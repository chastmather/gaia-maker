use super::*;
use crate::{
    reporting::stat::PlanetStats,
    sim::buildings::BuildingEffect,
    sim::terrain::{TileNeighbors, biome::Biome},
    sim::{PlanetSimulationSet, params::PLCurve},
    support::{misc::bisection, serde_with_types::CelsiusCurve},
    world::{AirTemperature, AttrMap, Planet, PlanetMap, SeaTemperature, Temperature, Tile},
};

pub(crate) struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        assets(app);
        app.add_systems(
            FixedUpdate,
            (
                sim_update_sea_level,
                sim_advance_rainfall_calc,
                sim_snow_calc,
            )
                .in_set(PlanetSimulationSet),
        );
    }
}

pub const RAINFALL_DURATION: f32 = 360.0;

#[derive(Component, Default)]
pub struct WaterState {
    vapor_new: f32,
    pub humidity: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, Resource)]
pub struct Water {
    /// Volume of water including ice [m^3]
    pub water_volume: f32,
    /// Sea level [m]
    pub sea_level: i32,
    /// Volume of ice [m^3]
    pub ice_volume: f32,
}

#[derive(Deserialize)]
pub(crate) struct InitialWater {
    pub water_volume: f32,
}

impl FromWorld for InitialWater {
    fn from_world(_: &mut World) -> Self {
        crate::sim::new::read_start()
    }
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

fn update_tile_sea_level(tile: &mut Tile, sea_level: i32, fertility_factor: f32) -> bool {
    if tile.height < sea_level && tile.biome.is_land() {
        tile.biome = Biome::Ocean;
        true
    } else {
        if tile.height >= sea_level && tile.biome.is_sea() {
            tile.fertility *= fertility_factor;
            tile.biome = Biome::Rock;
        }
        false
    }
}

pub fn sim_update_sea_level(
    planet: Res<Planet>,
    mut water: ResMut<WaterParams>,
    mut tiles: ParamSet<(
        Query<&Tile>,
        Query<(&mut Tile, &AirTemperature, &mut SeaTemperature)>,
    )>,
) {
    let volume = water.bulk.sea_water_volume();
    let sea_level = bisection(
        |x| water_balance(tiles.p0().iter(), x, planet.tile_area(), volume),
        0.0,
        10000.0,
        10,
        10.0,
    ) as i32;
    water.bulk.sea_level = sea_level;
    let fertility_factor = water.change_from_ocean_fertility_factor;
    for (mut tile, &air, mut sea) in &mut tiles.p1() {
        if update_tile_sea_level(&mut tile, sea_level, fertility_factor) {
            sea.set_from_kelvin(*air);
        }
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
                &AirTemperature,
            )>,
            Query<&Tile>,
        ),
        Query<(&mut Tile, &mut WaterState, &AirTemperature)>,
    )>,
) {
    for _ in 0..water.n_loop_vapor_calc {
        let (mut sources, adjacent) = tiles.p0();
        for (tile, neighbors, effect, mut state, &air) in sources {
            state.vapor_new = if tile.biome == Biome::Ocean {
                water.ocean_vaporization_table.sample(air.as_kelvin()) / RAINFALL_DURATION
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
        for (mut tile, state, _) in &mut tiles.p1() {
            tile.vapor = state.vapor_new;
        }
    }

    let mut sum_rainfall = 0.0;
    for (mut tile, mut state, air) in &mut tiles.p1() {
        let rainfall = tile.vapor * RAINFALL_DURATION;
        tile.rainfall = rainfall;
        sum_rainfall += rainfall as f64;
        state.humidity = water.drying_factors.humidity(rainfall, air);
    }
    stats.average_rainfall = sum_rainfall as f32 / planet.size() as f32;
}

pub fn sim_snow_calc(
    planet: Res<Planet>,
    mut water: ResMut<WaterParams>,
    tiles: Query<(&AirTemperature, &mut Tile)>,
    mut ice_height_sum: Local<f32>,
) {
    *ice_height_sum = 0.0;
    for (air, mut tile) in tiles {
        let melting_rate = water.melting_rate(air);
        if melting_rate > 0.0 {
            if tile.ice > 0.0 {
                tile.ice -= melting_rate;
                if tile.ice < 0.0 {
                    tile.ice = 0.0;
                }
            }
        } else {
            let temp_c = air.as_celsius();
            let a = tile.rainfall - water.snow_rainfall_per_celsius * temp_c;
            debug_assert!(a >= 0.0);
            let ice_limit = water.ice_thickness_limit_table.sample(a);
            let mass = tile.rainfall * water.fallen_snow_factor;
            tile.ice = (tile.ice + mass).min(ice_limit).max(tile.ice);
        }

        *ice_height_sum += tile.ice;
    }
    water.bulk.ice_volume = *ice_height_sum * planet.tile_area();
}

use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub(crate) struct WaterParams {
    #[serde(default)]
    pub bulk: Water,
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
    /// Drying factors for humidity calculation.
    pub drying_factors: DryingFactors,
    /// Ice melting temperature.
    pub ice_melting_temp: Temperature,
    /// Ice melting speed [m/K]
    pub ice_melting_height_per_temp: f32,
    /// Snow accumulation rainfall reduction [mm/°C]
    pub snow_rainfall_per_celsius: f32,
    /// Table mapping `rainfall - snow_rainfall_per_celsius * temp[°C]` [mm] to ice thickness limit [m].
    pub ice_thickness_limit_table: PLCurve,
    /// Factor for adding ice height from rainfall [m/(rainfall)mm]
    pub fallen_snow_factor: f32,
    /// Fertility factor when changed from ocean
    pub change_from_ocean_fertility_factor: f32,
}

impl WaterParams {
    pub fn height(&self, tile: &Tile) -> i32 {
        tile.height - self.bulk.sea_level
    }

    /// Adjust `bulk.water_volume` to reach the requested sea level or area, then
    /// update tile biomes for the resulting sea level.
    pub(crate) fn adjust_water_volume(
        &mut self,
        map: &mut PlanetMap<Tile>,
        tile_area: f32,
        target_sea_level: Option<f32>,
        target_sea_area: Option<f32>,
        difference_in_elevation: f32,
    ) {
        let target_sea_level =
            target_sea_level.map(|target_sea_level| target_sea_level * difference_in_elevation);
        let target_diff = target_sea_level.is_some().then_some(50.0).unwrap_or(0.02);
        let max_water_volume = self.bulk.water_volume;
        let (width, height) = map.sides();

        let water_volume = bisection(
            |water_volume| {
                let sea_level = bisection(
                    |x| water_balance(map.iter(), x, tile_area, water_volume),
                    0.0,
                    10000.0,
                    10,
                    10.0,
                );
                if let Some(target_sea_level) = target_sea_level {
                    sea_level - target_sea_level
                } else {
                    let sea_level = sea_level as i32;
                    let n_sea_tile = map.iter().filter(|tile| tile.height < sea_level).count();
                    let ratio = n_sea_tile as f32 / (width * height) as f32;
                    ratio - target_sea_area.unwrap()
                }
            },
            0.0,
            max_water_volume * 10.0,
            20,
            target_diff,
        );
        self.bulk.water_volume = water_volume;
        let sea_level = bisection(
            |x| water_balance(map.iter(), x, tile_area, water_volume),
            0.0,
            10000.0,
            10,
            10.0,
        ) as i32;
        self.bulk.sea_level = sea_level;
        for tile in map.iter_mut() {
            update_tile_sea_level(tile, sea_level, self.change_from_ocean_fertility_factor);
        }
    }
}

/// Drying factors for surface humidity calculation.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DryingFactors {
    /// Rainfall removed per degree above the threshold [mm/°C].
    pub rate: f32,
    /// Air temperature above which drying reduces rainfall.
    pub threshold: Temperature,
}

impl DryingFactors {
    /// Surface humidity [mm] after drying `rainfall` at `air`.
    pub fn humidity(&self, rainfall: f32, air: &AirTemperature) -> f32 {
        let temp_c = air.as_celsius().max(0.0);
        (rainfall - self.rate * (temp_c - self.threshold.as_celsius())).max(0.0)
    }
}

impl WaterParams {
    fn delta(&self, air: &AirTemperature) -> f32 {
        air.as_celsius() - self.ice_melting_temp.as_celsius()
    }

    /// Ice melting rate [m/cycle]; positive above the melting temperature.
    pub fn melting_rate(&self, air: &AirTemperature) -> f32 {
        self.ice_melting_height_per_temp * self.delta(air)
    }
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<WaterParams>(app, "params/default.water.ron");
}
