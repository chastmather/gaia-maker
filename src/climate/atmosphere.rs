use crate::sim::params::PLCurve;
use crate::world::Planet;
use bevy::ecs::world::FromWorld;
use bevy::prelude::*;
use bevy::prelude::{Res, ResMut};
use strum::IntoEnumIterator;

use bevy::platform::collections::HashMap;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter, EnumString};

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

type GasQuantum = HashMap<GasKind, f32>;

impl GasKind {
    /// Atomic weight of carbon [g/mol].
    const CARBON_ATOMIC_WEIGHT: f64 = 12.0;
    /// Atomic weight of nitrogen [g/mol].
    const NITROGEN_ATOMIC_WEIGHT: f64 = 14.0;
    /// Atomic weight of oxygen [g/mol].
    const OXYGEN_ATOMIC_WEIGHT: f64 = 16.0;
    /// Atomic weight of argon [g/mol].
    const ARGON_ATOMIC_WEIGHT: f64 = 40.0;
}

const CO2_MOLAR_MASS: f64 = GasKind::CARBON_ATOMIC_WEIGHT + 2.0 * GasKind::OXYGEN_ATOMIC_WEIGHT;

/// Molar mass of a gas [g/mol].
impl From<GasKind> for f64 {
    fn from(gas: GasKind) -> Self {
        match gas {
            GasKind::Nitrogen => 2.0 * GasKind::NITROGEN_ATOMIC_WEIGHT,
            GasKind::Oxygen => 2.0 * GasKind::OXYGEN_ATOMIC_WEIGHT,
            GasKind::CarbonDioxide => CO2_MOLAR_MASS,
            GasKind::Argon => GasKind::ARGON_ATOMIC_WEIGHT,
        }
    }
}

const CO2_CARBON_WEIGHT_RATIO: f32 = (CO2_MOLAR_MASS / GasKind::CARBON_ATOMIC_WEIGHT) as f32;
const CO2_OXYGEN_WEIGHT_RATIO: f32 =
    (CO2_MOLAR_MASS / (2.0 * GasKind::OXYGEN_ATOMIC_WEIGHT)) as f32;

const AEROSOL_EQUILIBRIUM_TARGET: f32 = 1.0;

fn combustion_gases(mass: f32) -> (f32, f32) {
    (
        -mass * CO2_OXYGEN_WEIGHT_RATIO,
        mass * CO2_CARBON_WEIGHT_RATIO,
    )
}

#[derive(Component)]
pub(crate) struct Offgassing(GasQuantum);

impl Default for Offgassing {
    fn default() -> Self {
        let mut out: GasQuantum = default();
        for gas in GasKind::iter() {
            out.insert(gas, 0.0);
        }
        Self(out)
    }
}

impl std::ops::AddAssign for Offgassing {
    fn add_assign(&mut self, rhs: Self) {
        for (gas, mass) in rhs.0 {
            *self.0.entry(gas).or_default() += mass;
        }
    }
}

impl Offgassing {
    pub(crate) fn from_burned(mass: f32) -> Self {
        let (o2, co2) = combustion_gases(mass);
        let mut out: GasQuantum = default();
        out.insert(GasKind::Oxygen, o2);
        out.insert(GasKind::CarbonDioxide, co2);
        Self(out)
    }

    pub(crate) fn add_gas(&mut self, kind: GasKind, mass: f32) {
        *self.0.entry(kind).or_default() += mass;
    }
}

/// Atmospheric gas masses and derived state.
///
/// This is part of `Planet` and is serialized by saves and benchmark fixtures, not
/// loaded from the RON assets.
#[derive(bevy::prelude::Resource, FromWorld, Clone, Debug, Serialize, Deserialize)]
pub struct Atmosphere {
    atm: f32,
    /// Gases mass [Mt].
    ///
    /// `f64` is deliberate: total mass is ~10^9 Mt, while small per-tile carbon
    /// and nitrogen fluxes can be below 1 Mt. `f32` spacing at that magnitude is
    /// up to hundreds of Mt, so those fluxes would be rounded away. Accessors
    /// narrow to `f32` at the boundary.
    mass: HashMap<GasKind, f64>,
    /// Gass mole ratio
    mole_ratio: GasQuantum,
    /// Cloud amount [%]. The average is 50%
    cloud_amount: f32,
    /// Aerosol amount
    aerosol: f32,
}

