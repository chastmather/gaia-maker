//! Simulation definitions and the RON asset schema.
//!
//! `Params`, `StartPlanet`, `BiomeAttrs`, `StructureAttrs`, and `AnimalAttr` are
//! deserialized directly from `assets/*.ron`. Keep these parts of the schema in
//! sync with those files:
//!
//! - struct field names (structs do not use `rename_all`),
//! - enum spellings (`snake_case`, `kebab-case`, or variant names),
//! - enum-indexed parameter tables, serialized as fixed-length tuples.
//!
//! PLCurves, probabilities, and sampling ranges validate during deserialization.
//! Population remains a transparent scalar in assets and saves.
//!
//! RON does not encode float width; the target Rust type selects `f32` or `f64`.
//! `f32` is the default for simulation state and parameters. `f64` is reserved for
//! a large dynamic range (atmosphere mass), cross-tile accumulation, or an
//! external API such as `rand::Rng::random_bool`. The `f64` probability fields
//! below are therefore an API convenience, not a precision policy.
//!
//! There is no asset version field. Compatibility relies on `#[serde(default)]`,
//! optional fields, and updating the assets when a required field changes.

use std::{
    collections::{BTreeMap, HashMap},
    marker::PhantomData,
};

use bevy::{
    ecs::{component::Component, resource::Resource, world::FromWorld},
    prelude::*,
};
use derive_more::{From, Into, IsVariant};
use fnv::FnvHashMap;
use geom::Coords;
use num_derive::FromPrimitive;
use rand::distr::uniform::{SampleBorrow, UniformSampler, UniformUsize};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};
use serde_with::{DisplayFromStr, serde_as};
use strum::{
    AsRefStr, Display, EnumCount, EnumDiscriminants, EnumIter, EnumString, FromRepr,
    IntoEnumIterator,
};

use super::{params::*, serde_with_types::*, *};

pub const TILE_SIZE: f32 = 48.0;
pub const PIECE_SIZE: f32 = TILE_SIZE / 2.0;

pub const KELVIN_CELSIUS: f32 = 273.15;
pub const RAINFALL_DURATION: f32 = 360.0;

pub type AnimalId = arrayvec::ArrayString<20>;

#[derive(Resource, FromWorld, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Basics {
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

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct PlanetState {
    solar_power: SolarPower,
    /// Biomass increase speed
    #[serde(default)]
    forestation_speed: Forestation,
    #[serde(default)]
    animal_evolution: AnimalEvolution,
    #[serde(default)]
    civ_prob: CivProb,
}

impl Planet {
    pub fn forestation_speed(&self) -> i32 {
        self.state.forestation_speed.into()
    }

    pub fn animal_evolution(&self) -> i32 {
        self.state.animal_evolution.into()
    }

    pub fn civ_prob(&self) -> i32 {
        self.state.civ_prob.into()
    }

    pub fn forest_mut(&mut self) -> &mut i32 {
        let Self {
            state:
                PlanetState {
                    forestation_speed: num,
                    ..
                },
            ..
        } = self;
        num
    }

    pub fn animal_evolution_mut(&mut self) -> &mut i32 {
        let Self {
            state:
                PlanetState {
                    animal_evolution: num,
                    ..
                },
            ..
        } = self;
        num
    }

    pub fn civ_prob_mut(&mut self) -> &mut i32 {
        let Self {
            state: PlanetState { civ_prob: num, .. },
            ..
        } = self;
        num
    }
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Debug,
    Serialize,
    Deserialize,
    From,
    Into,
    Deref,
    DerefMut
)]
#[serde(transparent)]
struct Forestation(i32);
impl Default for Forestation {
    fn default() -> Self {
        Self(CONTROL_DEFAULT)
    }
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Debug,
    Serialize,
    Deserialize,
    From,
    Into,
    Deref,
    DerefMut
)]
#[serde(transparent)]
struct AnimalEvolution(pub i32);
impl Default for AnimalEvolution {
    fn default() -> Self {
        Self(CONTROL_DEFAULT)
    }
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Debug,
    Serialize,
    Deserialize,
    From,
    Into,
    Deref,
    DerefMut
)]
#[serde(transparent)]
struct CivProb(pub i32);
impl Default for CivProb {
    fn default() -> Self {
        Self(CONTROL_DEFAULT)
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, derive_more::Mul)]
struct SolarPower {
    /// Multiplier for solar power
    multiplier: f32,
    /// Solar power at the planet [W/m^2]
    power: f32,
}

impl SolarPower {
    fn multiplier_add_assign(&mut self, val: impl Into<f32>) {
        self.multiplier += val.into()
    }

    pub fn set_multiplier(&mut self, multiplier: f32) {
        self.multiplier = multiplier;
    }
}

impl Default for SolarPower {
    fn default() -> Self {
        Self {
            multiplier: 1.0,
            power: Default::default(),
        }
    }
}

impl Planet {
    pub fn apply_solar_multiplier(&mut self) {
        self.state.solar_power.power =
            self.basics.solar_constant * self.state.solar_power.multiplier
    }

    pub fn reset_solar_multiplier(&mut self) {
        self.state.solar_power.set_multiplier(1.0);
    }

    pub fn solar_power(&self) -> f32 {
        self.state.solar_power.power
    }

    pub fn multiplier(&self) -> f32 {
        self.state.solar_power.multiplier
    }

    pub fn multiplier_add_assign(&mut self, val: impl Into<f32>) {
        self.state.solar_power.multiplier_add_assign(val.into())
    }
}

impl PlanetState {
    pub fn multiplier_add_assign(&mut self, val: impl Into<f32>) {
        self.solar_power.multiplier_add_assign(val.into())
    }
}

const CONTROL_DEFAULT: i32 = 100;

#[derive(Component, Clone, Debug, Serialize, Deserialize)]
pub struct StructureAttrs {
    pub width: usize,
    pub height: usize,
    pub columns: usize,
    pub rows: usize,
    pub building: BuildingAttrs,
}

