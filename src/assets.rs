//! Loading and runtime assembly of game assets.
//!
//! RON assets are registered by filename suffix (`*.params.ron`, `*.biomes.ron`,
//! `*.structures.ron`, `*.start_planet.ron`, `*.animal.ron`, `*.music.ron`, and
//! `*.credits.ron`) and the RON asset wrappers are deserialize-only. Their schema
//! lives in `planet::defs`; `Params` is assembled from `planet.params.ron` plus
//! the separate biome, structure, start-planet, and animal assets.
//!
//! RON does not encode float width: the target Rust type selects `f32` or `f64`,
//! so changing a plain numeric field from one to the other does not require
//! editing the assets. The format contracts are field names, enum spellings,
//! fixed array lengths derived from enum `LEN` constants, and the units imposed
//! by serde adapters such as `Celsius` and `Percent`.
//!
//! `Atmosphere` and the rest of `Planet` are not asset types; their serde layout
//! is used by saves and benchmark fixtures instead.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_asset_loader::prelude::*;
use bevy_common_assets::ron::RonAssetPlugin;
use bevy_kira_audio::AudioSource;
use compact_str::CompactString;
use fnv::FnvHashMap;
use serde::Deserialize;
use serde_with::{DisplayFromStr, Same, serde_as};
use strum::{AsRefStr, IntoEnumIterator};

use crate::GameState;
use crate::audio::MusicListAsset;
use crate::gz::GunzipBin;
use crate::planet::*;

#[derive(Clone, Copy, Debug)]
pub struct AssetsPlugin;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, SystemSet)]
pub struct AssetsListSystemSet;

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(RonAssetPlugin::<ParamsAsset>::new(&["params.ron"]))
            .add_plugins(RonAssetPlugin::<BiomeAssetList>::new(&["biomes.ron"]))
            .add_plugins(RonAssetPlugin::<StructureAssetList>::new(&[
                "structures.ron",
            ]))
            .add_plugins(RonAssetPlugin::<StartPlanetAsset>::new(&[
                "start_planet.ron",
            ]))
            .add_plugins(RonAssetPlugin::<AnimalAsset>::new(&["animal.ron"]))
            .add_plugins(RonAssetPlugin::<MusicListAsset>::new(&["music.ron"]))
            .add_plugins(RonAssetPlugin::<CreditsAsset>::new(&["credits.ron"]))
            .add_loading_state(
                LoadingState::new(GameState::AssetLoading)
                    .continue_to_state(GameState::MainMenu)
                    .load_collection::<crate::text_assets::TranslationTexts>()
                    .load_collection::<PlanetAssetCollection>()
                    .load_collection::<UiAssets>()
                    .load_collection::<BiomeTextures>()
                    .load_collection::<StructureTextures>()
                    .load_collection::<SoundEffectSources>()
                    .load_collection::<MusicLists>()
                    .load_collection::<Credits>(),
            )
            .add_systems(
                OnExit(GameState::AssetLoading),
                (
                    init_asset_resources,
                    crate::text_assets::set_text_global,
                    crate::audio::set_music_list,
                )
                    .chain()
                    .in_set(AssetsListSystemSet),
            )
            .init_resource::<PlanetAssetCollection>();
    }
}

#[derive(Debug, Resource, AssetCollection)]
pub struct UiAssets {
    #[asset(path = "fonts/Mplus2-SemiBold.otf.gz")]
    pub font: Handle<GunzipBin>,
    #[asset(path = "ui", collection(mapped, typed))]
    pub ui_imgs: HashMap<String, Handle<Image>>,
    #[asset(path = "start_planets", collection(mapped))]
    pub start_planet: HashMap<String, UntypedHandle>,
    #[asset(path = "animals", collection(mapped))]
    pub animal_imgs: HashMap<String, UntypedHandle>,
    #[asset(path = "ui/tile-colored.png")]
    pub tile_colored: Handle<Image>,
}

