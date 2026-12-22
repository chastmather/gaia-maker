use crate::buildings::structure::BuildingEffect;
use crate::reporting::stat::PlanetStats;
use crate::sim::params::PLCurve;
use crate::sim::sim::Sim;
use crate::support::{misc::bisection, serde_with_types::CelsiusCurve};
use crate::terrain::biome::Biome;
use crate::terrain::tiles::TileNeighbors;
use crate::world::{AttrMap, KELVIN_CELSIUS, Planet, PlanetMap, Tile};
use bevy::ecs::world::FromWorld;
use bevy::prelude::*;
use bevy::{
    ecs::resource::Resource,
    prelude::{Res, ResMut},
};
use serde::{Deserialize, Serialize};

pub const RAINFALL_DURATION: f32 = 360.0;

#[derive(Component, Default)]
pub struct WaterState {
    vapor_new: f32,
    pub humidity: f32,
}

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
    pub fn new(water_volume: f32) -> Self {
        Water {
            water_volume,
            sea_level: 0,
            ice_volume: 0.0,
        }
    }

    pub fn sea_water_volume(&self) -> f32 {
        let v = self.water_volume - self.ice_volume;
        if v > 0.0 { v } else { 0.0 }
    }
}

fn update_tile_sea_level(tile: &mut Tile, sea_level: i32, fertility_factor: f32) {
    if tile.height < sea_level && tile.biome.is_land() {
        tile.biome = Biome::Ocean;
        tile.sea_temp = tile.temp;
    } else if tile.height >= sea_level && tile.biome.is_sea() {
        tile.fertility *= fertility_factor;
        tile.biome = Biome::Rock;
    }
}

fn water_balance<'a>(
    tiles: impl Iterator<Item = &'a Tile>,
    sea_level: f32,
    tile_area: f32,
    sea_water_volume: f32,
) -> f32 {
    tiles
        .map(|tile| (sea_level - tile.height as f32).max(0.0) * tile_area)
        .sum::<f32>()
        - sea_water_volume
}

pub fn sim_update_sea_level(
    mut planet: ResMut<Planet>,
    sim: Res<Sim>,
    water: Res<WaterParams>,
    mut tiles: Query<&mut Tile>,
) {
    let volume = planet.water.sea_water_volume();
    let sea_level = bisection(
        |x| water_balance(tiles.iter(), x, sim.tile_area, volume),
        0.0,
        10000.0,
        10,
        10.0,
    ) as i32;
    planet.water.sea_level = sea_level;
    for mut tile in &mut tiles {
        update_tile_sea_level(
            &mut tile,
            sea_level,
            water.change_from_ocean_fertility_factor,
        );
    }
}

pub fn sim_advance_rainfall_calc(
    planet: Res<Planet>,
    mut stats: ResMut<PlanetStats>,
    biomes: Res<AttrMap<Biome>>,
    water: Res<WaterParams>,
    mut tiles: ParamSet<(
        (
            Query<(
                &Tile,
                &TileNeighbors,
                Option<&BuildingEffect>,
                &mut WaterState,
            )>,
            Query<&Tile>,
        ),
        Query<(&mut Tile, &mut WaterState)>,
    )>,
) {
    for _ in 0..water.n_loop_vapor_calc {
        let (mut sources, adjacent) = tiles.p0();
        for (tile, neighbors, effect, mut state) in &mut sources {
            state.vapor_new = if tile.biome == Biome::Ocean {
                water.ocean_vaporization_table.sample(tile.temp) / RAINFALL_DURATION
            } else if let Some(BuildingEffect::Vapor { value }) = effect {
                *value / RAINFALL_DURATION
            } else {
                let flow: f32 = adjacent
                    .iter_many(neighbors.cardinal())
                    .matched()
                    .map(|other| {
                        let diff_height = (other.height - tile.height).max(0);
                        let d = water.vapor_diffusion_factor
                            / (1.0
                                + diff_height as f32
                                    * water.coeff_vapor_diffusion_adjust_by_h_diff);
                        0.5 * d * (other.vapor - tile.vapor).max(0.0)
                    })
                    .sum();
                let loss = tile.vapor
                    * water.vapor_loss_ratio
                    * (1.0 - biomes[&tile.biome].revaporization_ratio);
                tile.vapor + flow - loss
            };
        }
        for (mut tile, state) in &mut tiles.p1() {
            tile.vapor = state.vapor_new;
        }
    }

    let mut sum_rainfall = 0.0;
    for (mut tile, mut state) in &mut tiles.p1() {
        let rainfall = tile.vapor * RAINFALL_DURATION;
        tile.rainfall = rainfall;
        sum_rainfall += rainfall as f64;
        let temp = (tile.temp - KELVIN_CELSIUS).max(0.0);
        state.humidity =
            (rainfall - water.drying_factors.0 * (temp - water.drying_factors.1)).max(0.0);
    }
    stats.average_rainfall = sum_rainfall as f32 / planet.size() as f32;
}

