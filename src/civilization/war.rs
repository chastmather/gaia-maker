use super::*;
use crate::civilization::civ::{Age, Civs, Settlement};
use crate::ecology::animal::AnimalId;
use crate::events::tile::nuclear_explosion::TileNuclearExplosion;
use crate::events::tile::troop::TileTroop;
use crate::events::tile::war::TileWar;
use crate::reporting::achievement::Achievement;
use crate::reporting::report::ReportContent;
use crate::sim::{CycleCache, Sim, TileEnergy};
use crate::terrain::TileCoords;
use crate::world::Planet;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::prelude::{Commands, Query, Res, ResMut};
use geom::Coords;
use itertools::*;
use rand::Rng as RandRng;
use rand::RngExt;
use rand::seq::IndexedRandom;

const SETTLEMENT_STR_SUPPLY_INTERVAL_CYCLES: u64 = 3;
const TROOP_STR_THRESHOLD: f32 = 0.01;

const BASE_CIVIL_WAR_PROB: f32 = 1.0e-4;
const BASE_COMBAT_SPEED: f32 = 0.02;
const CIVIL_WAR_OFFENCE_FACTOR: f32 = 0.6;
const INTER_SPECIES_WAR_PROB: [f64; 6] = [0.0, 0.0, 2e-3, 4e-3, 4e-3, 3e-3];
const INTER_SPECIES_WAR_DURATION_CYCLES: (u64, u64) = (250, 400);
const INTER_SPECIES_WAR_INTERVAL_CYCLES: (u64, u64) = (150, 400);
const SPAWN_TROOP_PROB: f64 = 0.005;
const NUCLEAR_WAR_PROB: [f64; 6] = [0.0, 0.0, 0.0, 0.0, 2e-3, 8e-5];
const NUCLEAR_WAR_DURATION_CYCLES: u64 = 16;
const NUCLEAR_WAR_INTERVAL_CYCLES: u64 = 10000;
const NUCLEAR_WAR_BOMB_PROB: f64 = 0.01;

