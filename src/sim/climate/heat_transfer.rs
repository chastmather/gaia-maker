use super::*;
use crate::{
    reporting::stat::PlanetStats,
    sim::buildings::BuildingEffect,
    sim::climate::{atmosphere::Atmosphere, water::WaterParams},
    sim::terrain::{TileCoords, TileNeighbors, biome::Biome},
    sim::{PlanetSimulationSet, Sim, params::PLCurve},
    world::{AirTemperature, AttrMap, KELVIN_CELSIUS, Planet, SeaTemperature, Tile},
};
use bevy::{ecs::schedule::ScheduleLabel, math::NormedVectorSpace};
use serde_with::serde_as;

/// Cloud cover [%] for one tile.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct CloudCover {
    amount: f32,
}

impl Default for CloudCover {
    fn default() -> Self {
        Self { amount: 50.0 }
    }
}

impl CloudCover {
    fn amount(&self) -> f32 {
        self.amount
    }
}

/// Computed albedo for one tile.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Albedo {
    value: f32,
}

impl Default for Albedo {
    fn default() -> Self {
        Self { value: 0.0 }
    }
}

impl Albedo {
    pub(crate) fn value(&self) -> f32 {
        self.value
    }

    pub(crate) fn set(&mut self, value: f32) {
        self.value = value;
    }

    fn absorbed_insolation(&self, insolation: f32) -> f32 {
        insolation * (1.0 - self.value())
    }
}

/// Combined heat capacity of a tile's air column and surface layer [J/K].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HeatCapacity(f32);

impl HeatCapacity {
    fn new(value: f32) -> Self {
        Self(value)
    }

    /// Heat content [J] at `temperature`.
    fn heat_content(&self, temperature: impl Into<Temperature>) -> f32 {
        self.0 * temperature.into().as_kelvin() as f32
    }

    /// Temperature for `heat` [J].
    fn temperature(&self, heat: f32) -> Temperature {
        Temperature::Kelvin((heat / self.0) as u64)
    }
}

/// Kilograms per megatonne.
const KG_PER_MEGATONNE: f32 = 1.0E+9;

/// Heat capacity of the air column above one tile [J/K].
///
/// This excludes the land or sea surface layer and is used for horizontal air
/// heat diffusion.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AirHeatCapacity(f32);

impl AirHeatCapacity {
    /// `atmosphere_mass` [Mt], `air_heat_cap` [J/(kg*K)]; returns [J/K] per tile.
    fn per_tile(atmosphere_mass: f32, tile_count: usize, air_heat_cap: f32) -> Self {
        Self(atmosphere_mass / tile_count as f32 * air_heat_cap * KG_PER_MEGATONNE)
    }
}

struct GreenhouseEffect {
    base: f32,
    height_decrease: f32,
    atmosphere: f32,
}

impl GreenhouseEffect {
    fn new(co2_effect: f32, cloud_effect: f32, height_decrease: f32, atmosphere: f32) -> Self {
        Self {
            base: (co2_effect + cloud_effect).clamp(0.0, 1.0),
            height_decrease,
            atmosphere,
        }
    }

    fn base(&self) -> f32 {
        self.base
    }

    fn at_height(&self, height_above_sea_level: i32) -> f32 {
        self.base
            * (1.0 - self.height_decrease * height_above_sea_level.max(0) as f32 * self.atmosphere)
                .max(0.0)
    }
}

struct AtmosphereRadiation {
    tile_area: f32,
    geothermal_power_per_tile: f32,
    seconds_per_step: f32,
}

impl AtmosphereRadiation {
    fn new(
        tile_area: f32,
        geothermal_power_per_tile: f32,
        secs_per_cycle: f32,
        steps: usize,
    ) -> Self {
        Self {
            tile_area,
            geothermal_power_per_tile,
            seconds_per_step: secs_per_cycle / steps as f32,
        }
    }

