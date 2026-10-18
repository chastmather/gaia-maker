use std::time::Duration;

use bevy::prelude::*;

use crate::config::Config;
use crate::draw::UpdateDraw;
use crate::saveload::SavedTime;
use crate::screen::{Centering, HoverTile};
use crate::tutorial::{TUTORIAL_PLANET, TutorialState};
use crate::ui::{UiWindowsSystemSet, WindowsOpenState};
use crate::{GameSpeed, GameState, GameSystemSet, planet::*};

pub use crate::saveload::SaveState;

#[derive(Clone, Copy, Debug)]
pub struct ManagePlanetPlugin;

const GLOBAL_DATA_FILE_NAME: &str = "global.json";

#[derive(Clone, Default, Debug, Resource, serde::Serialize, serde::Deserialize)]
pub struct GlobalData {
    pub latest_save_dir_file: Option<(String, bool, u32)>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, Message)]
pub enum ManagePlanet {
    New(StartParams),
    Save {
        auto: bool,
        _new_name: Option<String>,
    },
    Load {
        sub_dir_name: String,
        auto: bool,
        n: u32,
    },
    Delete {
        sub_dir_name: String,
        all: bool,
        auto: bool,
        n: u32,
    },
}

#[derive(Clone, Default, Debug, Message)]
pub struct SwitchPlanet;

#[derive(Clone, Default, Debug, Message)]
pub struct GlobalDataChanged {
    pub app_exit_after_saved: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, SystemSet)]
pub struct ManagePlanetSystemSet;

impl Plugin for ManagePlanetPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ManagePlanet>()
            .add_message::<ManagePlanetError>()
            .add_message::<SwitchPlanet>()
            .add_message::<GlobalDataChanged>()
            .init_resource::<SaveState>()
            .add_systems(
                OnExit(GameState::AssetLoading),
                (load_global_data, set_save_state),
            )
            .add_systems(OnEnter(GameState::MainMenu), reset_save_state)
            .add_systems(
                OnEnter(GameState::Running),
                start_sim.in_set(GameSystemSet::StartSim),
            )
            .add_systems(
                FixedUpdate,
                update
                    .pipe(run_simulation)
                    .pipe(finish_simulation)
                    .run_if(in_state(GameState::Running)),
            )
            .add_systems(
                Update,
                manage_planet
                    .before(GameSystemSet::Draw)
                    .in_set(ManagePlanetSystemSet),
            )
            .add_systems(Update, save_global_data_on_changed)
            .add_systems(
                Update,
                crate::tutorial::update_tutorial
                    .run_if(in_state(GameState::Running))
                    .before(UiWindowsSystemSet),
            );
    }
}