#[derive(Default, Debug, Resource)]
pub struct WarState {
    pub counter: HashMap<usize, usize>,
    pub target_settlements: HashMap<AnimalId, (f32, Coords)>,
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

#[derive(Component)]
pub(crate) struct ActiveWar {
    event: WarEvent,
    started: u64,
    duration: u64,
}

pub(crate) fn cause_war_random(
    wars: Query<&ActiveWar>,
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    civs: Res<Civs>,
    settlements: Query<&Settlement>,
    mut commands: Commands,
) {
    for settlement in &settlements {
        let aggressiveness = civs
            .iter()
            .find_map(|civ| (civ.id == settlement.id).then_some(civ.civ_control.aggressiveness))
            .unwrap_or_default() as f32
            / 100.0;

        let a = if aggressiveness > 1.0 {
            aggressiveness * aggressiveness
        } else {
            aggressiveness
        };

        let prob = BASE_CIVIL_WAR_PROB * a;
        if sim.rng.random_bool(prob as f64) {
            todo!("structure is now a Settlement component");
        }
    }

    let cycles = planet.cycles;
    let mut next_id = wars.iter().map(|war| war.event.i + 1).max().unwrap_or_default();
    for [a, b] in civs.iter().array_combinations() {
        let age = a.current_age().max(b.current_age());

        let a0 = a.civ_control.aggressiveness as f64 / 100.0;
        let a1 = b.civ_control.aggressiveness as f64 / 100.0;
        let sq = (a0 * a0 + a1 * a1).sqrt();

        if !sim.rng.random_bool(INTER_SPECIES_WAR_PROB[age as usize] * sq) {
            continue;
        }

        // Start inter spieces war
        let duration = sim
            .rng
            .random_range(INTER_SPECIES_WAR_INTERVAL_CYCLES.0..INTER_SPECIES_WAR_INTERVAL_CYCLES.1)
            + INTER_SPECIES_WAR_DURATION_CYCLES.1;
        let planet_event = WarEvent {
            i: next_id,
            kind: WarKind::InterSpecies(a.id, b.id),
            start_pos: None,
            ceased: false,
        };
        next_id += 1;
        commands.spawn(ActiveWar {
            event: planet_event,
            started: cycles,
            duration,
        });
        commands.trigger(Achievement::InterSpeciesWar);
        planet.reports.append(
            cycles,
            ReportContent::EventInterSpeciesWar {
                id_a: a.id,
                id_b: b.id,
                name_a: civs.name(a.id),
                name_b: civs.name(b.id),
            },
        );
    }
}

pub(crate) fn sim_war(
    mut wars: Query<&mut ActiveWar>,
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    civs: Res<Civs>,
    settlements: Query<(bevy::ecs::world::FilteredEntityRef, &Settlement)>,
    mut commands: Commands,
) {
    let cycles = planet.cycles;
    commands.despawn_all_where::<&ActiveWar, ()>(move |war| {
        cycles.saturating_sub(war.started) >= war.duration
    });
    if let Some(mut war) = wars
        .iter_mut()
        .find(|war| war.event.kind == WarKind::NuclearWar && !war.event.ceased)
    {
        if cycles.saturating_sub(war.started) > NUCLEAR_WAR_DURATION_CYCLES {
            war.event.ceased = true;
        }

        for (tile, settlement) in &settlements {
            if settlement.age >= Age::Industrial && sim.rng.random_bool(NUCLEAR_WAR_BOMB_PROB) {
                commands.entity(tile.id()).insert(TileNuclearExplosion {
                    remaining_cycles: TileNuclearExplosion::default_cycles(),
                });
            }
        }
    }

    for mut war in &mut wars {
        let WarKind::InterSpecies(id_a, id_b) = war.event.kind else {
            continue;
        };
        if war.event.ceased {
            continue;
        }
        let progress = cycles.saturating_sub(war.started);
        let extinct = !civs.iter().any(|c| c.id == id_a) || !civs.iter().any(|c| c.id == id_b);
        if progress > INTER_SPECIES_WAR_DURATION_CYCLES.0 || extinct {
            let prob = if progress > INTER_SPECIES_WAR_DURATION_CYCLES.1 {
                1.0
            } else {
                1.0 / (INTER_SPECIES_WAR_DURATION_CYCLES.1 - INTER_SPECIES_WAR_DURATION_CYCLES.0)
                    as f64
            };
            if extinct || sim.rng.random_bool(prob) {
                war.event.ceased = true;
                if !extinct {
                    planet.reports.append(
                        cycles,
                        ReportContent::EventInterSpeciesWarCeased {
                            id_a,
                            id_b,
                            name_a: civs.name(id_a),
                            name_b: civs.name(id_b),
                        },
                    );
                }
            }
        }
    }
}

pub(crate) fn sim_settlement_str(
    planet: Res<Planet>,
    params: Res<WarSimParams>,
    mut settlements: Query<(&TileEnergy, &mut Settlement)>,
) {
    if planet.cycles % SETTLEMENT_STR_SUPPLY_INTERVAL_CYCLES != 0 {
        return;
    }

    for (energy, mut settlement) in &mut settlements {
        let max = base_settlement_strength(&settlement, energy.efficiency);
        if settlement.str < max {
            settlement.str += max * params.settlement_str_supply_ratio;
        } else {
            settlement.str *= params.garrison_troop_str_remaing_rate;
        }
    }
}

pub fn spawn_troops(
    planet: Res<Planet>,
    mut sim: ResMut<Sim>,
    cache: Res<CycleCache>,
    params: Res<WarSimParams>,
    mut commands: Commands,
) {
    todo!("structure is now a Settlement component");
    //     let sim = &mut *sim;
    //     let cache = &*cache;
    //     let params = &*params;
    //     if planet.cycles % SETTLEMENT_STR_SUPPLY_INTERVAL_CYCLES != 1 {
    //         return;
    //     }
    //     update_target_settlements(&tiles, sim, params);

    //     for p in tiles.iter_idx() {
    //         let Some(Structure::Settlement(mut settlement)) = tiles.get(p).structure else {
    //             continue;
    //         };

    //         if !sim.rng.sample(params.event.spawn_troop_prob) || str < 0.5 * max {
    //             continue;
    //         }

    //         if let Some(dest) = choose_target(&tiles, sim, p, id, &events) {
    //             let str = 0.5 * str;
    //             if let Some(mut settlement) = tiles.settlement_mut(p) {
    //                 settlement.str = str;
    //             }

    //             commands.trigger(TileEvent<TileTroop> {
    //                 entity: tiles.entity(p),
    //                 state: Some(TileTroop {
    //                     id,
    //                     age,
    //                     dest,
    //                     str,
    //                 }),
    //             });
    //         }
    //     }
}

fn choose_target<'a>(
    wars: impl Iterator<Item = &'a ActiveWar>,
    nearby: impl Iterator<Item = (&'a TileCoords, &'a Settlement)>,
    src_id: AnimalId,
    targets: &HashMap<AnimalId, (f32, Coords)>,
    rng: &mut impl RandRng,
) -> Option<Coords> {
    for (coords, settlement) in nearby {
        if src_id != settlement.id {
            return Some(coords.coords());
        }
    }
    let enemies = get_enemies::<5>(wars, src_id);
    let enemy_id = enemies.choose(rng)?;
    targets.get(enemy_id).map(|(_, p)| *p)
}