    fn heat_exchange(
        &self,
        current_temperature: impl Into<Temperature>,
        absorbed_insolation: f32,
        greenhouse_effect: f32,
    ) -> f32 {
        let inflow = absorbed_insolation * self.tile_area + self.geothermal_power_per_tile;
        let outflow = STEFAN_BOLTZMANN_CONSTANT
            * current_temperature.into().powi(4).as_kelvin() as f32
            * self.tile_area
            * (1.0 - greenhouse_effect);
        (inflow - outflow) * self.seconds_per_step
    }
}

/// Stefan-Boltzmann Constant [W/(m2*K4)]
const STEFAN_BOLTZMANN_CONSTANT: f32 = 5.670E-8;

#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
struct AtmosphereTemperatureStep;

/// Heat accumulated while all tiles still read the previous air temperature.
#[derive(Component, Default)]
struct AtmosphereHeat(f32);
/// Per-tile air heat-transfer working state.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[require(AtmosphereHeat)]
pub(crate) struct ClimateState {
    pub insolation: f32,
    /// Heat capacity of the air column above this tile [J/K].
    ///
    /// Used for horizontal air heat diffusion.
    pub air_heat_cap: AirHeatCapacity,
    /// Combined heat capacity of this tile's air column and surface layer [J/K].
    ///
    /// Used to convert accumulated heat into air temperature.
    pub total_heat_cap: HeatCapacity,
}

/// Per-tile sea heat-transfer working state.
///
/// Present only on tiles with a deep sea layer; component presence is the
/// water-climate predicate.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WaterClimate {
    /// Working deep-sea temperature [K].
    pub temp: SeaTemperature,
    /// Heat capacity of the deep sea layer [J/K].
    pub heat_cap: f32,
}

pub(crate) struct HeatTransfer;

impl Plugin for HeatTransfer {
    fn build(&self, app: &mut App) {
        assets(app);
        app.init_resource::<SolarPower>()
            .init_schedule(AtmosphereTemperatureStep)
            .add_systems(
                AtmosphereTemperatureStep,
                (
                    begin_atmosphere_heat_step,
                    accumulate_atmosphere_radiation,
                    accumulate_atmosphere_diffusion,
                    accumulate_atmosphere_structure_heat,
                    finish_atmosphere_temperature_step,
                ),
            )
            .add_systems(
                FixedUpdate,
                (
                    calc_insolation,
                    update_heat_capacities,
                    update_albedo,
                    advance_atmosphere_temperature,
                    prepare_sea_heat_diffusion,
                    diffuse_sea_heat,
                    exchange_atmosphere_sea_heat,
                    store_temperatures,
                )
                    .in_set(PlanetSimulationSet),
            );
    }
}

fn calc_insolation(
    planet: Res<Planet>,
    solar: Res<SolarPower>,
    params: Res<HeatTransferParams>,
    mut memo: Local<f32>,
    added: Query<(), Added<TileCoords>>,
    mut tiles: Query<(&TileCoords, &mut ClimateState)>,
) {
    let solar_power = planet.identity.solar_constant * solar.multiplier();

    if memo.distance(solar_power) < 1.0e-3 && added.is_empty() {
        return;
    }

    *memo = solar_power;

    for (coords, mut climate) in &mut tiles {
        climate.insolation =
            solar_power * params.latitude_insolation_table.sample(coords.lat().abs());
    }
}