impl Atmosphere {
    pub fn new(pressures: &HashMap<GasKind, f64>, mol_per_atm: f32) -> Self {
        let mass = pressures
            .iter()
            .map(|(&gas_kind, atm)| {
                (
                    gas_kind,
                    atm * (f64::from(mol_per_atm) * f64::from(gas_kind)),
                )
            })
            .collect();
        let mole_ratio = GasKind::iter().map(|gas_kind| (gas_kind, 0.0)).collect();

        Atmosphere {
            atm: 0.0,
            mass,
            mole_ratio,
            cloud_amount: 50.0,
            aerosol: AEROSOL_EQUILIBRIUM_TARGET,
        }
    }

    pub fn total_mass(&self) -> f32 {
        self.mass.values().sum::<f64>() as f32
    }

    pub fn atm(&self) -> f32 {
        self.atm
    }

    pub fn partial_pressure(&self, kind: GasKind) -> f32 {
        self.atm * self.mole_ratio[&kind]
    }

    pub fn cloud_amount(&self) -> f32 {
        self.cloud_amount
    }

    pub fn mass(&self, kind: GasKind) -> f32 {
        *self.mass.get(&kind).unwrap() as f32
    }

    pub fn set_mass(&mut self, kind: GasKind, value: f32) {
        *self.mass.get_mut(&kind).unwrap() = value as f64
    }

    pub fn add(&mut self, kind: GasKind, value: impl Into<f64>) {
        let mass = self.mass.get_mut(&kind).unwrap();
        *mass = (*mass + value.into()).max(0.0);
    }

    pub fn add_aerosol(&mut self, amount: f32) {
        self.aerosol += amount;
    }

    fn take_co2(&mut self, co2_mass: f32, carbon_mass: f32) -> bool {
        let co2_mass_in_atmo = self.mass.get_mut(&GasKind::CarbonDioxide).unwrap();
        if *co2_mass_in_atmo > co2_mass as f64 {
            *co2_mass_in_atmo -= co2_mass as f64;
            self.add(GasKind::Oxygen, carbon_mass * CO2_OXYGEN_WEIGHT_RATIO);
            true
        } else {
            false
        }
    }

    pub fn remove_co2(&mut self, co2_mass: f32) -> bool {
        debug_assert!(co2_mass >= 0.0);
        let carbon_mass = co2_mass / CO2_CARBON_WEIGHT_RATIO;
        self.take_co2(co2_mass, carbon_mass)
    }

    pub fn remove_carbon(&mut self, carbon_mass: f32) -> bool {
        debug_assert!(carbon_mass >= 0.0);
        let co2_mass = carbon_mass * CO2_CARBON_WEIGHT_RATIO;
        self.take_co2(co2_mass, carbon_mass)
    }

    pub fn burn_carbon(&mut self, carbon_mass: f32) {
        let (o2, co2) = combustion_gases(carbon_mass);
        self.add(GasKind::Oxygen, o2);
        self.add(GasKind::CarbonDioxide, co2);
    }

    pub fn remove_atmo(&mut self, value: impl Into<f64>) {
        let value = value.into();
        let total_mass = self.mass.values().sum::<f64>();
        for kind in GasKind::iter() {
            let mass = self.mass.get_mut(&kind).unwrap();
            let v = value * *mass / total_mass;
            *mass = (*mass - v).max(0.0);
        }
    }
}

pub fn sim_atmosphere(mut planet: ResMut<Planet>, params: Res<AtmoParams>) {
    let atmo = &mut planet.atmo;
    let mut moles = HashMap::new();
    let mut total_moles = 0.0;
    for gas_kind in GasKind::iter() {
        let mole = atmo.mass[&gas_kind] / f64::from(gas_kind);
        moles.insert(gas_kind, mole);
        total_moles += mole;
    }
    for gas_kind in GasKind::iter() {
        atmo.mole_ratio
            .insert(gas_kind, (moles[&gas_kind] / total_moles) as f32);
    }
    atmo.atm = (total_moles / params.mol_per_atm as f64) as f32;

    // Aerosol
    let base_supply = (1.0 - params.aerosol_remaining_rate) * AEROSOL_EQUILIBRIUM_TARGET;
    atmo.aerosol += base_supply;
    atmo.aerosol *= params.aerosol_remaining_rate;

    atmo.cloud_amount = params.aerosol_cloud_table.sample(atmo.aerosol);
}

use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct AtmoParams {
    /// Atm per 10^12 mol (10^12g = 1Mt)
    pub mol_per_atm: f32,
    /// Aerosol remaining rate per one cycle
    pub aerosol_remaining_rate: f32,
    /// Aerosol to cloud table
    pub aerosol_cloud_table: PLCurve,
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<AtmoParams>(app, "params/default.atmo.ron");
}
