use crate::buildings::structure::{Structure, StructureAttrs};
use crate::civilization::civ::Settlement;
use crate::terrain::biome::Biome;
use crate::world::{Animals, Tile};
mod convert;
mod overlay;
mod picking;
mod terrain;

use crate::draw::convert::StructureVisuals;

use super::*;

pub(crate) use convert::TileWorld;

use bevy::{ecs::entity::EntityHashSet, prelude::*, sprite::Anchor};
use geom::Coords;
pub(crate) use overlay::ColorMaterials;
use overlay::*;
pub(crate) use picking::{TilePickingPlugin, TilePickingSystems};
use std::marker::PhantomData;
use strum::{AsRefStr, EnumIter};

pub(crate) const TILE_SIZE: f32 = 48.0;
const PIECE_SIZE: f32 = TILE_SIZE / 2.0;

impl TileWorld for Coords {
    fn from_world(world: Vec2) -> Self {
        Self(
            (world.x / TILE_SIZE).floor() as i32,
            (world.y / TILE_SIZE).floor() as i32,
        )
    }

    fn origin(self) -> Transform {
        Transform::from_translation(
            (Vec2::new(self.0 as f32, self.1 as f32) * TILE_SIZE).extend(self.sort_depth()),
        )
    }

    fn sort_depth(self) -> f32 {
        -self.1 as f32 / 256.0
    }

    fn center(self, depth: f32) -> Transform {
        let origin = self.origin().translation.truncate();
        Transform::from_translation((origin + Vec2::splat(TILE_SIZE / 2.0)).extend(depth))
    }

    fn biome_corner(self, attrs: &crate::terrain::biome::BiomeAttrs) -> Transform {
        let offset = Vec2::new(((self.0 + 1) / 2) as f32, ((self.1 + 1) / 2) as f32);
        Transform::from_translation(
            ((offset + Vec2::splat(0.5)) * PIECE_SIZE).extend(attrs.z / 10.0),
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, AsRefStr, Default, EnumIter, States)]
pub enum Overlay {
    On(MapLayer),
    #[default]
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, AsRefStr, Default)]
pub enum MapLayer {
    #[default]
    Height,
    AirTemperature,
    Rainfall,
    Fertility,
    Biomass,
    BuriedCarbon,
}

#[derive(Clone, Copy, Debug)]
pub struct DrawPlugin;

/// TODO: SLOP: IS IT A RESOURCE OR A SUBSTATE. PICK ONE.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Resource, Hash, SubStates)]
#[source (GameState = GameState::InGame )]
pub struct DisplayOpts {
    pub animals: bool,
    pub cities: bool,
    pub city_icons: bool,
    pub structures: bool,
}

impl Default for DisplayOpts {
    fn default() -> Self {
        Self {
            animals: true,
            cities: true,
            city_icons: false,
            structures: true,
        }
    }
}

impl Plugin for DrawPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(OverlayPlugin)
            .init_resource::<DisplayOpts>()
            .init_resource::<ZoomLevel>()
            .init_state::<Overlay>();
        // .add_observer(redraw_terrain)
        // .add_observer(redraw_structure)
        // .add_observer(redraw_icon)
        // .add_observer(redraw_animal)
        // .add_observer(redraw_event)
        // .add_observer(redraw_overlay)
    }
}

#[derive(Resource, Clone, Copy, PartialEq, Eq, Default, Debug, EnumIter)]
pub enum ZoomLevel {
    Far, // ortho.scale = 1.5
    #[default]
    Normal, // 1.0
    Near, // 0.75
    Closest, // 0.5
}

impl ZoomLevel {
    pub fn scale(self) -> f32 {
        match self {
            Self::Far => 1.5,
            Self::Normal => 1.0,
            Self::Near => 0.75,
            Self::Closest => 0.5,
        }
    }
}

const Z_ANIMAL: f32 = 400.0;
const Z_TILE_EVENT: f32 = 500.0;
const Z_OVERLAY: f32 = 800.0;

/// Position of a tile in the presentation hierarchy, including wrapped copies.
#[derive(SceneComponent, Clone, Debug, PartialEq, Eq, Default)]
#[require(Transform, Visibility, Children)]
struct TilePosition {
    pos: Coords,
    render_ghosts: EntityHashSet,
}

