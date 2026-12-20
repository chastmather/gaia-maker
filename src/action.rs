use bevy::prelude::*;
use geom::Coords;

use crate::GameState;
use crate::audio::SoundEffectPlayer;
use crate::draw::TilePickingSystems;
use crate::manage_planet::SwitchPlanet;
use crate::planet::debug::PlanetDebug;
use crate::planet::*;
use crate::screen::{CauseEventKind, CursorMode, OccupiedScreenSpace};
use crate::ui::{Dialog, WindowsOpenState};
use bevy::window::PrimaryWindow;

#[derive(Clone, Copy, Debug)]
pub struct ActionPlugin;

///TODO: This should be replaced with Bevy's first-party picking API. Should be an [EntityEvent] to decouple from game position.
#[derive(Clone, Copy, Debug, Event)]
pub struct CursorAction {
    pub p: Coords,
    pub _drag: bool,
}

impl Plugin for ActionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TileStroke>()
            .add_observer(CursorAction::apply)
            .add_observer(|_: On<SwitchPlanet>, mut stroke: ResMut<TileStroke>| {
                *stroke = default();
            })
            .add_systems(
                OnExit(GameState::InGame),
                |mut stroke: ResMut<TileStroke>| {
                    *stroke = default();
                },
            )
            .add_systems(
                PostUpdate,
                TileStroke::dispatch
                    .run_if(in_state(GameState::InGame))
                    .after(TilePickingSystems)
                    .before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

impl CursorAction {
    fn apply(
        on: On<Self>,
        state: Res<State<GameState>>,
        mode: Res<State<CursorMode>>,
        mut sim: ResMut<Sim>,
        params: Res<Params>,
        mut planet: ResMut<Planet>,
        mut res: ResMut<Resources>,
        mut wos: ResMut<WindowsOpenState>,
        mut sound: SoundEffectPlayer,
        mut civs: ResMut<Civs>,
        mut events: ResMut<Events>,
        mut commands: Commands,
        mut tiles: Tiles,
    ) {
        let p = on.p;
        if *state != GameState::InGame
            || matches!(**mode, CursorMode::Normal)
            || !tiles.in_range(p)
            || !wos.dialogs.is_empty()
            || wos.save
            || wos.load
        {
            return;
        }
        match **mode {
            CursorMode::Normal => unreachable!(),
            CursorMode::Demolition => {
                if !planet.demolition(&mut tiles, p) {
                    return;
                }
                sound.play("demolish");
            }
            CursorMode::Civilize => {
                if res.gene_point < params.event.civilize_cost {
                    return;
                }
                let Some(id) = planet.get_civilizable_animal(&tiles, p, &params) else {
                    return;
                };
                if civs.iter().any(|c| c.id == id) {
                    if !planet.placeable(&tiles, p) {
                        return;
                    }
                    planet.place_settlement(
                        &mut tiles,
                        p,
                        Settlement {
                            id,
                            pop: params.sim.settlement_init_pop[Age::Stone],
                            ..default()
                        },
                        &mut civs,
                    );
                    res.consume(Cost::GenePoint {
                        min_cost: params.event.civilize_cost,
                    });
                    sound.play("civilize");
                } else {
                    wos.dialogs.push(Dialog::Civilize { p, id });
                    sound.play("select-item");
                    return;
                }
            }
            CursorMode::Build(kind) => {
                if params.structures[&kind].building.buildable(&res).is_break()
                    || !planet.placeable(&tiles, p)
                {
                    return;
                }
                planet.place(&mut tiles, p, new_structure(kind), &params, &mut res);
                sound.play("build");
            }
            CursorMode::TileEvent(kind) => {
                if !planet.cause_tile_event(
                    &tiles,
                    p,
                    kind,
                    &mut sim,
                    &params,
                    &mut res,
                    &mut events,
                    &mut commands,
                ) {
                    return;
                }
                let name = match kind {
                    TileEventKind::Fire => "fire",
                    TileEventKind::BlackDust => "black-dust",
                    TileEventKind::AerosolInjection => "aerosol-injection",
                    TileEventKind::Plague => "plague",
                    TileEventKind::VolcanicEruption => "volcanic-eruption",
                    TileEventKind::SolarRay => "solar-ray",
                    _ => "",
                };
                if !name.is_empty() {
                    sound.play(name);
                }
            }
            CursorMode::SpawnAnimal(id) => {
                if !planet.animal_spawnable(&tiles, p, id, &params, &res) {
                    return;
                }
                planet.spawn_animal(&mut tiles, p, id, &params, &mut res);
                sound.play("spawn-animal");
            }
            CursorMode::EditBiome(biome) => planet.edit_biome(&mut tiles, p, biome),
            CursorMode::ChangeHeight(value) => {
                planet.change_height(&mut tiles, p, value as i32, &mut sim, &params)
            }
            CursorMode::PlaceSettlement(id, age) => {
                if !planet.placeable(&tiles, p) {
                    return;
                }
                planet.place_settlement(
                    &mut tiles,
                    p,
                    Settlement {
                        id,
                        age,
                        pop: params.sim.settlement_init_pop[age],
                        ..default()
                    },
                    &mut civs,
                );
            }
            CursorMode::CauseEvent(kind) => match kind {
                CauseEventKind::Decadence => planet.cause_decadence(
                    &tiles,
                    p,
                    &mut sim,
                    &params,
                    &mut events,
                    &civs,
                    &mut commands,
                ),
                CauseEventKind::CivilWar => {
                    planet.cause_civil_war(&tiles, p, &mut sim, &params, &mut events, &mut commands)
                }
                CauseEventKind::NuclearExplsion => {
                    planet.cause_nuclear_explosion(&tiles, p, &mut sim, &params, &mut commands)
                }
            },
        }
        // Flush derived economy/domain state before another queued action can spend.
        commands.run_schedule(PlanetRefresh);
    }
}

/// A paint gesture starts on a tile and acts when the canonical coordinate changes.
#[derive(Default, Resource)]
struct TileStroke(Option<Coords>);

impl TileStroke {
    fn dispatch(
        mut stroke: ResMut<Self>,
        buttons: Res<ButtonInput<MouseButton>>,
        window: Single<&Window, With<PrimaryWindow>>,
        screen: Res<OccupiedScreenSpace>,
        mode: Res<State<CursorMode>>,
        mut next_mode: ResMut<NextState<CursorMode>>,
    ) {
        if !buttons.pressed(MouseButton::Left)
            || buttons.just_pressed(MouseButton::Right)
            || !window.focused
        {
            stroke.0 = None;
            return;
        }
        if buttons.just_pressed(MouseButton::Left) {
            stroke.0 = None;
            if window
                .cursor_position()
                .is_some_and(|p| !screen.check(window.width(), window.height(), p))
                && !matches!(**mode, CursorMode::EditBiome(_))
                && !matches!(*next_mode, NextState::Pending(_))
            {
                next_mode.set(CursorMode::Normal);
            }
        }

        // let Some(p) = hover.coords() else { return };
        // let initial = buttons.just_pressed(MouseButton::Left);
        // if initial || stroke.0.is_some_and(|previous| previous != p) {
        //     commands.trigger(CursorAction { p, _drag: !initial });
        //     stroke.0 = Some(p);
        // }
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

impl From<StructureKind> for Cost {
    fn from(value: StructureKind) -> Self {
        match value {
            StructureKind::OxygenGenerator => todo!(),
            StructureKind::Rainmaker => todo!(),
            StructureKind::FertilizationPlant => todo!(),
            StructureKind::Heater => todo!(),
            StructureKind::CarbonCapturer => todo!(),
            StructureKind::GiftTower => todo!(),
            StructureKind::Settlement => todo!(),
        }
    }
}

impl Cost {
    fn is_affordable(&self, now: f32) -> bool {
        let &cost = match self {
            Cost::Power { min_cost, .. } => min_cost,
            Cost::Material { min_cost } => min_cost,
            Cost::GenePoint { min_cost } => min_cost,
        };
        cost <= now
    }
}

fn is_cost(amt: f32) -> bool {
    amt < 0.0
}

fn as_cost(amt: f32) -> f32 {
    -amt
}

fn is_affordable(cost: f32, reserve: f32) -> bool {
    cost < reserve
}

struct CostRes {
    cost: Cost,
    affordable: bool,
}
///FIXME: Was a Vec, had up to two different costs, now excluive, should fix that after final cleanup lands.
impl TryFrom<(&Resources, &Params, &CursorMode)> for CostRes {
    type Error = ();

    fn try_from(
        (res, params, cursor_mode): (&Resources, &Params, &CursorMode),
    ) -> Result<Self, Self::Error> {
        Ok(match cursor_mode {
            CursorMode::Build(kind) => {
                let Some(attr) = params.structures.get(kind).map(|a| &a.building) else {
                    return Err(());
                };

                let power = attr.power;
                if is_cost(power) {
                    CostRes {
                        affordable: is_affordable(as_cost(power), res.surplus_power()),
                        cost: Cost::Power {
                            min_cost: as_cost(power),
                            cycles: 0,
                        },
                    }
                } else {
                    CostRes {
                        affordable: is_affordable(attr.cost, res.material),
                        cost: Cost::Material {
                            min_cost: attr.cost,
                        },
                    }
                }
            }
            CursorMode::SpawnAnimal(animal_id) => {
                let min_cost = params.animals[animal_id].cost;
                CostRes {
                    affordable: is_affordable(min_cost, res.gene_point),
                    cost: Cost::GenePoint { min_cost },
                }
            }
            CursorMode::TileEvent(kind) => {
                let cost = *params
                    .event
                    .tile_event_costs
                    .get(kind)
                    .expect("tile_event_cost table missing");
                CostRes {
                    affordable: !res.enough_to_consume(cost),
                    cost,
                }
            }
            CursorMode::Civilize => {
                let min_cost = params.event.civilize_cost;
                CostRes {
                    affordable: min_cost > res.gene_point,
                    cost: Cost::GenePoint { min_cost },
                }
            }
            _ => return Err(()),
        })
    }
}
