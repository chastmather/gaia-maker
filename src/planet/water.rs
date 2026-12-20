use super::misc::bisection;
use super::*;
use bevy::{
    ecs::resource::Resource,
    prelude::{Res, ResMut},
};
use geom::Direction;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, FromWorld, Resource)]
pub struct Water {
    /// Volume of water including ice [m^3]
    pub water_volume: f32,
    /// Sea level [m]
    pub sea_level: i32,
    /// Volume of ice [m^3]
    pub ice_volume: f32,
}

impl Water {
    pub fn new(start_params: &StartParams) -> Self {
        Water {
            water_volume: start_params.water_volume,
            sea_level: 0,
            ice_volume: 0.0,
        }
    }

    pub fn sea_water_volume(&self) -> f32 {
        let v = self.water_volume - self.ice_volume;
        if v > 0.0 { v } else { 0.0 }
    }
}

fn update_tile_sea_level(tile: &mut Tile, sea_level: i32, params: &Params) {
    if tile.height < sea_level && tile.biome.is_land() {
        tile.biome = Biome::Ocean;
        tile.sea_temp = tile.temp;
    } else if tile.height >= sea_level && tile.biome.is_sea() {
        tile.fertility *= params.sim.change_from_ocean_fertility_factor;
        tile.biome = Biome::Rock;
    }
}

impl Planet {
    pub fn sim_water(
        mut planet: ResMut<Planet>,
        mut sim: ResMut<Sim>,
        params: Res<Params>,
        mut tiles: Tiles,
    ) {
        planet.update_sea_level(&mut tiles, &sim, &params);
        planet.advance_rainfall_calc(&mut tiles, &mut sim, &params);
        planet.snow_calc(&mut tiles, &mut sim, &params);
    }

    pub fn update_sea_level(&mut self, tiles: &mut Tiles, sim: &Sim, params: &Params) {
        self.water.sea_level = bisection(
            |x| self.target_function(sim, x, tiles),
            0.0,
            10000.0,
            10,
            10.0,
        ) as i32;

        for p in tiles.iter_idx() {
            let sea_level = self.water.sea_level;
            let mut tile = tiles.get_mut(p);
            update_tile_sea_level(&mut tile, sea_level, params);
        }
    }

    pub fn update_sea_level_map(&mut self, map: &mut PlanetMap<Tile>, sim: &Sim, params: &Params) {
        self.water.sea_level = bisection(
            |x| self.target_function_map(sim, x, map),
            0.0,
            10000.0,
            10,
            10.0,
        ) as i32;

        for tile in map.iter_mut() {
            update_tile_sea_level(tile, self.water.sea_level, params);
        }
    }

    fn target_function(&self, sim: &Sim, assumed_sea_level: f32, tiles: &Tiles) -> f32 {
        let tile_area = sim.tile_area;
        let sum: f32 = tiles
            .iter()
            .map(|tile| {
                let height = tile.height as f32;
                if height < assumed_sea_level {
                    (assumed_sea_level - height) * tile_area
                } else {
                    0.0
                }
            })
            .sum();
        sum - self.water.sea_water_volume()
    }

    fn target_function_map(&self, sim: &Sim, assumed_sea_level: f32, map: &PlanetMap<Tile>) -> f32 {
        let tile_area = sim.tile_area;
        let sum: f32 = map
            .iter()
            .map(|tile| {
                let height = tile.height as f32;
                if height < assumed_sea_level {
                    (assumed_sea_level - height) * tile_area
                } else {
                    0.0
                }
            })
            .sum();
        sum - self.water.sea_water_volume()
    }

    pub fn advance_rainfall_calc(&mut self, tiles: &mut Tiles, sim: &mut Sim, params: &Params) {
        let map_iter_idx = tiles.iter_idx();
        let coords_converter = sim.coords_converter();

        // Calculate new vapor amount of tiles
        for _ in 0..params.sim.n_loop_vapor_calc {
            for p in map_iter_idx {
                let tile = tiles.get(p);
                let biome = tile.biome;
                let height_here = tile.height;
                let building_effect = self.working_building_effect(tiles, p, params);
                let vapor_new = if biome == Biome::Ocean {
                    params.sim.ocean_vaporization_table.sample(tile.temp) / RAINFALL_DURATION
                } else if let Some(BuildingEffect::Vapor { value }) = building_effect {
                    value / RAINFALL_DURATION
                } else {
                    let adjacent_tile_flow: f32 = Direction::FOUR_DIRS
                        .into_iter()
                        .map(|dir| {
                            if let Some(adjacent_tile) = coords_converter.conv(p + dir.as_coords())
                            {
                                let diff_height =
                                    (tiles.get(adjacent_tile).height - height_here).max(0);
                                let d = params.sim.vapor_diffusion_factor
                                    / (1.0
                                        + diff_height as f32
                                            * params.sim.coeff_vapor_diffusion_adjust_by_h_diff);
                                let delta_vapor =
                                    (sim.vapor[adjacent_tile] - sim.vapor[p]).max(0.0);
                                0.5 * d * delta_vapor
                            } else {
                                0.0
                            }
                        })
                        .sum();
                    let loss = sim.vapor[p]
                        * params.sim.vapor_loss_ratio
                        * (1.0 - params.biomes[&biome].revaporization_ratio);
                    sim.vapor[p] + adjacent_tile_flow - loss
                };
                sim.vapor_new[p] = vapor_new;
            }
            std::mem::swap(&mut sim.vapor, &mut sim.vapor_new);
        }

        // f64 accumulator: `Stat` stores the resulting average as f32.
        let mut sum_rainfall = 0.0;

        // Set calculated new rainfall
        for p in map_iter_idx {
            let mut tile = tiles.get_mut(p);
            tile.vapor = sim.vapor[p];
            let rainfall = sim.vapor[p] * RAINFALL_DURATION;
            tile.rainfall = rainfall;
            sum_rainfall += rainfall as f64;
            let temp = (tile.temp - KELVIN_CELSIUS).max(0.0);
            sim.humidity[p] = (rainfall
                - params.sim.drying_factors.0 * (temp - params.sim.drying_factors.1))
                .max(0.0);
        }

        self.stat.average_rainfall = sum_rainfall as f32 / self.size() as f32;
    }

    pub fn snow_calc(&mut self, tiles: &mut Tiles, sim: &mut Sim, params: &Params) {
        let mut ice_height_sum = 0.0;

        for p in tiles.iter_idx() {
            let mut tile = tiles.get_mut(p);
            let t = tile.temp;

            if t > params.sim.ice_melting_temp {
                if tile.ice > 0.0 {
                    let d = t - params.sim.ice_melting_temp;
                    tile.ice -= params.sim.ice_melting_height_per_temp * d;
                    if tile.ice < 0.0 {
                        tile.ice = 0.0;
                    }
                }
            } else {
                let a = tile.rainfall + 0.1 * -(t - KELVIN_CELSIUS);
                debug_assert!(a >= 0.0);
                let ice_limit = params.sim.ice_thickness_limit_table.sample(a);
                let mass = tile.rainfall * params.sim.fallen_snow_factor;
                if ice_limit > tile.ice + mass {
                    tile.ice += mass;
                } else if ice_limit > tile.ice {
                    tile.ice = ice_limit;
                }
            }

            ice_height_sum += tile.ice as f64;
        }

        self.water.ice_volume = ice_height_sum as f32 * sim.tile_area;
    }
}