fn update_heat_capacities(
    planet: Res<Planet>,
    atmo: Res<Atmosphere>,
    params: Res<HeatTransferParams>,
    water: Res<WaterParams>,
    mut commands: Commands,
    mut tiles: Query<(
        Entity,
        &Tile,
        &SeaTemperature,
        &mut ClimateState,
        Option<&mut WaterClimate>,
    )>,
) {
    let air_heat_cap_per_tile =
        AirHeatCapacity::per_tile(atmo.total_mass(), planet.size(), params.air_heat_cap);
    let tile_area = planet.tile_area();

    for (entity, tile, sea, mut climate, water_climate) in &mut tiles {
        let surface_heat_cap = match tile.biome {
            Biome::Ocean => params.sea_heat_cap * params.sea_surface_depth as f32,
            _ => params.land_surface_heat_cap,
        };
        climate.air_heat_cap = air_heat_cap_per_tile;
        climate.total_heat_cap =
            HeatCapacity::new(air_heat_cap_per_tile.0 + surface_heat_cap * tile_area);

        let deep_layer_thickness = deep_sea_layer_thickness(water.height(tile), &params);
        if deep_layer_thickness > 0 {
            let heat_cap = params.sea_heat_cap * deep_layer_thickness as f32 * tile_area;
            match water_climate {
                Some(mut water_climate) => water_climate.heat_cap = heat_cap,
                None => {
                    commands.entity(entity).insert(WaterClimate {
                        temp: *sea,
                        heat_cap,
                    });
                }
            }
        } else if water_climate.is_some() {
            commands.entity(entity).remove::<WaterClimate>();
        }
    }
}

fn update_albedo(
    sim_params: Res<HeatTransferParams>,
    biomes: Res<AttrMap<Biome>>,
    mut tiles: Query<(&mut Albedo, &Tile, &CloudCover)>,
) {
    for (mut albedo, tile, cloud) in &mut tiles {
        let cloud_albedo = sim_params.cloud_albedo_table.sample(cloud.amount());
        let tile_albedo = biomes[&tile.biome].albedo;
        albedo.set((tile_albedo * tile_albedo + cloud_albedo * cloud_albedo).sqrt());
    }
}

fn advance_atmosphere_temperature(mut commands: Commands, params: Res<HeatTransferParams>) {
    for _ in 0..params.n_loop_atmo_heat_calc {
        commands.run_schedule(AtmosphereTemperatureStep);
    }
}

fn begin_atmosphere_heat_step(
    mut tiles: Query<(&ClimateState, &AirTemperature, &mut AtmosphereHeat)>,
) {
    for (climate, air, mut heat) in &mut tiles {
        heat.0 = climate.total_heat_cap.heat_content(*air);
    }
}

fn accumulate_atmosphere_radiation(
    planet: Res<Planet>,
    atmo: Res<atmosphere::Atmosphere>,
    params: Res<HeatTransferParams>,
    water: Res<WaterParams>,
    mut tiles: Query<(
        &Tile,
        &Albedo,
        &AirTemperature,
        &ClimateState,
        &mut AtmosphereHeat,
    )>,
) {
    let greenhouse = GreenhouseEffect::new(
        params.co2_green_house_effect_table.sample(atmo.pp_co2()),
        params
            .cloud_green_house_effect_table
            .sample(atmo.cloud_amount()),
        params.green_house_effect_height_decrease,
        atmo.atm(),
    );
    let radiation = AtmosphereRadiation::new(
        planet.tile_area(),
        planet.identity.geothermal_power / planet.size() as f32,
        params.secs_per_cycle,
        params.n_loop_atmo_heat_calc,
    );

    for (tile, albedo, air, climate, mut accumulated) in &mut tiles {
        let absorbed_insolation = albedo.absorbed_insolation(climate.insolation);
        let greenhouse_effect = greenhouse.at_height(water.height(tile));
        let heat = radiation.heat_exchange(*air, absorbed_insolation, greenhouse_effect);
        accumulated.0 += heat;
    }
}

fn accumulate_atmosphere_diffusion(
    params: Res<HeatTransferParams>,
    mut tiles: Query<(
        &AirTemperature,
        &ClimateState,
        &TileNeighbors,
        &mut AtmosphereHeat,
    )>,
    climates: Query<&AirTemperature>,
) {
    for (air, climate, neighbors, mut heat) in &mut tiles {
        heat.0 += climates
            .iter_many(neighbors.cardinal())
            .matched()
            .map(|adjacent| {
                let delta_temp = adjacent.as_kelvin() as f32 - air.as_kelvin() as f32;
                0.5 * params.air_diffusion_factor * climate.air_heat_cap.0 * delta_temp
            })
            .sum::<f32>();
    }
}

