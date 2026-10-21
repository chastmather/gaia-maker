use bevy::prelude::*;
use geom::Coords;

use crate::audio::SoundEffectPlayer;
use crate::planet::debug::PlanetDebug;
use crate::planet::*;
use crate::screen::{CauseEventKind, CursorMode};
use crate::ui::{Dialog, WindowsOpenState};
use crate::{GameState, GameSystemSet};

#[derive(Clone, Copy, Debug)]
pub struct ActionPlugin;

#[derive(Clone, Copy, Debug, Message)]
pub struct CursorAction {
    pub p: Coords,
    pub _drag: bool,
}

impl Plugin for ActionPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<CursorAction>().add_systems(
            Update,
            cursor_action
                .run_if(in_state(GameState::InGame))
                .before(GameSystemSet::Draw),
        );
    }
}

fn cursor_action(
    mut er: MessageReader<CursorAction>,
    cursor_mode: Res<CursorMode>,
    mut sim: ResMut<Sim>,
    mut cache: ResMut<CycleCache>,
    params: Res<Params>,
    mut planet: ResMut<Planet>,
    mut res: ResMut<Resources>,
    mut wos: ResMut<WindowsOpenState>,
    mut se_player: SoundEffectPlayer,
) {
    for e in er.read() {
        let CursorAction { p, .. } = *e;

        match *cursor_mode {
            CursorMode::Normal => (),
            CursorMode::Demolition => {
                if planet.demolition(p, &mut sim, &mut cache, &params, &mut res) {
                    se_player.play("demolish");
                }
            }
            CursorMode::Civilize => {
                if res.gene_point >= params.event.civilize_cost
                    && let Some(id) = planet.get_civilizable_animal(p, &params)
                {
                    if planet.civs.contains_key(&id) {
                        let age = CivilizationAge::Stone;
                        planet.place_settlement(
                            p,
                            Settlement {
                                id,
                                age,
                                pop: params.sim.settlement_init_pop[age],
                                ..Default::default()
                            },
                        );
                        res.consume(Cost::GenePoint(params.event.civilize_cost));
                        se_player.play("civilize");
                    } else {
                        wos.dialogs.push(Dialog::Civilize { p, id });
                        se_player.play("select-item");
                    }
                }
            }
            CursorMode::Build(kind) => {
                if params.structures[&kind].building.buildable(&res).is_continue()
                    && planet.placeable(p)
                {
                    planet.place(
                        p,
                        new_structure(kind),
                        &mut sim,
                        &mut cache,
                        &params,
                        &mut res,
                    );
                    se_player.play("build");
                }
            }
            CursorMode::TileEvent(kind) => {
                if planet.cause_tile_event(p, kind, &mut sim, &mut cache, &params, &mut res) {
                    let se = match kind {
                        TileEventKind::Fire => "fire",
                        TileEventKind::BlackDust => "black-dust",
                        TileEventKind::AerosolInjection => "aerosol-injection",
                        TileEventKind::Plague => "plague",
                        TileEventKind::VolcanicEruption => "volcanic-eruption",
                        TileEventKind::SolarRay => "solar-ray",
                        _ => "",
                    };
                    if !se.is_empty() {
                        se_player.play(se);
                    }
                }
            }
            CursorMode::SpawnAnimal(animal_id) => {
                if planet.animal_spawnable(p, animal_id, &params, &res) {
                    planet.spawn_animal(p, animal_id, &params, &mut res);
                    se_player.play("spawn-animal");
                }
            }
            CursorMode::EditBiome(biome) => {
                planet.edit_biome(p, biome);
            }
            CursorMode::ChangeHeight(value) => {
                planet.change_height(p, value, &mut sim, &params);
            }
            CursorMode::PlaceSettlement(id, age) => {
                planet.place_settlement(
                    p,
                    Settlement {
                        id,
                        age,
                        pop: params.sim.settlement_init_pop[age],
                        ..Default::default()
                    },
                );
            }
            CursorMode::CauseEvent(kind) => match kind {
                CauseEventKind::Decadence => {
                    planet.cause_decadence(p, &mut sim, &params);
                }
                CauseEventKind::CivilWar => {
                    planet.cause_civil_war(p, &mut sim, &params);
                }
                CauseEventKind::NuclearExplsion => {
                    planet.cause_nuclear_explosion(p, &mut sim, &params);
                }
            },
        }
    }
}

fn new_structure(kind: StructureKind) -> Structure {
    match kind {
        StructureKind::OxygenGenerator => Structure::OxygenGenerator,
        StructureKind::Rainmaker => Structure::Rainmaker,
        StructureKind::FertilizationPlant => Structure::FertilizationPlant,
        StructureKind::Heater => Structure::Heater,
        StructureKind::CarbonCapturer => Structure::CarbonCapturer,
        StructureKind::GiftTower => Structure::GiftTower,
        _ => unreachable!(),
    }
}

pub fn cursor_mode_lack_and_cost(
    res: &Resources,
    params: &Params,
    cursor_mode: &CursorMode,
) -> Vec<(bool, Cost)> {
    let mut cost_list = Vec::new();

    match cursor_mode {
        CursorMode::Build(kind) => {
            if let Some(attr) = params.structures.get(kind).map(|a| &a.building) {
                if attr.power < 0.0 {
                    cost_list.push((
                        -attr.power > res.surplus_power(),
                        Cost::Power(-attr.power, 0),
                    ));
                }
                if attr.cost > 0.0 {
                    cost_list.push((attr.cost > res.material, Cost::Material(attr.cost)));
                }
            }
        }
        CursorMode::SpawnAnimal(animal_id) => {
            let attr = &params.animals[animal_id];
            cost_list.push((attr.cost > res.gene_point, Cost::GenePoint(attr.cost)));
        }
        CursorMode::TileEvent(kind) => {
            if let Some(cost) = params.event.tile_event_costs.get(kind) {
                cost_list.push((!res.enough_to_consume(*cost), *cost));
            }
        }
        CursorMode::Civilize => {
            let cost = params.event.civilize_cost;
            cost_list.push((cost > res.gene_point, Cost::GenePoint(cost)));
        }
        _ => (),
    }
    cost_list
}
