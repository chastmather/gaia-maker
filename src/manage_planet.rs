use super::*;
use crate::civilization::civ::Civs;
use crate::reporting::monitoring::MonitoringParams;
use crate::reporting::stat::PlanetStats;
use crate::sim::new::StartParams;
use crate::sim::resources::Resources;
use crate::sim::simulation::PlanetSimulation;
use crate::world::{Planet, PlanetMap, Tile};
use std::time::Duration;

use bevy::{ecs::system::SystemParam, prelude::*};
use geom::Coords;

use crate::draw::TileWorld;
use crate::screen::Centering;
use crate::ui::{UiWindowsSystemSet, WindowsOpenState};
use crate::{GameSpeed, GameState};

pub use crate::saveload::SaveState;

#[derive(Clone, Copy, Debug)]
pub struct ManagePlanetPlugin;

const GLOBAL_DATA_FILE_NAME: &str = "global.json";

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize, Resource)]
pub struct ManageConfig {
    pub autosave_enabled: bool,
    pub autosave_cycle_duration: u64,
    pub autosave_max_files: usize,
    pub manual_max_files: usize,
    pub report_lifespan: u64,
    pub slow_speed_sim_duration_ms: u64,
    pub medium_speed_sim_duration_ms: u64,
}

impl Default for ManageConfig {
    fn default() -> Self {
        Self {
            autosave_enabled: true,
            autosave_cycle_duration: 1000,
            autosave_max_files: 5,
            manual_max_files: 5,
            report_lifespan: 10000,
            slow_speed_sim_duration_ms: 250,
            medium_speed_sim_duration_ms: 100,
        }
    }
}

#[derive(Clone, Default, Debug, Resource, serde::Serialize, serde::Deserialize)]
pub struct GlobalData {
    pub latest_save_dir_file: Option<(String, bool, usize)>,
}

#[derive(Clone, Debug, Event)]
pub struct NewPlanetRequested {
    pub start: StartParams,
}

#[derive(Clone, Debug, Event)]
pub struct LoadPlanetRequested {
    pub sub_dir_name: String,
    pub auto: bool,
    pub n: usize,
}

#[derive(Clone, Debug, Event)]
pub struct SavePlanetRequested {
    pub auto: bool,
    pub new_name: Option<String>,
}

#[derive(Clone, Debug, Event)]
pub struct DeleteSaveRequested {
    pub sub_dir_name: String,
    pub all: bool,
    pub auto: bool,
    pub n: usize,
}

#[derive(Clone, Debug, Default, Event)]
pub struct InstallPlanet;

#[derive(Clone, Debug)]
pub struct PlanetInstall {
    pub planet: Planet,
    pub map: PlanetMap<Tile>,
    pub resources: Resources,
    pub civs: Civs,
}

#[derive(Default, Resource)]
pub struct PendingPlanetInstall(pub Option<PlanetInstall>);

#[derive(Clone, Default, Debug, Event)]
pub struct GlobalDataChanged {
    pub app_exit_after_saved: bool,
}

///This is a monstrosity
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, SystemSet)]
pub struct ManagePlanetSystemSet;

impl Plugin for ManagePlanetPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(pause_on_switch)
            .add_observer(on_new_planet)
            .add_observer(on_load_planet)
            .add_observer(on_save_planet)
            .add_observer(on_delete_save)
            .add_observer(install_planet)
            .init_resource::<PendingPlanetInstall>()
            .init_resource::<SaveState>()
            .add_systems(
                OnExit(GameState::AssetLoading),
                (load_global_data, set_save_state),
            )
            .add_systems(OnEnter(GameState::MainMenu), reset_save_state)
            .add_systems(
                FixedUpdate,
                update
                    .pipe(run_simulation)
                    .pipe(finish_simulation)
                    .run_if(in_state(GameState::InGame)),
            )
            .add_observer(save_global_data_on_changed)
            .add_systems(
                Update,
                crate::tutorial::update_tutorial
                    .run_if(in_state(GameState::InGame))
                    .before(UiWindowsSystemSet),
            );
    }
}