impl AsRef<BuildingAttrs> for StructureAttrs {
    fn as_ref(&self) -> &BuildingAttrs {
        &self.building
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, EnumDiscriminants)]
#[strum_discriminants(name(StructureKind))]
#[strum_discriminants(derive(PartialOrd, Ord, Hash, Serialize, Deserialize))]
#[strum_discriminants(derive(EnumIter, AsRefStr, Display))]
#[strum_discriminants(serde(rename_all = "snake_case"))]
#[strum_discriminants(strum(serialize_all = "kebab-case"))]
pub enum Structure {
    OxygenGenerator,
    Rainmaker,
    FertilizationPlant,
    Heater,
    CarbonCapturer,
    GiftTower,
    Settlement(Settlement),
}

impl Structure {
    pub fn kind(&self) -> StructureKind {
        self.into()
    }
}

impl StructureKind {
    pub fn buildable_by_player(self) -> bool {
        !matches!(self, Self::Settlement)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, EnumDiscriminants)]
#[strum_discriminants(name(TileEventKind))]
#[strum_discriminants(derive(PartialOrd, Ord, Hash, Serialize, Deserialize))]
#[strum_discriminants(derive(EnumIter, AsRefStr, Display))]
#[strum_discriminants(serde(rename_all = "snake_case"))]
#[strum_discriminants(strum(serialize_all = "kebab-case"))]
pub enum EventsEnum {
    Fire,
    BlackDust {
        remaining_cycles: usize,
    },
    AerosolInjection {
        remaining_cycles: usize,
    },
    Plague {
        i: usize,
        cured: bool,
        target_pop: f32,
    },
    Vehicle {
        kind: VehicleKind,
        id: AnimalId,
        age: Age,
        direction: (i8, i8),
        moved_counter: u16,
    },
    Decadence {
        cured: bool,
    },
    War {
        i: usize,
        offence_str: f32,
        offence: AnimalId,
    },
    NuclearExplosion {
        remaining_cycles: usize,
    },
    Troop {
        id: AnimalId,
        age: Age,
        dest: Coords,
        str: f32,
    },
    Exodus {
        remaining_cycles: usize,
    },
    VolcanicEruption {
        remaining_cycles: usize,
        power: f32,
    },
    SolarRay {
        remaining_cycles: usize,
    },
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileFire;

#[derive(Component, Clone, Copy, Debug)]
pub struct TileBlackDust {
    pub remaining_cycles: usize,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileAerosolInjection {
    pub remaining_cycles: usize,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TilePlague {
    pub i: usize,
    pub cured: bool,
    pub target_pop: f32,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileVehicle {
    pub kind: VehicleKind,
    pub id: AnimalId,
    pub age: Age,
    pub direction: (i8, i8),
    pub moved_counter: u16,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileDecadence {
    pub cured: bool,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileWar {
    pub i: usize,
    pub offence_str: f32,
    pub offence: AnimalId,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileNuclearExplosion {
    pub remaining_cycles: usize,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileTroop {
    pub id: AnimalId,
    pub age: Age,
    pub dest: Coords,
    pub str: f32,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileExodus {
    pub remaining_cycles: usize,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileVolcanicEruption {
    pub remaining_cycles: usize,
    pub power: f32,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TileSolarRay {
    pub remaining_cycles: usize,
}

#[derive(EntityEvent)]
pub struct TileEvent {
    pub entity: Entity,
    pub event: EventsEnum,
}

impl TileEvent {
    pub fn observe_fire(
        on: On<Self>,
        mut tiles: Query<&mut Tile>,
        params: Res<Params>,
        mut sim: ResMut<Sim>,
        mut cmd: Commands,
        mut planet: ResMut<Planet>,
    ) -> Result {
        if let EventsEnum::Fire = on.event {
            let entity = on.entity;
            let mut tile = tiles.get_mut(entity)?;
            let biomass = tile.biomass;
            let burned_biomass = biomass * params.event.fire_burn_ratio;
            let biomass = biomass - burned_biomass;
            tile.biomass = biomass;
            let burned_biomass = sim.biomass_density_to_mass() * burned_biomass;

            let (o2, co2) = planet.atmo.to_o2_and_co2(burned_biomass);

            let extinction_biomass = sim.rng.sample(misc::ConstantDist::from(
                params.event.biomass_at_fire_extinction_range,
            ));
            let aerosol = params.event.fire_aerosol;
            tile.structure = None;
            tile.animal = [None; AnimalSize::LEN];
            planet.atmo.add(GasKind::Oxygen, o2);
            planet.atmo.add(GasKind::CarbonDioxide, co2);
            planet.atmo.aerosol += aerosol;
            if biomass > extinction_biomass {
                cmd.entity(entity).insert(TileFire);
            } else {
                cmd.entity(entity).remove::<TileFire>();
            }
        }
        Ok(())
    }

    pub fn observe_state(on: On<Self>, mut cmd: Commands) {
        let entity = on.entity;
        match on.event {
            EventsEnum::Fire => {}
            EventsEnum::BlackDust { remaining_cycles } => {
                cmd.entity(entity).insert(TileBlackDust { remaining_cycles });
            }
            EventsEnum::AerosolInjection { remaining_cycles } => {
                cmd.entity(entity)
                    .insert(TileAerosolInjection { remaining_cycles });
            }
            EventsEnum::Plague {
                i,
                cured,
                target_pop,
            } => {
                cmd.entity(entity).insert(TilePlague {
                    i,
                    cured,
                    target_pop,
                });
            }
            EventsEnum::Vehicle {
                kind,
                id,
                age,
                direction,
                moved_counter,
            } => {
                cmd.entity(entity).insert(TileVehicle {
                    kind,
                    id,
                    age,
                    direction,
                    moved_counter,
                });
            }
            EventsEnum::Decadence { cured } => {
                cmd.entity(entity).insert(TileDecadence { cured });
            }
            EventsEnum::War {
                i,
                offence_str,
                offence,
            } => {
                cmd.entity(entity).insert(TileWar {
                    i,
                    offence_str,
                    offence,
                });
            }
            EventsEnum::NuclearExplosion { remaining_cycles } => {
                cmd.entity(entity)
                    .insert(TileNuclearExplosion { remaining_cycles });
            }
            EventsEnum::Troop { id, age, dest, str } => {
                cmd.entity(entity).insert(TileTroop { id, age, dest, str });
            }
            EventsEnum::Exodus { remaining_cycles } => {
                cmd.entity(entity).insert(TileExodus { remaining_cycles });
            }
            EventsEnum::VolcanicEruption {
                remaining_cycles,
                power,
            } => {
                cmd.entity(entity).insert(TileVolcanicEruption {
                    remaining_cycles,
                    power,
                });
            }
            EventsEnum::SolarRay { remaining_cycles } => {
                cmd.entity(entity).insert(TileSolarRay { remaining_cycles });
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum VehicleKind {
    Ship = 1,
    AirPlane,
}

impl EventsEnum {
    pub fn kind(&self) -> TileEventKind {
        self.into()
    }
}

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimalAttr {
    pub size: AnimalSize,
    pub cost: f32,
    pub habitat: AnimalHabitat,
    #[serde(default = "animal_ratio_attr_default")]
    #[serde_as(as = "Percent")]
    pub growth_speed: f32,
    /// Livable temperature range
    #[serde_as(as = "(Celsius, Celsius)")]
    pub temp: (f32, f32),
    /// Settlement effect to livability
    pub settlement_effect: f32,
    pub civ_prob: f32,
    pub color: [u8; 3],
    #[serde(default)]
    pub evolve_from: Vec<(AnimalId, f32)>,
}

fn animal_ratio_attr_default() -> f32 {
    1.0
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Debug,
    Serialize,
    Deserialize,
    AsRefStr,
    strum::EnumCount,
    PartialOrd,
    Ord,
    FromPrimitive,
    FromRepr
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
#[repr(u8)]
pub enum AnimalSize {
    Small = 0,
    Medium = 1,
    Large = 2,
}

impl AnimalSize {
    pub const LEN: usize = <AnimalSize as strum::EnumCount>::COUNT;

    pub fn iter() -> [Self; Self::LEN] {
        [Self::Small, Self::Medium, Self::Large]
    }
}

#[serde_as]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnimalHabitat {
    Land,
    Sea,
    Biomes(#[serde_as(as = "Vec<DisplayFromStr>")] Vec<Biome>),
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Animal {
    pub id: AnimalId,
    pub n: f32,
    #[serde(default)]
    pub evo_exp: f32,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
pub struct Civilization {
    #[serde(skip)]
    pub id: AnimalId,
    pub name: Option<String>,
    pub most_advanced_age: Age,
    pub total_pop: f32,
    pub total_settlement: [usize; Age::COUNT],
    pub total_energy_consumption: [f32; EnergySource::COUNT],
    #[serde(default)]
    pub civ_control: CivControl,
}

impl Civilization {
    pub fn new(id: AnimalId) -> Self {
        Self { id, ..default() }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct CivControl {
    pub pop_growth: i32,
    pub tech_development: i32,
    pub aggressiveness: i32,
    pub energy_weight: BTreeMap<EnergySource, u8>,
}

impl Default for CivControl {
    fn default() -> Self {
        Self {
            pop_growth: CONTROL_DEFAULT,
            tech_development: CONTROL_DEFAULT,
            aggressiveness: CONTROL_DEFAULT,
            energy_weight: EnergySource::iter().map(|s| (s, 100)).collect(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug, Serialize, Deserialize)]
pub struct Settlement {
    pub id: AnimalId,
    pub age: Age,
    pub pop: Population,
    pub tech_exp: f32,
    pub str: f32,
    pub biomass_consumption: f32,
    pub state: SettlementState,
    pub kind: SettlementKind,
    pub since_state_changed: u16,
}

/// Settlement population; scaling preserves population, division by population yields a ratio.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    PartialOrd,
    Default,
    Deserialize,
    Serialize,
    derive_more::From,
    derive_more::Into,
    derive_more::Display,
    derive_more::Add,
    derive_more::Sub,
    derive_more::AddAssign,
    derive_more::SubAssign,
    derive_more::Mul,
    derive_more::MulAssign,
    derive_more::DivAssign
)]
#[serde(transparent)]
pub struct Population(f32);

impl Population {
    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }
    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }
}

impl std::ops::Div for Population {
    type Output = f32;
    fn div(self, rhs: Self) -> f32 {
        self.0 / rhs.0
    }
}

impl std::ops::Div<f32> for Population {
    type Output = Self;
    fn div(self, rhs: f32) -> Self {
        Self(self.0 / rhs)
    }
}

impl From<Population> for f64 {
    fn from(value: Population) -> Self {
        value.0.into()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash, Debug)]
#[derive(
    Serialize_repr,
    Deserialize_repr,
    AsRefStr,
    Display,
    EnumIter,
    FromPrimitive,
    EnumCount,
    FromRepr
)]
#[repr(usize)]
#[strum(serialize_all = "kebab-case")]
pub enum Age {
    #[default]
    Stone,
    Bronze,
    Iron,
    Industrial,
    Atomic,
    EarlySpace,
}

/// Uniform sampling for enums whose integer representations are contiguous.
pub struct UniformEnum<E>(UniformUsize, PhantomData<E>);

impl<E> UniformSampler for UniformEnum<E>
where
    E: MinMax,
{
    type X = E;

    fn new<B1, B2>(low: B1, high: B2) -> Result<Self, rand::distr::uniform::Error>
    where
        B1: SampleBorrow<E>,
        B2: SampleBorrow<E>,
    {
        let low = (*low.borrow()).into();
        let high = (*high.borrow()).into();
        Ok(Self(UniformUsize::new(low, high)?, PhantomData))
    }

    fn new_inclusive<B1, B2>(low: B1, high: B2) -> Result<Self, rand::distr::uniform::Error>
    where
        B1: SampleBorrow<E>,
        B2: SampleBorrow<E>,
    {
        let low = (*low.borrow()).into();
        let high = (*high.borrow()).into();
        Ok(Self(UniformUsize::new_inclusive(low, high)?, PhantomData))
    }

    fn sample<R: rand::prelude::Rng + ?Sized>(&self, rng: &mut R) -> Self::X {
        E::from_usize(self.0.sample(rng)).expect("UniformEnum requires contiguous enum values")
    }
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    Debug,
    Deserialize_repr,
    Serialize_repr,
    PartialOrd,
    Ord,
    EnumCount,
    FromPrimitive,
    FromRepr,
    AsRefStr
)]
#[repr(u8)]
#[strum(serialize_all = "kebab-case")]
pub enum SettlementState {
    #[default]
    Growing,
    Stable,
    Declining,
    Deserted,
}

impl SettlementState {
    pub const LEN: usize = Self::Deserted as usize + 1;
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum SettlementKind {
    #[default]
    Normal = 0,
    Aquatic,
    Shelter,
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Debug,
    EnumCount,
    FromPrimitive,
    FromRepr
)]
#[derive(Serialize, Deserialize, AsRefStr, EnumIter)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
#[repr(u8)]
pub enum EnergySource {
    Biomass = 0,
    SolarWind,
    HydroGeothermal,
    FossilFuel,
    Nuclear,
    Gift,
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Debug,
    Serialize,
    Deserialize,
    EnumString,
    EnumIter,
    AsRefStr
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
pub enum GasKind {
    Oxygen,
    Nitrogen,
    CarbonDioxide,
    Argon,
}

#[derive(Default)]
enum Price {
    #[default]
    Free,
    Costs(f32),
}

#[derive(Component, Clone, Debug, Serialize, Deserialize)]
pub struct BuildingAttrs {
    /// The power needed for a building, currently scoped via "free is negative."
    /// TODO: Replace with something like an Option-shaped enum, plus whatever else is ergonomic.
    #[serde(default)]
    pub power: f32,
    #[serde(default)]
    pub cost: f32,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub build_max: Option<usize>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub effect: Option<BuildingEffect>,
    #[serde(default)]
    pub control: BuildingControl,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
#[derive(Serialize, Deserialize, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
pub enum BuildingControl {
    #[default]
    AlwaysEnabled,
    IncreaseRate,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[derive(Serialize, Deserialize, EnumString, EnumIter, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
pub enum SpaceBuilding {
    FusionReactor,
    AsteroidMiningStation,
    DysonSwarmUnit,
    OrbitalMirror,
    IceImporter,
    NitrogenImporter,
    CarbonImporter,
    IonIrradiator,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum BuildingKind {
    Structure(StructureKind),
    Space(SpaceBuilding),
}

impl From<StructureKind> for BuildingKind {
    fn from(kind: StructureKind) -> Self {
        BuildingKind::Structure(kind)
    }
}

impl<T: Into<SpaceBuilding>> From<T> for BuildingKind {
    fn from(kind: T) -> Self {
        BuildingKind::Space(kind.into())
    }
}

#[derive(Component, Clone, PartialEq, Debug, Serialize, Deserialize, AsRefStr)]
#[strum(serialize_all = "kebab-case")]
pub enum BuildingEffect {
    ProduceMaterial {
        mass: f32,
    },
    AdjustSolarPower,
    RemoveAtmo {
        mass: f32,
        efficiency_table: PLCurve,
    },
    SprayToAtmo {
        kind: GasKind,
        mass: f32,
        limit_atm: f32,
    },
    AddWater {
        value: f32,
    },
    Vapor {
        value: f32,
    },
    Heater {
        heat: f32,
    },
    Fertilize {
        increment: f32,
        max: f32,
        range: usize,
    },
    CaptureCarbonDioxide {
        mass: f32,
        limit_atm: f32,
    },
    SupplyEnergy {
        value: f32,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, EnumDiscriminants, IsVariant)]
#[strum_discriminants(name(PlanetEventKind))]
#[strum_discriminants(derive(PartialOrd, Ord, Hash, Serialize, Deserialize, EnumIter, AsRefStr,))]
#[strum_discriminants(serde(rename_all = "snake_case"))]
#[strum_discriminants(strum(serialize_all = "kebab-case"))]
pub enum PlanetEvent {
    Plague(PlagueEvent),
    Decadence(DecadenceEvent),
    War(WarEvent),
    Exodus(ExodusEvent),
}

impl PlanetEvent {
    pub fn exodus(&self) -> Option<ExodusEvent> {
        match self {
            PlanetEvent::Exodus(out) => Some(*out),
            _ => None,
        }
    }

    pub fn kind(&self) -> PlanetEventKind {
        self.into()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PlagueEvent {
    pub i: usize,
    pub start_pos: Coords,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DecadenceEvent {
    pub id: AnimalId,
    pub start_pos: Coords,
    pub remaining_cycles: i32,
    pub age: Age,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarEvent {
    pub i: usize,
    pub kind: WarKind,
    pub start_pos: Option<Coords>,
    pub ceased: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum WarKind {
    CivilWar,
    InterCity,
    InterSpecies(AnimalId, AnimalId),
    NuclearWar,
}

impl WarKind {
    pub fn interspecies(me: AnimalId, them: AnimalId) -> Self {
        WarKind::InterSpecies(me, them)
    }
}

impl PartialEq for WarKind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::InterSpecies(l0, l1), Self::InterSpecies(r0, r1)) => {
                l0 == r0 && l1 == r1 || l0 == r1 && l1 == r0
            }
            _ => core::mem::discriminant(self) == core::mem::discriminant(other),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExodusEvent {
    pub id: AnimalId,
}

#[derive(Resource, Default, Clone, Debug, Serialize, Deserialize, Deref)]
pub struct AttrMap<T: Attributes>(FnvHashMap<T, T::Attrs>);

impl<T: Attributes> From<FnvHashMap<T, T::Attrs>> for AttrMap<T> {
    fn from(map: FnvHashMap<T, T::Attrs>) -> Self {
        Self(map)
    }
}

impl<T: Attributes> FromIterator<(T, T::Attrs)> for AttrMap<T> {
    fn from_iter<I: IntoIterator<Item = (T, T::Attrs)>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

pub trait Attributes: Clone + Eq + std::hash::Hash {
    type Attrs: Serialize + serde::de::DeserializeOwned;
}

/// Top-level schema of `assets/planet.params.ron`.
///
/// `biomes`, `structures`, `start_planets`, and `animals` are skipped here and
/// assembled from their own assets when asset loading completes.
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource)]
pub struct Params {
    pub sim: SimParams,
    pub event: EventParams,
    pub custom_planet: CustomPlanetParams,
    pub default_start_params: StartParams,
    pub history: HistoryParams,
    #[serde(skip)]
    pub biomes: AttrMap<Biome>,
    #[serde(skip)]
    pub structures: FnvHashMap<StructureKind, StructureAttrs>,
    pub space_buildings: FnvHashMap<SpaceBuilding, BuildingAttrs>,
    #[serde(skip)]
    pub start_planets: Vec<StartPlanet>,
    #[serde(skip)]
    pub animals: HashMap<AnimalId, AnimalAttr>,
    pub monitoring: MonitoringParams,
}

impl Params {
    pub fn building_attrs<T: Into<BuildingKind>>(&self, kind: T) -> &BuildingAttrs {
        match kind.into() {
            BuildingKind::Structure(kind) => &self.structures[&kind].building,
            BuildingKind::Space(kind) => &self.space_buildings[&kind],
        }
    }
}

/// Initial conditions for a generated planet.
///
/// `atmo` matches the f64 atmosphere-mass calculation; the start-planet ranges
/// that override it are f32 (`StartPlanet`) and are widened when sampled.
#[derive(Resource, FromWorld, Clone, Debug, Serialize, Deserialize)]
pub struct StartParams {
    pub basics: Basics,
    pub size: (usize, usize),
    pub difference_in_elevation: f32,
    pub material: f32,
    /// Gas amounts [atm]. Presets provide f32 ranges; see the type-level note.
    pub atmo: FnvHashMap<GasKind, f64>,
    pub water_volume: f32,
    pub space_buildings: FnvHashMap<SpaceBuilding, usize>,
    pub cycles_before_start: usize,
    pub initial_conditions: Vec<InitialCondition>,
    pub height_table: HeightCurve,
    pub target_sea_level: Option<f32>,
    pub target_sea_area: Option<f32>,
    #[serde(default)]
    pub height_map: Vec<f32>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub initial_buried_carbon: Option<InitialBuriedCarbon>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InitialBuriedCarbon {
    pub n_spot: (usize, usize),
    pub mass: (f32, f32),
    pub radius: (usize, usize),
    pub scattering: f32,
}

/// Simulation tuning from `sim` in `assets/planet.params.ron`.
///
/// Probability wrappers retain the original f32/f64 precision. Enum tables
/// accept only their domain key; PLCurves own interpolation and validation.
#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimParams {
    /// Atm per 10^12 mol (10^12g = 1Mt)
    pub mol_per_atm: f32,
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
    /// Aerosol remaining rate per one cycle
    pub aerosol_remaining_rate: f32,
    /// Aerosol to cloud table
    pub aerosol_cloud_table: PLCurve,
    /// Greeh house effect table of CO2
    pub co2_green_house_effect_table: PLCurve,
    /// Greeh house effect table of cloud
    pub cloud_green_house_effect_table: PLCurve,
    /// Greeh house effect decrease by height at 1atm
    pub green_house_effect_height_decrease: f32,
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
    /// Max fertility table by temperature
    #[serde_as(as = "CelsiusCurve")]
    pub temperature_fertility_table: PLCurve,
    /// Max fertility table by humidity
    pub humidity_fertility_table: PLCurve,
    /// Max fertility table by nitrogen atm
    pub nitrogen_fertility_table: PLCurve,
    /// Fertility growth from biomass
    pub fertility_growth_from_biomass_table: PLCurve,
    /// Base decrement value of fertility
    pub fertility_base_decrement: f32,
    /// Factor of fertility from adjacent tiles
    pub fertility_adjacent_factor: f32,
    /// Fertility attenuation factor in sea
    pub sea_fertility_attenuation_factor: f32,
    /// Fertility factor when changed from ocean
    pub change_from_ocean_fertility_factor: f32,
    /// Fertility impact by settlement
    pub fertility_settlement_impact: ByAge<f32>,
    /// Nitrogen in soil per area [m2] each percent
    pub soil_nitrogen: f32,
    /// Max biomass by fertility
    pub max_biomass_fertility_table: PLCurve,
    /// Max biomass by humidity
    pub max_biomass_humidity_table: PLCurve,
    /// Max biomass by O2
    pub max_biomass_factor_o2_table: PLCurve,
    /// Max biomass by settlement population
    pub max_biomass_pop_table: PLCurve,
    /// Max biomass by settlement population effect to adjacent tiles
    pub max_biomass_pop_adj_factor: f32,
    /// Base biomass increase speed
    pub base_biomass_increase_speed: f32,
    /// Base biomass decrease speed
    pub base_biomass_decrease_speed: f32,
    /// The controllable ratio of biomass increase speed by forestation speed
    pub biomass_increase_speed_control_ratio: f32,
    /// Biomass growth speed factor by atm
    pub biomass_growth_speed_atm_table: PLCurve,
    /// Biomass growth speed factor by CO2
    pub biomass_growth_speed_co2_table: PLCurve,
    /// Biomass increase penalty by adjacent settlements
    pub biomass_increase_speed_factor_by_settlements: f32,
    /// Table of decreased biomass to buried carbon ratio by oxygen atm
    pub biomass_to_buried_carbon_ratio_o2_table: PLCurve,
    /// Table of decreased biomass to buried carbon ratio by carbon dioxide atm
    pub biomass_to_buried_carbon_ratio_co2_table: PLCurve,
    /// Sea biomass factor compared to land
    pub sea_biomass_factor: f32,
    /// Required thickness of ice for ice sheet [m]
    pub ice_thickness_of_ice_sheet: f32,
    /// Ice melting temperature [K]
    pub ice_melting_temp: f32,
    /// Ice melting speed [m/K]
    pub ice_melting_height_per_temp: f32,
    /// Table to calculate (rainfall - 0.1 * temp[°C]) -> ice thickness limit [m]
    pub ice_thickness_limit_table: PLCurve,
    /// Factor for adding ice height from rainfall [m/(rainfall)mm]
    pub fallen_snow_factor: f32,
    /// Biome transition probability before start simulation
    pub before_start_biome_transition_probability: Probability<f32>,
    /// Animal simulation interval cycles
    pub animal_sim_interval: usize,
    /// Animal extinction threshold
    pub animal_extinction_threshold: f32,
    /// Basic animal growth speed
    pub animal_growth_speed: f32,
    /// Maximum animal growth speed
    pub animal_growth_speed_max: f32,
    /// Animal capacity effect by biomass
    pub animal_cap_max_biomass: f32,
    /// Animal capacity effect by fertility in sea tiles
    pub animal_cap_max_fertility: f32,
    /// Probability of animal moving
    pub animal_move_weight: Probability<f64>,
    /// Weight to calculate animal congestion rate by other animals
    pub animal_congestion_weight_by_other_animals: f32,
    /// Coefficent to calculate animal fission probability
    pub coef_animal_fisson_a: f32,
    /// Coefficent to calculate animal fission probability
    pub coef_animal_fisson_b: f32,
    /// Coefficent to calculate animal random kill probability by congestion rate
    pub coef_animal_kill_by_congestion_a: f32,
    /// Coefficent to calculate animal random kill probability by congestion rate
    pub coef_animal_kill_by_congestion_b: f32,
    /// Probability to overwrite other animals if the animal evolved from them
    pub animal_fission_overwrite_prob: Probability<f64>,
    /// Animal livable oxygen range by size
    pub livable_oxygen_range: ByAnimalSize<(f32, f32)>,
    /// Coefficent to calculate gene point income.
    pub coef_gene_point_income: f32,
    /// Needed evolution experience to evolve
    pub needed_evo_exp_to_evolve: f32,
    /// Base evolution probability
    pub base_evolution_prob: Probability<f32>,
    /// Base civilization probability
    pub base_civ_prob: Probability<f32>,
    /// Civilization probability factor by animal size
    pub civ_prob_factor_by_size: ByAnimalSize<f32>,
    /// Civilization probability factor by existing civilizations
    pub civ_prob_factor_by_existing_civs: ByAge<f32>,
    /// Civilization probability factor by aquatic animal
    pub civ_prob_aquatic: f32,
    /// Initial population of settlements
    pub settlement_init_pop: ByAge<Population>,
    /// Max population of settlements
    pub settlement_max_pop: ByAge<Population>,
    /// Population capacity factor by settlement state
    pub pop_factor_by_settlement_state: BySettlementState<f32>,
    /// Livable temperature bonus by civilization
    pub civ_temp_bonus: ByAge<f32>,
    /// The number of cycles until settlement state becomes changeable
    pub settlement_state_changeable_cycles: u16,
    /// Threshold to detect biomass decrease
    pub settlement_biomass_decrease_threshold: f32,
    /// Settlement becomes deserted when the tile biomass is under this factor
    pub settlement_deserted_by_biomass_factor: f32,
    /// Settlement state change weight table
    pub settlement_state_change_weight_table: BySettlementState<BySettlementState<usize>>,
    /// Settlement state change weight table when biomass decreases
    pub settlement_state_change_weight_table_decrease: BySettlementState<BySettlementState<usize>>,
    /// Settlement state change weight table after bad event
    pub settlement_state_change_weight_after_bad_event: BySettlementState<BySettlementState<usize>>,
    /// Settlement in stable state population fluctuation
    pub settlement_stable_pop_fluctuation: f32,
    /// Settlement spread simulation interval cycles
    pub settlement_spread_interval_cycles: u64,
    /// Population of settlements to calculate spread probability
    pub settlement_spread_pop: ByAge<Population>,
    /// Base population growth speed
    pub base_pop_growth_speed: f32,
    /// Base settlement spreading probability
    pub base_settlement_spreading_prob: Probability<f32>,
    /// Base settlement spreading threshold by congestion rate and livability
    pub base_settlement_spreading_threshold: f32,
    /// Technology propagation probability by nearby settlements
    pub technology_propagation_prob: Probability<f64>,
    /// Settlement population to extinction
    pub settlement_extinction_threshold: f32,
    /// Energy demand per pop [GJ]
    pub energy_demand_per_pop: ByAge<f32>,
    /// Consumed biomass to energy factor [GJ/Mt]
    pub biomass_energy_factor: f32,
    /// Resource availability factor
    pub resource_availability_factor: f32,
    /// Advance tech inverval cycles
    pub advance_tech_interval_cycles: u64,
    /// Base tech exp
    pub base_tech_exp: f32,
    /// Tech exp total population factor
    pub tech_exp_total_pop_factor: ByAge<f32>,
    /// Tech exp declining speed at settlement that has bad state
    pub tech_exp_declining_speed: f32,
    /// Required tech exp to evolve the age
    pub tech_exp_evolution: AgeThresholds,
    /// Rainfall to hydro energy source table [mm] - [GJ/m^2]
    pub table_rainfall_hydro: PLCurve,
    /// Available geothermal ratio by civilization
    pub available_geothermal_ratio: f32,
    /// Solar constant to wind & solar energy source table [W/m^2] - [GJ/m^2]
    pub table_solar_constant_wind_solar: PLCurve,
    /// Threshold of buried carbon to be available as fossil fuel [Mt]
    pub buried_carbon_energy_threshold: f32,
    /// The number of tiles to mine fossil fuel
    pub n_tiles_fossil_fuel_mine: usize,
    /// Max sea depth to use geothermal or fossil fuel [m]
    pub max_depth_undersea_resource: i32,
    /// Fossil fuel combustion energy [GJ/Mt]
    pub fossil_fuel_combustion_energy: f32,
    /// The ratio of available fossil fuel per cycle.
    pub available_fossil_fuel_ratio: f32,
    /// Basic nuclear supply ratio
    pub base_nuclear_ratio: f32,
    /// Energy source limit by settlement age
    pub energy_source_limit_by_age: ByAge<ByEnergySource<f32>>,
    /// Energy source waste by settlement age
    pub energy_source_waste_by_age: ByAge<ByEnergySource<f32>>,
    /// Base energy efficiency
    pub energy_efficiency: ByAge<ByEnergySource<f32>>,
    /// Energy efficiency with high qualicty
    pub energy_high_efficiency: ByAge<ByEnergySource<f32>>,
    /// Biomass energy efficiency factor by density [kg/m^2] table
    pub biomass_energy_efficiency_density_factor_table: PLCurve,
    /// Biomass energy efficiency factor by fertility [kg/m^2] table
    pub biomass_energy_efficiency_sea_fertility_factor_table: PLCurve,
    /// High efficiency energy limit by ratio to supply
    pub high_efficiency_limit_by_supply: ByEnergySource<f32>,
    /// High efficiency energy limit by ratio to demand
    pub high_efficiency_limit_by_demand: ByEnergySource<f32>,
    /// Factor to calculate impact on biomass by energy source
    pub energy_source_biomass_impact: ByEnergySource<f32>,
    /// Biomass impact of high efficiency wind solar energy source
    pub high_efficiency_wind_solar_biomass_impact: f32,
    /// Required energy efficiency to sustain settlement
    pub energy_efficiency_required: ByAge<f32>,
    /// Supply ratio of settlement strength
    pub settlement_str_supply_ratio: f32,
    /// Troop strength remaining rate after moving
    pub moved_troop_str_remaing_rate: f32,
    /// Troop strength remaining rate after garrison
    pub garrison_troop_str_remaing_rate: f32,
}

/// Event tuning from `event` in `assets/planet.params.ron`.
///
/// Probabilities and half-open sampling ranges implement `Distribution`, so
/// event systems can draw directly from validated parameters.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EventParams {
    /// Animal civilize cost
    pub civilize_cost: f32,
    /// Resource cost for tile event
    pub tile_event_costs: BTreeMap<TileEventKind, Cost>,
    /// The ratio of biomass burn at one cycle
    pub fire_burn_ratio: f32,
    /// Biomass at fire extinction [kg/m2]
    pub biomass_at_fire_extinction_range: (f32, f32),
    /// Aerosol supply by fire
    pub fire_aerosol: f32,
    /// Black dust albedo
    pub black_dust_albedo: f32,
    /// Black dust cycles
    pub black_dust_cycles: usize,
    /// Additional decrease of black dust cycles by rainfall
    pub black_dust_decrease_by_rainfall: f32,
    /// Aerosol injection cycles
    pub aerosol_injection_cycles: usize,
    /// Aerosol injection amount
    pub aerosol_injection_amount: f32,
    /// Plague list
    pub plague_list: Vec<PlagueParams>,
    /// Base probability of plague spreading
    pub plague_spread_base_prob: Probability<f32>,
    /// Base lethality speed of plague
    pub plague_base_lethality_speed: f32,
    /// Decadence probability
    pub decadence_prob: Probability<f64>,
    /// Decadence population threashold to max population
    pub decadence_pop_threshold: f32,
    /// Decadence cycles
    pub decadence_cycles: SamplingRange<usize>,
    /// Decadence minimum interval cycles
    pub decadence_interval_cycles: SamplingRange<usize>,
    /// Decadence infectivity
    pub decadence_infectivity: Probability<f64>,
    /// Vehicle spawn probability
    pub vehicle_spawn_prob: Probability<f32>,
    /// Probability of vehicle moving north or south
    pub vehicle_ns_move_prob: Probability<f64>,
    /// Penalty to vehicle settlement probability
    pub vehicle_settlement_penalty: f32,
    /// Base probability to ca
    pub base_civil_war_prob: Probability<f32>,
    /// Base speed of combat
    pub base_combat_speed: f32,
    /// Coefficent of pop decrease by combat damage
    pub coef_pop_decrease_by_combat_damage: f32,
    /// Offence power factor when starting civil war
    pub civil_war_offence_factor: f32,
    /// Probability to cause inter species war per cycle
    pub inter_species_war_prob: ByAge<Probability<f64>>,
    /// Inter species war duration cycles
    pub inter_species_war_duration_cycles: SamplingRange<u64>,
    /// Inter species war interval cycles
    pub inter_species_war_interval_cycles: SamplingRange<u64>,
    /// Probability of settlements spawn troops
    pub spawn_troop_prob: Probability<f64>,
    /// Nuclear explosion cycles
    pub nuclear_explosion_cycles: usize,
    /// The ratio of biomass burn by nuclear explosion at one cycle
    pub nuclear_explosion_biomass_burn_ratio: f32,
    /// Aerosol supply by nuclear explosion
    pub nuclear_explosion_aerosol: f32,
    /// Probability to cause nuclear war per cycle
    pub nuclear_war_prob: ByAge<Probability<f64>>,
    /// Nuclear war duration cycles
    pub nuclear_war_duration_cycles: u64,
    /// Nuclear war interval cycles
    pub nuclear_war_interval_cycles: u64,
    /// Nuclear war city bombing probability
    pub nuclear_war_bomb_prob: Probability<f64>,
    /// Base probability to start exodus
    pub base_exodus_prob: Probability<f32>,
    /// Tech level threshold to start exodus
    pub exodus_tech_level_threshold: f32,
    /// Population threshold to start exodus
    pub exodus_pop_threshold: f32,
    /// Settlement exodus probability
    pub settlement_exodus_prob: Probability<f32>,
    /// Settlement exodus cycles
    pub settlement_exodus_cycles: usize,
    /// Volcanic eruption probability
    pub volcanic_eruption_prob: Probability<f64>,
    /// Volcanic eruption cycles
    pub volcanic_eruption_cycles: SamplingRange<usize>,
    /// Volcanic eruption power
    pub volcanic_eruption_power: SamplingRange<f32>,
    /// Artificial volcanic eruption power
    pub artificial_volcanic_eruption_power: SamplingRange<f32>,
    /// The ratio of biomass burn at one cycle by volcanic eruption
    pub volcanic_eruption_burn_ratio: f32,
    /// The ratio of released biomass at one cycle by volcanic eruption
    pub volcanic_eruption_carbon_release_ratio: f32,
    /// Aerosol supply by volcanic eruption
    pub volcanic_eruption_aerosol: f32,
    /// CO2 supply by volcanic eruption [Mt]
    pub volcanic_eruption_carbon_dioxide: f32,
    /// Terrain uplift by volcanic eruption [m]
    pub volcanic_deposition: SamplingRange<i32>,
    /// Solar ray cycles
    pub solar_ray_cycles: usize,
    /// Solar ray aerosol
    pub solar_ray_aerosol: f32,
    /// Terrain digging by solar ray [m]
    pub solar_ray_digging: (i32, i32),
    /// Generated gases by solar ray
    pub solar_ray_gases: HashMap<GasKind, f32>,
    /// Random range of generated gases by solar ray
    pub solar_ray_gases_random_range: SamplingRange<f32>,
    /// Buried carbon burn ratio by solar ray
    pub solar_ray_buried_carbon_burn_ratio: f32,
    /// Ocean vaporization by solar ray
    pub solar_ray_ocean_vaporization: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct PlagueParams {
    /// Weight to choose
    pub w: f32,
    /// Weight to choose when manual
    pub w_manual: f32,
    /// Plague infectivity
    pub infectivity: f32,
    /// Plague distant lethality
    pub distant_infectivity: f32,
    /// Plague lethality
    pub lethality: f32,
    /// Infection limit by elapsed cycles
    pub infection_limit_cycles: u64,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Cost {
    /// Needed surplus power and cycles
    Power {
        min_cost: f32,
        cycles: usize,
    },
    /// Physical build resources needed
    Material {
        min_cost: f32,
    },
    GenePoint {
        min_cost: f32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, FromWorld)]
pub struct NewPlanetRangedParam {
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, FromWorld)]
pub struct NewPlanetPercentageParam {
    pub default_percentage: f32,
    pub max: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, FromWorld)]
pub struct CustomPlanetParams {
    pub solar_constant: NewPlanetRangedParam,
    pub difference_in_elevation: NewPlanetRangedParam,
    pub water_volume: NewPlanetPercentageParam,
    pub nitrogen: NewPlanetPercentageParam,
    pub carbon_dioxide: NewPlanetPercentageParam,
}

#[derive(Clone, Debug, Serialize, Deserialize, FromWorld)]
pub struct HistoryParams {
    pub max_record: usize,
    pub interval_cycles: u64,
}

/// A preset from `assets/start_planets/*.start_planet.ron`.
///
/// Optional fields use `unwrap_or_skip`, so RON files contain the bare value
/// rather than `Some(...)`; omission means `None` and falls back to
/// `default_start_params` where applicable. If `height_map` is non-empty it must
/// contain exactly `default_start_params.size.0 * default_start_params.size.1`
/// values.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartPlanet {
    pub id: String,
    pub habitability: PlanetHabitability,
    /// Planet radius [km]
    pub radius: (f32, f32),
    pub solar_constant: (f32, f32),
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub geothermal_power: Option<(f32, f32)>,
    pub elevation: (f32, f32),
    pub water_volume: (f32, f32),
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub nitrogen: Option<(f32, f32)>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub oxygen: Option<(f32, f32)>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub carbon_dioxide: Option<(f32, f32)>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub argon: Option<(f32, f32)>,
    pub initial_conditions: Vec<InitialCondition>,
    #[serde(default)]
    pub height_table: HeightCurve,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub target_sea_level: Option<f32>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub target_sea_area: Option<f32>,
    #[serde(default)]
    pub height_map: Vec<f32>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub initial_buried_carbon: Option<InitialBuriedCarbon>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[derive(Serialize, Deserialize, EnumString, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
pub enum PlanetHabitability {
    Ideal,
    Adequate,
    Poor,
    Hostile,
}

#[derive(Clone, Debug, Serialize, Deserialize, FromWorld)]
pub struct MonitoringParams {
    pub interval_cycles: u64,
    pub warn_high_temp_threshold: f32,
    pub warn_low_temp_threshold: f32,
    pub warn_low_oxygen_threshold: f32,
    pub warn_low_carbon_dioxide_threshold: f32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum InitialCondition {
    Snowball { thickness: (f32, f32) },
}
