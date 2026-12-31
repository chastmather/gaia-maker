use super::*;
use crate::manage_planet::NewPlanetRequested;
use crate::sim::terrain::map_generator::StartPlanets;
use crate::sim::{PlanetSimulationSet, new::GeneratePlanet, params::PLCurve};
use crate::support::misc::{SymmetricalLinearDist, get_rng};

pub(crate) struct AtmospherePlugin;

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        let handle = crate::assets::ron_asset::<AtmoParams>(app, "params/default.atmo.ron");
        #[derive(Deserialize)]
        struct InitialPressures {
            atmo: HashMap<GasKind, f64>,
        }
        let initial: InitialPressures = crate::sim::new::read_start();
        app.add_observer(
            move |request: On<NewPlanetRequested>,
                  presets: Res<StartPlanets>,
                  tuning: Res<Assets<AtmoParams>>,
                  mut commands: Commands| {
                let params = tuning.get(&handle).expect("params/default.atmo.ron").clone();
                let mut pressures = initial.atmo.clone();
                match &request.start {
                    GeneratePlanet::Preset(id) => {
                        let p = presets.by_id(id);
                        let mut rng = get_rng();
                        for (gas, range) in [
                            (GasKind::Nitrogen, p.nitrogen),
                            (GasKind::Oxygen, p.oxygen),
                            (GasKind::CarbonDioxide, p.carbon_dioxide),
                            (GasKind::Argon, p.argon),
                        ] {
                            if let Some(range) = range {
                                pressures.insert(
                                    gas,
                                    rng.sample(SymmetricalLinearDist::from(range)).into(),
                                );
                            }
                        }
                    }
                    GeneratePlanet::Custom {
                        nitrogen,
                        carbon_dioxide,
                        ..
                    } => {
                        pressures.insert(GasKind::Nitrogen, *nitrogen);
                        pressures.insert(GasKind::CarbonDioxide, *carbon_dioxide);
                    }
                }
                let mass = GasMass(
                    pressures
                        .into_iter()
                        .map(|(gas, atm)| {
                            (gas, atm * f64::from(params.mol_per_atm) * f64::from(gas))
                        })
                        .collect(),
                );
                let mut atmosphere = Atmosphere {
                    mass,
                    params,
                    atm: Atm(0.0),
                    mole_ratio: MoleRatio(default()),
                    cloud_amount: CloudAmount(50.0),
                    aerosol: Aerosol(AEROSOL_EQUILIBRIUM_TARGET),
                };
                atmosphere.update_pressure();
                commands.insert_resource(atmosphere);
            },
        );
        app.add_systems(
            FixedUpdate,
            (|mut atmo: ResMut<Atmosphere>| atmo.sim_atmosphere()).in_set(PlanetSimulationSet),
        );
    }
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
#[strum(serialize_all = "kebab-case")]
pub enum GasKind {
    Oxygen,
    Nitrogen,
    CarbonDioxide,
    Argon,
}

type GasQuantum = HashMap<GasKind, f32>;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Atm(f32);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct GasMass(HashMap<GasKind, f64>);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MoleRatio(GasQuantum);

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct CloudAmount(f32);

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Aerosol(f32);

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
/// Runtime atmospheric state initialized from the selected gas pressures.
#[derive(bevy::prelude::Resource, Clone, Debug, Serialize, Deserialize)]
pub struct Atmosphere {
    atm: Atm,
    /// Gases mass [Mt].
    ///
    /// `f64` is deliberate: total mass is ~10^9 Mt, while small per-tile carbon
    /// and nitrogen fluxes can be below 1 Mt. `f32` spacing at that magnitude is
    /// up to hundreds of Mt, so those fluxes would be rounded away. Accessors
    /// narrow to `f32` at the boundary.
    mass: GasMass,
    /// Gass mole ratio
    mole_ratio: MoleRatio,
    /// Cloud amount [%]. The average is 50%
    cloud_amount: CloudAmount,
    /// Aerosol amount
    aerosol: Aerosol,
    params: AtmoParams,
}

impl Atmosphere {
    pub fn total_mass(&self) -> f32 {
        self.mass.0.values().sum::<f64>() as f32
    }

    pub fn atm(&self) -> f32 {
        self.atm.0
    }

    fn partial_pressure(&self, kind: GasKind) -> f32 {
        self.atm.0 * self.mole_ratio.0[&kind]
    }

    pub fn partial_pressure_of(&self, kind: GasKind) -> f32 {
        self.partial_pressure(kind)
    }

    pub fn pp_co2(&self) -> f32 {
        self.partial_pressure(GasKind::CarbonDioxide)
    }

    pub fn pp_o2(&self) -> f32 {
        self.partial_pressure(GasKind::Oxygen)
    }

    pub fn pp_n2(&self) -> f32 {
        self.partial_pressure(GasKind::Nitrogen)
    }

    pub fn cloud_amount(&self) -> f32 {
        self.cloud_amount.0
    }

    pub fn mass(&self, kind: GasKind) -> f32 {
        *self.mass.0.get(&kind).unwrap() as f32
    }

    pub fn set_mass(&mut self, kind: GasKind, value: f32) {
        *self.mass.0.get_mut(&kind).unwrap() = value as f64
    }

    pub fn add(&mut self, kind: GasKind, value: impl Into<f64>) {
        let mass = self.mass.0.get_mut(&kind).unwrap();
        *mass = (*mass + value.into()).max(0.0);
    }

    pub fn add_aerosol(&mut self, amount: f32) {
        self.aerosol.0 += amount;
    }

    fn take_co2(&mut self, co2_mass: f32, carbon_mass: f32) -> bool {
        let co2_mass_in_atmo = self.mass.0.get_mut(&GasKind::CarbonDioxide).unwrap();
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
        let total_mass = self.mass.0.values().sum::<f64>();
        for kind in GasKind::iter() {
            let mass = self.mass.0.get_mut(&kind).unwrap();
            let v = value * *mass / total_mass;
            *mass = (*mass - v).max(0.0);
        }
    }
}

impl Atmosphere {
    fn update_pressure(&mut self) {
        let mut moles = HashMap::new();
        let mut total_moles = 0.0;
        for gas_kind in GasKind::iter() {
            let mole = self.mass.0[&gas_kind] / f64::from(gas_kind);
            moles.insert(gas_kind, mole);
            total_moles += mole;
        }
        for gas_kind in GasKind::iter() {
            self.mole_ratio.0.insert(
                gas_kind,
                if total_moles > 0.0 {
                    (moles[&gas_kind] / total_moles) as f32
                } else {
                    0.0
                },
            );
        }
        self.atm.0 = (total_moles / self.params.mol_per_atm as f64) as f32;
    }
    pub fn sim_atmosphere(&mut self) {
        self.update_pressure();
        // Aerosol
        let base_supply = (1.0 - self.params.aerosol_remaining_rate) * AEROSOL_EQUILIBRIUM_TARGET;
        self.aerosol.0 += base_supply;
        self.aerosol.0 *= self.params.aerosol_remaining_rate;

        self.cloud_amount.0 = self.params.aerosol_cloud_table.sample(self.aerosol.0);
    }
}

use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, Asset, TypePath)]
pub struct AtmoParams {
    /// Atm per 10^12 mol (10^12g = 1Mt)
    pub mol_per_atm: f32,
    /// Aerosol remaining rate per one cycle
    pub aerosol_remaining_rate: f32,
    /// Aerosol to cloud table
    pub aerosol_cloud_table: PLCurve,
}
