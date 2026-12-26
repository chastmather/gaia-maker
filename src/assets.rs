//! Native Bevy asset loading for the text files used by the game.

use bevy::asset::LoadedFolder;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_common_assets::ron::RonAssetPlugin;
use bevy_kira_audio::AudioSource;
use serde::Deserialize;
use std::collections::BTreeMap;
use strum::AsRefStr;

use crate::GameState;
use crate::audio::MusicListAsset;
use crate::gz::GunzipBin;

#[derive(Clone, Copy, Debug)]
pub struct AssetsPlugin;

/// Keep each requested RON asset alive until its module installs the resource.
#[derive(Resource, Default)]
struct LoadingAssets(Vec<UntypedHandle>);

pub(crate) fn ron_asset<T: Asset + serde::de::DeserializeOwned>(
    app: &mut App,
    path: &'static str,
) -> Handle<T> {
    let (_, extension) = path.split_once('.').expect("RON asset extension");
    app.add_plugins(RonAssetPlugin::<T>::new(&[extension]));
    let handle = app.world().resource::<AssetServer>().load::<T>(path);
    app.init_resource::<LoadingAssets>()
        .world_mut()
        .resource_mut::<LoadingAssets>()
        .0
        .push(handle.clone().untyped());
    handle
}

pub(crate) fn ron_resource<T: Asset + Resource + Clone + serde::de::DeserializeOwned>(
    app: &mut App,
    path: &'static str,
) {
    let handle = ron_asset::<T>(app, path);
    app.add_systems(
        OnExit(GameState::AssetLoading),
        move |assets: Res<Assets<T>>, mut commands: Commands| {
            commands.insert_resource(assets.get(&handle).expect(path).clone());
        },
    );
}

#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
#[serde(transparent)]
pub struct CreditsAsset(pub BTreeMap<CreditSection, Vec<String>>);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Deserialize, AsRefStr)]
pub enum CreditSection {
    Developer,
    #[strum(serialize = "Background Illustration")]
    BackgroundIllustration,
    #[strum(serialize = "BGM")]
    Bgm,
}

#[derive(Debug, Default, Resource)]
pub struct SoundEffectSources {
    pub sound_effects: HashMap<String, Handle<AudioSource>>,
}

#[derive(Resource)]
struct AssetHandles {
    credits: Handle<CreditsAsset>,
    music: Handle<MusicListAsset>,
    font: Handle<GunzipBin>,
    ui: Handle<LoadedFolder>,
    se: Handle<LoadedFolder>,
    text_en: Handle<LoadedFolder>,
    text_ja: Handle<LoadedFolder>,
}

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PlanetAssetsPlugin)
            .add_plugins(RonAssetPlugin::<MusicListAsset>::new(&["music.ron"]))
            .add_plugins(RonAssetPlugin::<CreditsAsset>::new(&["credits.ron"]))
            .init_resource::<SoundEffectSources>()
            .add_systems(OnEnter(GameState::AssetLoading), load_asset_handles)
            .add_systems(
                Update,
                (
                    install_ui_textures,
                    install_translation_texts,
                    install_sound_effects,
                    enter_main_menu,
                )
                    .run_if(
                        in_state(GameState::AssetLoading)
                            .and_then(planet_assets_ready)
                            .and_then(all_ready),
                    ),
            )
            .add_systems(
                OnExit(GameState::AssetLoading),
                (
                    crate::text_assets::set_text_global,
                    crate::audio::set_music_list,
                ),
            );
    }
}

fn load_asset_handles(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(AssetHandles {
        credits: server.load("list.credits.ron"),
        music: server.load("music/list.music.ron"),
        font: server.load("fonts/Mplus2-SemiBold.otf.gz"),
        ui: server.load_folder("ui"),
        se: server.load_folder("se"),
        text_en: server.load_folder("text/en"),
        text_ja: server.load_folder("text/ja"),
    });
}

fn planet_assets_ready(
    server: Res<AssetServer>,
    folders: Res<PlanetFolders>,
    loading: Res<LoadingAssets>,
) -> bool {
    server.is_loaded_with_dependencies(folders.start_planets.id())
        && server.is_loaded_with_dependencies(folders.animals.id())
        && loading
            .0
            .iter()
            .all(|handle| server.is_loaded_with_dependencies(handle.id()))
}

fn all_ready(server: Res<AssetServer>, handles: Res<AssetHandles>) -> bool {
    [
        handles.credits.id().untyped(),
        handles.music.id().untyped(),
        handles.font.id().untyped(),
        handles.ui.id().untyped(),
        handles.se.id().untyped(),
        handles.text_en.id().untyped(),
        handles.text_ja.id().untyped(),
    ]
    .into_iter()
    .all(|id| server.is_loaded_with_dependencies(id))
}

