mod achievement;
mod action;
mod animal;
mod atmo;
mod biome;
mod buildings;
mod civ;
mod civ_energy;
mod decadence;
mod defs;
mod event;
mod exodus;
mod geological_event;
mod heat_transfer;
mod initial_conditions;
mod map_generator;
mod misc;
mod monitoring;
mod new;
mod par;
mod params;
mod plague;
mod report;
mod requirement;
mod resources;
mod serde_with_types;
mod sim;
mod simulation;
mod stat;
mod tile_event;
mod war;
mod water;

pub mod debug;
pub mod save;

pub use achievement::{ACHIEVEMENTS, Achievement, check_achievements};
pub use atmo::Atmosphere;
use civ::Civs;
pub use defs::*;
pub use event::*;
pub use params::*;
pub use report::*;
pub use requirement::Requirement;
pub use resources::*;
pub use sim::{CoordsConverter, CycleCache, Sim};
#[cfg(test)]
pub(crate) use simulation::test_params;
pub use simulation::{PlanetSimulation, PlanetStage, SimulationPlugin};
pub use stat::{Record, Stat};
pub use tile_event::TileEvents;
pub use water::*;

use bevy::prelude::{Component, Deref, DerefMut};
use derive_more::{From, Index, IndexMut};
use fnv::FnvHashMap;
use geom::{Array2d, Coords};
use misc::SymmetricalLinearDist;
use rand::{Rng, RngExt as _, seq::IndexedRandom};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use strum::IntoEnumIterator;

#[derive(Component, Clone, Debug, Serialize, Deserialize)]
pub struct Tile {
    pub biome: Biome,
    pub structure: Option<Structure>,
    pub animal: [Option<Animal>; AnimalSize::LEN],
    pub height: f32,
    /// Biomass density [kg/m2]
    pub biomass: f32,
    /// Tile fertility [%]
    pub fertility: f32,
    /// Air temperature [K]
    pub temp: f32,
    /// Sea temperature [K]
    pub sea_temp: f32,
    pub rainfall: f32,
    pub vapor: f32,
    /// Buried carbon mass [Mt]
    pub buried_carbon: f32,
    pub ice: f32,
    pub tile_events: TileEvents,
}

impl Default for Tile {
    fn default() -> Self {
        Self {
            biome: Biome::Rock,
            structure: None,
            animal: [None, None, None],
            height: 0.0,
            biomass: 0.0,
            fertility: 0.0,
            temp: 300.0,
            sea_temp: 300.0,
            rainfall: 0.0,
            vapor: 0.0,
            buried_carbon: 0.0,
            ice: 0.0,
            tile_events: TileEvents::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Building {
    pub n: usize,
    pub control: BuildingControlValue,
}

#[derive(
    Clone,
    Debug,
    Serialize,
    Deserialize,
    bevy::prelude::Resource,
    Deref,
    DerefMut,
    From,
    Index,
    IndexMut
)]
#[serde(transparent)]
pub struct PlanetMap<T>(Array2d<T>);

impl<T> PlanetMap<T> {
    pub fn place(&mut self, p: Coords, new: T) {
        self[p] = new
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Default, Debug, Serialize, Deserialize)]
pub enum BuildingControlValue {
    #[default]
    AlwaysEnabled,
    IncreaseRate(i32),
}

#[derive(Clone, Debug, bevy::prelude::Resource)]
pub struct Planet {
    pub cycles: u64,
    pub basics: Basics,
    pub state: State,
    pub map: PlanetMap<Tile>,
    pub atmo: Atmosphere,
    pub water: Water,
    pub space_buildings: FnvHashMap<SpaceBuilding, Building>,
    pub events: Events,
    pub civs: Civs,
    pub stat: Stat,
    pub reports: Reports,
}

impl Planet {
    fn sides(&self) -> (usize, usize) {
        self.map.sides()
    }