fn load_global_data(mut command: Commands) {
    let global_data = match crate::platform::read_data_file(GLOBAL_DATA_FILE_NAME)
        .and_then(|data| serde_json::from_str(&data).context("deserialize global data"))
    {
        Ok(global_data) => global_data,
        Err(e) => {
            log::warn!("cannot load global data: {:?}", e);
            let global_data = GlobalData::default();
            let s = serde_json::to_string(&global_data).unwrap();
            if let Err(e) = crate::platform::write_data_file(GLOBAL_DATA_FILE_NAME, &s) {
                log::error!("cannot write global data: {:?}", e);
            }
            global_data
        }
    };
    command.insert_resource(global_data);
}

fn save_global_data_on_changed(
    on: On<GlobalDataChanged>,
    mut app_exit_events: MessageWriter<AppExit>,
    global_data: If<Res<GlobalData>>,
) {
    let s = serde_json::to_string(global_data.as_ref()).unwrap();
    if let Err(e) = crate::platform::write_data_file(GLOBAL_DATA_FILE_NAME, &s) {
        log::error!("cannot write global data: {:?}", e);
        return;
    }
    if on.event().app_exit_after_saved {
        app_exit_events.write(AppExit::Success);
    }
}

fn set_save_state(mut save_state: ResMut<SaveState>) {
    let mut save_sub_dirs = match crate::platform::save_sub_dirs() {
        Ok(save_sub_dirs) => save_sub_dirs,
        Err(e) => {
            log::warn!("{}", e);
            Vec::new()
        }
    };
    save_sub_dirs.sort_by_key(|(time, _)| std::cmp::Reverse(time.clone()));
    save_state.dirs = save_sub_dirs.into();
}

fn reset_save_state(mut save_state: ResMut<SaveState>) {
    save_state.change_current("", false);
}

fn pause_on_switch(_: On<Add<Planet>>, mut speed: ResMut<GameSpeed>) {
    *speed = GameSpeed::Paused
}

fn update(
    speed: Res<GameSpeed>,
    time: Res<Time<Real>>,
    wos: Res<WindowsOpenState>,
    conf: Res<ManageConfig>,
    (mut last_advance_planet, mut last_frame, mut delay_counter): (
        Local<Duration>,
        Local<Duration>,
        Local<u8>,
    ),
) -> bool {
    if wos.save || wos.load {
        return false;
    }

    let now = time.elapsed();

    let advance_planet = match *speed {
        GameSpeed::Paused => false,
        GameSpeed::Slow => {
            now - *last_advance_planet > Duration::from_millis(conf.slow_speed_sim_duration_ms)
        }
        GameSpeed::Medium => {
            now - *last_advance_planet > Duration::from_millis(conf.medium_speed_sim_duration_ms)
        }
        GameSpeed::Fast => {
            let diff = now - *last_frame;
            if diff > Duration::from_millis(1000 / 50) {
                let n = diff.subsec_millis() / (1000 / 60);
                *delay_counter = delay_counter.saturating_add(n as u8);
            } else {
                *delay_counter = delay_counter.saturating_sub(1);
            }
            if *delay_counter < 100 {
                true
            } else {
                now - *last_advance_planet
                    > Duration::from_millis(conf.medium_speed_sim_duration_ms / 2)
            }
        }
    };
    let advance_planet = if advance_planet {
        now - *last_frame < Duration::from_millis(1000 / 30)
    } else {
        advance_planet
    };

    if advance_planet {
        // debug::clear_logs(hover_tile.as_deref().and_then(HoverTile::coords));
        *last_advance_planet = now;
    }
    *last_frame = now;
    advance_planet
}

fn run_simulation(In(advance): In<bool>, world: &mut World) -> bool {
    if advance {
        world.run_schedule(PlanetSimulation);
    }
    advance
}