fn install_ui_textures(
    mut commands: Commands,
    handles: Res<AssetHandles>,
    planet_folders: Res<PlanetFolders>,
    folders: Res<Assets<LoadedFolder>>,
) {
    commands.insert_resource(crate::ui::UiTextures {
        font: handles.font.clone(),
        ui_imgs: typed_handles_by_path::<Image>(&folders, &handles.ui),
        start_planet: handles_by_path(&folders, &planet_folders.start_planets),
        animal_imgs: handles_by_path(&folders, &planet_folders.animals),
        textures: HashMap::default(),
    });
}

fn install_translation_texts(
    mut commands: Commands,
    handles: Res<AssetHandles>,
    folders: Res<Assets<LoadedFolder>>,
) {
    commands.insert_resource(crate::text_assets::TranslationTexts {
        en: folder_handles(&folders, &handles.text_en).to_vec(),
        ja: folder_handles(&folders, &handles.text_ja).to_vec(),
    });
}

fn install_sound_effects(
    mut commands: Commands,
    handles: Res<AssetHandles>,
    folders: Res<Assets<LoadedFolder>>,
) {
    commands.insert_resource(SoundEffectSources {
        sound_effects: typed_handles_by_path::<AudioSource>(&folders, &handles.se),
    });
}

fn enter_main_menu(mut next_state: ResMut<NextState<GameState>>) {
    next_state.set(GameState::MainMenu);
}

fn folder_handles<'a>(
    folders: &'a Assets<LoadedFolder>,
    handle: &Handle<LoadedFolder>,
) -> &'a [UntypedHandle] {
    folders
        .get(handle)
        .map(|folder| folder.handles.as_slice())
        .unwrap_or_default()
}

fn handles_by_path(
    folders: &Assets<LoadedFolder>,
    handle: &Handle<LoadedFolder>,
) -> HashMap<String, UntypedHandle> {
    folder_handles(folders, handle)
        .iter()
        .filter_map(|handle| Some((handle.path()?.to_string(), handle.clone())))
        .collect()
}

fn typed_handles_by_path<T: Asset>(
    folders: &Assets<LoadedFolder>,
    handle: &Handle<LoadedFolder>,
) -> HashMap<String, Handle<T>> {
    folder_handles(folders, handle)
        .iter()
        .filter_map(|handle| {
            let path = handle.path()?.to_string();
            let typed = handle.clone().try_typed::<T>().ok()?;
            Some((path, typed))
        })
        .collect()
}

pub(crate) struct PlanetAssetsPlugin;

#[derive(Resource)]
pub(super) struct PlanetFolders {
    pub start_planets: Handle<LoadedFolder>,
    pub animals: Handle<LoadedFolder>,
}

impl Plugin for PlanetAssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            crate::buildings::structure::assets,
            crate::ecology::animal::assets,
            crate::climate::atmosphere::assets,
            crate::terrain::biome::assets,
            crate::civilization::civ::assets,
            crate::civilization::civ_energy::assets,
            crate::climate::heat_transfer::assets,
            crate::terrain::map_generator::assets,
            crate::reporting::monitoring::assets,
            crate::sim::new::assets,
            crate::sim::resources::assets,
            crate::reporting::stat::assets,
            crate::events::assets,
            crate::civilization::war::assets,
            crate::climate::water::assets,
        ))
        .add_systems(
            OnEnter(crate::GameState::AssetLoading),
            |mut commands: Commands, server: Res<AssetServer>| {
                commands.insert_resource(PlanetFolders {
                    start_planets: server.load_folder("start_planets"),
                    animals: server.load_folder("animals"),
                });
            },
        );
    }
}

/// Load the game's planet assets once for native headless simulations.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_planet_assets() -> App {
    use crate::GameState;
    use bevy::{
        asset::{AssetApp, AssetPlugin},
        image::{CompressedImageFormats, ImageLoader, ImagePlugin},
        state::app::StatesPlugin,
    };

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        ImagePlugin::default(),
        StatesPlugin,
    ))
    .register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE))
    .init_state::<GameState>()
    .add_plugins(PlanetAssetsPlugin)
    .add_systems(
        Update,
        enter_main_menu.run_if(in_state(GameState::AssetLoading).and_then(planet_assets_ready)),
    );
    app.finish();
    app.cleanup();
    let start = std::time::Instant::now();
    while app.world().resource::<State<GameState>>().get() != &GameState::MainMenu {
        app.update();
        assert!(
            start.elapsed().as_secs() < 3,
            "timed out loading planet assets"
        );
        std::thread::yield_now();
    }
    app
}