pub fn sim_snow_calc(
    mut planet: ResMut<Planet>,
    sim: Res<Sim>,
    water: Res<WaterParams>,
    mut tiles: Query<&mut Tile>,
) {
    let mut ice_height_sum = 0.0;
    for mut tile in &mut tiles {
        let t = tile.temp;

        if t > water.ice_melting_temp {
            if tile.ice > 0.0 {
                let d = t - water.ice_melting_temp;
                tile.ice -= water.ice_melting_height_per_temp * d;
                if tile.ice < 0.0 {
                    tile.ice = 0.0;
                }
            }
        } else {
            let a = tile.rainfall + 0.1 * -(t - KELVIN_CELSIUS);
            debug_assert!(a >= 0.0);
            let ice_limit = water.ice_thickness_limit_table.sample(a);
            let mass = tile.rainfall * water.fallen_snow_factor;
            if ice_limit > tile.ice + mass {
                tile.ice += mass;
            } else if ice_limit > tile.ice {
                tile.ice = ice_limit;
            }
        }

        ice_height_sum += tile.ice as f64;
    }
    planet.water.ice_volume = ice_height_sum as f32 * sim.tile_area;
}

impl Planet {
    pub fn update_sea_level_map(
        &mut self,
        map: &mut PlanetMap<Tile>,
        sim: &Sim,
        fertility_factor: f32,
    ) -> f32 {
        let sea_level = bisection(
            |x| water_balance(map.iter(), x, sim.tile_area, self.water.sea_water_volume()),
            0.0,
            10000.0,
            10,
            10.0,
        );
        self.water.sea_level = sea_level as i32;

        for tile in map.iter_mut() {
            update_tile_sea_level(tile, self.water.sea_level, fertility_factor);
        }
        sea_level
    }
}
use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct WaterParams {
    /// The number of loop of vapor transfer calculation
    pub n_loop_vapor_calc: usize,
    /// The ratio of tile vapor diffusion
    pub vapor_diffusion_factor: f32,
    /// Coefficent to adjust vapor diffusion by height difference
    pub coeff_vapor_diffusion_adjust_by_h_diff: f32,
    /// The ratio of vapor loss
    pub vapor_loss_ratio: f32,
    /// Vaporizaion from ocean tile - °C table
    #[serde_as(as = "CelsiusCurve")]
    pub ocean_vaporization_table: PLCurve,
    /// Drying factors for humidity calculation (humidity = rainfall - factors.0 * (temperature + factors.1))
    pub drying_factors: (f32, f32),
    /// Ice melting temperature [K]
    pub ice_melting_temp: f32,
    /// Ice melting speed [m/K]
    pub ice_melting_height_per_temp: f32,
    /// Table to calculate (rainfall - 0.1 * temp[°C]) -> ice thickness limit [m]
    pub ice_thickness_limit_table: PLCurve,
    /// Factor for adding ice height from rainfall [m/(rainfall)mm]
    pub fallen_snow_factor: f32,
    /// Fertility factor when changed from ocean
    pub change_from_ocean_fertility_factor: f32,
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<WaterParams>(app, "params/default.water.ron");
}
