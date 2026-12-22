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
                finish_loading.run_if(in_state(GameState::AssetLoading)),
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

pub(crate) fn planet_assets_ready(world: &World) -> bool {
    let server = world.resource::<AssetServer>();
    let folders = world.resource::<PlanetFolders>();
    server.is_loaded_with_dependencies(folders.start_planets.id())
        && server.is_loaded_with_dependencies(folders.animals.id())
        && world
            .resource::<LoadingAssets>()
            .0
            .iter()
            .all(|handle| server.is_loaded_with_dependencies(handle.id()))
}

fn finish_loading(world: &mut World) {
    let handles = world.resource::<AssetHandles>();
    let folder_ids = [
        handles.ui.id().untyped(),
        handles.se.id().untyped(),
        handles.text_en.id().untyped(),
        handles.text_ja.id().untyped(),
    ];
    let asset_ids = [
        handles.credits.id().untyped(),
        handles.music.id().untyped(),
        handles.font.id().untyped(),
    ];
    let ready = {
        let server = world.resource::<AssetServer>();
        asset_ids.iter().all(|&id| {
            server.is_loaded(id) && server.recursive_dependency_load_state(id).is_loaded()
        }) && folder_ids.iter().all(|&id| {
            server
                .get_recursive_dependency_load_state(id)
                .is_some_and(|state| state.is_loaded())
        })
    };
    if !ready || !planet_assets_ready(world) {
        return;
    }

    let folders = world.resource::<PlanetFolders>();
    let start_planets_handle = folders.start_planets.clone();
    let animals_handle = folders.animals.clone();
    let ui_handle = handles.ui.clone();
    let se_handle = handles.se.clone();
    let text_en_handle = handles.text_en.clone();
    let text_ja_handle = handles.text_ja.clone();
    let font_handle = handles.font.clone();

    let ui_handles = folder_handles(world, &ui_handle);
    let mut ui_imgs = HashMap::new();
    let mut start_planet_imgs = HashMap::new();
    for handle in folder_handles(world, &start_planets_handle) {
        if let Some(path) = handle.path() {
            start_planet_imgs.insert(path.to_string(), handle);
        }
    }
    let mut animal_imgs = HashMap::new();
    for handle in folder_handles(world, &animals_handle) {
        if let Some(path) = handle.path() {
            animal_imgs.insert(path.to_string(), handle);
        }
    }
    for handle in ui_handles {
        if let Ok(typed) = handle.clone().try_typed::<Image>()
            && let Some(path) = handle.path()
        {
            ui_imgs.insert(path.to_string(), typed);
        }
    }
    world.insert_resource(crate::ui::UiTextures {
        font: font_handle,
        ui_imgs,
        start_planet: start_planet_imgs,
        animal_imgs,
        textures: HashMap::default(),
    });

    world.insert_resource(crate::text_assets::TranslationTexts {
        en: folder_handles(world, &text_en_handle),
        ja: folder_handles(world, &text_ja_handle),
    });

    let mut sound_effects = HashMap::new();
    for handle in folder_handles(world, &se_handle) {
        if let Ok(typed) = handle.clone().try_typed::<AudioSource>()
            && let Some(path) = handle.path()
        {
            sound_effects.insert(path.to_string(), typed);
        }
    }
    world.insert_resource(SoundEffectSources { sound_effects });

    world
        .resource_mut::<NextState<GameState>>()
        .set(GameState::MainMenu);
}

fn folder_handles(world: &World, handle: &Handle<LoadedFolder>) -> Vec<UntypedHandle> {
    world
        .resource::<Assets<LoadedFolder>>()
        .get(handle)
        .map(|folder| folder.handles.clone())
        .unwrap_or_default()
}

pub(crate) struct PlanetAssetsPlugin;

#[derive(Resource)]
pub(crate) struct PlanetFolders {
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
    .add_plugins(PlanetAssetsPlugin);
    app.finish();
    app.cleanup();
    let start = std::time::Instant::now();
    loop {
        app.update();
        if crate::assets::planet_assets_ready(app.world()) {
            break;
        }
        assert!(
            start.elapsed().as_secs() < 3,
            "timed out loading planet assets"
        );
        std::thread::yield_now();
    }
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::MainMenu);
    app.update();
    app
}
