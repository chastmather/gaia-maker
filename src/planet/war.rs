use bevy::prelude::{Commands, Query, Res, ResMut};
use fnv::FnvHashSet;
use rand::seq::IndexedRandom;

use super::*;

use itertools::*;

const SETTLEMENT_STR_SUPPLY_INTERVAL_CYCLES: u64 = 3;
const TROOP_STR_THRESHOLD: f32 = 0.01;

pub fn cause_war_random(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    civs: Res<Civs>,
    mut events: ResMut<Events>,
    tiles: Tiles,
    mut commands: Commands,
) {
    let planet = &mut *planet;
    let sim = &mut *sim;
    let params = &*params;
    let events = &mut *events;
    for p in tiles.iter_idx() {
        let Some(Structure::Settlement(settlement)) = tiles.get(p).structure else {
            continue;
        };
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

        let prob = params.event.base_civil_war_prob.get() * a;
        if sim.rng.random_bool(prob as f64) {
            start_civil_war(&tiles, sim, params, p, settlement, events, &mut commands);
        }
    }

    for [a, b] in civs.iter().array_combinations() {
        let age = a.current_age().max(b.current_age());

        let a0 = a.civ_control.aggressiveness as f64 / 100.0;
        let a1 = b.civ_control.aggressiveness as f64 / 100.0;
        let sq = (a0 * a0 + a1 * a1).sqrt();

        if !sim
            .rng
            .random_bool(params.event.inter_species_war_prob[age].get() * sq)
        {
            continue;
        }
        if events.iter().any(|e| {
            if let PlanetEvent::War(WarEvent { kind, .. }) = &e.event {
                *kind == WarKind::InterSpecies(a.id, b.id)
                    || *kind == WarKind::InterSpecies(b.id, a.id)
            } else {
                false
            }
        }) {
            continue;
        }

        // Start inter spieces war
        let duration = sim.rng.sample(params.event.inter_species_war_interval_cycles)
            + params.event.inter_species_war_duration_cycles.end();
        let planet_event = WarEvent {
            i: empty_war_id(events),
            kind: WarKind::InterSpecies(a.id, b.id),
            start_pos: None,
            ceased: false,
        };
        events.start_event(PlanetEvent::War(planet_event), duration);
        sim.new_achievements.insert(Achievement::InterSpeciesWar);
        planet.reports.append(
            planet.cycles,
            ReportContent::EventInterSpeciesWar {
                id_a: a.id,
                id_b: b.id,
                name_a: civs.name(a.id),
                name_b: civs.name(b.id),
            },
        );
    }

    if !events.iter().any(|e| {
        if let PlanetEvent::War(WarEvent { kind, .. }) = e.event {
            kind == WarKind::NuclearWar
        } else {
            false
        }
    }) {
        for civ in civs.iter() {
            let aggressiveness = civ.civ_control.aggressiveness as f64 / 100.0;
            let a = if aggressiveness > 1.0 {
                aggressiveness * aggressiveness
            } else {
                aggressiveness
            };
            let prob = params.event.nuclear_war_prob[civ.most_advanced_age].get() * a;

            if sim.rng.random_bool(prob) {
                // Start nuclear war
                let planet_event = WarEvent {
                    i: empty_war_id(events),
                    kind: WarKind::NuclearWar,
                    start_pos: None,
                    ceased: false,
                };
                events.start_event(
                    PlanetEvent::War(planet_event),
                    params.event.nuclear_war_interval_cycles,
                );
                planet
                    .reports
                    .append(planet.cycles, ReportContent::EventNuclearWar {});
                break;
            }
        }
    }
}