fn update_target_settlements(sim: &mut Sim, params: &WarSimParams) {
    todo!("structure is now a Settlement component");
    //     sim.war.target_settlements.clear();

    //     for p in tiles.iter_idx() {
    //         let Some(settlement) = tiles.settlement(p) else {
    //             continue;
    //         };
    //         let Settlement { id, pop, .. } = *settlement;

    //         let mut energy_score = 0.0;
    //         for &d in [Coords(0, 0)].iter().chain(geom::CHEBYSHEV_DISTANCE_1_COORDS) {
    //             if let Some(p_adj) = sim.convert_p_cyclic(p + d) {
    //                 let tile = tiles.get(p_adj);
    //                 if tile.buried_carbon > params.sim.war.buried_carbon_energy_threshold {
    //                     energy_score += (0.25 * tile.buried_carbon
    //                         / params.sim.war.buried_carbon_energy_threshold)
    //                         .min(2.0);
    //                 }
    //                 if matches!(tile.structure, Some(Structure::GiftTower)) {
    //                     energy_score += 1000.0;
    //                 }
    //             }
    //         }
    //         let pop_score = pop / params.sim.war.settlement_max_pop[Age::EarlySpace];
    //         let score = energy_score + pop_score;

    //         sim.war.target_settlements
    //             .entry(id)
    //             .and_modify(|s| {
    //                 if score > s.0 {
    //                     s.0 = score;
    //                     s.1 = p;
    //                 }
    //             })
    //             .or_insert((score, p));
    //     }
}

pub fn start_civil_war(sim: &mut Sim, params: &WarSimParams, p: Coords, settlement: &Settlement) {
    todo!("structure is now a Settlement component");
    //     let i = empty_war_id(events);
    //     let planet_event = WarEvent {
    //         i,
    //         kind: WarKind::CivilWar,
    //         start_pos: Some(p),
    //         ceased: false,
    //     };
    //     events.start_event(PlanetEvent::War(planet_event), None);

    //     let region1 = if settlement.age >= Age::Iron {
    //         geom::CHEBYSHEV_DISTANCE_1_COORDS
    //     } else {
    //         &[]
    //     };
    //     let region2 = if settlement.age >= Age::Industrial && sim.rng.random_bool(0.5) {
    //         geom::CHEBYSHEV_DISTANCE_2_COORDS
    //     } else {
    //         &[]
    //     };

    //     for &d in [Coords::new(0, 0)]
    //         .iter()
    //         .chain(region1.iter())
    //         .chain(region2.iter())
    //     {
    //         let Some(p) = sim.convert_p_cyclic(p + d) else {
    //             continue;
    //         };
    //         let Some(Structure::Settlement(target_settlement)) = tiles.get(p).structure else {
    //             continue;
    //         };
    //         if target_settlement.id == settlement.id {
    //             commands.trigger(TileEvent<TileWar> {
    //                 entity: tiles.entity(p),
    //                 state: Some(TileWar {
    //                     i,
    //                     offence_str: settlement.str * params.event.civil_war_offence_factor,
    //                     offence: settlement.id,
    //                 }),
    //             });
    //         }
    //     }
}