    /// Update after user action without advance the cycle
    pub fn update(
        &mut self,
        res: &mut Resources,
        sim: &mut Sim,
        cache: &mut CycleCache,
        params: &Params,
    ) {
        // Variables need to initialize before simulation
        res.reset_before_update();
        self.reset_solar_multiplier();

        civ_energy::update_civ_domain(self, sim, cache);
        buildings::update(self, res, cache, params);

        self.apply_solar_multiplier();

        // Add gene point based on planet biomass
        res.diff_gene_point = (self.stat.sum_biomass / params.sim.coef_gene_point_income).sqrt();
    }

    pub fn size(&self) -> usize {
        self.map.iter().len()
    }

    pub fn calc_longitude_latitude<T: Into<Coords>>(&self, coords: T) -> (f32, f32) {
        let coords = coords.into();
        let (nx, ny) = self.map.sides();

        let x = (2.0 * coords.0 as f32 + 1.0) / (2.0 * nx as f32); // 0.0 ~ 1.0
        let y = ((2.0 * coords.1 as f32 + 1.0) / (2.0 * ny as f32)) * 2.0 - 1.0; // -1.0 ~ 1.0

        let longtitude = x * 2.0 * PI; // 0.0 ~ 2pi
        let latitude = y.asin(); // -pi/2 ~ pi/2
        (longtitude, latitude)
    }

    pub fn height_above_sea_level(&self, p: Coords) -> f32 {
        self.map[p].height - self.water.sea_level
    }
}

pub fn start_planet_to_start_params(id: &str, params: &Params) -> StartParams {
    let mut rng = misc::get_rng();

    let start_planet = params
        .start_planets
        .iter()
        .find(|start_planet| start_planet.id == id)
        .unwrap();

    let mut atmo = params.default_start_params.atmo.clone();

    if let Some(range) = start_planet.nitrogen {
        *atmo.get_mut(&GasKind::Nitrogen).unwrap() =
            rng.sample(SymmetricalLinearDist::from(range)).into();
    }
    if let Some(range) = start_planet.oxygen {
        *atmo.get_mut(&GasKind::Oxygen).unwrap() =
            rng.sample(SymmetricalLinearDist::from(range)).into();
    }
    if let Some(range) = start_planet.carbon_dioxide {
        *atmo.get_mut(&GasKind::CarbonDioxide).unwrap() =
            rng.sample(SymmetricalLinearDist::from(range)).into();
    }
    if let Some(range) = start_planet.argon {
        *atmo.get_mut(&GasKind::Argon).unwrap() =
            rng.sample(SymmetricalLinearDist::from(range)).into();
    }

    StartParams {
        basics: Basics {
            name: "".into(),
            origin: id.into(),
            radius: floor(
                10.0,
                rng.sample(SymmetricalLinearDist::from(start_planet.radius)),
            ) * 1000.0,
            solar_constant: floor(
                10.0,
                rng.sample(SymmetricalLinearDist::from(start_planet.solar_constant)),
            ),
            geothermal_power: start_planet
                .geothermal_power
                .map(|geothermal_power| rng.sample(SymmetricalLinearDist::from(geothermal_power)))
                .unwrap_or(params.default_start_params.basics.geothermal_power),
        },
        difference_in_elevation: rng.sample(SymmetricalLinearDist::from(start_planet.elevation)),
        water_volume: rng.sample(SymmetricalLinearDist::from(start_planet.water_volume)),
        atmo,
        initial_conditions: start_planet.initial_conditions.clone(),
        height_table: start_planet.height_table.clone(),
        target_sea_level: start_planet.target_sea_level,
        target_sea_area: start_planet.target_sea_area,
        height_map: start_planet.height_map.clone(),
        initial_buried_carbon: start_planet.initial_buried_carbon.clone(),
        ..params.default_start_params.clone()
    }
}

fn floor(a: f32, f: f32) -> f32 {
    (f / a).floor() * a
}
