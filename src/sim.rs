use super::*;

pub mod new;
pub mod params;
pub mod resources;
pub mod simulation;

use crate::ecology::animal::AnimalId;
use crate::world::{Planet, PlanetMap, Tile};
use bevy::prelude::*;
use rand::RngExt;
use rand::rngs::SmallRng;
use std::f32::consts::PI;

/// Holds data for simulation
#[derive(Resource)]
pub struct Sim {
    /// Base seed for deterministic per-tile RNG streams
    pub seed: u64,
    /// Fast rng for simulation
    pub rng: SmallRng,
    /// Before start simulation or not
    pub(crate) before_start: bool,
    /// Planet size
    pub size: (usize, usize),
    /// Tile area [m^2]
    pub tile_area: f32,
    /// The number of tiles
    pub n_tiles: usize,
    /// Area factor relative to a planet of default size
    pub planet_area_factor: f32,
}

impl Sim {
    fn with_size(planet: &Planet, size: (usize, usize), default_radius: f32) -> Self {
        let n_tiles = size.0 * size.1;
        let tile_area = 4.0 * PI * planet.identity.radius * planet.identity.radius
            / (size.0 as f32 * size.1 as f32);
        let planet_area_factor = (planet.identity.radius / default_radius).powi(2);

        let mut rng = crate::support::misc::get_rng();
        let seed: u64 = rng.random();

        Sim {
            rng,
            seed,
            before_start: false,
            size,
            tile_area,
            n_tiles,
            planet_area_factor,
        }
    }

    pub fn new_from_map(planet: &Planet, map: &PlanetMap<Tile>, default_radius: f32) -> Self {
        let size = map.sides();
        Self::with_size(planet, size, default_radius)
    }

    /// Return the factor to calculate tile biomass [Mt] from density.
    pub fn biomass_density_to_mass(&self) -> f32 {
        self.tile_area * 1.0e-9
    }
}

/// Shared energy supply per tile, rebuilt each cycle.
#[derive(Resource, Default)]
pub struct CycleCache {
    pub energy_wind_solar: f32,
}

#[derive(Component, Default)]
pub(crate) struct TileDomain(pub Option<AnimalId>);

#[derive(Component, Default)]
pub(crate) struct SettlementCongestion(pub f32);

#[derive(Component, Default)]
pub(crate) struct TileEnergy {
    pub efficiency: f32,
    pub hydro_geothermal: f32,
}
