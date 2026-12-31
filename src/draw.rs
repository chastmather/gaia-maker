mod overlay;
mod picking;

use super::*;
use overlay::*;

pub(crate) use convert::TileWorld;
pub(crate) use overlay::ColorMaterials;
pub(crate) use picking::{TilePickingPlugin, TilePickingSystems};

use bevy::{ecs::entity::EntityHashSet, sprite::Anchor};
use geom::Coords;
use strum::{AsRefStr, EnumIter};

use std::marker::PhantomData;

pub(crate) const TILE_SIZE: f32 = 48.0;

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
}

#[derive(States, Clone, Copy, PartialEq, Eq, Hash, Debug, AsRefStr, Default, EnumIter)]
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
                Pickable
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

pub(super) trait TileWorld {
    fn from_world(world: Vec2) -> Self;
    fn origin(self) -> Transform;
    fn sort_depth(self) -> f32;
    fn center(self, depth: f32) -> Transform;
}