pub fn sim_war(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    civs: Res<Civs>,
    mut events: ResMut<Events>,
    tiles: Tiles,
    mut commands: Commands,
) {
    let planet = &mut *planet;
    let sim = &mut *sim;
    let params = &*params;
    if let Some((e, progress)) = events.iter_mut().find_map(|e| {
        if let PlanetEvent::War(event) = &mut e.event {
            if event.kind == WarKind::NuclearWar && !event.ceased {
                Some((event, e.progress))
            } else {
                None
            }
        } else {
            None
        }
    }) {
        if progress > params.event.nuclear_war_duration_cycles {
            e.ceased = true;
        }

        for p in tiles.iter_idx() {
            let Some(Structure::Settlement(settlement)) = tiles.get(p).structure else {
                continue;
            };

            if settlement.age >= Age::Industrial
                && sim.rng.sample(params.event.nuclear_war_bomb_prob)
            {
                commands.trigger(TileEvent {
                    entity: tiles.entity(p),
                    event: EventsEnum::NuclearExplosion {
                        remaining_cycles: params.event.nuclear_explosion_cycles,
                    },
                });
            }
        }
    }

    for (e, progress, id_a, id_b) in events.iter_mut().filter_map(|e| {
        if let PlanetEvent::War(event) = &mut e.event
            && let WarKind::InterSpecies(id_a, id_b) = event.kind
        {
            (!event.ceased).then_some((event, e.progress, id_a, id_b))
        } else {
            None
        }
    }) {
        let progress = progress;
        let extinct = !civs.iter().any(|c| c.id == id_a) || !civs.iter().any(|c| c.id == id_b);
        if progress > *params.event.inter_species_war_duration_cycles.start() || extinct {
            let prob = if progress > *params.event.inter_species_war_duration_cycles.end() {
                1.0
            } else {
                1.0 / (params.event.inter_species_war_duration_cycles.end()
                    - params.event.inter_species_war_duration_cycles.start())
                    as f64
            };
            if extinct || sim.rng.random_bool(prob) {
                e.ceased = true;
                if !extinct {
                    planet.reports.append(
                        planet.cycles,
                        ReportContent::EventInterSpeciesWarCeased {
                            id_a,
                            id_b,
                            name_a: super::civ::civ_name(&civs, id_a),
                            name_b: super::civ::civ_name(&civs, id_b),
                        },
                    );
                }
            }
        }
    }
}

pub fn sim_settlement_str(
    planet: Res<Planet>,
    cache: Res<CycleCache>,
    params: Res<Params>,
    mut tiles: Tiles,
) {
    let cache = &*cache;
    let params = &*params;
    if planet.cycles % SETTLEMENT_STR_SUPPLY_INTERVAL_CYCLES != 0 {
        return;
    }

    for p in tiles.iter_idx() {
        let Some(Structure::Settlement(settlement)) = &mut tiles.get_mut(p).structure else {
            continue;
        };
        let max = base_settlement_strength(settlement, p, cache);
        if settlement.str < max {
            settlement.str += max * params.sim.settlement_str_supply_ratio;
        } else {
            settlement.str *= params.sim.garrison_troop_str_remaing_rate;
        }
    }
}

pub fn spawn_troops(
    planet: Res<Planet>,
    mut sim: ResMut<Sim>,
    cache: Res<CycleCache>,
    params: Res<Params>,
    events: Res<Events>,
    mut tiles: Tiles,
    mut commands: Commands,
) {
    let sim = &mut *sim;
    let cache = &*cache;
    let params = &*params;
    if planet.cycles % SETTLEMENT_STR_SUPPLY_INTERVAL_CYCLES != 1 {
        return;
    }
    update_target_settlements(&tiles, sim, params);

    for p in tiles.iter_idx() {
        let Some(Structure::Settlement(mut settlement)) = tiles.get(p).structure else {
            continue;
        };

        if !sim.rng.sample(params.event.spawn_troop_prob)
            || settlement.str < 0.5 * base_settlement_strength(&settlement, p, cache)
        {
            continue;
        }

        if let Some(dest) = choose_target(&tiles, sim, p, settlement.id, &events) {
            let str = 0.5 * settlement.str;
            settlement.str = str;
            tiles.get_mut(p).structure = Some(Structure::Settlement(settlement));

            commands.trigger(TileEvent {
                entity: tiles.entity(p),
                event: EventsEnum::Troop {
                    id: settlement.id,
                    age: settlement.age,
                    dest,
                    str,
                },
            });
        }
    }
}

fn choose_target(
    tiles: &Tiles,
    sim: &mut Sim,
    p: Coords,
    src_id: AnimalId,
    events: &Events,
) -> Option<Coords> {
    let adj_iter = geom::CHEBYSHEV_DISTANCE_1_COORDS
        .iter()
        .chain(geom::CHEBYSHEV_DISTANCE_2_COORDS)
        .filter_map(|d| sim.convert_p_cyclic(p + *d));
    for p_adj in adj_iter {
        if let Some(Structure::Settlement(Settlement { id, .. })) = tiles.get(p_adj).structure
            && src_id != id
            && events.in_war(src_id, id).is_some()
        {
            return Some(p_adj);
        }
    }

    if let Some(enemy_id) = get_enemies(events, src_id).choose(&mut sim.rng) {
        sim.war_target_settlements.get(enemy_id).map(|(_, p)| *p)
    } else {
        None
    }
}

