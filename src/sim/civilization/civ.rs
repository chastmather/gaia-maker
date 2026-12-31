use crate::sim::civilization::civ_energy::EnergySource;
use crate::sim::ecology::animal::AnimalId;
use crate::sim::params::{AgeThresholds, ByAge, ByEnergySource, BySettlementState, Probability};
use crate::world::CONTROL_DEFAULT;
use bevy::ecs::resource::Resource;
use bevy::prelude::*;
use strum::IntoEnumIterator;

use bevy::platform::collections::HashMap;
use num_derive::FromPrimitive;
use serde_repr::{Deserialize_repr, Serialize_repr};
use std::collections::BTreeMap;
use strum::{AsRefStr, Display, EnumCount, EnumIter, FromRepr};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Civilization {
    pub id: AnimalId,
    pub name: String,
    pub most_advanced_age: Age,
    pub total_pop: usize,
    pub settlement_count: ByAge<usize>,
    pub total_energy_consumption: ByEnergySource<f32>,
    #[serde(default)]
    pub civ_control: CivControl,
}

impl Civilization {
    pub fn new(id: AnimalId, name: String) -> Self {
        Self {
            id,
            name,
            most_advanced_age: default(),
            total_pop: default(),
            settlement_count: default(),
            total_energy_consumption: default(),
            civ_control: default(),
        }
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

#[derive(Component, Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Settlement {
    pub id: AnimalId,
    pub age: Age,
    pub pop: Population,
    pub tech_exp: f32,
    pub str: f32,
    pub biomass_consumption: f32,
    pub efficiency: f32,
    pub state: SettlementState,
    pub kind: SettlementKind,
    pub since_state_changed: u16,
    fertility: f32,
}

impl Settlement {
    pub fn new(id: AnimalId, age: Age, pop: Population) -> Self {
        Self {
            id,
            age,
            pop,
            tech_exp: 0.0,
            str: 0.0,
            biomass_consumption: 0.0,
            efficiency: 0.0,
            state: default(),
            kind: default(),
            since_state_changed: 0,
            fertility: 0.0,
        }
    }

    pub fn strength(&self) -> f32 {
        let pop: usize = self.pop.into();
        pop as f32 * self.efficiency * 0.01
    }
}

/// Settlement population; scaling preserves population, division by population yields a ratio.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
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
pub struct Population(pub usize); // TODO: Eliminate bad code that requires pub inner, do not expand usage

impl Population {
    pub const ONE: Self = Self(1);
    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }
    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }
}

impl std::iter::Sum for Population {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        Self(iter.map(|v| v.0).sum())
    }
}

impl std::ops::Div for Population {
    type Output = f32;
    fn div(self, rhs: Self) -> f32 {
        self.0 as f32 / rhs.0 as f32
    }
}

