// pub fn cause_plague(
//     tiles: &Tiles,
//     params: &Params,
//     p: Coords,
//     events: &mut Events,
//     commands: &mut Commands,
// ) {
//     if !events.iter().any(|e| matches!(e.event, PlanetEvent::Plague(_))) {
//         events.start_event(
//             PlanetEvent::Plague(PlagueEvent {
//                 idx: 0,
//                 start_pos: p,
//             }),
//             None,
//         );
//     }
//     if tiles.settlement(p).is_some() {
//         commands.trigger(TilePlagueEvent {
//             entity: tiles.entity(p),
//         });
//     }
// }

// /// Advance the active plague and retire it once no settlements are infected.
// pub fn sim_plague(
//     mut sim: ResMut<Sim>,
//     params: Res<Params>,
//     mut events: ResMut<Events>,
//     mut tiles: Tiles,
//     plague: Query<&TilePlague>,
//     mut commands: Commands,
// ) {
//     let sim = &mut *sim;
//     let params = &*params;
//     let Some((plague_event, elapsed_cycles)) = events.iter().find_map(|e| match e.event {
//         PlanetEvent::Plague(plague) => Some((plague, e.progress)),
//         _ => None,
//     }) else {
//         return;
//     };
//     let plague_params = &params.event.plague_list[plague_event.idx];
//     let infection_enabled_by_cycles = elapsed_cycles <= plague_params.infection_limit_cycles;
//     let mut count_infected = 0;

//     let mut pop_max_uninfected_settlement = Population::default();
//     let mut p_pop_max_uninfected_settlement = None;

//     for p in tiles.iter_idx() {
//         let entity = tiles.entity(p);
//         let Some(settlement_snapshot) = tiles.settlement(p).copied() else {
//             if plague.get(entity).is_ok() {
//                 commands.trigger(TilePlagueEvent { entity });
//             }
//             continue;
//         };
//         let Some((cured, target_pop)) = plague
//             .get(entity)
//             .ok()
//             .map(|plague| (plague.cured, plague.target_pop))
//         else {
//             if settlement_snapshot.age >= Age::Industrial
//                 && settlement_snapshot.pop > pop_max_uninfected_settlement
//             {
//                 pop_max_uninfected_settlement = settlement_snapshot.pop;
//                 p_pop_max_uninfected_settlement = Some(p);
//             }
//             continue;
//         };

//         if cured {
//             continue;
//         }
//         count_infected += 1;

//         let new_pop = settlement_snapshot.pop
//             - (settlement_snapshot.pop - Population::from(target_pop / 2.0))
//                 * params.event.plague_base_lethality_speed;
//         let died = new_pop < Population::from(target_pop);
//         if let Some(mut settlement) = tiles.settlement_mut(p) {
//             settlement.pop = new_pop;
//             if died {
//                 settlement.change_state_after_bad_event(sim, params);
//             }
//         }

//         if died {
//             commands.trigger(TilePlagueEvent { entity });
//             continue;
//         }

//         // Spread plague
//         if infection_enabled_by_cycles
//             && sim.rng.random_bool(
//                 (params.event.plague_spread_base_prob.get() * plague_params.infectivity)
//                     .min(1.0)
//                     .into(),
//             )
//         {
//             let mut target_tiles: ArrayVec<(Coords, f32), 8> = ArrayVec::new();
//             for d in geom::CHEBYSHEV_DISTANCE_1_COORDS {
//                 if let Some(p_adj) = sim.convert_p_cyclic(p + *d)
//                     && let Some(target_settlement) = tiles.settlement(p_adj)
//                 {
//                     target_tiles.push((p_adj, target_settlement.pop.into()));
//                 }
//             }
//             if let Some(&(p_target, _)) = target_tiles.choose(&mut sim.rng) {
//                 let target_entity = tiles.entity(p_target);
//                 if plague.get(target_entity).is_err() {
//                     commands.trigger(TilePlagueEvent {
//                         entity: target_entity,
//                     });
//                 }
//             }
//         }
//     }

//     if count_infected == 0 {
//         events.retain(|e| e.event.kind() != PlanetEventKind::Plague);
//         // Clear remaining plague tile events
//         for p in tiles.iter_idx() {
//             let entity = tiles.entity(p);
//             if plague.get(entity).is_ok() {
//                 commands.trigger(TilePlagueEvent { entity });
//             }
//         }
//     } else {
//         // Spread to distant settlement
//         if infection_enabled_by_cycles
//             && let Some(p) = p_pop_max_uninfected_settlement
//             && sim.rng.random_bool(
//                 (params.event.plague_spread_base_prob.get() * plague_params.distant_infectivity)
//                     .min(1.0)
//                     .into(),
//             )
//         {
//             commands.trigger(TilePlagueEvent {
//                 entity: tiles.entity(p),
//             });
//         }
//     }
// }