/// `assets/planet.params.ron`; a transparent wrapper over `Params`.
#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
#[serde(transparent)]
pub struct ParamsAsset(Params);

/// Biome attributes keyed by kebab-case name (`"temperate-forest"`).
///
/// The string key is asset-specific: `Biome` serializes as its numeric repr when
/// stored in `Planet`.
#[serde_as]
#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
#[serde(transparent)]
pub struct BiomeAssetList(
    #[serde_as(as = "FnvHashMap<DisplayFromStr, Same>")] FnvHashMap<Biome, BiomeAttrs>,
);

#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
#[serde(transparent)]
pub struct StructureAssetList(FnvHashMap<StructureKind, StructureAttrs>);

#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
#[serde(transparent)]
pub struct StartPlanetAsset(StartPlanet);

#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
#[serde(transparent)]
pub struct AnimalAsset(AnimalAttr);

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

/// Atlas layouts (or fully loaded textures) keyed by their domain type.
#[derive(Resource)]
pub(crate) struct TextureHandles<K, V = Handle<TextureAtlasLayout>>(FnvHashMap<K, V>);

impl<K, V> TextureHandles<K, V> {
    #[cfg(test)]
    pub(crate) fn new(handles: FnvHashMap<K, V>) -> Self {
        Self(handles)
    }
}

impl<K: Eq + std::hash::Hash, V> TextureHandles<K, V> {
    pub(crate) fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + std::hash::Hash + ?Sized,
    {
        self.0.get(key)
    }
}

impl<K: Eq + std::hash::Hash, V> std::ops::Index<&K> for TextureHandles<K, V> {
    type Output = V;

    fn index(&self, key: &K) -> &Self::Output {
        &self.0[key]
    }
}

// #[derive(Resource)]
// pub struct TextureHandles {
//     pub biome_layouts: FnvHashMap<Biome, Handle<TextureAtlasLayout>>,
//     pub structure_layouts: FnvHashMap<StructureKind, Handle<TextureAtlasLayout>>,
//     pub animals: HashMap<AnimalId, LoadedTexture>,
//     pub tile_animations: HashMap<CompactString, LoadedTexture>,
// }

#[derive(Clone, Debug)]
pub struct LoadedTexture {
    pub layout: Handle<TextureAtlasLayout>,
    pub image: Handle<Image>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Resource, AssetCollection, FromWorld)]
pub struct PlanetAssetCollection {
    #[asset(path = "planet.params.ron")]
    params: Handle<ParamsAsset>,
    #[asset(path = "biomes/list.biomes.ron")]
    biomes: Handle<BiomeAssetList>,
    #[asset(path = "structures/list.structures.ron")]
    structures: Handle<StructureAssetList>,
    #[asset(path = "start_planets", collection(mapped))]
    start_planet_handles: HashMap<String, UntypedHandle>,
    #[asset(path = "animals", collection(mapped))]
    animal_handles: HashMap<String, UntypedHandle>,
    #[asset(path = "tile_animations", collection(mapped, typed))]
    tile_animation_handles: HashMap<String, Handle<Image>>,
}

define_asset_list_from_enum! {
    #[asset(dir_path = "biomes")]
    #[asset(extension = "png")]
    pub struct BiomeTextures {
        pub textures: HashMap<Biome, Handle<Image>>,
    }
}

define_asset_list_from_enum! {
    #[asset(dir_path = "structures")]
    #[asset(extension = "png")]
    pub struct StructureTextures {
        pub textures: HashMap<StructureKind, Handle<Image>>,
    }
}

#[derive(Debug, Resource, AssetCollection)]
pub struct SoundEffectSources {
    #[asset(path = "se", collection(mapped, typed))]
    pub sound_effects: HashMap<String, Handle<AudioSource>>,
}

#[derive(Debug, Resource, AssetCollection)]
pub struct MusicLists {
    #[asset(path = "music/list.music.ron")]
    pub _list: Handle<MusicListAsset>,
}

