use std::sync::OnceLock;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::AudioConfig;
use crate::manage_planet::ManageConfig;
use crate::platform::WindowConfig;
use crate::screen::ScreenConfig;
use crate::text_assets::TextConfig;
use crate::ui::UiConfig;

pub const CONF_FILE_NAME: &str = "conf.toml";

const DEFAULT_CONF: &str = include_str!("../assets/default.conf.toml");

#[derive(Clone, Copy, Debug)]
pub struct ConfigPlugin;

impl Plugin for ConfigPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (crate::platform::window_resize, save_config).chain(),
        );
    }
}

fn save_config(
    text: Res<TextConfig>,
    audio: Res<AudioConfig>,
    screen: Res<ScreenConfig>,
    ui: Res<UiConfig>,
    manage: Res<ManageConfig>,
    window: Res<WindowConfig>,
) {
    let changed = (text.is_changed() && !text.is_added())
        || (audio.is_changed() && !audio.is_added())
        || (screen.is_changed() && !screen.is_added())
        || (ui.is_changed() && !ui.is_added())
        || (manage.is_changed() && !manage.is_added())
        || (window.is_changed() && !window.is_added());
    if !changed {
        return;
    }

    let conf = Config {
        text: text.clone(),
        audio: audio.clone(),
        screen: screen.clone(),
        ui: ui.clone(),
        manage: manage.clone(),
        window: Some(window.clone()),
    };
    let conf = toml::to_string(&conf).unwrap();
    if let Err(e) = crate::platform::write_data_file(CONF_FILE_NAME, &conf) {
        log::error!("cannot save conf: {}", e);
    }
    log::info!("conf saved");
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Config {
    pub text: TextConfig,
    pub audio: AudioConfig,
    pub screen: ScreenConfig,
    pub ui: UiConfig,
    pub manage: ManageConfig,
    pub window: Option<WindowConfig>,
}

impl Config {
    pub fn load() -> Self {
        let conf: Self = match crate::platform::read_data_file(CONF_FILE_NAME)
            .and_then(|data| toml::from_str(&data).context("deserialize config error"))
        {
            Ok(conf) => conf,
            Err(e) => {
                log::info!("cannot load config: {}", e);
                toml::from_str(DEFAULT_CONF).expect("invalid default config")
            }
        };
        crate::text_assets::set_lang(conf.text.lang);
        conf
    }
}

static LOADED_CONFIG: OnceLock<Config> = OnceLock::new();

pub fn loaded_config() -> &'static Config {
    LOADED_CONFIG.get_or_init(Config::load)
}

impl FromWorld for TextConfig {
    fn from_world(_: &mut World) -> Self {
        loaded_config().text.clone()
    }
}

impl FromWorld for AudioConfig {
    fn from_world(_: &mut World) -> Self {
        loaded_config().audio.clone()
    }
}

impl FromWorld for ScreenConfig {
    fn from_world(_: &mut World) -> Self {
        loaded_config().screen.clone()
    }
}

impl FromWorld for UiConfig {
    fn from_world(_: &mut World) -> Self {
        loaded_config().ui.clone()
    }
}

impl FromWorld for ManageConfig {
    fn from_world(_: &mut World) -> Self {
        loaded_config().manage.clone()
    }
}

impl FromWorld for WindowConfig {
    fn from_world(_: &mut World) -> Self {
        loaded_config()
            .window
            .clone()
            .unwrap_or_else(|| crate::platform::PreferredWindowResolution::default().into())
    }
}
