use bevy::prelude::{Res, ResMut};

use super::*;

const CAUSE_EXODUS_INTERVAL_CYCLES: u64 = 4;

pub fn sim_exodus(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    mut civs: ResMut<Civs>,
    mut events: ResMut<Events>,
) {
    let planet = &mut *planet;
    let sim = &mut *sim;
    let Some(id) = events.find_exodus() else {
        return;
    };

    let mut remaining_settlements = 0;

    for p in planet.map.iter_idx() {
        let Some(Structure::Settlement(settlement)) = &planet.map[p].structure else {
            continue;
        };
        if settlement.id != id {
            continue;
        }

        remaining_settlements += 1;

        if !planet.map[p].tile_events.contains(TileEventKind::Exodus)
            && sim.rng.sample(params.event.settlement_exodus_prob)
        {
            planet.map[p].tile_events.insert(TileEvent::Exodus {
                remaining_cycles: params.event.settlement_exodus_cycles,
            });
        }

        if let Some(TileEvent::Exodus { remaining_cycles }) =
            planet.map[p].tile_events.find_mut(TileEventKind::Exodus)
        {
            *remaining_cycles -= 1;

            if *remaining_cycles == 0 {
                planet.map[p].structure = None;
                planet.map[p].tile_events.remove(TileEventKind::Exodus);
            }
        }
    }

    if remaining_settlements == 0 {
        delete_civ(planet, id);
        planet.reports.append(
            planet.cycles,
            ReportContent::EventExodusCompleted {
                id,
                name: civs.name(id),
            },
        );
        civs.retain(|c| c.id != id);
        events.retain(|e| e.event.kind() != PlanetEventKind::Exodus);
    }
}

pub fn cause_exodus(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    civs: Res<Civs>,
    mut events: ResMut<Events>,
) {
    let planet = &mut *planet;
    let sim = &mut *sim;
    let params = &*params;
    if planet.cycles % CAUSE_EXODUS_INTERVAL_CYCLES != 0
        || civs.iter().all(|civ| civ.most_advanced_age < Age::EarlySpace)
    {
        return;
    }

    for event in events.iter() {
        if matches!(
            event.event,
            PlanetEvent::Decadence(_)
                | PlanetEvent::Exodus(_)
                | PlanetEvent::War(_)
                | PlanetEvent::Plague(_)
        ) {
            return;
        }
    }

    for civ in civs.iter() {
        let id = civ.id;
        let Some(average) = tech_avg(&planet.map, id) else {
            continue;
        };

        if average < params.event.exodus_tech_level_threshold
            || civ.total_pop < params.event.exodus_pop_threshold
        {
            continue;
        }

        let tech_control_weight = (civ.civ_control.tech_development as f32 / 100.0).powi(2);

        let nuclear_control = civ.civ_control.energy_weight[&EnergySource::Nuclear] as f32 / 100.0;
        let atomic_weight = if nuclear_control < 0.5 {
            0.0
        } else {
            nuclear_control.powi(2)
        };

        let exodus_prob: f32 = params.event.base_exodus_prob.get()
            * tech_control_weight
            * atomic_weight
            * (average / params.event.exodus_tech_level_threshold)
            * (civ.total_pop / params.event.exodus_pop_threshold);

        if sim.rng.random_bool(exodus_prob.clamp(0.0, 1.0).into()) {
            events.start_event(PlanetEvent::Exodus(ExodusEvent { id }), None);
            sim.new_achievements.insert(Achievement::Exodus);
            planet.reports.append(
                planet.cycles,
                ReportContent::EventExodus {
                    id,
                    name: civs.name(id),
                },
            );
        }
    }
}

fn tech_avg(map: &PlanetMap<Tile>, id: AnimalId) -> Option<f32> {
    let (sum, count) = map
        .iter()
        .filter_map(|tile| match tile.structure {
            Some(Structure::Settlement(s)) if s.id == id => Some(s.tech_exp),
            _ => None,
        })
        .fold((0.0, 0), |(sum, count), exp| (sum + exp, count + 1));
    (count > 0).then(|| sum / count as f32)
}

pub fn delete_civ(planet: &mut Planet, civ_id: AnimalId) {
    for p in planet.map.iter_idx() {
        if let Some(Structure::Settlement(settlement)) = planet.map[p].structure
            && settlement.id == civ_id
        {
            planet.map[p].structure = None;
        }

        planet.map[p].tile_events.retain(|tile_event| {
            if let TileEvent::Vehicle { id, .. } = tile_event
                && *id == civ_id
            {
                return false;
            }
            if let TileEvent::Troop { id, .. } = tile_event
                && *id == civ_id
            {
                return false;
            }
            true
        });
    }
}