fn accumulate_atmosphere_structure_heat(
    mut heaters: Query<(&BuildingEffect, &mut AtmosphereHeat)>,
) {
    for (effect, mut accumulated) in &mut heaters {
        if let BuildingEffect::Heater { heat } = effect {
            accumulated.0 += *heat;
        }
    }
}

fn finish_atmosphere_temperature_step(
    mut tiles: Query<(&ClimateState, &mut AirTemperature, &AtmosphereHeat)>,
) {
    for (climate, mut air, heat) in &mut tiles {
        let temp = climate.total_heat_cap.temperature(heat.0);
        air.set_from_kelvin(temp);
    }
}

fn prepare_sea_heat_diffusion(mut tiles: Query<(&SeaTemperature, &mut WaterClimate)>) {
    for (sea, mut water) in &mut tiles {
        water.temp = *sea;
    }
}

fn diffuse_sea_heat(
    params: Res<HeatTransferParams>,
    mut tiles: Query<(&WaterClimate, &TileNeighbors, &mut SeaTemperature)>,
    climates: Query<&WaterClimate>,
) {
    for (water, neighbors, mut sea) in &mut tiles {
        let old_heat_amount = water.heat_cap * water.temp.as_kelvin() as f32;
        let adjacent_tile_flow: f32 = climates
            .iter_many(neighbors.cardinal())
            .matched()
            .map(|adjacent| {
                let delta_temp = adjacent.temp.as_kelvin() as f32 - water.temp.as_kelvin() as f32;
                let c = water.heat_cap.min(adjacent.heat_cap);
                0.5 * params.sea_diffusion_factor * c * delta_temp
            })
            .sum();
        let temp = (old_heat_amount + adjacent_tile_flow) / water.heat_cap;
        sea.set_from_kelvin(temp);
    }
}

fn exchange_atmosphere_sea_heat(
    planet: Res<Planet>,
    params: Res<HeatTransferParams>,
    water: Res<WaterParams>,
    mut tiles: Query<(
        &Tile,
        &mut AirTemperature,
        &mut SeaTemperature,
        &WaterClimate,
        &ClimateState,
    )>,
) {
    for (tile, mut air, mut sea, water_climate, climate) in &mut tiles {
        let deep_layer_thickness = deep_sea_layer_thickness(water.height(tile), &params);
        let d = params
            .sea_heat_transfer_layer_thickness
            .min(deep_layer_thickness);
        let t_surface = *air;
        let t_deep = *sea;
        let delta_q = 0.25
            * (t_deep.as_kelvin() as f32 - t_surface.as_kelvin() as f32)
            * planet.tile_area()
            * d as f32
            * params.sea_heat_cap;

        let air_temp = t_surface.as_kelvin() as f32 + delta_q / climate.total_heat_cap.0;
        air.set_from_kelvin(air_temp);

        let sea_temp = t_deep.as_kelvin() as f32 - delta_q / water_climate.heat_cap;
        sea.set_from_kelvin(sea_temp);
    }
}

fn store_temperatures(
    mut stat: ResMut<PlanetStats>,
    mut sum_temp: Local<f64>,
    mut sum_sea_temp: Local<f64>,
    mut n_sea_tile: Local<usize>,
    mut tiles: Query<(&Tile, &AirTemperature, &SeaTemperature)>,
) {
    *sum_temp = 0.0;
    *sum_sea_temp = 0.0;
    *n_sea_tile = 0;
    for (tile, air, sea) in &mut tiles {
        *sum_temp += air.as_kelvin() as f64;

        if tile.is_sea() {
            *sum_sea_temp += sea.as_kelvin() as f64;
            *n_sea_tile += 1;
        }
    }

    stat.average_air_temp = (*sum_temp / tiles.count() as f64) as f32;

    if *n_sea_tile > 0 {
        stat.average_sea_temp = (*sum_sea_temp / *n_sea_tile as f64) as f32;
    } else {
        stat.average_sea_temp = KELVIN_CELSIUS;
    }
}