fn finish_simulation(
    In(advance): In<bool>,
    mut planet: ResMut<Planet>,
    stats: Res<PlanetStats>,
    monitoring: Res<MonitoringParams>,
    config: Res<ManageConfig>,
    mut cmd: Commands,
) {
    if !advance {
        return;
    }
    planet.monitor(&stats, &monitoring, config.report_lifespan);
    if config.autosave_enabled && planet.cycles % config.autosave_cycle_duration == 0 {
        cmd.trigger(SavePlanetRequested {
            auto: true,
            new_name: None,
        });
    }
}

#[derive(Clone, Debug, Event, Resource)]
pub enum ManagePlanetError {
    Decode,
    Other,
}

#[derive(SystemParam)]
struct PlanetSaveResources<'w> {
    planet: Res<'w, Planet>,
    res: Res<'w, Resources>,
    civs: Res<'w, Civs>,
}

#[derive(SystemParam)]
struct ManagementResources<'w> {
    conf: Res<'w, ManageConfig>,
    global_data: ResMut<'w, GlobalData>,
}

fn on_new_planet(
    _on: On<NewPlanetRequested>,
    _cmd: Commands,
    _pending: ResMut<PendingPlanetInstall>,
    _save_state: ResMut<SaveState>,
    _global_data: ResMut<GlobalData>,
) {
    todo!("generate the planet, register its save directory, then trigger InstallPlanet")
}

fn on_load_planet(
    _on: On<LoadPlanetRequested>,
    _cmd: Commands,
    _pending: ResMut<PendingPlanetInstall>,
    _save_state: ResMut<SaveState>,
) {
    todo!("load into PendingPlanetInstall, or emit ManagePlanetError and revert SaveState")
}

fn on_save_planet(
    _on: On<SavePlanetRequested>,
    _cmd: Commands,
    _planet: Res<Planet>,
    _resources: Res<Resources>,
    _civs: Res<Civs>,
    _save_state: ResMut<SaveState>,
    _global_data: ResMut<GlobalData>,
    _config: Res<ManageConfig>,
) {
    todo!("snapshot planet data, write the save, and update SaveState and GlobalData")
}

fn on_delete_save(_on: On<DeleteSaveRequested>, _cmd: Commands, _save_state: ResMut<SaveState>) {
    todo!("delete the save file or subdirectory and update SaveState")
}

fn install_planet(
    _on: On<InstallPlanet>,
    _cmd: Commands,
    _pending: ResMut<PendingPlanetInstall>,
    _next_state: ResMut<NextState<GameState>>,
) {
    todo!("replace tiles and planet resources, center the camera, and enter GameState::InGame")
}

// fn manage_planet(
//     on: On<ManagePlanet>,
//     mut cmd: Commands,
//     loaded: Option<PlanetSaveResources>,
//     mut save_state: ResMut<SaveState>,
//     initialized: If<ManagementResources>,
//     tiles: Tiles,
// ) {
//     // Concerns of the origin/main `manage_planet` handler that must be restored here:
//     // - Handler gating: require the needed resources and read one ManagePlanet event
//     //   per frame.
//     // - `ManagePlanet::New`:
//     //   - generate and warm up the planet from StartParams;
//     //   - sanitize and deduplicate the save-directory name from the planet name;
//     //   - prepend the directory to SaveState and make it current;
//     //   - initialize tutorial state and bonus material for TUTORIAL_PLANET;
//     //   - write the initial autosave and update GlobalData.latest_save_dir_file;
//     //   - emit GlobalDataChanged.
//     // - `ManagePlanet::Save`:
//     //   - require a loaded planet, then serialize planet, resources, civs, events,
//     //     and the tile map;
//     //   - update latest_save_dir_file, enforce save-file limits, emit
//     //     GlobalDataChanged, and log failures.
//     // - `ManagePlanet::Load`:
//     //   - switch SaveState to the requested directory, load the save and its
//     //     metadata, and revert the current directory on failure;
//     //   - report failures as ManagePlanetError::Decode vs Other and log them.
//     // - `ManagePlanet::Delete`:
//     //   - delete either a whole save subdirectory (clearing auto/manual file
//     //     lists) or one save file;
//     //   - update current-directory lists, prune an emptied directory, and log.
//     // - Install the New/Load result:
//     //   - center the camera on the planet;
//     //   - construct/insert Sim and replace/insert Planet and the other save
//     //     resources, clear stale tile entities and derived caches, and refresh
//     //     derived state;
//     //   - emit SwitchPlanet and enter GameState::InGame (origin/main used
//     //     GameState::Running).
//     let ManagementResources {
//         params,
//         conf,
//         mut global_data,
//     } = initialized.0;

