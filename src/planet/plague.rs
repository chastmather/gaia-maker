use arrayvec::ArrayVec;
use geom::Coords;
use rand::{RngExt, seq::IndexedRandom};

use super::*;
use bevy::prelude::{Commands, Query, Res, ResMut};

pub fn cause_plague(
    tiles: &Tiles,
    params: &Params,
    p: Coords,
    events: &mut Events,
    commands: &mut Commands,
) {
    let plague = events
        .iter()
        .find_map(|e| match e.event {
            PlanetEvent::Plague(plague) => Some(plague),
            _ => None,
        })
        .unwrap_or_else(|| {
            let plague = PlagueEvent { i: 0, start_pos: p };
            events.start_event(PlanetEvent::Plague(plague), None);
            plague
        });
    let plague_params = &params.event.plague_list[plague.i];
    if let Some(Structure::Settlement(settlement)) = tiles.get(p).structure {
        commands.trigger(TileEvent {
            entity: tiles.entity(p),
            event: EventsEnum::Plague {
                i: plague.i,
                cured: false,
                target_pop: f32::from(settlement.pop) * (1.0 - plague_params.lethality),
            },
        });
    }
}

/// Advance the active plague and retire it once no settlements are infected.
pub fn sim_plague(
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    mut events: ResMut<Events>,
    mut tiles: Tiles,
    mut plague: Query<&mut TilePlague>,
    mut commands: Commands,
) {
    let sim = &mut *sim;
    let params = &*params;
    let Some((plague_event, elapsed_cycles)) = events.iter().find_map(|e| match e.event {
        PlanetEvent::Plague(plague) => Some((plague, e.progress)),
        _ => None,
    }) else {
        return;
    };
    let plague_params = &params.event.plague_list[plague_event.i];
    let infection_enabled_by_cycles = elapsed_cycles <= plague_params.infection_limit_cycles;
    let mut count_infected = 0;

    let mut pop_max_uninfected_settlement = Population::default();
    let mut p_pop_max_uninfected_settlement = None;

    for p in tiles.iter_idx() {
        let entity = tiles.entity(p);
        let Some(Structure::Settlement(mut settlement)) = tiles.get(p).structure else {
            if plague.get(entity).is_ok() {
                commands.entity(entity).remove::<TilePlague>();
            }
            continue;
        };
        let Some((i, cured, target_pop)) = plague
            .get(entity)
            .ok()
            .map(|plague| (plague.i, plague.cured, plague.target_pop))
        else {
            if settlement.age >= Age::Industrial && settlement.pop > pop_max_uninfected_settlement {
                pop_max_uninfected_settlement = settlement.pop;
                p_pop_max_uninfected_settlement = Some(p);
            }
            continue;
        };

        if !cured {
            count_infected += 1;
            settlement.pop -= (settlement.pop - Population::from(target_pop / 2.0))
                * params.event.plague_base_lethality_speed;

            if settlement.pop < Population::from(target_pop) {
                if let Ok(mut event) = plague.get_mut(entity) {
                    event.cured = true;
                }
                settlement.change_state_after_bad_event(sim, params);
                tiles.get_mut(p).structure = Some(Structure::Settlement(settlement));
                continue;
            }
            tiles.get_mut(p).structure = Some(Structure::Settlement(settlement));

            // Spread plague
            if infection_enabled_by_cycles
                && sim.rng.random_bool(
                    (params.event.plague_spread_base_prob.get() * plague_params.infectivity)
                        .min(1.0)
                        .into(),
                )
            {
                let mut target_tiles: ArrayVec<(Coords, f32), 8> = ArrayVec::new();
                for d in geom::CHEBYSHEV_DISTANCE_1_COORDS {
                    if let Some(p_adj) = sim.convert_p_cyclic(p + *d)
                        && let Some(Structure::Settlement(target_settlement)) =
                            tiles.get(p_adj).structure
                    {
                        target_tiles.push((p_adj, target_settlement.pop.into()));
                    }
                }
                if let Some((p_target, pop)) = target_tiles.choose(&mut sim.rng) {
                    let target_entity = tiles.entity(*p_target);
                    if plague.get(target_entity).is_err() {
                        commands.trigger(TileEvent {
                            entity: target_entity,
                            event: EventsEnum::Plague {
                                i,
                                cured: false,
                                target_pop: pop * (1.0 - plague_params.lethality),
                            },
                        });
                    }
                }
            }
        }
    }

    if count_infected == 0 {
        // Clear remaining plague tile events
        for p in tiles.iter_idx() {
            commands.entity(tiles.entity(p)).remove::<TilePlague>();
        }
        events.retain(|e| e.event.kind() != PlanetEventKind::Plague);
    } else {
        // Spread to distant settlement
        if infection_enabled_by_cycles
            && let Some(p) = p_pop_max_uninfected_settlement
            && sim.rng.random_bool(
                (params.event.plague_spread_base_prob.get() * plague_params.distant_infectivity)
                    .min(1.0)
                    .into(),
            )
        {
            commands.trigger(TileEvent {
                entity: tiles.entity(p),
                event: EventsEnum::Plague {
                    i: plague_event.i,
                    cured: false,
                    target_pop: f32::from(pop_max_uninfected_settlement)
                        * (1.0 - plague_params.lethality),
                },
            });
        }
    }
}
