use super::*;
use crate::sim::civilization::civ::Age;
use crate::sim::ecology::animal::AnimalId;
use geom::Coords;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DecadenceEvent {
    pub id: AnimalId,
    pub start_pos: Coords,
    pub remaining_cycles: i32,
    pub age: Age,
}

// pub fn cause_decadence_random(
//     mut planet: ResMut<Planet>,
//     mut sim: ResMut<Sim>,
//     params: Res<Params>,
//     civs: Res<Civs>,
//     tiles: Tiles,
//     mut commands: Commands,
// ) {
//     for p in tiles.iter_idx() {
//         let Some(settlement) = tiles.settlement(p) else {
//             continue;
//         };

//         let civ_age = civs
//             .iter()
//             .find(|c| c.id == settlement.id)
//             .unwrap()
//             .most_advanced_age;

//         if civ_age < Age::Iron {
//             continue;
//         }

//         if settlement.age == civ_age
//             && matches!(
//                 settlement.state,
//                 SettlementState::Growing | SettlementState::Stable
//             )
//             && settlement.since_state_changed > params.sim.settlement_state_changeable_cycles
//             && settlement.pop
//                 > params.sim.settlement_max_pop[civ_age] * params.event.decadence_pop_threshold
//             && decadence_roll(sim, params)
//         {
//             cause_decadence(
//                 planet,
//                 &tiles,
//                 sim,
//                 params,
//                 p,
//                 &mut events,
//                 &civs,
//                 &mut commands,
//             );
//         }
//     }
// }

// fn decadence_roll(sim: &mut Sim, params: &Params) -> bool {
//     sim.rng.sample(params.event.decadence_prob)
// }

// pub fn cause_decadence(
//     planet: &mut Planet,
//     tiles: &Tiles,
//     sim: &mut Sim,
//     params: &Params,
//     p: Coords,
//     events: &mut Events,
//     civs: &Civs,
//     commands: &mut Commands,
// ) {
//     // let Some(Structure::Settlement(settlement)) = tiles.get(p).structure else {
//     //     return;
//     // };

//     // commands.trigger(TileDecadenceEvent {
//     //     entity: tiles.entity(p),
//     // });
//     // let remaining_cycles = sim.rng.sample(params.event.decadence_cycles);
//     // let duration = remaining_cycles + sim.rng.sample(params.event.decadence_interval_cycles);

//     // events.start_event(
//     //     PlanetEvent::Decadence(DecadenceEvent {
//     //         start_pos: p,
//     //         id: settlement.id,
//     //         age: settlement.age,
//     //         remaining_cycles: remaining_cycles as i32,
//     //     }),
//     //     duration as u64,
//     // );
//     // planet.reports.append(
//     //     planet.cycles,
//     //     ReportContent::EventCivDecadence {
//     //         pos: p,
//     //         id: settlement.id,
//     //         name: civs.name(settlement.id),
//     //     },
//     // );
// }
// /// TODO: Clean up the bizarre indexing going on, integrate with [TileEventState] API

// pub fn sim_decadence(
//     mut sim: ResMut<Sim>,
//     params: Res<Params>,
//     mut tiles: Tiles,
//     decadences: Query<&Decadence>,
//     settlement_events: Query<
//         Entity,
//         Or<(
//             With<TileWar>,
//             With<Decadence>,
//             With<TilePlague>,
//             With<TileExodus>,
//         )>,
//     >,
//     mut commands: Commands,
// ) {
//     // for (tile, animals, settlement, children) in tiles.iter_data() {

//     //         let Some(Structure::Settlement(settlement)) = settlement else {
//     //             commands.trigger(TileDecadenceEvent { entity });
//     //             continue;
//     //         };
//     //         let Some(&DecadenceEvent {
//     //             remaining_cycles,
//     //             age,
//     //             ..
//     //         }) = events.get(&settlement.id)
//     //         else {
//     //             commands.trigger(TileDecadenceEvent { entity });
//     //             continue;
//     //         };

//     //         if remaining_cycles <= 0 {
//     //             commands.trigger(TileDecadenceEvent { entity });
//     //             continue;
//     //         }

//     //         if settlement.age < age {
//     //             commands.trigger(TileDecadenceEvent { entity });
//     //             settlement.change_state_after_bad_event(sim, params);
//     //             continue;
//     //         }

//     //         if matches!(
//     //             settlement.state,
//     //             SettlementState::Growing | SettlementState::Stable
//     //         ) {
//     //             settlement.state = SettlementState::Declining;
//     //         }

//     //         (settlement.id, settlement.age)
//     //     };

//     //     if sim.rng.sample(params.event.decadence_infectivity) {
//     //         let mut target_tiles: ArrayVec<Coords, 8> = ArrayVec::new();
//     //         for d in geom::CHEBYSHEV_DISTANCE_1_COORDS {
//     //             if let Some(p_adj) = sim.convert_p_cyclic(/*p*/ + *d) {
//     //                 let adj_entity = tiles.entity(p_adj);
//     //                 if let Some(Structure::Settlement(settlement)) = tiles.get(p_adj).structure
//     //                     && settlement.id == id
//     //                     && settlement.age == age
//     //                     && !settlement_events.contains(adj_entity)
//     //                 {
//     //                     target_tiles.push(p_adj);
//     //                 }
//     //             }
//     //         }
//     //         if let Some(p_target) = target_tiles.choose(&mut sim.rng) {
//     //             commands.trigger(TileDecadenceEvent {
//     //                 entity: tiles.entity(*p_target),
//     //             });
//     //         }
//     //     }
//     // }
// }
