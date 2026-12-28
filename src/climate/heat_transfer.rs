use crate::buildings::structure::BuildingEffect;
use crate::climate::atmosphere::GasKind;
use crate::reporting::stat::PlanetStats;
use crate::sim::new::StartDefaults;
use crate::sim::params::PLCurve;
use crate::sim::Sim;
use crate::sim::simulation::{PlanetSimulation, PlanetStage};
use crate::terrain::biome::Biome;
use crate::terrain::{TileCoords, TileNeighbors};
use crate::world::{AttrMap, KELVIN_CELSIUS, Planet, Tile};
use bevy::prelude::*;
use bevy::{
    ecs::schedule::ScheduleLabel,
    math::NormedVectorSpace,
    prelude::{App, Commands, In, IntoScheduleConfigs, Plugin, Query, Res, ResMut},
};
use serde::{Deserialize, Serialize};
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

struct HeatCapacity(f32);

impl HeatCapacity {
    fn new(value: f32) -> Self {
        Self(value)
    }

    fn heat_content(&self, temperature: f32) -> f32 {
        self.0 * temperature
    }

    fn temperature(&self, heat: f32) -> f32 {
        heat / self.0
    }
}

struct AirHeatCapacity(f32);

impl AirHeatCapacity {
    fn per_tile(atmosphere_mass: f32, tile_count: usize, air_heat_cap: f32) -> Self {
        Self(atmosphere_mass / tile_count as f32 * air_heat_cap * 1.0E+9)
    }

    fn value(&self) -> f32 {
        self.0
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
        current_temperature: f32,
        absorbed_insolation: f32,
        greenhouse_effect: f32,
    ) -> f32 {
        let inflow = absorbed_insolation * self.tile_area + self.geothermal_power_per_tile;
        let outflow = STEFAN_BOLTZMANN_CONSTANT
            * current_temperature.powi(4)
            * self.tile_area
            * (1.0 - greenhouse_effect);
        (inflow - outflow) * self.seconds_per_step
    }
}

struct AtmosphereDiffusion {
    air_heat_cap_per_tile: f32,
    diffusion_factor: f32,
}

impl AtmosphereDiffusion {
    fn new(air_heat_cap_per_tile: f32, diffusion_factor: f32) -> Self {
        Self {
            air_heat_cap_per_tile,
            diffusion_factor,
        }
    }
}

/// Stefan-Boltzmann Constant [W/(m2*K4)]
const STEFAN_BOLTZMANN_CONSTANT: f32 = 5.670E-8;

#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
struct AtmosphereTemperatureStep;

/// Heat accumulated while all tiles still read the previous air temperature.
#[derive(Component, Default)]
struct AtmosphereHeat(f32);

/// Per-tile heat-transfer working state.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[require(AtmosphereHeat)]
pub(crate) struct ClimateState {
    pub insolation: f32,
    pub air_temp: f32,
    pub atmo_heat_cap: f32,
    pub water_temp: f32,
    pub water_heat_cap: f32,
}

impl ClimateState {
    pub(crate) fn new(temp: f32) -> Self {
        Self {
            air_temp: temp,
            ..default()
        }
    }
}

pub(crate) struct HeatTransfer;

impl Plugin for HeatTransfer {
    fn build(&self, app: &mut App) {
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
                PlanetSimulation,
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
                    .in_set(PlanetStage::HeatTransfer),
            );
    }
}

