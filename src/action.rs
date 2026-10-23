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

#[derive(Clone, Copy, Debug, Event)]
pub struct CursorAction {
    pub p: Coords,
    pub _drag: bool,
}

impl Plugin for ActionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            queue_cursor_actions
                .run_if(in_state(GameState::InGame).and(in_state(CursorMode::Normal)))
                .before(GameSystemSet::Draw),
        );
    }
}

// fn queue_cursor_actions(on: On<CursorAction>, mut commands: Commands) {
//     commands.run_system_cached_with(cursor_action;
//     commands.run_schedule(PlanetRefresh);
// }

fn cursor_action(
    In((p, cursor_mode)): In<(Coords, CursorMode)>,
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    mut planet: ResMut<Planet>,
    mut res: ResMut<Resources>,
    mut wos: ResMut<WindowsOpenState>,
    mut se_player: SoundEffectPlayer,
    mut civs: ResMut<crate::planet::Civs>,
    mut events: ResMut<crate::planet::Events>,
) {
    match cursor_mode {
        CursorMode::Normal => (),
        CursorMode::Demolition => fun_name(p, &mut planet, &mut se_player),
        CursorMode::Civilize => fun_name1(
            p,
            &params,
            &mut planet,
            &mut res,
            wos,
            &mut se_player,
            &mut civs,
        ),
        CursorMode::Build(kind) => {
            fun_name2(p, &params, &mut planet, &mut res, &mut se_player, kind)
        }
        CursorMode::TileEvent(kind) => fun_name3(
            p,
            &mut sim,
            &params,
            &mut planet,
            &mut res,
            &mut se_player,
            &mut events,
            kind,
        ),
        CursorMode::SpawnAnimal(animal_id) => {
            fun_name4(p, &params, &mut planet, res, se_player, animal_id)
        }
        CursorMode::EditBiome(biome) => fun_name5(p, &mut planet, biome),
        CursorMode::ChangeHeight(value) => fun_name6(p, &mut sim, &params, &mut planet, value),
        CursorMode::PlaceSettlement(id, age) => {
            fun_name7(p, &params, &mut planet, &mut civs, id, age)
        }
        CursorMode::CauseEvent(kind) => fun_name8(p, sim, params, planet, civs, events, kind),
    }
}

fn fun_name8(
    p: Coords,
    mut sim: ResMut<'_, Sim>,
    params: Res<'_, Params>,
    mut planet: ResMut<'_, Planet>,
    civs: ResMut<'_, Civs>,
    mut events: ResMut<'_, Events>,
    kind: CauseEventKind,
) {
    match kind {
        CauseEventKind::Decadence => {
            planet.cause_decadence(p, &mut sim, &params, &mut events, &civs);
        }
        CauseEventKind::CivilWar => {
            planet.cause_civil_war(p, &mut sim, &params, &mut events);
        }
        CauseEventKind::NuclearExplsion => {
            planet.cause_nuclear_explosion(p, &mut sim, &params);
        }
    }
}

fn fun_name7(
    p: Coords,
    params: &Res<'_, Params>,
    planet: &mut ResMut<'_, Planet>,
    civs: &mut ResMut<'_, Civs>,
    id: arrayvec::ArrayString<20>,
    age: Age,
) {
    planet.place_settlement(
        p,
        Settlement {
            id,
            age,
            pop: params.sim.settlement_init_pop[age],
            ..Default::default()
        },
        civs,
    );
}

fn fun_name6(
    p: Coords,
    sim: &mut ResMut<'_, Sim>,
    params: &Res<'_, Params>,
    planet: &mut ResMut<'_, Planet>,
    value: usize,
) {
    planet.change_height(p, value as f32, sim, params);
}

fn fun_name5(p: Coords, planet: &mut ResMut<'_, Planet>, biome: Biome) {
    planet.edit_biome(p, biome);
}

fn fun_name4(
    p: Coords,
    params: &Res<'_, Params>,
    planet: &mut ResMut<'_, Planet>,
    mut res: ResMut<'_, Resources>,
    mut se_player: SoundEffectPlayer<'_>,
    animal_id: arrayvec::ArrayString<20>,
) {
    if planet.animal_spawnable(p, animal_id, params, &res) {
        planet.spawn_animal(p, animal_id, params, &mut res);
        se_player.play("spawn-animal");
    }
}

fn fun_name3(
    p: Coords,
    sim: &mut ResMut<'_, Sim>,
    params: &Res<'_, Params>,
    planet: &mut ResMut<'_, Planet>,
    res: &mut ResMut<'_, Resources>,
    se_player: &mut SoundEffectPlayer<'_>,
    events: &mut ResMut<'_, Events>,
    kind: TileEventKind,
) {
    if planet.cause_tile_event(p, kind, sim, params, res, events) {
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

fn fun_name2(
    p: Coords,
    params: &Res<'_, Params>,
    planet: &mut ResMut<'_, Planet>,
    res: &mut ResMut<'_, Resources>,
    se_player: &mut SoundEffectPlayer<'_>,
    kind: StructureKind,
) {
    if params.structures[&kind].building.buildable(&*res).is_continue() && planet.placeable(p) {
        planet.place(p, new_structure(kind), params, res);
        se_player.play("build");
    }
}

fn fun_name1(
    p: Coords,
    params: &Res<'_, Params>,
    planet: &mut ResMut<'_, Planet>,
    res: &mut ResMut<'_, Resources>,
    mut wos: ResMut<'_, WindowsOpenState>,
    se_player: &mut SoundEffectPlayer<'_>,
    civs: &mut ResMut<'_, Civs>,
) {
    if res.gene_point >= params.event.civilize_cost
        && let Some(id) = planet.get_civilizable_animal(p, params)
    {
        if civs.iter().any(|c| c.id == id) {
            planet.place_settlement(
                p,
                Settlement {
                    id,
                    pop: params.sim.settlement_init_pop[Age::Stone],
                    ..Default::default()
                },
                civs,
            );
            res.consume(Cost::GenePoint(params.event.civilize_cost));
            se_player.play("civilize");
        } else {
            wos.dialogs.push(Dialog::Civilize { p, id });
            se_player.play("select-item");
        }
    }
}

fn fun_name(p: Coords, planet: &mut ResMut<'_, Planet>, se_player: &mut SoundEffectPlayer<'_>) {
    if planet.demolition(p) {
        se_player.play("demolish");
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