#[derive(Debug, Resource, AssetCollection)]
pub struct Credits {
    #[asset(path = "list.credits.ron")]
    pub _list: Handle<CreditsAsset>,
}

impl FromWorld for TextureHandles<Biome> {
    fn from_world(world: &mut World) -> Self {
        let mut biome_texture_rects = HashMap::new();
        for j in 0..2 {
            for i in 0..3 {
                let x = (TILE_SIZE as u32 + 2) * i;
                let y = (TILE_SIZE as u32 + 2) * j;
                let rect_size = UVec2::new(PIECE_SIZE as u32, PIECE_SIZE as u32);
                biome_texture_rects.insert(
                    (i * 2, j * 2),
                    URect::from_center_size(
                        UVec2::new(x + 1 + PIECE_SIZE as u32 / 2, y + 1 + PIECE_SIZE as u32 / 2),
                        rect_size,
                    ),
                );
                biome_texture_rects.insert(
                    (i * 2 + 1, j * 2),
                    URect::from_center_size(
                        UVec2::new(
                            x + 1 + (PIECE_SIZE * 1.5) as u32,
                            y + 1 + PIECE_SIZE as u32 / 2,
                        ),
                        rect_size,
                    ),
                );
                biome_texture_rects.insert(
                    (i * 2, j * 2 + 1),
                    URect::from_center_size(
                        UVec2::new(
                            x + 1 + PIECE_SIZE as u32 / 2,
                            y + 1 + (PIECE_SIZE * 1.5) as u32,
                        ),
                        rect_size,
                    ),
                );
                biome_texture_rects.insert(
                    (i * 2 + 1, j * 2 + 1),
                    URect::from_center_size(
                        UVec2::new(
                            x + 1 + (PIECE_SIZE * 1.5) as u32,
                            y + 1 + (PIECE_SIZE * 1.5) as u32,
                        ),
                        rect_size,
                    ),
                );
            }
        }
        let mut texture_atlas_assets = world.resource_mut::<Assets<TextureAtlasLayout>>();
        let biomes = Biome::iter()
            .map(|biome| {
                let mut texture_atlas = TextureAtlasLayout::new_empty(UVec2::new(
                    (TILE_SIZE as u32 + 2) * 3,
                    (TILE_SIZE as u32 + 2) * 2,
                ));
                for j in 0..4 {
                    for i in 0..6 {
                        texture_atlas.add_texture(biome_texture_rects[&(i, j)]);
                    }
                }
                (biome, texture_atlas_assets.add(texture_atlas))
            })
            .collect();

        Self(biomes)
    }
}

impl FromWorld for TextureHandles<StructureKind> {
    fn from_world(world: &mut World) -> Self {
        let structure_asset_list = world.resource::<Assets<StructureAssetList>>();
        let collection = world.resource::<PlanetAssetCollection>();
        let structure_attrs = structure_asset_list
            .get(&collection.structures)
            .unwrap()
            .0
            .clone();

        let mut texture_atlas_assets = world.resource_mut::<Assets<TextureAtlasLayout>>();
        let structures = StructureKind::iter()
            .map(|structure| {
                let attrs = &structure_attrs[&structure];
                let texture_atlas = TextureAtlasLayout::from_grid(
                    UVec2::new(attrs.width as u32, attrs.height as u32),
                    attrs.columns as u32,
                    attrs.rows as u32,
                    None,
                    None,
                );

                (structure, texture_atlas_assets.add(texture_atlas))
            })
            .collect();

        Self(structures)
    }
}