pub(crate) fn advance_troops(
    mut sim: ResMut<Sim>,
    params: Res<WarSimParams>,
    troops: Query<&TileTroop>,
    wars: Query<&TileWar>,
    mut commands: Commands,
) {
    if troops.is_empty() && wars.is_empty() {
        return;
    }
    todo!("structure is now a Settlement component");
    //     let mut moved_troops = Vec::new();
    //     let mut source_entities = HashSet::default();

    //     for p_prev in tiles.iter_idx() {
    //         let entity = tiles.entity(p_prev);
    //         let Ok(TileTroop { id, str, dest, age }) = troops.get(entity) else {
    //             continue;
    //         };
    //         let (id, str, dest, age) = (*id, *str, *dest, *age);
    //         source_entities.insert(entity);
    //         commands.trigger(TileEvent<TileTroop> {
    //             entity,
    //             state: None,
    //         });

    //         let str = str * params.sim.war.moved_troop_str_remaing_rate;

    //         let d = direction(p_prev, dest, tiles.sides().0);
    //         if d.0 == 0 && d.1 == 0 {
    //             // Choose new target
    //             if let Some(dest) = choose_target(&tiles, &mut sim, p_prev, id, &events) {
    //                 moved_troops.push((p_prev, id, str, dest, age));
    //             }
    //         } else {
    //             let p = p_prev + d;
    //             moved_troops.push((p, id, str, dest, age));
    //         }
    //     }

    //     let mut local_troops: std::collections::HashMap<Entity, Option<TileTroop>> =
    //         std::collections::HashMap::new();
    //     let mut local_wars: std::collections::HashMap<Entity, TileWar> =
    //         std::collections::HashMap::new();

    //     for (p, troop_id, troop_str, troop_dest, troop_age) in moved_troops {
    //         if troop_str < TROOP_STR_THRESHOLD {
    //             continue;
    //         }
    //         let p = sim.convert_p_cyclic(p).unwrap();
    //         let entity = tiles.entity(p);
    //         if !local_troops.contains_key(&entity) {
    //             let existing = if source_entities.contains(&entity) {
    //                 None
    //             } else {
    //                 troops.get(entity).ok().map(|troop| *troop)
    //             };
    //             local_troops.insert(entity, existing);
    //         }
    //         local_troops.insert(
    //             entity,
    //             Some(TileTroop {
    //                 id: troop_id,
    //                 age: troop_age,
    //                 dest: troop_dest,
    //                 str: troop_str,
    //             }),
    //         );

    //         if let Some(Structure::Settlement(target_settlement)) = tiles.get(p).structure {
    //             let war_i = (troop_id != target_settlement.id)
    //                 .then(|| events.in_war(troop_id, target_settlement.id))
    //                 .flatten();

    //             if let Some(war_i) = war_i {
    //                 let existing = local_wars
    //                     .get(&entity)
    //                     .copied()
    //                     .or_else(|| wars.get(entity).ok().copied());
    //                 let war = if let Some(TileWar {
    //                     i,
    //                     offence,
    //                     offence_str,
    //                 }) = existing
    //                 {
    //                     let (offence, offence_str) = if offence == troop_id {
    //                         (troop_id, offence_str + troop_str)
    //                     } else if troop_str >= offence_str {
    //                         (troop_id, troop_str)
    //                     } else {
    //                         (offence, offence_str)
    //                     };
    //                     TileWar {
    //                         i,
    //                         offence,
    //                         offence_str,
    //                     }
    //                 } else {
    //                     TileWar {
    //                         i: war_i.i,
    //                         offence: troop_id,
    //                         offence_str: troop_str,
    //                     }
    //                 };
    //                 local_wars.insert(entity, war);
    //             } else {
    //                 let (id, age, dest, str) = if let Some(Some(TileTroop { id, age, str, dest })) =
    //                     local_troops.get(&entity).copied()
    //                 {
    //                     if id == troop_id {
    //                         if troop_str > str {
    //                             (troop_id, troop_age, troop_dest, troop_str + str)
    //                         } else {
    //                             (troop_id, age, dest, troop_str + str)
    //                         }
    //                     } else if events.in_war(troop_id, id).is_some() {
    //                         let mut troop_str = troop_str;
    //                         let mut str = str;
    //                         exec_combat_until_finish(&mut troop_str, &mut str);
    //                         if troop_str > TROOP_STR_THRESHOLD {
    //                             (troop_id, troop_age, troop_dest, troop_str)
    //                         } else if str > TROOP_STR_THRESHOLD {
    //                             (id, age, dest, str)
    //                         } else {
    //                             continue;
    //                         }
    //                     } else if troop_str > str {
    //                         (troop_id, troop_age, troop_dest, troop_str)
    //                     } else {
    //                         (id, age, dest, str)
    //                     }
    //                 } else {
    //                     (troop_id, troop_age, troop_dest, troop_str)
    //                 };
    //                 local_troops.insert(entity, Some(TileTroop { id, age, dest, str }));
    //             }
    //         }
    //     }

    //     for (entity, troop) in local_troops {
    //         if let Some(troop) = troop {
    //             commands.trigger(TileEvent<TileTroop> {
    //                 entity,
    //                 state: Some(troop),
    //             });
    //         }
    //     }
    //     for (entity, war) in local_wars {
    //         commands.trigger(TileEvent<TileWar> {
    //             entity,
    //             state: Some(war),
    //         });
    //     }
}

