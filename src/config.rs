use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::AudioConfig;
use crate::manage_planet::ManageConfig;
use crate::platform::WindowConfig;
use crate::screen::ScreenConfig;
use crate::text_assets::TextConfig;
use crate::ui::UiConfig;

pub const CONF_FILE_NAME: &str = "conf.toml";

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

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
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
                Self::default()
            }
        };
        crate::text_assets::set_lang(conf.text.lang);
        conf
    }
}
