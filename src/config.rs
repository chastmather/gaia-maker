use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter};

use crate::text_assets::Lang;

pub const CONF_FILE_NAME: &str = "conf.toml";

const DEFAULT_CONF: &str = include_str!("../assets/default.conf.toml");

#[derive(Clone, Copy, Debug)]
pub struct ConfigPlugin;

impl Plugin for ConfigPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Config>().add_systems(
            Update,
            (
                crate::platform::window_resize,
                on_change.run_if(resource_changed::<Config>),
            )
                .chain(),
        );
    }
}

fn on_change(conf: Res<Config>) {
    // `init_resource` inserting the resource also counts as a change; don't rewrite it.
    if conf.is_added() {
        return;
    }

    let conf = toml::to_string(&*conf).unwrap();
    if let Err(e) = crate::platform::write_data_file(CONF_FILE_NAME, &conf) {
        log::error!("cannot save conf: {}", e);
    }
    log::info!("conf saved");
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Resource)]
pub struct Config {
    pub lang: Lang,
    pub camera_move_speed: f32,
    pub ui: UiConfig,
    pub autosave_enabled: bool,
    pub autosave_cycle_duration: u64,
    pub autosave_max_files: usize,
    pub manual_max_files: usize,
    pub report_lifespan: u64,
    pub screen_refresh_rate: HighLow3,
    pub show_fps: bool,
    pub sound_effect_volume: u8,
    pub bgm_volume: u8,
    pub slow_speed_sim_duration_ms: u64,
    pub medium_speed_sim_duration_ms: u64,
    pub window: Option<WindowConfig>,
}

impl Config {
    pub fn load() -> Self {
        let conf = match crate::platform::read_data_file(CONF_FILE_NAME)
            .and_then(|data| toml::from_str(&data).context("deserialize config error"))
        {
            Ok(conf) => conf,
            Err(e) => {
                log::info!("cannot load config: {}", e);
                toml::from_str(DEFAULT_CONF).expect("invalid default config")
            }
        };
        let conf = crate::platform::modify_conf(conf);
        crate::text_assets::set_lang(conf.lang);
        conf
    }
}

impl FromWorld for Config {
    fn from_world(_world: &mut World) -> Self {
        Self::load()
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Reflect)]
pub struct UiConfig {
    pub scale_factor: f32,
    pub font_scale: f32,
    pub reports_in_list: usize,
    pub min_sidebar_width: f32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct WindowConfig {
    pub size: (usize, usize),
    #[serde(default)]
    pub maximized: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[derive(Serialize, Deserialize, AsRefStr, EnumIter)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
pub enum HighLow3 {
    Low,
    Medium,
    High,
}