fn update_target_settlements(tiles: &Tiles, sim: &mut Sim, params: &Params) {
    sim.war_target_settlements.clear();

    for p in tiles.iter_idx() {
        let Some(Structure::Settlement(settlement)) = tiles.get(p).structure else {
            continue;
        };
        let Settlement { id, pop, .. } = settlement;

        let mut energy_score = 0.0;
        for &d in [Coords(0, 0)].iter().chain(geom::CHEBYSHEV_DISTANCE_1_COORDS) {
            if let Some(p_adj) = sim.convert_p_cyclic(p + d) {
                let tile = tiles.get(p_adj);
                if tile.buried_carbon > params.sim.buried_carbon_energy_threshold {
                    energy_score += (0.25 * tile.buried_carbon
                        / params.sim.buried_carbon_energy_threshold)
                        .min(2.0);
                }
                if matches!(tile.structure, Some(Structure::GiftTower)) {
                    energy_score += 1000.0;
                }
            }
        }
        let pop_score = pop / params.sim.settlement_max_pop[Age::EarlySpace];
        let score = energy_score + pop_score;

        sim.war_target_settlements
            .entry(id)
            .and_modify(|s| {
                if score > s.0 {
                    s.0 = score;
                    s.1 = p;
                }
            })
            .or_insert((score, p));
    }
}

pub fn start_civil_war(
    tiles: &Tiles,
    sim: &mut Sim,
    params: &Params,
    p: Coords,
    settlement: Settlement,
    events: &mut Events,
    commands: &mut Commands,
) {
    let i = empty_war_id(events);
    let planet_event = WarEvent {
        i,
        kind: WarKind::CivilWar,
        start_pos: Some(p),
        ceased: false,
    };
    events.start_event(PlanetEvent::War(planet_event), None);

    let region1 = if settlement.age >= Age::Iron {
        geom::CHEBYSHEV_DISTANCE_1_COORDS
    } else {
        &[]
    };
    let region2 = if settlement.age >= Age::Industrial && sim.rng.random_bool(0.5) {
        geom::CHEBYSHEV_DISTANCE_2_COORDS
    } else {
        &[]
    };

    for &d in [Coords::new(0, 0)]
        .iter()
        .chain(region1.iter())
        .chain(region2.iter())
    {
        let Some(p) = sim.convert_p_cyclic(p + d) else {
            continue;
        };
        let Some(Structure::Settlement(target_settlement)) = tiles.get(p).structure else {
            continue;
        };
        if target_settlement.id == settlement.id {
            commands.trigger(TileEvent {
                entity: tiles.entity(p),
                event: EventsEnum::War {
                    i,
                    offence_str: settlement.str * params.event.civil_war_offence_factor,
                    offence: settlement.id,
                },
            });
        }
    }
}

