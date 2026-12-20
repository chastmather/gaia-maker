use super::*;
use arrayvec::ArrayVec;
use bevy::prelude::{Commands, Res, ResMut};
use geom::Coords;
use rand::seq::IndexedRandom;
use std::collections::HashMap;

use super::{Planet, ReportContent, Sim, defs::*};

pub fn cause_decadence_random(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    mut events: ResMut<Events>,
    civs: Res<Civs>,
    tiles: Tiles,
    mut commands: Commands,
) {
    let planet = &mut *planet;
    let sim = &mut *sim;
    let params = &*params;
    for p in tiles.iter_idx() {
        let Some(Structure::Settlement(settlement)) = &tiles.get(p).structure else {
            continue;
        };
        if events
            .iter()
            .any(|e| matches!(e.event, PlanetEvent::Decadence(d) if d.id == settlement.id))
        {
            continue;
        }
        let civ_age = civs
            .iter()
            .find(|c| c.id == settlement.id)
            .unwrap()
            .most_advanced_age;

        if civ_age < Age::Iron {
            continue;
        }

        if settlement.age == civ_age
            && matches!(
                settlement.state,
                SettlementState::Growing | SettlementState::Stable
            )
            && settlement.since_state_changed > params.sim.settlement_state_changeable_cycles
            && settlement.pop
                > params.sim.settlement_max_pop[civ_age] * params.event.decadence_pop_threshold
            && decadence_roll(sim, params)
        {
            cause_decadence(
                planet,
                &tiles,
                sim,
                params,
                p,
                &mut events,
                &civs,
                &mut commands,
            );
        }
    }
}

fn decadence_roll(sim: &mut Sim, params: &Params) -> bool {
    sim.rng.sample(params.event.decadence_prob)
}

pub fn cause_decadence(
    planet: &mut Planet,
    tiles: &Tiles,
    sim: &mut Sim,
    params: &Params,
    p: Coords,
    events: &mut Events,
    civs: &Civs,
    commands: &mut Commands,
) {
    let Some(Structure::Settlement(settlement)) = tiles.get(p).structure else {
        return;
    };

    commands.trigger(TileEvent {
        entity: tiles.entity(p),
        event: EventsEnum::Decadence { cured: false },
    });
    let remaining_cycles = sim.rng.sample(params.event.decadence_cycles);
    let duration = remaining_cycles + sim.rng.sample(params.event.decadence_interval_cycles);

    events.start_event(
        PlanetEvent::Decadence(DecadenceEvent {
            start_pos: p,
            id: settlement.id,
            age: settlement.age,
            remaining_cycles: remaining_cycles as i32,
        }),
        duration as u64,
    );
    planet.reports.append(
        planet.cycles,
        ReportContent::EventCivDecadence {
            pos: p,
            id: settlement.id,
            name: civs.name(settlement.id),
        },
    );
}

pub fn sim_decadence(
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    mut events: ResMut<Events>,
    mut tiles: Tiles,
    tile_events: TileEventsView,
    mut commands: Commands,
) {
    let sim = &mut *sim;
    let params = &*params;
    let events: HashMap<_, _> = events
        .iter_mut()
        .filter_map(|e| match &mut e.event {
            PlanetEvent::Decadence(decadence) => {
                decadence.remaining_cycles -= 1;
                Some((decadence.id, *decadence))
            }
            _ => None,
        })
        .collect();

    for p in tiles.iter_idx() {
        let entity = tiles.entity(p);
        let Some(cured) = tile_events.decadence.get(entity).ok().map(|d| d.cured) else {
            continue;
        };
        if cured {
            continue;
        }
        let (id, age) = {
            let Some(Structure::Settlement(settlement)) = &mut tiles.get_mut(p).structure else {
                continue;
            };
            let Some(&DecadenceEvent {
                remaining_cycles,
                age,
                ..
            }) = events.get(&settlement.id)
            else {
                commands.entity(entity).remove::<TileDecadence>();
                continue;
            };

            if remaining_cycles <= 0 {
                commands.entity(entity).remove::<TileDecadence>();
                continue;
            }

            if settlement.age < age {
                commands.trigger(TileEvent {
                    entity,
                    event: EventsEnum::Decadence { cured: true },
                });
                settlement.change_state_after_bad_event(sim, params);
                continue;
            }

            if matches!(
                settlement.state,
                SettlementState::Growing | SettlementState::Stable
            ) {
                settlement.state = SettlementState::Declining;
            }

            (settlement.id, settlement.age)
        };

        if sim.rng.sample(params.event.decadence_infectivity) {
            let mut target_tiles: ArrayVec<Coords, 8> = ArrayVec::new();
            for d in geom::CHEBYSHEV_DISTANCE_1_COORDS {
                if let Some(p_adj) = sim.convert_p_cyclic(p + *d) {
                    let adj_entity = tiles.entity(p_adj);
                    if let Some(Structure::Settlement(settlement)) = tiles.get(p_adj).structure
                        && settlement.id == id
                        && settlement.age == age
                        && !tile_events.has_settlement_event(adj_entity)
                    {
                        target_tiles.push(p_adj);
                    }
                }
            }
            if let Some(p_target) = target_tiles.choose(&mut sim.rng) {
                commands.trigger(TileEvent {
                    entity: tiles.entity(*p_target),
                    event: EventsEnum::Decadence { cured: false },
                });
            }
        }
    }
}