//     let new_planet = match on.event() {
//         ManagePlanet::New(start_params) => {
//             let (planet, map, mut res, civs, events) = Planet::new(start_params, &params);
//             let sub_dir_name = sanitize_filename::sanitize_with_options(
//                 &start_params.basics.name,
//                 sanitize_filename::Options {
//                     truncate: true,
//                     windows: true,
//                     replacement: " ",
//                 },
//             );
//             let sub_dir_name = crate::saveload::check_save_dir_name_dup(&save_state, sub_dir_name);
//             save_state
//                 .dirs
//                 .push_front((SavedTime::now(), sub_dir_name.clone()));
//             save_state.change_current(&sub_dir_name, true);

//             if planet.basics.origin == TUTORIAL_PLANET {
//                 save_state.save_file_metadata.tutorial_state = Some(TutorialState::default());
//                 res.material = 8.0e+5; // Additional material for tutorial
//             }

//             if let Err(e) =
//                 crate::saveload::save_to(&planet, &res, &civs, &events, &map, &mut save_state, true)
//             {
//                 log::warn!("cannot save: {:?}", e);
//             }

//             global_data.latest_save_dir_file = Some((sub_dir_name, true, 1));
//             cmd.trigger(GlobalDataChanged::default());

//             Some((planet, map, res, civs, events))
//         }
//         ManagePlanet::Save { auto, .. } => {
//             let Some(PlanetSaveResources {
//                 planet,
//                 res,
//                 civs,
//             }) = loaded
//             else {
//                 log::warn!("cannot save without a loaded planet");
//                 return;
//             };
//             let map = tiles.to_map();
//             match crate::saveload::save_to(
//                 &planet,
//                 &res,
//                 &civs,
//                 &events,
//                 &map,
//                 &mut save_state,
//                 *auto,
//             ) {
//                 Ok((save_sub_dir, n)) => {
//                     global_data.latest_save_dir_file = Some((save_sub_dir, *auto, n));
//                     crate::saveload::check_save_files_limit(&mut save_state, &conf);
//                     cmd.trigger(GlobalDataChanged::default());
//                 }
//                 Err(e) => {
//                     log::warn!("cannot save: {:?}", e);
//                 }
//             }

//             None
//         }
//         ManagePlanet::Load {
//             sub_dir_name,
//             auto,
//             n,
//         } => {
//             let prev_save_sub_dir = save_state.current_save_sub_dir.clone();
//             save_state.change_current(sub_dir_name, false);
//             match crate::saveload::load_from(&save_state, *auto, *n) {
//                 Ok((state, metadata)) => {
//                     save_state.save_file_metadata = metadata;
//                     Some(state)
//                 }
//                 Err(e) => {
//                     log::warn!("cannot load: {:?}", e);
//                     save_state.change_current(&prev_save_sub_dir, false);
//                     None
//                 }
//             }
//         }
//         ManagePlanet::Delete {
//             sub_dir_name,
//             all,
//             auto,
//             n,
//         } => {
//             log::info!("delete {}, all={}, auto={} #{}", sub_dir_name, all, auto, n);
//             if *all {
//                 if let Err(e) = crate::platform::delete_save_sub_dir(sub_dir_name) {
//                     log::warn!("cannot delete save sub dir: {:?}", e);
//                 }
//                 save_state.auto_save_files.clear();
//                 save_state.manual_save_files.clear();
//             } else {
//                 let file_name = crate::saveload::save_file_name(*auto, *n);
//                 log::info!("delete save file \"{}/{}\"", sub_dir_name, file_name);
//                 if let Err(e) = crate::platform::delete_savefile(sub_dir_name, &file_name) {
//                     log::warn!("cannot delete save file: {:?}", e);
//                 }
//                 if *sub_dir_name == save_state.current_save_sub_dir {
//                     if *auto {
//                         save_state.auto_save_files.remove(n);
//                     } else {
//                         save_state.manual_save_files.remove(n);
//                     }
//                 }
//             }

