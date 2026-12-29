#![allow(clippy::comparison_chain, clippy::manual_is_multiple_of)]

use tile_geom as geom;

#[macro_use]
mod tools;
#[macro_use]
mod text_assets;

mod achievement_save;
mod action;
mod assets;
mod audio;
mod config;
mod draw;
mod gz;
mod manage_planet;
mod platform;
mod saveload;
mod screen;
mod text;
mod time;
mod title_screen;
mod tutorial;
mod ui;

pub mod buildings;
pub mod civilization;
pub mod climate;
pub mod ecology;
pub mod events;
pub mod reporting;
pub mod sim;
mod support;
pub mod terrain;
pub mod world;

use std::path::PathBuf;

use bevy::{
    platform::collections::*,
    prelude::*,
    window::{PresentMode, WindowResolution},
    winit::WinitSettings,
};
use clap::Parser;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter};

const APP_NAME: &str = concat!("Gaia Maker v", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Parser, Debug)]
#[clap(author, about, version)]
struct Args {
    /// Specify the number of threads used to run this game
    #[arg(long, default_value_t = 4)]
    num_threads: usize,
    /// Log file path
    #[arg(long)]
    log_file: Option<PathBuf>,
    #[arg(long)]
    launcher_port: Option<u16>,
}

/// Builds the game app.
pub fn build() -> App {
    let (preferred, _, audio, screen, ui, manage, window_config, window) = configure();

    let default_plugins = DefaultPlugins
        .set(bevy::log::LogPlugin {
            custom_layer: crate::platform::log_plugin_custom_layer,
            ..default()
        })
        .set(TaskPoolPlugin {
            task_pool_options: TaskPoolOptions::with_num_threads(4),
        })
        .set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        });
    #[cfg(test)]
    let default_plugins = default_plugins.disable::<bevy::winit::WinitPlugin>();

    let mut app = App::new();
    app.init_resource::<text_assets::TextConfig>()
        .insert_resource(audio)
        .insert_resource(screen)
        .insert_resource(ui)
        .insert_resource(manage)
        .insert_resource(window_config.unwrap_or_else(|| preferred.into()))
        .add_plugins(AssetPlugin)
        .add_plugins(default_plugins)
        .insert_resource(SpritePickingSettings {
            picking_mode: SpritePickingMode::BoundingBox,
            require_markers: true,
        })
        .add_plugins(bevy::diagnostic::FrameTimeDiagnosticsPlugin::default())
        .add_plugins(gz::GzPlugin)
        .add_plugins(text_assets::TextAssetsPlugin)
        .init_state::<GameState>()
        .add_plugins(config::ConfigPlugin)
        .add_plugins(assets::AssetsPlugin)
        .add_plugins(screen::ScreenPlugin)
        .add_plugins(audio::GameAudioPlugin)
        .add_plugins(title_screen::TitleScreenPlugin)
        .add_plugins(draw::DrawPlugin)
        .init_resource::<world::Planet>()
        .init_resource::<sim::CycleCache>()
        .add_plugins(draw::TilePickingPlugin)
        .add_plugins(action::ActionPlugin)
        .add_plugins(sim::simulation::SimulationPlugin)
        .add_plugins(manage_planet::ManagePlanetPlugin)
        .add_plugins(ui::UiPlugin)
        .add_plugins(achievement_save::AchievementPlugin)
        .insert_resource(WinitSettings::game())
        .init_resource::<GameSpeed>();
    app
}

fn configure() -> (
    platform::PreferredWindowResolution,
    text_assets::TextConfig,
    audio::AudioConfig,
    screen::ScreenConfig,
    ui::UiConfig,
    manage_planet::ManageConfig,
    Option<platform::WindowConfig>,
    Window,
) {
    let config = config::Config::load();
    let preferred = platform::PreferredWindowResolution::get(config.window.as_ref());
    let config::Config {
        text,
        audio,
        screen,
        ui,
        manage,
        window: window_config,
    } = config;

    let mut window = Window {
        title: APP_NAME.into(),
        present_mode: PresentMode::Fifo,
        canvas: Some("#game-screen".into()),
        ..default()
    };
    window.resolution = WindowResolution::new(preferred.size.0 as u32, preferred.size.1 as u32);
    if preferred.maximized {
        window.set_maximized(true);
    }
    (
        preferred,
        text,
        audio,
        screen,
        ui,
        manage,
        window_config,
        window,
    )
}

/// Builds and runs the game.
pub fn run(mut app: App) -> AppExit {
    app.run()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, States)]
pub enum GameState {
    #[default]
    AssetLoading,
    MainMenu,
    InGame,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Resource)]
pub enum GameSpeed {
    #[default]
    Paused,
    Slow,
    Medium,
    Fast,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, SystemSet)]
pub enum GameSystemSet {
    Draw,
}

struct AssetPlugin;

impl Plugin for AssetPlugin {
    // #[cfg(feature = "asset_tar")]
    // fn build(&self, app: &mut App) {
    //     use std::path::PathBuf;
    //     #[cfg(feature = "deb")]
    //     fn asset_file_path() -> PathBuf {
    //         let current_exe = std::env::current_exe().expect("cannot get current exe path");
    //         let usr_dir = current_exe
    //             .parent()
    //             .expect("cannot get usr directory path")
    //             .parent()
    //             .expect("cannot get usr directory path");
    //         usr_dir.join("share/games/gaia-maker/assets.tar.gz")
    //     }
    //     #[cfg(all(not(feature = "deb"), not(target_arch = "wasm32")))]
    //     fn asset_file_path() -> PathBuf {
    //         let current_exe = std::env::current_exe().expect("cannot get current exe path");
    //         let dir = current_exe.parent().expect("invalid current exe path");
    //         dir.join("assets.tar.gz")
    //     }
    //     #[cfg(all(not(feature = "deb"), target_arch = "wasm32"))]
    //     fn asset_file_path() -> PathBuf {
    //         "assets.tar".into()
    //     }

    //     app.add_plugins(bevy_asset_tar::AssetTarPlugin {
    //         archive_files: vec![asset_file_path()],
    //         addon_directories: platform::addon_directory(),
    //         ..Default::default()
    //     });
    // }

    // #[cfg(not(feature = "asset_tar"))]
    fn build(&self, _app: &mut App) {}
}
