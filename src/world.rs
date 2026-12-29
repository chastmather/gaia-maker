use super::*;
use std::f32::consts::PI;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use derive_more::{Deref, DerefMut};
use geom::{Array2d, Coords};
use serde::{Deserialize, Serialize};

use crate::buildings::structure::{BuildingEffect, SpaceBuilding};
use crate::climate::atmosphere::{Atmosphere, Offgassing};
use crate::climate::heat_transfer::{Albedo, ClimateState, CloudCover};
use crate::climate::water::{Water, WaterState};
use crate::reporting::report::Reports;
use crate::sim::{SettlementCongestion, TileDomain, TileEnergy};
use crate::terrain::biome::Biome;

pub const KELVIN_CELSIUS: f32 = 273.15;

pub(crate) const CONTROL_DEFAULT: i32 = 100;

/// Immutable planet identity and physical constants persisted with `Planet`.
///
/// Defaults come from `assets/params/default.start.ron`; start presets in
/// `assets/start_planets/*.start_planet.ron` override `radius`, `solar_constant`,
/// and optionally `geothermal_power` when sampled.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct PlanetIdentity {
    /// Planet name
    #[serde(default)]
    pub name: String,
    /// Planet origin id
    #[serde(default)]
    pub origin: String,
    /// Planet radius [m]
    pub radius: f32,
    /// Solar constant at the planet [W/m^2]
    pub solar_constant: f32,
    /// Geothermal power from the planet core [W]
    pub geothermal_power: f32,
}

#[derive(Resource, Asset, TypePath, Default, Clone, Debug, Serialize, Deserialize, Deref)]
#[serde(transparent)]
pub struct AttrMap<T: Attributes>(HashMap<T, T::Attrs>);

impl<T: Attributes> From<HashMap<T, T::Attrs>> for AttrMap<T> {
    fn from(map: HashMap<T, T::Attrs>) -> Self {
        Self(map)
    }
}

impl<T: Attributes> FromIterator<(T, T::Attrs)> for AttrMap<T> {
    fn from_iter<I: IntoIterator<Item = (T, T::Attrs)>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

pub trait Attributes: TypePath + Clone + Eq + std::hash::Hash + Send + Sync + 'static {
    type Attrs: Serialize + serde::de::DeserializeOwned + Send + Sync + 'static;
}

#[derive(Component, derive_more::IntoIterator, Clone, Serialize, Deserialize, Default)]
#[into_iterator(owned, ref)]
pub(crate) struct Animals(
    pub(crate) HashMap<crate::ecology::animal::AnimalSize, crate::ecology::animal::Animal>,
);

#[derive(Resource, Deref, DerefMut)]
pub struct Rng(rand::rngs::SmallRng);

#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[require(
    Offgassing,
    Animals,
    CloudCover,
    Albedo,
    ClimateState,
    WaterState,
    TileDomain,
    SettlementCongestion,
    TileEnergy
)]
pub struct Tile {
    pub biome: Biome,
    pub height: i32,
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
    pub aerosol: f32,
}

impl Default for Tile {
    fn default() -> Self {
        Self {
            biome: Biome::Rock,
            height: 0,
            biomass: 0.0,
            fertility: 0.0,
            temp: 300.0,
            sea_temp: 300.0,
            rainfall: 0.0,
            vapor: 0.0,
            buried_carbon: 0.0,
            ice: 0.0,
            aerosol: 0.0,
        }
    }
}

impl Tile {
    pub fn is_desert(&self) -> bool {
        self.biome.is_desert()
    }

    pub fn is_sea(&self) -> bool {
        self.biome.is_sea()
    }
}

#[derive(Component, Clone, Debug, Default, Serialize, Deserialize)]
pub struct Building {
    effects: Vec<BuildingEffect>,
}

impl Building {
    pub fn effects(&self) -> &[BuildingEffect] {
        &self.effects
    }
}

#[derive(
    Clone,
    Debug,
    Serialize,
    Deserialize,
    bevy::prelude::Resource,
    Deref,
    DerefMut,
    derive_more::From,
    derive_more::Index,
    derive_more::IndexMut,
    Default,
    derive_more::IntoIterator
)]
#[into_iterator(owned, ref, ref_mut)]
#[serde(transparent)]
pub struct PlanetMap<T>(Array2d<T>);

impl<T: Default> PlanetMap<T> {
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

#[derive(Clone, Debug, bevy::prelude::Resource, FromWorld, Serialize, Deserialize)]
pub struct Planet {
    pub cycles: u64,
    pub size: (usize, usize),
    pub identity: PlanetIdentity,
    pub(crate) atmo: Atmosphere,
    pub water: Water,
    pub space_buildings: HashMap<SpaceBuilding, SpaceBuildingState>,
    pub reports: Reports,
    pub(crate) plague_count: usize,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct SpaceBuildingState {
    pub n: usize,
    pub control: BuildingControlValue,
}

impl Planet {
    pub fn space_building(&self, kind: SpaceBuilding) -> SpaceBuildingState {
        self.space_buildings.get(&kind).copied().unwrap_or_default()
    }

    pub fn space_building_mut(&mut self, kind: SpaceBuilding) -> &mut SpaceBuildingState {
        self.space_buildings.entry(kind).or_default()
    }

    pub fn sides(&self) -> (usize, usize) {
        self.size
    }

    pub fn size(&self) -> usize {
        self.size.0 * self.size.1
    }

    pub fn calc_lat_long<T: Into<Coords>>(&self, coords: T) -> (f32, f32) {
        let coords = coords.into();
        let (nx, ny) = self.sides();

        let x = (2.0 * coords.0 as f32 + 1.0) / (2.0 * nx as f32); // 0.0 ~ 1.0
        let y = ((2.0 * coords.1 as f32 + 1.0) / (2.0 * ny as f32)) * 2.0 - 1.0; // -1.0 ~ 1.0

        let longtitude = x * 2.0 * PI; // 0.0 ~ 2pi
        let latitude = y.asin(); // -pi/2 ~ pi/2
        (latitude, longtitude)
    }

    pub fn height_above_sea_level(&self, tile: &Tile) -> i32 {
        tile.height - self.water.sea_level
    }

    pub fn plague_count(&self) -> usize {
        self.plague_count
    }

    pub fn atmo(&self) -> &Atmosphere {
        &self.atmo
    }
}