impl std::ops::Div<usize> for Population {
    type Output = Self;
    fn div(self, rhs: usize) -> Self {
        Self(self.0 / rhs)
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

#[derive(Resource, Clone, Debug, Deref, DerefMut, Default)]
pub struct Civs(Vec<Civilization>);

impl Civs {
    pub fn name(&self, id: AnimalId) -> String {
        match self.iter().find(|civ| civ.id == id) {
            Some(civ) if !civ.name.is_empty() => civ.name.clone(),
            Some(_) => t!("civ", id),
            None => id.to_string(),
        }
    }
}

impl Civilization {
    pub fn current_age(&self) -> Age {
        Age::iter()
            .rev()
            .find(|&age| self.settlement_count[age] > 0)
            .unwrap_or_default()
    }
}

#[derive(Resource, Default, Debug)]
pub struct CivHistory(HashMap<AnimalId, CivHistoryValues>);

impl CivHistory {
    pub fn iter(&self) -> impl Iterator<Item = (AnimalId, &CivHistoryValues)> {
        self.0.iter().map(|(key, sum_values)| (*key, sum_values))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (AnimalId, &mut CivHistoryValues)> {
        self.0.iter_mut().map(|(key, sum_values)| (*key, sum_values))
    }

    pub fn get_mut(&mut self, animal_id: AnimalId) -> &mut CivHistoryValues {
        self.0.get_mut(&animal_id).unwrap()
    }

    pub fn reset(&mut self, ids: impl Iterator<Item = AnimalId>) {
        for value in self.0.values_mut() {
            *value = CivHistoryValues::default();
        }
        for id in ids {
            self.0.entry(id).or_default();
        }
    }
}

impl std::ops::AddAssign<Query<'_, '_, &Settlement>> for CivHistory {
    fn add_assign(&mut self, settlements: Query<'_, '_, &Settlement>) {
        for settlement in &settlements {
            self.get_mut(settlement.id).total_pop_prev += settlement.pop.into();
        }
    }
}

/// Per-civilization accumulators rebuilt each cycle.
///
/// `total_pop` and `total_energy_consumption` are `f64` because they sum many
/// settlement values before being written back to the `f32` fields on
/// `Civilization`.
#[derive(Clone, Default, Debug)]
pub struct CivHistoryValues {
    pub total_pop: Population,
    pub total_pop_prev: Population,
    pub total_settlement: ByAge<usize>,
    pub total_energy_consumption: ByEnergySource<f32>,
    pub fossil_fuel_src_tiles: BTreeMap<ordered_float::NotNan<f32>, Entity>,
    pub fossil_fuel_supply: f32,
    pub gift_supply: f32,
    pub n_moving: Population,
}

const SETTLEMENT_STATE_UPDATE_INTERVAL_CYCLES: u16 = 8;
const SETTLEMENT_RANDOM_EVENT_INTERVAL_CYCLES: u64 = 10;

struct CivsPlugin;

impl Plugin for CivsPlugin {
    fn build(&self, app: &mut App) {
        todo!()
    }
}

// // pub fn advance_settlements(
// //     params: Res<Params>,
// //     mut civs: ResMut<Civs>,
// //     events: Res<Events>,
// //     mut tiles: Tiles,
// //     tile_events: TileEventsView,
// // ) {
// //     let exodus_civ_id = events.find_exodus();
// //     for pos in tiles.iter_idx() {
// //         let Some(Structure::Settlement(mut settlement)) = tiles.get(pos).structure else {
// //             continue;
// //         };
// //         let animal_id = settlement.id;
// //         let animal_attr = &params.animals[&animal_id];
// //         let cr = cache.settlement_cr[pos];

// //         // Delete settlement if the biome is unhabitable for the animal
// //         if !animal_attr.habitat.match_biome(tiles.get(pos).biome) {
// //             tiles.get_mut(pos).structure = None;
// //             continue;
// //         }

// //         // Energy
// //         crate::civilization::crate::civilization::civ_energy::process_settlement_energy(
// //             &tiles,
// //             sim,
// //             cache,
// //             pos,
// //             &mut settlement,
// //             params,
// //             cr,
// //             civs,
// //         );

// //         // Skip by exodus
// //         if exodus_civ_id.is_some_and(|exodus_civ_id| animal_id == exodus_civ_id) {
// //             let civ_sum_values = sim.civ.history.get_mut(animal_id);
// //             civ_sum_values.total_settlement[settlement.age as usize] += 1;
// //             civ_sum_values.total_pop += f64::from(settlement.pop);
// //             continue;
// //         }

// //         // Settlement state update
// //         settlement.since_state_changed = settlement.since_state_changed.saturating_add(1);
// //         if settlement.since_state_changed % SETTLEMENT_STATE_UPDATE_INTERVAL_CYCLES == 0 {
// //             update_state(
// //                 &tiles,
// //                 sim,
// //                 &*cache,
// //                 pos,
// //                 &mut settlement,
// //                 params,
// //                 animal_attr,
// //             );
// //         }

// //         // Tech exp
// //         if planet.cycles % params.sim.advance_tech_interval_cycles == 0 {
// //             tech_exp(&mut settlement, planet, pos, params, civs);
// //         }

// //         settlement.grow(
// //             planet,
// //             &tiles,
// //             &tile_events,
// //             sim,
// //             params,
// //             animal_attr,
// //             pos,
// //             civs,
// //         );

// //         // Settlement extinction
// //         if settlement.pop
// //             < params.sim.settlement_init_pop[settlement.age]
// //                 * params.sim.settlement_extinction_threshold
// //         {
// //             tiles.get_mut(pos).structure = None;
// //             continue;
// //         } else {
// //             tiles.get_mut(pos).structure = Some(Structure::Settlement(settlement));
// //         };

// //         // Settlement spreading
// //         if planet.cycles % params.sim.settlement_spread_interval_cycles == 0 {
// //             spread_settlement(
// //                 planet,
// //                 &mut tiles,
// //                 &tile_events,
// //                 sim,
// //                 &*cache,
// //                 pos,
// //                 &settlement,
// //                 params,
// //                 animal_attr,
// //                 civs,
// //             );
// //         }

// //         debug_assert!(settlement.pop > Population::default(), "{}", settlement.pop);
// //         let civ_sum_values = sim.civ.history.get_mut(animal_id);
// //         civ_sum_values.total_settlement[settlement.age as usize] += 1;
// //         civ_sum_values.total_pop += f64::from(settlement.pop);
// //     }
// // }

// // pub fn update_civilizations(
// //     mut planet: ResMut<Planet>,
// //     sim: Res<Sim>,
// //     mut civs: ResMut<Civs>,
// //     events: Res<Events>,
// // ) {
// //     let planet = &mut *planet;
// //     let exodus_civ_id = events.find_exodus();
// //     for (id, settlement_count) in sim.civ.history.iter() {
// //         if let Some(exodus_civ_id) = exodus_civ_id
// //             && exodus_civ_id == id
// //         {
// //             continue;
// //         }

// //         if settlement_count.total_settlement.values().sum::<usize>() == 0
// //             && settlement_count.n_moving == 0
// //         {
// //             let name = civs.name(id);
// //             if civs.iter().any(|c| c.id == id) {
// //                 civs.retain(|c| c.id != id);
// //                 planet
// //                     .reports
// //                     .append(planet.cycles, ReportContent::EventCivExtinct { id, name })
// //             }
// //             continue;
// //         }
// //         let c = civs.get_or_insert(id);
// //         c.settlement_count = settlement_count.total_settlement;
// //         c.total_pop = settlement_count.total_pop;
// //         c.total_energy_consumption = settlement_count.total_energy_consumption;
// //     }
// // }

// // impl Settlement {
// //     fn grow(
// //         &mut self,
// //         planet: &Planet,
// //         tiles: &Tiles,
// //         sim: &mut Sim,
// //         params: &Params,
// //         animal_attr: &AnimalAttr,
// //         p: Coords,
// //         civs: &Civs,
// //     ) {
// //         // Pop growth & decline
// //         let civ_temp_bonus = params.sim.civ_temp_bonus[self.age];
// //         let cap_animal = {
// //             let tile = tiles.get(p);

// //             let cap_temp = crate::support::misc::range_to_livability_trapezoid(
// //                 (
// //                     animal_attr.temp.0 - civ_temp_bonus,
// //                     animal_attr.temp.1 + civ_temp_bonus,
// //                 ),
// //                 5.0,
// //                 tile.temp,
// //             );
// //             let cap_oxygen = crate::support::misc::range_to_livability_trapezoid(
// //                 params.sim.livable_oxygen_range[animal_attr.size],
// //                 5.0,
// //                 planet.atmo.partial_pressure(GasKind::Oxygen),
// //             );

// //             cap_temp * cap_oxygen
// //         };
// //         let cap = params.sim.settlement_max_pop[self.age] * sim.planet_area_factor * cap_animal;
// //         let cap = match self.state {
// //             SettlementState::Growing => cap,
// //             SettlementState::Stable => {
// //                 let fluct = params.sim.settlement_stable_pop_fluctuation;
// //                 self.pop.min(cap) * sim.rng.random_range((1.0 - fluct)..(1.0 + fluct))
// //             }
// //             SettlementState::Declining | SettlementState::Deserted => {
// //                 self.pop * params.sim.pop_factor_by_settlement_state[self.state]
// //             }
// //         };
// //         let cap = cap.max(Population::from(1e-10));
// //         let dn = params.sim.base_pop_growth_speed * f32::from(self.pop) * (1.0 - self.pop / cap);

// //         let dn = if dn > 0.0 {
// //             if !tile_events.has_blocker(tiles.entity(p)) {
// //                 let control = civs
// //                     .iter()
// //                     .find(|c| c.id == self.id)
// //                     .map(|civ| civ.civ_control.pop_growth)
// //                     .unwrap_or_default();
// //                 crate::support::crate::support::misc::apply_control_value(dn, 1.0, control)
// //             } else {
// //                 0.0
// //             }
// //         } else {
// //             dn
// //         };
// //         self.pop += Population::from(dn);
// //     }
// // }

// // fn update_state(
// //     tiles: &Tiles,
// //     sim: &mut Sim,
// //     cache: &CycleCache,
// //     p: Coords,
// //     settlement: &mut Settlement,
// //     params: &Params,
// //     _animal_attr: &AnimalAttr,
// // ) {
// //     let density_to_mass = sim.biomass_density_to_mass();
// //     if settlement.state != SettlementState::Deserted
// //         && (settlement.biomass_consumption
// //             > tiles.get(p).biomass
// //                 * density_to_mass
// //                 * params.sim.settlement_deserted_by_biomass_factor
// //             || settlement.efficiency < params.sim.energy_efficiency_required[settlement.age])
// //     {
// //         settlement.change_state(SettlementState::Deserted);
// //         return;
// //     }
// //     let biomass_decrease = sim.diff_biomass[p] < params.sim.settlement_biomass_decrease_threshold;
// //     if settlement.since_state_changed < params.sim.settlement_state_changeable_cycles
// //         || !(biomass_decrease && settlement.state != SettlementState::Growing)
// //     {
// //         return;
// //     }

// //     static CHANGE_WEIGHT: OnceLock<BySettlementState<WeightedEnum<SettlementState>>> =
// //         OnceLock::new();
// //     let change_weight = CHANGE_WEIGHT.get_or_init(|| {
// //         params.sim.settlement_state_change_weight_table.map(|row| {
// //             row.weights()
// //                 .expect("invalid settlement_state_change_weight_table")
// //         })
// //     });
// //     static CHANGE_WEIGHT_DECREASE: OnceLock<BySettlementState<WeightedEnum<SettlementState>>> =
// //         OnceLock::new();
// //     let change_weight_decrease = CHANGE_WEIGHT_DECREASE.get_or_init(|| {
// //         params
// //             .sim
// //             .settlement_state_change_weight_table_decrease
// //             .map(|row| {
// //                 row.weights()
// //                     .expect("invalid settlement_state_change_weight_table")
// //             })
// //     });
// //     let table = if biomass_decrease {
// //         change_weight_decrease
// //     } else {
// //         change_weight
// //     };
// //     let new_state = table[settlement.state].sample(&mut sim.rng);
// //     if new_state != settlement.state {
// //         settlement.change_state(new_state);
// //     }
// // }

// // fn spread_settlement(
// //     planet: &Planet,
// //     tiles: &mut Tiles,
// //     sim: &mut Sim,
// //     cache: &CycleCache,
// //     p: Coords,
// //     settlement: &Settlement,
// //     params: &Params,
// //     animal_attr: &AnimalAttr,
// //     civs: &Civs,
// // ) {
// //     let pop_growth_control = civs
// //         .iter()
// //         .find(|c| c.id == settlement.id)
// //         .map(|civ| civ.civ_control.pop_growth)
// //         .unwrap_or_default();
// //     let normalized_pop =
// //         (settlement.pop / params.sim.settlement_spread_pop[settlement.age]).min(2.0);
// //     let prob = (params.sim.base_settlement_spreading_prob.get() * normalized_pop).clamp(0.0, 1.0);
// //     let prob = crate::support::crate::support::misc::apply_control_value(prob, 1.0, pop_growth_control);
// //     if !sim.rng.random_bool(prob.into()) {
// //         return;
// //     }
// //     let mut target_tiles: ArrayVec<Coords, 16> = ArrayVec::new();
// //     for d in geom::CHEBYSHEV_DISTANCE_2_COORDS {
// //         let Some(q) = sim.convert_p_cyclic(p + *d) else {
// //             continue;
// //         };
// //         if !animal_attr.habitat.match_biome(tiles.get(q).biome)
// //             || tile_events.has_blocker(tiles.entity(q))
// //         {
// //             continue;
// //         }
// //         if tiles.get(q).structure.is_none() {
// //             let cap_animal = {
// //                 let temp_bonus = params.sim.civ_temp_bonus[settlement.age];
// //                 let tile = tiles.get(p);
// //                 let cap_temp = range_to_livability_trapezoid(
// //                     (
// //                         animal_attr.temp.0 - temp_bonus,
// //                         animal_attr.temp.1 + temp_bonus,
// //                     ),
// //                     5.0,
// //                     tile.temp,
// //                 );
// //                 let cap_oxygen = range_to_livability_trapezoid(
// //                     params.sim.livable_oxygen_range[animal_attr.size],
// //                     5.0,
// //                     planet.atmo.partial_pressure(GasKind::Oxygen),
// //                 );
// //                 cap_temp * cap_oxygen
// //             };
// //             if cache.settlement_cr[q]
// //                 < params.sim.base_settlement_spreading_threshold
// //                     * (tiles.get(q).fertility / 100.0)
// //                     * cap_animal
// //             {
// //                 target_tiles.push(q);
// //             }
// //         } else if let Some(Structure::Settlement(s)) = &mut tiles.get_mut(q).structure
// //             && s.age < settlement.age
// //             && s.id == settlement.id
// //             && sim.rng.sample(params.sim.technology_propagation_prob)
// //         {
// //             s.age = settlement.age;
// //             s.tech_exp = 0.0;
// //         }
// //     }
// //     if let Some(p_target) = target_tiles.choose(&mut sim.rng) {
// //         tiles.get_mut(*p_target).structure = Some(Structure::Settlement(Settlement {
// //             pop: params.sim.settlement_init_pop[settlement.age],
// //             ..*settlement
// //         }));
// //     }
// // }

// fn tech_exp(
//     settlement: &mut Settlement,
//     planet: &mut Planet,
//     p: Coords,
//     params: &Params,
//     civs: &mut Civs,
// ) {
//     let age = settlement.age;
//     let normalized_pop = settlement.pop / params.sim.settlement_init_pop[age];
//     let civ = civs.iter_mut().find(|c| c.id == settlement.id).unwrap();

//     let diff = if matches!(
//         settlement.state,
//         SettlementState::Growing | SettlementState::Stable
//     ) && normalized_pop > 1.0
//     {
//         let total_pop_factor =
//             (civ.total_pop / params.sim.tech_exp_total_pop_factor[settlement.age]).min(2.0);
//         let diff = params.sim.base_tech_exp * normalized_pop.sqrt() * total_pop_factor;
//         crate::support::crate::support::misc::apply_control_value(diff, 1.0, civ.civ_control.tech_development)
//     } else {
//         -params.sim.tech_exp_declining_speed
//     };
//     settlement.tech_exp += diff;

//     if let Some(new_age) = age.next()
//         && params
//             .sim
//             .tech_exp_evolution
//             .get(age)
//             .is_some_and(|threshold| settlement.tech_exp > threshold)
//     {
//         settlement.age = new_age;
//         settlement.tech_exp = 0.0;
//         settlement.change_state(SettlementState::Growing);

//         // Check this age advance is the first for this civilization
//         if civ.most_advanced_age < new_age {
//             civ.most_advanced_age = new_age;
//             planet.reports.append(
//                 planet.cycles,
//                 ReportContent::EventCivAdvance {
//                     id: settlement.id,
//                     name: civs.name(settlement.id),
//                     age: new_age,
//                     pos: p,
//                 },
//             );
//         }
//     } else if let Some(previous_age) = age.previous()
//         && settlement.tech_exp < -100.0
//     {
//         settlement.age = previous_age;
//         settlement.tech_exp = 0.0;
//         settlement.change_state(SettlementState::Stable);
//     }
// }

// pub fn random_event_turn<const TURN: u64>(planet: Res<Planet>, events: Res<Events>) -> bool {
//     events.find_exodus().is_none()
//         && planet.cycles % SETTLEMENT_RANDOM_EVENT_INTERVAL_CYCLES == TURN
// }

// pub fn no_exodus(events: Res<Events>) -> bool {
//     events.find_exodus().is_none()
// }

// pub fn spawn_vehicles(
//     mut sim: ResMut<Sim>,
//     params: Res<Params>,
//     events: Res<Events>,
//     tiles: Tiles,
//     tile_events: TileEventsView,
//     mut commands: Commands,
// ) {
//     let sim = &mut *sim;
//     let params = &*params;
//     let exodus_civ_id = events.find_exodus();

//     for p in tiles.iter_idx() {
//         let Some(Structure::Settlement(settlement)) = tiles.get(p).structure else {
//             continue;
//         };

//         if let Some(exodus_civ_id) = exodus_civ_id
//             && settlement.id == exodus_civ_id
//         {
//             continue;
//         }

//         for d in geom::CHEBYSHEV_DISTANCE_1_COORDS {
//             let Some(p_adj) = sim.convert_p_cyclic(p + *d) else {
//                 continue;
//             };

//             if tile_events.has(tiles.entity(p_adj), TileEventKind::Vehicle)
//                 || !sim.rng.sample(params.event.vehicle_spawn_prob)
//             {
//                 continue;
//             }

//             let dx = match d.0 {
//                 -1 => -1,
//                 1 => 1,
//                 _ => {
//                     if sim.rng.random_bool(0.5) {
//                         -1
//                     } else {
//                         1
//                     }
//                 }
//             };
//             if tiles.get(p_adj).biome == Biome::Ocean && tiles.get(p).biome.is_land() {
//                 let kind = if settlement.age >= Age::Atomic {
//                     if sim.rng.random_bool(0.4) {
//                         VehicleKind::AirPlane
//                     } else {
//                         VehicleKind::Ship
//                     }
//                 } else if settlement.age >= Age::Iron {
//                     VehicleKind::Ship
//                 } else {
//                     continue;
//                 };
//                 commands.trigger(TileEvent {
//                     entity: tiles.entity(p_adj),
//                     event: EventsEnum::Vehicle {
//                         kind,
//                         id: settlement.id,
//                         age: settlement.age,
//                         direction: Coords(dx, d.1),
//                         moved_counter: 0,
//                     },
//                 });
//             } else if settlement.age >= Age::Atomic
//                 && tiles.get(p_adj).structure.is_none()
//                 && sim.rng.random_bool(0.2)
//             {
//                 commands.trigger(TileEvent {
//                     entity: tiles.entity(p_adj),
//                     event: EventsEnum::Vehicle {
//                         kind: VehicleKind::AirPlane,
//                         id: settlement.id,
//                         age: settlement.age,
//                         direction: Coords(dx, d.1),
//                         moved_counter: 0,
//                     },
//                 });
//             }
//         }
//     }
// }

// pub fn civilize_animal(
//     planet: &mut Planet,
//     tiles: &mut Tiles,
//     params: &Params,
//     pos: Coords,
//     animal_id: AnimalId,
//     manual: bool,
//     civs: &mut Civs,
// ) {
//     if manual {
//         planet.reports.append(
//             planet.cycles,
//             ReportContent::EventCivilized {
//                 animal: animal_id,
//                 pos,
//             },
//         )
//     } else {
//         planet.reports.append(
//             planet.cycles,
//             ReportContent::EventAchieveCivilization {
//                 animal: animal_id,
//                 pos,
//             },
//         )
//     }
//     civs.get_or_insert(animal_id);
//     let settlement = Settlement {
//         id: animal_id,
//         age: Age::Stone,
//         pop: params.sim.settlement_init_pop[Age::Stone],
//         ..Default::default()
//     };
//     for p in tile_geom::SpiralIter::new(pos).take(0xFF) {
//         if tiles.in_range(p) && tiles.get(p).structure.is_none() {
//             tiles.get_mut(p).structure = Some(Structure::Settlement(settlement));
//             break;
//         }
//     }
// }

// impl Settlement {
//     pub fn change_state(&mut self, new_state: SettlementState) {
//         self.state = new_state;
//         self.since_state_changed = 0;
//     }

//     pub fn change_state_after_bad_event(&mut self, sim: &mut Sim, params: &Params) {
//         static CHANGE_WEIGHT: OnceLock<BySettlementState<WeightedEnum<SettlementState>>> =
//             OnceLock::new();
//         let table = CHANGE_WEIGHT.get_or_init(|| {
//             params
//                 .sim
//                 .settlement_state_change_weight_after_bad_event
//                 .map(|row| {
//                     row.weights()
//                         .expect("invalid settlement_state_change_weight_table")
//                 })
//         });
//         let new_state = table[self.state].sample(&mut sim.rng);
//         if new_state != self.state {
//             self.change_state(new_state);
//         }
//     }
// }

// pub fn civ_name(civs: &Civs, id: AnimalId) -> String {
//     if let Some(civ) = civs.iter().find(|c| c.id == id) {
//         if let Some(name) = &civ.name {
//             name.into()
//         } else {
//             t!("civ", id)
//         }
//     } else {
//         id.to_string()
//     }
// }

// impl Civs {
//     pub fn name(&self, id: AnimalId) -> String {
//         civ_name(self, id)
//     }

//     pub fn get_or_insert(&mut self, id: AnimalId) -> &mut Civilization {
//         let index = self.iter().position(|c| c.id == id).unwrap_or_else(|| {
//             self.push(Civilization::new(id));
//             self.len() - 1
//         });
//         &mut self[index]
//     }
// }

// impl Civilization {
//     pub fn current_age(&self) -> Age {
//         Age::iter()
//             .rev()
//             .find(|age| self.settlement_count[*age as usize] > 0)
//             .unwrap_or_default()
//     }
// }

// impl Serialize for Civs {
//     fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
//         serializer.collect_map(self.iter().map(|civ| (civ.id, civ)))
//     }
// }
// impl<'de> Deserialize<'de> for Civs {
//     fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
//         let map = FnvHashMap::<AnimalId, Civilization>::deserialize(deserializer)?;
//         let mut civs: Vec<_> = map
//             .into_iter()
//             .map(|(id, mut civ)| {
//                 civ.id = id;
//                 civ
//             })
//             .collect();
//         civs.sort_by_key(|c| c.id);
//         Ok(Self(civs))
//     }
// }

use serde::{Deserialize, Serialize};

use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct CivParams {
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
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<CivParams>(app, "params/default.civ.ron");
}