fn calc_insolation(
    planet: Res<Planet>,
    solar: Res<SolarPower>,
    params: Res<HeatTransferParams>,
    mut memo: Local<f32>,
    mut tiles: Query<(&TileCoords, &mut ClimateState)>,
) {
    let solar_power = planet.identity.solar_constant * solar.multiplier();
    if memo.distance(solar_power) < 1.0e-3 {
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
    sim: Res<Sim>,
    params: Res<HeatTransferParams>,
    mut tiles: Query<(&Tile, &mut ClimateState)>,
) {
    let air_heat_cap_per_tile =
        AirHeatCapacity::per_tile(planet.atmo.total_mass(), sim.n_tiles, params.air_heat_cap)
            .value();
    let tile_area = sim.tile_area;

    for (tile, mut climate) in &mut tiles {
        let surface_heat_cap = match tile.biome {
            Biome::Ocean => params.sea_heat_cap * params.sea_surface_depth as f32,
            _ => params.land_surface_heat_cap,
        };
        climate.atmo_heat_cap = air_heat_cap_per_tile + surface_heat_cap * tile_area;

        let deep_layer_thickness =
            deep_sea_layer_thickness(planet.height_above_sea_level(tile), &params);
        climate.water_heat_cap = params.sea_heat_cap * deep_layer_thickness as f32 * tile_area;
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

fn begin_atmosphere_heat_step(mut tiles: Query<(&ClimateState, &mut AtmosphereHeat)>) {
    for (climate, mut heat) in &mut tiles {
        let capacity = HeatCapacity::new(climate.atmo_heat_cap);
        heat.0 = capacity.heat_content(climate.air_temp);
    }
}

fn accumulate_atmosphere_radiation(
    planet: Res<Planet>,
    sim: Res<Sim>,
    params: Res<HeatTransferParams>,
    defaults: Res<StartDefaults>,
    mut tiles: Query<(&Tile, &Albedo, &ClimateState, &mut AtmosphereHeat)>,
) {
    let greenhouse = GreenhouseEffect::new(
        params
            .co2_green_house_effect_table
            .sample(planet.atmo.partial_pressure(GasKind::CarbonDioxide)),
        params
            .cloud_green_house_effect_table
            .sample(planet.atmo.cloud_amount()),
        params.green_house_effect_height_decrease,
        planet.atmo.atm(),
    );
    let radiation = AtmosphereRadiation::new(
        sim.tile_area,
        defaults.identity.geothermal_power
            / (defaults.geometry.size.0 * defaults.geometry.size.1) as f32,
        params.secs_per_cycle,
        params.n_loop_atmo_heat_calc,
    );

    for (tile, albedo, climate, mut accumulated) in &mut tiles {
        let absorbed_insolation = albedo.absorbed_insolation(climate.insolation);
        let greenhouse_effect = greenhouse.at_height(planet.height_above_sea_level(tile));
        let heat =
            radiation.heat_exchange(climate.air_temp, absorbed_insolation, greenhouse_effect);
        accumulated.0 += heat;
    }
}

fn accumulate_atmosphere_diffusion(
    planet: Res<Planet>,
    sim: Res<Sim>,
    params: Res<HeatTransferParams>,
    mut tiles: Query<(&ClimateState, &TileNeighbors, &mut AtmosphereHeat)>,
    climates: Query<&ClimateState>,
) {
    let air_heat_cap_per_tile =
        AirHeatCapacity::per_tile(planet.atmo.total_mass(), sim.n_tiles, params.air_heat_cap)
            .value();
    let diffusion = AtmosphereDiffusion::new(air_heat_cap_per_tile, params.air_diffusion_factor);

    for (climate, neighbors, mut heat) in &mut tiles {
        heat.0 += climates
            .iter_many(neighbors.cardinal())
            .matched()
            .map(|adjacent| {
                let delta_temp = adjacent.air_temp - climate.air_temp;
                0.5 * diffusion.diffusion_factor * diffusion.air_heat_cap_per_tile * delta_temp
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

fn finish_atmosphere_temperature_step(mut tiles: Query<(&mut ClimateState, &AtmosphereHeat)>) {
    for (mut climate, heat) in &mut tiles {
        let capacity = HeatCapacity::new(climate.atmo_heat_cap);
        climate.air_temp = capacity.temperature(heat.0);
    }
}

fn prepare_sea_heat_diffusion(mut tiles: Query<(&Tile, &mut ClimateState)>) {
    for (tile, mut climate) in &mut tiles {
        climate.water_temp = tile.sea_temp;
    }
}

fn diffuse_sea_heat(
    params: Res<HeatTransferParams>,
    mut tiles: Query<(&ClimateState, &TileNeighbors, &mut Tile)>,
    climates: Query<&ClimateState>,
) {
    for (climate, neighbors, mut tile) in &mut tiles {
        if climate.water_heat_cap == 0.0 {
            continue;
        }
        let old_heat_amount = climate.water_heat_cap * climate.water_temp;
        let adjacent_tile_flow: f32 = climates
            .iter_many(neighbors.cardinal())
            .matched()
            .map(|adjacent| {
                let delta_temp = adjacent.water_temp - climate.water_temp;
                let c = climate.water_heat_cap.min(adjacent.water_heat_cap);
                0.5 * params.sea_diffusion_factor * c * delta_temp
            })
            .sum();
        tile.sea_temp = (old_heat_amount + adjacent_tile_flow) / climate.water_heat_cap;
    }
}

fn exchange_atmosphere_sea_heat(
    planet: Res<Planet>,
    sim: Res<Sim>,
    params: Res<HeatTransferParams>,
    mut tiles: Query<(&mut Tile, &mut ClimateState)>,
) {
    for (mut tile, mut climate) in &mut tiles {
        let deep_layer_thickness =
            deep_sea_layer_thickness(planet.height_above_sea_level(&tile), &params);
        if deep_layer_thickness == 0 {
            continue;
        }
        let d = params
            .sea_heat_transfer_layer_thickness
            .min(deep_layer_thickness);
        let t_surface = climate.air_temp;
        let t_deep = tile.sea_temp;
        let delta_q = 0.25 * (t_deep - t_surface) * sim.tile_area * d as f32 * params.sea_heat_cap;

        climate.air_temp = t_surface + delta_q / climate.atmo_heat_cap;

        tile.sea_temp = t_deep - delta_q / climate.water_heat_cap;
    }
}

fn store_temperatures(
    mut stat: ResMut<PlanetStats>,
    mut sum_temp: Local<f64>,
    mut sum_sea_temp: Local<f64>,
    mut n_sea_tile: Local<usize>,
    mut tiles: Query<(&mut Tile, &ClimateState)>,
) {
    *sum_temp = 0.0;
    *sum_sea_temp = 0.0;
    *n_sea_tile = 0;
    for (mut tile, climate) in &mut tiles {
        let t = climate.air_temp;
        tile.temp = t;
        *sum_temp += t as f64;

        if tile.is_sea() {
            *sum_sea_temp += tile.sea_temp as f64;
            *n_sea_tile += 1;
        }
    }

    stat.average_air_temp = *sum_temp as f32 / tiles.count() as f32;

    if *n_sea_tile > 0 {
        stat.average_sea_temp = *sum_sea_temp as f32 / *n_sea_tile as f32;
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
pub(crate) fn init_temp(
    planet: Res<Planet>,
    params: Res<HeatTransferParams>,
    mut tiles: Query<(&Albedo, &mut Tile, &mut ClimateState)>,
) {
    let greenhouse = GreenhouseEffect::new(
        params
            .co2_green_house_effect_table
            .sample(planet.atmo.partial_pressure(GasKind::CarbonDioxide)),
        params
            .cloud_green_house_effect_table
            .sample(planet.atmo.cloud_amount()),
        params.green_house_effect_height_decrease,
        planet.atmo.atm(),
    );
    let greenhouse_effect = greenhouse.base();

    for (albedo, mut tile, mut climate) in &mut tiles {
        let t4 = (1.0 - albedo.value()) * climate.insolation
            / (STEFAN_BOLTZMANN_CONSTANT * (1.0 - greenhouse_effect));
        let t = t4.sqrt().sqrt();
        tile.temp = t;
        climate.air_temp = t;
        if climate.water_heat_cap > 0.0 {
            tile.sea_temp = t;
        }
    }
}

pub(crate) fn fill_albedo(In(value): In<f32>, mut tiles: Query<&mut Albedo>) {
    for mut albedo in &mut tiles {
        albedo.set(value);
    }
}

impl Planet {
    pub fn cloud_albedo(&self, params: &HeatTransferParams) -> f32 {
        params.cloud_albedo_table.sample(self.atmo.cloud_amount())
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