//             // If the sub dir has been deleted, remove from dirs list
//             if save_state.auto_save_files.is_empty() && save_state.manual_save_files.is_empty() {
//                 save_state.dirs.retain(|(_, s)| s != sub_dir_name);
//             }
//             None
//         }
//     };

//     if let Some(resources) = new_planet {
//         cmd.run_system_cached_with(install_planet, resources);
//     }
// }

// /// Replace the complete saved state before refreshing derived simulation resources.
// fn install_planet(
//     In((planet, map, res, civs)): In<(Planet, PlanetMap<Tile>, Resources, Civs)>,
//     mut cmd: Commands,
//     old_tiles: Query<Entity, With<TileCoords>>,
//     params: Res<Params>,
//     mut next_state: ResMut<NextState<GameState>>,
// ) {
//     cmd.trigger(Centering::from(&planet));
//     let sim = Sim::new_from_map(&planet, &map, &*params);
//     for entity in &old_tiles {
//         cmd.entity(entity).despawn();
//     }
//     // let index = TileEntities::spawn_with_commands(&mut cmd, &map);
//     cmd.insert_resource(sim);
//     cmd.insert_resource(CycleCache::new(&planet));
//     cmd.insert_resource(planet);
//     cmd.insert_resource(res);
//     cmd.insert_resource(civs);
//     cmd.run_schedule(PlanetRefresh);
//     next_state.set(GameState::InGame);
// }

impl From<&Planet> for Centering {
    fn from(value: &Planet) -> Self {
        let (w, h) = value.sides();
        Centering::new(Coords(w as i32, h as i32).origin().translation.truncate() / 2.0)
    }
}

// #[cfg(test)]
// mod tests {
//     use super::*;

//     #[test]
//     fn gameplay_gates_cycles_and_emits_autosave_after_simulation() {
//         let params = test_params();
//         let (planet, map, res, civs, events) = Planet::new(&params.default_start_params, &params);
//         let sim = Sim::new_from_map(&planet, &map, &params);
//         let cache = CycleCache::new(&planet);
//         let mut conf: Config = toml::from_str(include_str!("../assets/default.conf.toml")).unwrap();
//         conf.autosave_enabled = true;
//         conf.autosave_cycle_duration = 1;
//         conf.slow_speed_sim_duration_ms = 10;
//         let mut app = App::new();
//         app.add_plugins(SimulationPlugin).add_observer(pause_on_switch);
//         let tiles = TileEntities::spawn_in_world(app.world_mut(), &map);
//         app.insert_resource(tiles)
//             .insert_resource(res)
//             .insert_resource(civs)
//             .insert_resource(events)
//             .insert_resource(planet)
//             .insert_resource(sim)
//             .insert_resource(cache)
//             .insert_resource(params)
//             .insert_resource(conf)
//             .init_resource::<GameSpeed>()
//             .init_resource::<Time<Real>>()
//             .init_resource::<WindowsOpenState>()
//             .add_systems(
//                 FixedUpdate,
//                 update.pipe(run_simulation).pipe(finish_simulation),
//             );
//         let step = |app: &mut App| {
//             app.world_mut()
//                 .resource_mut::<Time<Real>>()
//                 .advance_by(Duration::from_millis(20));
//             app.world_mut().run_schedule(FixedUpdate);
//         };