fn deep_sea_layer_thickness(height_above_sea_level: i32, sim: &HeatTransferParams) -> i32 {
    (-height_above_sea_level - sim.sea_surface_depth)
        .min(sim.max_deep_sea_layer_thickness)
        .max(0)
}

// Calculate initial temperature at the first simulation
fn init_temp(
    atmo: Res<Atmosphere>,
    params: Res<HeatTransferParams>,
    tiles: Query<(
        &Albedo,
        &mut AirTemperature,
        &mut SeaTemperature,
        &ClimateState,
        Option<&mut WaterClimate>,
    )>,
) {
    let greenhouse = GreenhouseEffect::new(
        params.co2_green_house_effect_table.sample(atmo.pp_co2()),
        params
            .cloud_green_house_effect_table
            .sample(atmo.cloud_amount()),
        params.green_house_effect_height_decrease,
        atmo.atm(),
    );
    let greenhouse_effect = greenhouse.base();
    let gh = STEFAN_BOLTZMANN_CONSTANT * (1.0 - greenhouse_effect);

    for (albedo, mut air, mut sea, climate, water) in tiles {
        let temp4 = (1.0 - albedo.value()) * climate.insolation / gh;
        let temp = Temperature::fourth_root(temp4);
        air.set_from_kelvin(temp);
        if let Some(mut water) = water {
            sea.set_from_kelvin(temp);
            water.temp = *sea;
        }
    }
}

fn fill_albedo(In(value): In<f32>, mut tiles: Query<&mut Albedo>) {
    for mut albedo in &mut tiles {
        albedo.set(value);
    }
}

impl Atmosphere {
    pub fn cloud_albedo(&self, params: &HeatTransferParams) -> f32 {
        params.cloud_albedo_table.sample(self.cloud_amount())
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, bevy::prelude::Resource)]
pub struct SolarPower {
    /// Multiplier for solar power
    multiplier: f32,
}

impl SolarPower {
    pub fn multiplier(&self) -> f32 {
        self.multiplier
    }

    pub fn multiplier_add_assign(&mut self, val: impl Into<f32>) {
        self.multiplier += val.into()
    }

    pub fn set_multiplier(&mut self, multiplier: f32) {
        self.multiplier = multiplier;
    }
}

impl Default for SolarPower {
    fn default() -> Self {
        Self { multiplier: 1.0 }
    }
}

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct HeatTransferParams {
    pub secs_per_cycle: f32,
    /// Heat capacity of air [J/(kg*K)]
    pub air_heat_cap: f32,
    /// Heat capacity of planet land surface [J/(K*m^2)]
    pub land_surface_heat_cap: f32,
    /// Heat capacity of planet sea [J/(K*m^3)]
    pub sea_heat_cap: f32,
    /// Depth of sea surface [m]
    pub sea_surface_depth: i32,
    /// Thickness of sea heat transfer layer [m]
    pub sea_heat_transfer_layer_thickness: i32,
    /// Max thickness of deep sea layer [m]
    pub max_deep_sea_layer_thickness: i32,
    /// Latitude and averaged insolation table
    pub latitude_insolation_table: PLCurve,
    /// The ratio of tile air diffusion
    pub air_diffusion_factor: f32,
    /// The ratio of tile sea diffusion
    pub sea_diffusion_factor: f32,
    /// The number of loop of atmosphere heat transfer calculation
    pub n_loop_atmo_heat_calc: usize,
    /// Albedo by cloud table
    pub cloud_albedo_table: PLCurve,
    /// Greeh house effect table of CO2
    pub co2_green_house_effect_table: PLCurve,
    /// Greeh house effect table of cloud
    pub cloud_green_house_effect_table: PLCurve,
    /// Greeh house effect decrease by height at 1atm
    pub green_house_effect_height_decrease: f32,
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<HeatTransferParams>(app, "params/default.heat_transfer.ron");
}