impl TilePosition {
    fn scene() -> impl Scene {
        bsn! {
                Sprite{
                    color: Color::NONE,
                    custom_size: Vec2::splat(TILE_SIZE)
                }
                Anchor::BOTTOM_LEFT
                Pickable::default()
            //    Children [ {TerrainLayer::batch()} ]
        }
    }
}

pub(crate) trait VisualLayer: Send + Sync + Sized + 'static {}

/// Stable owner of a layer's render components.
#[derive(Component)]
#[require(Transform, Visibility = Visibility::Hidden)]
pub(crate) struct Visual<L: VisualLayer>(PhantomData<L>);

impl<L: VisualLayer> Visual<L> {
    pub(crate) const fn new() -> Self {
        Self(PhantomData)
    }
}

/// Triggered on a `TilePosition` view entity to refresh its layers.
#[derive(EntityEvent)]
struct Redraw {
    entity: Entity,
}

fn request_redraws<C: Component>(positions: Query<Entity, With<C>>, mut commands: Commands) {
    for entity in &positions {
        commands.trigger(Redraw { entity });
    }
}

fn structure_scene(
    structure: Structure,
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    attrs: StructureAttrs,
    settlement: Option<&Settlement>,
    biome: Biome,
) -> impl Scene {
    let atlas = bevy::image::TextureAtlasTemplate {
        index: attrs.frame(settlement, biome),
        layout: layout.into(),
    };
    let placement = attrs.placement();
    bsn! { structure Sprite { image: {image}, texture_atlas: {Some(atlas)} } placement }
}

fn icon_scene(
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    placement: Transform,
) -> impl Scene {
    let atlas = bevy::image::TextureAtlasTemplate {
        layout: layout.into(),
        index: 2,
    };
    bsn! { Sprite { image: {image}, texture_atlas: {Some(atlas)} } placement }

    // let (_, settlement, attrs) = structure_context(params, tile, settlement, opts, has_exodus)?;
    // let settlement = settlement.filter(|_| opts.city_icons)?;
    // let sprite = &animal_textures[&settlement.id].sprite(2);
    // let placement = attrs.placement();
    // let offset = texture.icon_placement();
    // bsn! {
    //     sprite
    //  Transform::from_translation(
    //         (placement.translation.xy() + offset.translation.xy()).extend(offset.translation.z),
    //     )
    //     ActiveAnimation
    //     Saturation
    // }
}

fn animal_visible(
    opts: &DisplayOpts,
    tile: &Tile,
    settlement: Option<&Settlement>,
    animals: Option<&Animals>,
    has_vehicle_or_troop: bool,
) -> bool {
    todo!("structure is now a Settlement component");
    // if !opts.animals {
    //     return false;
    // }
    // let structure_visible = if settlement.is_some() {
    //     opts.cities
    // } else {
    //     tile.structure.is_some() && opts.structures
    // };
    // !structure_visible
    //     && !has_vehicle_or_troop
    //     && animals.is_some_and(|animals| largest_animal(animals).is_some())
}

fn animal_scene(
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    frame: usize,
    biome: Biome,
) -> impl Scene {
    let atlas = bevy::image::TextureAtlasTemplate {
        layout: layout.into(),
        index: frame,
    };
    let color = Color::srgba(1.0, 1.0, 1.0, if biome == Biome::Ocean { 0.7 } else { 1.0 });
    let placement = Coords(0, 0).center(Z_ANIMAL);
    bsn! { Sprite { image: {image}, texture_atlas: {Some(atlas)}, color: {color} } placement }

    // let texture = &animal_textures[largest_animal(animals?)?];
    // let animation = AnimatedTexture {
    //     speed: AnimatedTextureSpeed::Slow,
    //     n_frame: 2,
    //     start: 0,
    // };
    // let mut sprite = texture.sprite(animation.index(counter.slow));
    // sprite.color = Color::srgba(
    //     1.0,
    //     1.0,
    //     1.0,
    //     if tile.biome == Biome::Ocean { 0.7 } else { 1.0 },
    // );
    // Some(SpriteVisual {
    //     sprite,
    //     transform: Coords(0, 0).center(Z_ANIMAL),
    //     animation: Some(animation),
    //     desaturation: Some(desaturation.0.clone()),
    // })
}