impl FromWorld for Params {
    fn from_world(world: &mut World) -> Self {
        let collection = world.resource::<PlanetAssetCollection>();

        let mut params = world
            .resource::<Assets<ParamsAsset>>()
            .get(&collection.params)
            .unwrap()
            .clone()
            .0;
        params.biomes = world
            .resource::<Assets<BiomeAssetList>>()
            .get(&collection.biomes)
            .unwrap()
            .0
            .clone()
            .into();
        params.structures = world
            .resource::<Assets<StructureAssetList>>()
            .get(&collection.structures)
            .unwrap()
            .0
            .clone();

        // Start planets
        let start_planet_assets = world.resource::<Assets<StartPlanetAsset>>();
        for handle in collection.start_planet_handles.values() {
            if let Ok(handle) = handle.clone().try_typed::<StartPlanetAsset>() {
                let start_planet = start_planet_assets.get(&handle).cloned().unwrap().0;
                params.start_planets.push(start_planet);
            }
        }
        params
            .start_planets
            .sort_by(|a, b| match a.habitability.cmp(&b.habitability) {
                Ordering::Equal => a.id.cmp(&b.id),
                o => o,
            });

        // Animal attributes
        let animal_assets = world.resource::<Assets<AnimalAsset>>();
        for (path, handle) in &collection.animal_handles {
            let Some(animal_id) = animal_id_from_path(path) else {
                continue;
            };
            if let Ok(handle) = handle.clone().try_typed::<AnimalAsset>() {
                let animal = animal_assets.get(&handle).cloned().unwrap().0;
                params.animals.insert(animal_id, animal);
            }
        }

        params
    }
}

fn animal_id_from_path(path: &str) -> Option<AnimalId> {
    let animal_id = path
        .strip_prefix("animals/")
        .and_then(|s| s.split_once('.'))
        .expect("unexpected animal asset path")
        .0;
    match AnimalId::from(animal_id) {
        Ok(animal_id) => Some(animal_id),
        Err(e) => {
            log::warn!("invalid string \"{}\" for animal id: {}", animal_id, e);
            None
        }
    }
}

impl FromWorld for TextureHandles<AnimalId, LoadedTexture> {
    fn from_world(world: &mut World) -> Self {
        let image_handles: Vec<(AnimalId, Handle<Image>)> = {
            let collection = world.resource::<PlanetAssetCollection>();
            collection
                .animal_handles
                .iter()
                .filter_map(|(path, handle)| {
                    let animal_id = animal_id_from_path(path)?;
                    let handle = handle.clone().try_typed::<Image>().ok()?;
                    Some((animal_id, handle))
                })
                .collect()
        };

        let image_sizes: Vec<(AnimalId, Handle<Image>, u32, u32)> = {
            let images = world.resource::<Assets<Image>>();
            image_handles
                .into_iter()
                .map(|(animal_id, handle)| {
                    let image = images.get(&handle).unwrap();
                    (animal_id, handle, image.width() / 3, image.height())
                })
                .collect()
        };

        let mut texture_atlas_assets = world.resource_mut::<Assets<TextureAtlasLayout>>();
        let animals = image_sizes
            .into_iter()
            .map(|(animal_id, image, width, height)| {
                let layout = texture_atlas_assets.add(TextureAtlasLayout::from_grid(
                    UVec2::new(width, height),
                    3,
                    1,
                    None,
                    None,
                ));
                (
                    animal_id,
                    LoadedTexture {
                        layout,
                        image,
                        width,
                        height,
                    },
                )
            })
            .collect();

        Self(animals)
    }
}

