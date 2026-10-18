use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter};

use crate::GameState;
use crate::{assets::UiAssets, text_assets::Lang};

pub const CONF_FILE_NAME: &str = "conf.toml";

#[derive(Clone, Copy, Debug)]
pub struct ConfigPlugin;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, SystemSet)]
pub struct ConfigLoadSystemSet;

impl Plugin for ConfigPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ConfigChange>()
            .add_plugins(bevy_common_assets::toml::TomlAssetPlugin::<Config>::new(&[
                "conf.toml",
            ]))
            .add_systems(Update, on_change)
            .add_systems(
                OnExit(GameState::AssetLoading),
                load_conf.in_set(ConfigLoadSystemSet),
            );
    }
}

fn on_change(mut er_conf_change: MessageReader<ConfigChange>, conf: Option<Res<Config>>) {
    if let Some(conf) = conf
        && er_conf_change.read().last().is_some()
    {
        let conf = toml::to_string(&*conf).unwrap();
        if let Err(e) = crate::platform::write_data_file(CONF_FILE_NAME, &conf) {
            log::error!("cannot save conf: {}", e);
        }
        log::info!("conf saved");
    }
}

fn load_conf(mut command: Commands, ui_assets: Res<UiAssets>, conf: Res<Assets<Config>>) {
    let conf = match crate::platform::read_data_file(CONF_FILE_NAME)
        .and_then(|data| anyhow::Context::context(toml::from_str(&data), "deserialize conf"))
    {
        Ok(conf) => conf,
        Err(e) => {
            log::info!("cannot load config: {}", e);
            conf.get(&ui_assets.default_conf).unwrap().clone()
        }
    };
    let conf = crate::platform::modify_conf(conf);
    crate::text_assets::set_lang(conf.lang);
    command.insert_resource(conf);
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Asset, Resource, TypePath)]
pub struct Config {
    pub lang: Lang,
    pub camera_move_speed: f32,
    pub ui: UiConf,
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
    pub window: Option<WindowConf>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Reflect)]
pub struct UiConf {
    pub scale_factor: f32,
    pub font_scale: f32,
    pub reports_in_list: usize,
    pub min_sidebar_width: f32,
}

#[derive(Clone, PartialEq, Debug)]
#[derive(Serialize, Deserialize, Asset, Resource, TypePath)]
pub struct WindowConf {
    pub size: (u32, u32),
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

#[derive(Clone, Copy, Debug, Message)]
pub struct ConfigChange;

impl Default for ConfigChange {
    fn default() -> Self {
        ConfigChange
    }
}