//         step(&mut app);
//         assert_eq!(app.world().resource::<Planet>().cycles, 0);
//         *app.world_mut().resource_mut::<GameSpeed>() = GameSpeed::Slow;
//         app.world_mut().resource_mut::<WindowsOpenState>().save = true;
//         step(&mut app);
//         assert_eq!(app.world().resource::<Planet>().cycles, 0);
//         app.world_mut().resource_mut::<WindowsOpenState>().save = false;
//         // The first frame after a modal closes retains the existing frame-delay guard.
//         step(&mut app);
//         step(&mut app);
//         assert_eq!(app.world().resource::<Planet>().cycles, 1);

//         step(&mut app);
//         assert_eq!(*app.world().resource::<GameSpeed>(), GameSpeed::Paused);
//         assert_eq!(app.world().resource::<Planet>().cycles, 1);
//     }

//     #[test]
//     fn plugin_build_makes_save_state_available_to_systems() {
//         let mut app = App::new();
//         app.add_plugins(bevy::state::app::StatesPlugin)
//             .init_state::<GameState>()
//             .add_plugins(ManagePlanetPlugin);

//         assert!(app.world().contains_resource::<SaveState>());
//         app.world_mut().resource_mut::<SaveState>().current_save_sub_dir = "test".into();
//         // Run the main-menu entry system without touching save files.
//         app.world_mut().run_schedule(OnEnter(GameState::MainMenu));
//         assert!(
//             app.world()
//                 .resource::<SaveState>()
//                 .current_save_sub_dir
//                 .is_empty()
//         );
//     }

//     #[test]
//     fn loaded_params_are_available_after_deferred_insertion() {
//         fn load_params(mut commands: Commands) {
//             let params: Params = ron::from_str(include_str!("../assets/planet.params.ron"))
//                 .expect("repository parameters must deserialize");
//             commands.insert_resource(params);
//         }

//         fn consume_params(params: Res<Params>) {
//             assert!(params.default_start_params.basics.radius > 0.0);
//         }

//         let mut app = App::new();
//         app.add_systems(Update, (load_params, consume_params).chain());
//         app.update();
//         assert!(app.world().contains_resource::<Params>());
//     }

//     #[test]
//     fn installing_a_loaded_planet_replaces_civs_events_and_scratch_state() {
//         let params = test_params();
//         let (planet, mut map, res, mut civs, mut events) =
//             Planet::new(&params.default_start_params, &params);
//         let id = AnimalId::from("fox").unwrap();
//         let old_id = AnimalId::from("rat").unwrap();
//         let p = geom::Coords(0, 0);
//         civs.get_or_insert(id).name = Some("Foxes".into());
//         map[p].structure = Some(Structure::Settlement(Settlement {
//             id,
//             pop: 10.0.into(),
//             ..default()
//         }));
//         events.start_event(PlanetEvent::Exodus(ExodusEvent { id }), None);
//         let bytes = save::to_vec(&planet, &res, &civs, &events, &map).unwrap();
//         let loaded = save::from_slice(&bytes).unwrap();
//         let mut app = App::new();
//         app.add_plugins((bevy::state::app::StatesPlugin, SimulationPlugin))
//             .init_state::<GameState>()
//             .insert_resource(params);
//         app.world_mut().resource_mut::<Civs>().get_or_insert(old_id);
//         app.world_mut()
//             .resource_mut::<Events>()
//             .start_event(PlanetEvent::Exodus(ExodusEvent { id: old_id }), None);
//         app.world_mut()
//             .commands()
//             .run_system_cached_with(install_planet, loaded);
//         app.world_mut().flush();
//         let world = app.world();
//         assert_eq!(world.resource::<Civs>().len(), 1);
//         assert_eq!(world.resource::<Civs>()[0].id, id);
//         assert_eq!(world.resource::<Events>().find_exodus(), Some(id));
//         assert_eq!(world.resource::<CycleCache>().domain[p].unwrap().0, id);
//         assert_eq!(
//             world.resource::<CycleCache>().settlement_cr.sides(),
//             planet.sides()
//         );
//         assert_eq!(world.resource::<Planet>().cycles, 0);
//         assert_eq!(world.resource::<Resources>().material, res.material);
//     }
// }