fn direction(p: Coords, dest: Coords, w: usize) -> Coords {
    let w = w as i32;
    let dest = [dest, dest + Coords::new(w, 0), dest + Coords::new(-w, 0)]
        .into_iter()
        .min_by_key(|dest| dest.cdistance(p))
        .unwrap();
    let d = dest - p;
    Coords::new(
        if d.0 > 0 {
            1
        } else if d.0 < 0 {
            -1
        } else {
            0
        },
        if d.1 > 0 {
            1
        } else if d.1 < 0 {
            -1
        } else {
            0
        },
    )
}

fn base_settlement_strength(settlement: &Settlement, energy_eff: f32) -> f32 {
    f32::from(settlement.pop) * energy_eff * 0.01
}

/// Execution combat and returns damage and finished or not
pub fn exec_combat(defence_str: &mut f32, offence_str: &mut f32) -> (f32, bool) {
    let d_defence = *offence_str * BASE_COMBAT_SPEED;
    let d_offence = *defence_str * BASE_COMBAT_SPEED;
    *defence_str -= d_defence;
    *offence_str -= d_offence;
    (d_defence, d_defence <= 0.0 || d_offence <= 0.0)
}

/// Execution combat until finish
pub fn exec_combat_until_finish(defence_str: &mut f32, offence_str: &mut f32) {
    if *defence_str >= *offence_str {
        *defence_str = (defence_str.powi(2) - offence_str.powi(2)).sqrt();
        *offence_str = 0.0;
    } else {
        *defence_str = 0.0;
        *offence_str = (offence_str.powi(2) - defence_str.powi(2)).sqrt();
    }
}

fn get_enemies<'a, const N: usize>(
    wars: impl Iterator<Item = &'a ActiveWar>,
    id: AnimalId,
) -> smallvec::SmallVec<AnimalId, N> {
    wars.filter(|war| !war.event.ceased)
        .filter_map(|war| match war.event.kind {
            WarKind::InterSpecies(a, b) if a == id => Some(b),
            WarKind::InterSpecies(a, b) if b == id => Some(a),
            _ => None,
        })
        .collect()
}

use serde::{Deserialize, Serialize};

use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct WarSimParams {
    /// Supply ratio of settlement strength
    pub settlement_str_supply_ratio: f32,
    /// Troop strength remaining rate after moving
    pub moved_troop_str_remaing_rate: f32,
    /// Troop strength remaining rate after garrison
    pub garrison_troop_str_remaing_rate: f32,
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<WarSimParams>(app, "params/default.war.ron");
}
