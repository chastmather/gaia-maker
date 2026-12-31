use super::*;
use std::f32::consts::PI;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use derive_more::{Deref, DerefMut, From, Into};
use geom::{Array2d, Coords};
use num_traits::AsPrimitive;
use serde::{Deserialize, Serialize};

use crate::sim::buildings::{BuildingEffect, SpaceBuilding};
use crate::sim::civilization::civ_energy::{SettlementCongestion, TileDomain, TileEnergy};
use crate::sim::climate::atmosphere::Offgassing;
use crate::sim::climate::heat_transfer::{Albedo, ClimateState, CloudCover};
use crate::sim::climate::water::{Water, WaterState};
use crate::sim::ecology::animal::LivingTemp;
use crate::sim::terrain::biome::Biome;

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
    pub(crate) HashMap<crate::sim::ecology::animal::AnimalSize, crate::sim::ecology::animal::Animal>,
);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, derive_more::Display)]
pub enum Temperature {
    #[display("{_0} ºK")]
    Kelvin(u64),
    #[display("{_0} ºF")]
    Fahrenheit(f32),
    #[display("{_0} ºC")]
    Celsius(f32),
}

impl Default for Temperature {
    fn default() -> Self {
        Temperature::Kelvin(300)
    }
}

impl PartialEq for Temperature {
    fn eq(&self, other: &Self) -> bool {
        self.as_kelvin() == other.as_kelvin()
    }
}

impl PartialOrd for Temperature {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.as_kelvin().partial_cmp(&other.as_kelvin())
    }
}

impl Temperature {
    pub fn powi(&self, pow: i32) -> Self {
        Temperature::Kelvin((self.as_kelvin() as f32).powi(pow) as u64)
    }
    pub fn as_kelvin(self) -> u64 {
        match self {
            Temperature::Fahrenheit(f) => ((f - 32.0) * 5.0 / 9.0 + KELVIN_CELSIUS) as u64,
            Temperature::Celsius(c) => (c + KELVIN_CELSIUS) as u64,
            Temperature::Kelvin(k) => k,
        }
    }

    pub fn as_celsius(&self) -> f32 {
        self.as_kelvin() as f32 - KELVIN_CELSIUS
    }

    pub fn set_from_kelvin(&mut self, val: impl AsPrimitive<u64>) {
        *self = Temperature::Kelvin(val.as_())
    }

    /// Temperature whose Kelvin value is the fourth root of `kelvin_pow4`.
    pub fn fourth_root(kelvin_pow4: f32) -> Self {
        Temperature::Kelvin(kelvin_pow4.sqrt().sqrt() as u64)
    }
}

#[derive(Resource, Deref, DerefMut)]
pub struct Rng(rand::rngs::SmallRng);

#[derive(
    Component,
    Clone,
    Copy,
    Debug,
    PartialEq,
    PartialOrd,
    Serialize,
    Deserialize,
    Into,
    From,
    DerefMut,
    Deref
)]
pub struct AirTemperature(Temperature);

impl AirTemperature {
    pub fn as_kelvin(&self) -> u64 {
        self.0.as_kelvin()
    }

    pub fn as_celsius(&self) -> f32 {
        self.0.as_celsius()
    }
}

impl Default for AirTemperature {
    fn default() -> Self {
        Self(Temperature::Kelvin(300))
    }
}

impl num_traits::AsPrimitive<u64> for Temperature {
    fn as_(self) -> u64 {
        self.as_kelvin()
    }
}

#[derive(
    Component,
    Default,
    Clone,
    Copy,
    Debug,
    PartialEq,
    PartialOrd,
    Serialize,
    Deserialize,
    Into,
    From,
    DerefMut,
    Deref
)]
pub struct SeaTemperature(Temperature);

impl SeaTemperature {
    pub fn as_kelvin(&self) -> u64 {
        self.0.as_kelvin()
    }

    pub fn as_celsius(&self) -> f32 {
        self.0.as_celsius()
    }
}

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
    TileEnergy,
    AirTemperature,
    SeaTemperature
)]
pub struct Tile {
    pub biome: Biome,
    pub height: i32,
    /// Biomass density [kg/m2]
    pub biomass: f32,
    /// Tile fertility [%]
    pub fertility: f32,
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

#[derive(Clone, Debug, Resource, Serialize, Deserialize)]
pub struct Planet {
    pub cycles: usize,
    pub size: (usize, usize),
    pub identity: PlanetIdentity,
    pub space_buildings: HashMap<SpaceBuilding, SpaceBuildingState>,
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

    pub fn tile_area(&self) -> f32 {
        4.0 * PI * self.identity.radius * self.identity.radius / self.size() as f32
    }

    pub fn area_factor(&self, default_radius: f32) -> f32 {
        (self.identity.radius / default_radius).powi(2)
    }

    pub fn biomass_density_to_mass(&self) -> f32 {
        self.tile_area() * 1.0e-9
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
    pub fn plague_count(&self) -> usize {
        self.plague_count
    }
}

impl LivingTemp {
    pub fn temp(&self) -> Temperature {
        match self {
            LivingTemp::Water(temp) => temp.0,
            LivingTemp::Air(temp) => temp.0,
        }
    }
}