pub(super) fn advance_troops(
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    events: Res<Events>,
    tiles: Tiles,
    troops: Query<&TileTroop>,
    wars: Query<&TileWar>,
    mut commands: Commands,
) {
    let mut moved_troops = Vec::new();
    let mut source_entities = FnvHashSet::default();

    for p_prev in tiles.iter_idx() {
        let entity = tiles.entity(p_prev);
        let Ok(TileTroop { id, str, dest, age }) = troops.get(entity) else {
            continue;
        };
        let (id, str, dest, age) = (*id, *str, *dest, *age);
        source_entities.insert(entity);
        commands.entity(entity).remove::<TileTroop>();

        let str = str * params.sim.moved_troop_str_remaing_rate;

        let d = direction(p_prev, dest, tiles.sides().0);
        if d.0 == 0 && d.1 == 0 {
            // Choose new target
            if let Some(dest) = choose_target(&tiles, &mut sim, p_prev, id, &events) {
                moved_troops.push((p_prev, id, str, dest, age));
            }
        } else {
            let p = p_prev + d;
            moved_troops.push((p, id, str, dest, age));
        }
    }

    let mut local_troops: std::collections::HashMap<Entity, Option<TileTroop>> =
        std::collections::HashMap::new();
    let mut local_wars: std::collections::HashMap<Entity, TileWar> =
        std::collections::HashMap::new();

    for (p, troop_id, troop_str, troop_dest, troop_age) in moved_troops {
        if troop_str < TROOP_STR_THRESHOLD {
            continue;
        }
        let p = sim.convert_p_cyclic(p).unwrap();
        let entity = tiles.entity(p);
        if !local_troops.contains_key(&entity) {
            let existing = if source_entities.contains(&entity) {
                None
            } else {
                troops.get(entity).ok().map(|troop| *troop)
            };
            local_troops.insert(entity, existing);
        }
        local_troops.insert(
            entity,
            Some(TileTroop {
                id: troop_id,
                age: troop_age,
                dest: troop_dest,
                str: troop_str,
            }),
        );

        if let Some(Structure::Settlement(target_settlement)) = tiles.get(p).structure {
            let war_i = (troop_id != target_settlement.id)
                .then(|| events.in_war(troop_id, target_settlement.id))
                .flatten();

            if let Some(war_i) = war_i {
                let existing = local_wars
                    .get(&entity)
                    .copied()
                    .or_else(|| wars.get(entity).ok().copied());
                let war = if let Some(TileWar {
                    i,
                    offence,
                    offence_str,
                }) = existing
                {
                    let (offence, offence_str) = if offence == troop_id {
                        (troop_id, offence_str + troop_str)
                    } else if troop_str >= offence_str {
                        (troop_id, troop_str)
                    } else {
                        (offence, offence_str)
                    };
                    TileWar {
                        i,
                        offence,
                        offence_str,
                    }
                } else {
                    TileWar {
                        i: war_i.i,
                        offence: troop_id,
                        offence_str: troop_str,
                    }
                };
                local_wars.insert(entity, war);
            } else {
                let (id, age, dest, str) = if let Some(Some(TileTroop { id, age, str, dest })) =
                    local_troops.get(&entity).copied()
                {
                    if id == troop_id {
                        if troop_str > str {
                            (troop_id, troop_age, troop_dest, troop_str + str)
                        } else {
                            (troop_id, age, dest, troop_str + str)
                        }
                    } else if events.in_war(troop_id, id).is_some() {
                        let mut troop_str = troop_str;
                        let mut str = str;
                        exec_combat_until_finish(&mut troop_str, &mut str);
                        if troop_str > TROOP_STR_THRESHOLD {
                            (troop_id, troop_age, troop_dest, troop_str)
                        } else if str > TROOP_STR_THRESHOLD {
                            (id, age, dest, str)
                        } else {
                            continue;
                        }
                    } else if troop_str > str {
                        (troop_id, troop_age, troop_dest, troop_str)
                    } else {
                        (id, age, dest, str)
                    }
                } else {
                    (troop_id, troop_age, troop_dest, troop_str)
                };
                local_troops.insert(entity, Some(TileTroop { id, age, dest, str }));
            }
        }
    }

    for (entity, troop) in local_troops {
        if let Some(troop) = troop {
            commands.trigger(TileEvent {
                entity,
                event: EventsEnum::Troop {
                    id: troop.id,
                    age: troop.age,
                    dest: troop.dest,
                    str: troop.str,
                },
            });
        }
    }
    for (entity, war) in local_wars {
        commands.trigger(TileEvent {
            entity,
            event: EventsEnum::War {
                i: war.i,
                offence_str: war.offence_str,
                offence: war.offence,
            },
        });
    }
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

fn base_settlement_strength(settlement: &Settlement, p: Coords, cache: &CycleCache) -> f32 {
    f32::from(settlement.pop) * cache.energy_eff[p] * 0.01
}

/// Execution combat and returns damage and finished or not
pub fn exec_combat(defence_str: &mut f32, offence_str: &mut f32, params: &Params) -> (f32, bool) {
    let d_defence = *offence_str * params.event.base_combat_speed;
    let d_offence = *defence_str * params.event.base_combat_speed;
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

fn get_enemies(events: &Events, id: AnimalId) -> smallvec::SmallVec<[AnimalId; 2]> {
    let mut enemies = smallvec::SmallVec::new();
    for e in events.iter() {
        if let PlanetEvent::War(event) = &e.event
            && !event.ceased
        {
            match event.kind {
                WarKind::InterSpecies(aid, enemy_id) if aid == id => {
                    enemies.push(enemy_id);
                }
                WarKind::InterSpecies(enemy_id, aid) if aid == id => {
                    enemies.push(enemy_id);
                }
                _ => (),
            }
        }
    }
    enemies
}

fn empty_war_id(events: &Events) -> usize {
    'i_loop: for a in 0.. {
        for e in events.iter() {
            if let PlanetEvent::War(WarEvent { i, .. }) = &e.event
                && *i == a
            {
                continue 'i_loop;
            }
        }
        return a;
    }
    unreachable!()
}