impl FromWorld for TextureHandles<CompactString, LoadedTexture> {
    fn from_world(world: &mut World) -> Self {
        let image_handles: Vec<(CompactString, Handle<Image>)> = {
            let collection = world.resource::<PlanetAssetCollection>();
            collection
                .tile_animation_handles
                .iter()
                .map(|(path, handle)| {
                    let tile_animation_id: CompactString = path
                        .strip_prefix("tile_animations/")
                        .and_then(|s| s.split_once('.'))
                        .expect("unexpected tile animation asset path")
                        .0
                        .into();
                    (tile_animation_id, handle.clone())
                })
                .collect()
        };

        let image_sizes: Vec<(CompactString, Handle<Image>, u32, u32)> = {
            let images = world.resource::<Assets<Image>>();
            image_handles
                .into_iter()
                .map(|(tile_animation_id, handle)| {
                    let image = images.get(&handle).unwrap();
                    let nw = image.width() / TILE_SIZE as u32;
                    let nh = image.height() / TILE_SIZE as u32;
                    (tile_animation_id, handle, nw, nh)
                })
                .collect()
        };

        let mut texture_atlas_assets = world.resource_mut::<Assets<TextureAtlasLayout>>();
        let tile_animation_layout = texture_atlas_assets.add(TextureAtlasLayout::from_grid(
            UVec2::new(TILE_SIZE as u32, TILE_SIZE as u32),
            2,
            2,
            None,
            None,
        ));
        let tile_animations = image_sizes
            .into_iter()
            .map(|(tile_animation_id, image, nw, nh)| {
                let layout = if nw == 2 && nh == 2 {
                    tile_animation_layout.clone()
                } else {
                    texture_atlas_assets.add(TextureAtlasLayout::from_grid(
                        UVec2::new(TILE_SIZE as u32, TILE_SIZE as u32),
                        nw,
                        nh,
                        None,
                        None,
                    ))
                };
                (
                    tile_animation_id,
                    LoadedTexture {
                        layout,
                        image,
                        width: TILE_SIZE as u32,
                        height: TILE_SIZE as u32,
                    },
                )
            })
            .collect();

        Self(tile_animations)
    }
}

/// Initializes resources that are assembled from loaded assets.
///
/// The `FromWorld` implementations above read the loaded asset collections and
/// write texture atlas layouts, so they must run after asset loading completes.
fn init_asset_resources(world: &mut World) {
    world.init_resource::<TextureHandles<Biome>>();
    world.init_resource::<TextureHandles<StructureKind>>();
    world.init_resource::<Params>();
    world.init_resource::<TextureHandles<AnimalId, LoadedTexture>>();
    world.init_resource::<TextureHandles<CompactString, LoadedTexture>>();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded_asset<A: Asset + serde::de::DeserializeOwned>(
        world: &mut World,
        text: &str,
    ) -> Handle<A> {
        world.init_resource::<Assets<A>>();
        world
            .resource_mut::<Assets<A>>()
            .add(ron::from_str::<A>(text).unwrap())
    }

    #[test]
    fn loaded_assets_populate_simulation_params() {
        let mut world = World::new();
        let params = loaded_asset(&mut world, include_str!("../assets/planet.params.ron"));
        let biomes = loaded_asset(&mut world, include_str!("../assets/biomes/list.biomes.ron"));
        let structures = loaded_asset(
            &mut world,
            include_str!("../assets/structures/list.structures.ron"),
        );
        let start_planet = loaded_asset::<StartPlanetAsset>(
            &mut world,
            include_str!("../assets/start_planets/continental.start_planet.ron"),
        );
        let animal = loaded_asset::<AnimalAsset>(
            &mut world,
            include_str!("../assets/animals/fox.animal.ron"),
        );
        world.insert_resource(PlanetAssetCollection {
            params,
            biomes,
            structures,
            start_planet_handles: [(
                "start_planets/continental.start_planet.ron".into(),
                start_planet.untyped(),
            )]
            .into(),
            animal_handles: [("animals/fox.animal.ron".into(), animal.untyped())].into(),
            tile_animation_handles: default(),
        });
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<TextureAtlasLayout>>();

        init_asset_resources(&mut world);

        let params = world.resource::<Params>();
        assert_eq!(params.start_planets.len(), 1);
        assert_eq!(params.start_planets[0].id, "continental");
        assert_eq!(params.biomes.len(), Biome::iter().count());
        assert_eq!(params.structures.len(), StructureKind::iter().count());
        assert!(params.animals.contains_key(&AnimalId::from("fox").unwrap()));
        assert!(params.sim.secs_per_cycle > 0.0);
        let start = start_planet_to_start_params("continental", params);
        assert_eq!(start.basics.origin, "continental");
        assert!(start.basics.solar_constant > 0.0);
    }
}