fn load_global_data(mut command: Commands) {
    let global_data =
        match crate::platform::read_data_file(GLOBAL_DATA_FILE_NAME).and_then(|data| {
            anyhow::Context::context(serde_json::from_str(&data), "deserialize global data")
        }) {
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
    mut er_global_data_changed: MessageReader<GlobalDataChanged>,
    mut app_exit_events: MessageWriter<AppExit>,
    global_data: Option<Res<GlobalData>>,
) {
    let Some(global_data) = global_data else {
        return;
    };
    let mut changed = false;
    let mut exit = false;
    for c in er_global_data_changed.read() {
        changed = true;
        exit = c.app_exit_after_saved;
    }
    if changed {
        let s = serde_json::to_string(&*global_data).unwrap();
        if let Err(e) = crate::platform::write_data_file(GLOBAL_DATA_FILE_NAME, &s) {
            log::error!("cannot write global data: {:?}", e);
            return;
        }
        if exit {
            app_exit_events.write(AppExit::Success);
        }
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

fn start_sim(mut update_draw: ResMut<UpdateDraw>) {
    update_draw.update();
}

fn update(
    (mut planet, mut sim): (ResMut<Planet>, ResMut<Sim>),
    mut cache: ResMut<CycleCache>,
    params: Res<Params>,
    mut er_switch_planet: MessageReader<SwitchPlanet>,
    mut speed: ResMut<GameSpeed>,
    hover_tile: Query<&HoverTile>,
    time: Res<Time<Real>>,
    wos: Res<WindowsOpenState>,
    conf: Res<Config>,
    (mut last_advance_planet, mut last_frame, mut delay_counter): (
        Local<Duration>,
        Local<Duration>,
        Local<u8>,
    ),
) -> bool {
    if wos.save || wos.load || !wos.dialogs.is_empty() {
        return false;
    }

    if er_switch_planet.read().last().is_some() {
        *speed = GameSpeed::Paused;
        planet.update(&mut sim, &mut cache, &params);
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
        crate::planet::debug::clear_logs(
            hover_tile.single().ok().and_then(|hover_tile| hover_tile.0),
        );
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
    params: Res<Params>,
    conf: Res<Config>,
    time: Res<Time<Real>>,
    mut update_draw: ResMut<UpdateDraw>,
    mut ew_manage_planet: MessageWriter<ManagePlanet>,
    mut last_update_draw: Local<Duration>,
) {
    if !advance {
        return;
    }
    planet.monitor(&params, conf.report_lifespan);
    if conf.autosave_enabled && planet.cycles % conf.autosave_cycle_duration == 0 {
        ew_manage_planet.write(ManagePlanet::Save {
            auto: true,
            _new_name: None,
        });
    }

    let refresh_frame = match conf.screen_refresh_rate {
        crate::config::HighLow3::Low => 7,
        crate::config::HighLow3::Medium => 15,
        crate::config::HighLow3::High => 30,
    };
    let now = time.elapsed();
    if now - *last_update_draw > Duration::from_millis(1000 / refresh_frame) {
        *last_update_draw = now;
        update_draw.update();
    }
}

#[derive(Clone, Debug, Message)]
pub enum ManagePlanetError {
    Decode,
    Other,
}

fn manage_planet(
    mut command: Commands,
    mut er_manage_planet: MessageReader<ManagePlanet>,
    mut ew_manage_planet_error: MessageWriter<ManagePlanetError>,
    mut ew_switch_planet: MessageWriter<SwitchPlanet>,
    mut ew_global_data_changed: MessageWriter<GlobalDataChanged>,
    mut next_game_state: ResMut<NextState<GameState>>,
    mut ew_centering: MessageWriter<Centering>,
    planet: Option<Res<Planet>>,
    mut save_state: ResMut<SaveState>,
    res_maybe_initialized: (
        Option<Res<Params>>,
        Option<Res<Config>>,
        Option<ResMut<GlobalData>>,
    ),
) {
    let (Some(params), Some(conf), Some(mut global_data)) = res_maybe_initialized else {
        return;
    };

    let Some(e) = er_manage_planet.read().next() else {
        return;
    };
    let new_planet = match e {
        ManagePlanet::New(start_params) => {
            let mut planet = Planet::new(start_params, &params);
            let sub_dir_name = sanitize_filename::sanitize_with_options(
                &start_params.basics.name,
                sanitize_filename::Options {
                    truncate: true,
                    windows: true,
                    replacement: " ",
                },
            );
            let sub_dir_name = crate::saveload::check_save_dir_name_dup(&save_state, sub_dir_name);
            save_state
                .dirs
                .push_front((SavedTime::now(), sub_dir_name.clone()));
            save_state.change_current(&sub_dir_name, true);

            if planet.basics.origin == TUTORIAL_PLANET {
                save_state.save_file_metadata.tutorial_state = Some(TutorialState::default());
                planet.res.material = 8.0e+5; // Additional material for tutorial
            }

            if let Err(e) = crate::saveload::save_to(&planet, &mut save_state, true) {
                log::warn!("cannot save: {:?}", e);
            }

            global_data.latest_save_dir_file = Some((sub_dir_name, true, 1));
            ew_global_data_changed.write_default();

            Some(planet)
        }
        ManagePlanet::Save { auto, .. } => {
            let Some(planet) = planet else {
                log::warn!("cannot save without a loaded planet");
                ew_manage_planet_error.write(ManagePlanetError::Other);
                return;
            };
            match crate::saveload::save_to(&planet, &mut save_state, *auto) {
                Ok((save_sub_dir, n)) => {
                    global_data.latest_save_dir_file = Some((save_sub_dir, *auto, n));
                    crate::saveload::check_save_files_limit(&mut save_state, &conf);
                    ew_global_data_changed.write_default();
                }
                Err(e) => {
                    log::warn!("cannot save: {:?}", e);
                }
            }

            None
        }
        ManagePlanet::Load {
            sub_dir_name,
            auto,
            n,
        } => {
            let prev_save_sub_dir = save_state.current_save_sub_dir.clone();
            save_state.change_current(sub_dir_name, false);
            match crate::saveload::load_from(&save_state, *auto, *n) {
                Ok((planet, metadata)) => {
                    save_state.save_file_metadata = metadata;
                    Some(planet)
                }
                Err(e) => {
                    log::warn!("cannot load: {:?}", e);
                    let e = if e.is::<rmp_serde::decode::Error>() {
                        ManagePlanetError::Decode
                    } else {
                        ManagePlanetError::Other
                    };
                    ew_manage_planet_error.write(e);
                    save_state.change_current(&prev_save_sub_dir, false);
                    None
                }
            }
        }
        ManagePlanet::Delete {
            sub_dir_name,
            all,
            auto,
            n,
        } => {
            log::info!("delete {}, all={}, auto={} #{}", sub_dir_name, all, auto, n);
            if *all {
                if let Err(e) = crate::platform::delete_save_sub_dir(sub_dir_name) {
                    log::warn!("cannot delete save sub dir: {:?}", e);
                }
                save_state.auto_save_files.clear();
                save_state.manual_save_files.clear();
            } else {
                let file_name = crate::saveload::save_file_name(*auto, *n);
                log::info!("delete save file \"{}/{}\"", sub_dir_name, file_name);
                if let Err(e) = crate::platform::delete_savefile(sub_dir_name, &file_name) {
                    log::warn!("cannot delete save file: {:?}", e);
                }
                if *sub_dir_name == save_state.current_save_sub_dir {
                    if *auto {
                        save_state.auto_save_files.remove(n);
                    } else {
                        save_state.manual_save_files.remove(n);
                    }
                }
            }

            // If the sub dir has been deleted, remove from dirs list
            if save_state.auto_save_files.is_empty() && save_state.manual_save_files.is_empty() {
                save_state.dirs.retain(|(_, s)| s != sub_dir_name);
            }
            None
        }
    };

    if let Some(ref new_planet) = new_planet {
        ew_centering.write(Centering::from(new_planet));

        let sim = Sim::new(new_planet, &params);
        let cache = CycleCache::new(new_planet);
        command.insert_resource(sim);
        command.insert_resource(cache);
        command.insert_resource(new_planet.clone());

        ew_switch_planet.write_default();
        next_game_state.set(GameState::Running);
    }
}

impl From<&Planet> for Centering {
    fn from(value: &Planet) -> Self {
        Centering::new(Vec2::new(
            value.map.size().0 as f32 * TILE_SIZE / 2.0,
            value.map.size().1 as f32 * TILE_SIZE / 2.0,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gameplay_gates_cycles_and_emits_autosave_after_simulation() {
        let params = crate::planet::test_params();
        let planet = Planet::new(&params.default_start_params, &params);
        let sim = Sim::new(&planet, &params);
        let cache = CycleCache::new(&planet);
        let mut conf: Config = toml::from_str(include_str!("../assets/default.conf.toml")).unwrap();
        conf.autosave_enabled = true;
        conf.autosave_cycle_duration = 1;
        conf.slow_speed_sim_duration_ms = 10;
        let mut app = App::new();
        app.add_plugins(SimulationPlugin)
            .insert_resource(planet)
            .insert_resource(sim)
            .insert_resource(cache)
            .insert_resource(params)
            .insert_resource(conf)
            .init_resource::<GameSpeed>()
            .init_resource::<Time<Real>>()
            .init_resource::<WindowsOpenState>()
            .init_resource::<UpdateDraw>()
            .add_message::<SwitchPlanet>()
            .add_message::<ManagePlanet>()
            .add_systems(
                FixedUpdate,
                update.pipe(run_simulation).pipe(finish_simulation),
            );
        let step = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_millis(20));
            app.world_mut().run_schedule(FixedUpdate);
        };

        step(&mut app);
        assert_eq!(app.world().resource::<Planet>().cycles, 0);
        *app.world_mut().resource_mut::<GameSpeed>() = GameSpeed::Slow;
        app.world_mut().resource_mut::<WindowsOpenState>().save = true;
        step(&mut app);
        assert_eq!(app.world().resource::<Planet>().cycles, 0);
        app.world_mut().resource_mut::<WindowsOpenState>().save = false;
        // The first frame after a modal closes retains the existing frame-delay guard.
        step(&mut app);
        step(&mut app);
        assert_eq!(app.world().resource::<Planet>().cycles, 1);
        assert!(matches!(
            app.world_mut()
                .resource_mut::<Messages<ManagePlanet>>()
                .drain()
                .next(),
            Some(ManagePlanet::Save { auto: true, .. })
        ));

        app.world_mut().write_message(SwitchPlanet);
        step(&mut app);
        assert_eq!(*app.world().resource::<GameSpeed>(), GameSpeed::Paused);
        assert_eq!(app.world().resource::<Planet>().cycles, 1);
    }

    #[test]
    fn plugin_build_makes_save_state_available_to_systems() {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .add_plugins(ManagePlanetPlugin);

        assert!(app.world().contains_resource::<SaveState>());
        app.world_mut().resource_mut::<SaveState>().current_save_sub_dir = "test".into();
        // Run the main-menu entry system without touching save files.
        app.world_mut().run_schedule(OnEnter(GameState::MainMenu));
        assert!(
            app.world()
                .resource::<SaveState>()
                .current_save_sub_dir
                .is_empty()
        );
    }

    #[test]
    fn loaded_params_are_available_after_deferred_insertion() {
        fn load_params(mut commands: Commands) {
            let params: Params = ron::from_str(include_str!("../assets/planet.params.ron"))
                .expect("repository parameters must deserialize");
            commands.insert_resource(params);
        }

        fn consume_params(params: Res<Params>) {
            assert!(params.default_start_params.basics.radius > 0.0);
        }

        let mut app = App::new();
        app.add_systems(Update, (load_params, consume_params).chain());
        app.update();
        assert!(app.world().contains_resource::<Params>());
    }

    #[test]
    fn management_handles_requests_before_a_planet_exists() {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .add_plugins(ManagePlanetPlugin)
            .add_message::<Centering>()
            .insert_resource(
                ron::from_str::<Params>(include_str!("../assets/planet.params.ron")).unwrap(),
            )
            .insert_resource(
                toml::from_str::<Config>(include_str!("../assets/default.conf.toml")).unwrap(),
            )
            .init_resource::<GlobalData>();
        app.world_mut().write_message(ManagePlanet::Save {
            auto: false,
            _new_name: None,
        });

        // Exercise management directly to avoid filesystem-backed loading-state setup.
        let mut schedule = Schedule::default();
        schedule.add_systems(manage_planet);
        schedule.run(app.world_mut());

        assert!(!app.world().contains_resource::<Planet>());
        assert_eq!(
            app.world().resource::<Messages<ManagePlanetError>>().len(),
            1
        );
    }
}
