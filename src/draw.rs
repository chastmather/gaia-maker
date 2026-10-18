//! Rendering bridge from the planet simulation to ECS views.
//!
//! The simulation stores tiles in [`Planet::map`] (`Array2d<Tile>`), not as
//! entities. [`PlanetSimulation`] owns the work that turns updated planet data
//! into view children: after a cycle it attaches one [`TileView`] per visible,
//! unwrapped tile position and reconciles that tile's visual children.
//!
//! ```text
//! PlanetView                    state-scoped root, despawned on state exit
//! └── TileView                  one per visible, unwrapped tile position
//!     ├── terrain pieces        normal and mono variants
//!     ├── structure sprite      normal and mono variants
//!     ├── icon sprite           normal and mono variants
//!     ├── animal sprite         normal and mono variants
//!     ├── event sprite          normal and mono variants
//!     └── overlay mesh          one per non-`None` overlay layer
//! ```
//!
//! The planet determines the children, so the planet's update cycle attaches
//! them. The child set is a function of the current state: switching overlay
//! layer adds the mono children and removes the normal ones, attaches the active
//! overlay mesh, and drops it again on `None`. `DisplayOpts` works the same way,
//! so a tile only has the children it currently needs.
//!
//! ## Viewport residency
//!
//! `InScreenTileRange` controls which tile entities exist. That is entity
//! residency, not rendering: Bevy frustum-culls off-screen sprites and meshes.
//! Residency stays viewport-sized because the map wraps horizontally. Tiles near
//! the seam are placed at unwrapped viewport coordinates so the same planet tile
//! is drawn on both sides of the seam; mirroring the whole map would multiply the
//! child count. See [`PlanetView::sync_visible_tiles`].
//!
//! ## REVIEW (dirty, uncommitted)
//!
//! This module is part of the in-progress ECS render-bridge migration left dirty
//! for review:
//! - choose viewport-exact residency vs. chunked/whole-map retention;
//! - `screen_refresh_rate` is still serialized and shown in preferences but no
//!   longer limits rendering;
//! - decide whether terrain should remain one hierarchy of corner sprites or
//!   become a tilemap/mesh;
//! - review whether replacing children on state changes is preferable to
//!   pre-attaching variants and toggling visibility.

mod convert;
#[cfg(test)]
mod tests;

use self::convert::{StructureVisuals, TextureVisuals, TileWorld};
use crate::overlay::{ColorMaterials, OverlayLayerKind};
use crate::screen::InScreenTileRange;
use crate::{GameState, assets::*};
use crate::{GameSystemSet, planet::*};
use arrayvec::ArrayVec;
use bevy::ecs::schedule::SystemCondition;
use bevy::ecs::system::SystemParam;
use bevy::prelude::State;
use bevy::prelude::*;
use geom::{Coords, Direction, RectIter};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct DrawPlugin;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Resource)]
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
        // REVIEW(item 5): `State<GameState>` is included here because the view
        // root is also spawned by `OnEnter(Running)`. Confirm whether both are
        // needed or one is redundant.
        app.init_resource::<DisplayOpts>()
            .init_resource::<AnimationCounter>()
            .add_systems(Startup, init_tile_meshes)
            .add_systems(OnEnter(GameState::Running), PlanetView::spawn)
            .add_systems(
                Update,
                (
                    PlanetView::sync_visible_tiles.run_if(
                        in_state(GameState::Running).and_then(
                            resource_changed::<Planet>
                                .or_eager(resource_changed::<InScreenTileRange>)
                                .or_eager(resource_changed::<State<GameState>>),
                        ),
                    ),
                    attach_tile_children.run_if(
                        in_state(GameState::Running).and_then(
                            resource_changed::<Planet>
                                .or_eager(resource_changed::<InScreenTileRange>)
                                .or_eager(state_changed::<OverlayLayerKind>)
                                .or_eager(resource_changed::<DisplayOpts>)
                                .or_eager(resource_changed::<State<GameState>>),
                        ),
                    ),
                    AnimatedTexture::update.run_if(in_state(GameState::Running).and_then(
                        bevy::time::common_conditions::on_timer(std::time::Duration::from_millis(
                            500,
                        )),
                    )),
                )
                    .chain()
                    .in_set(GameSystemSet::Draw),
            );
    }
}

#[derive(Resource)]
pub(crate) struct TileMeshes(Handle<Mesh>);

fn init_tile_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(TileMeshes(meshes.add(Rectangle::new(TILE_SIZE, TILE_SIZE))));
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum AnimatedTextureSpeed {
    Fast,
    Slow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Component)]
struct AnimatedTexture {
    speed: AnimatedTextureSpeed,
    n_frame: u8,
    start: u8,
    monochrome_shift: u8,
    monochrome: bool,
}

#[derive(Debug, Default, Resource)]
pub(crate) struct AnimationCounter {
    fast: usize,
    slow: usize,
}

const CORNERS: [Coords; 4] = [Coords(-1, -1), Coords(-1, 1), Coords(1, 1), Coords(1, -1)];

const CORNER_PIECE_GRID: [(usize, usize); 4] = [(0, 1), (0, 0), (1, 0), (1, 1)];

const Z_ANIMAL: f32 = 400.0;
const Z_TILE_EVENT: f32 = 500.0;
const Z_OVERLAY: f32 = 800.0;

/// The state-scoped owner of the visible tile hierarchy.
#[derive(Component)]
#[require(Transform, Visibility)]
struct PlanetView;

impl PlanetView {
    fn spawn(mut commands: Commands) {
        commands.spawn((Self, DespawnOnExit(GameState::Running)));
    }

    /// Add tiles entering the viewport and despawn tiles leaving it.
    ///
    /// REVIEW(item 1): viewport-exact residency. Bevy culls rendering; this
    /// exists to bound entity count and to provide the unwrapped positions the
    /// horizontal wrap seam needs. Decide whether to keep this or move to chunk
    /// retention/whole-map residency.
    fn sync_visible_tiles(
        mut commands: Commands,
        root: Single<Entity, With<Self>>,
        planet: Res<Planet>,
        range: Res<InScreenTileRange>,
        tiles: Query<(Entity, &TileView)>,
    ) {
        let converter = CoordsConverter::new(&planet);
        let mut existing: HashMap<_, _> = tiles
            .iter()
            .map(|(entity, tile)| ((tile.pos.0, tile.pos.1), entity))
            .collect();
        for pos in RectIter::new(range.from, range.to) {
            if converter.conv(pos).is_some() && existing.remove(&(pos.0, pos.1)).is_none() {
                commands.spawn((
                    TileView { pos },
                    pos.origin(),
                    Visibility::Inherited,
                    ChildOf(*root),
                ));
            }
        }
        for entity in existing.into_values() {
            commands.entity(entity).despawn();
        }
    }
}

/// One visible tile. Visual children are attached by [`attach_tile_children`].
#[derive(Component)]
#[require(Transform, Visibility)]
pub(crate) struct TileView {
    pos: Coords,
}

/// Stable identity of one visual child, used to reconcile attachments.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Component)]
pub(crate) enum VisualKey {
    Terrain { index: usize, mono: bool },
    Structure { mono: bool },
    Icon { mono: bool },
    Animal { mono: bool },
    Event { mono: bool },
    Overlay(OverlayLayerKind),
}

/// A desired child: either a sprite slot or one overlay layer mesh.
enum VisualSpec {
    Sprite {
        sprite: Sprite,
        transform: Transform,
        animation: Option<AnimatedTexture>,
    },
    Overlay {
        mesh: Handle<Mesh>,
        material: Handle<ColorMaterial>,
    },
}

impl VisualSpec {
    fn spawn(self, commands: &mut Commands, parent: Entity, key: VisualKey) {
        match self {
            Self::Sprite {
                sprite,
                transform,
                animation,
            } => {
                let mut entity = commands.spawn((
                    sprite,
                    transform,
                    Visibility::Inherited,
                    ChildOf(parent),
                    key,
                ));
                if let Some(animation) = animation {
                    entity.insert(animation);
                }
            }
            Self::Overlay { mesh, material } => {
                commands.spawn((
                    Mesh2d(mesh),
                    MeshMaterial2d(material),
                    Coords(0, 0).center(Z_OVERLAY),
                    Visibility::Inherited,
                    ChildOf(parent),
                    key,
                ));
            }
        }
    }

    /// Refresh an attached child in place. `insert_if_neq` leaves the child
    /// untouched when the planet produced the same value.
    fn refresh(self, commands: &mut Commands, entity: Entity) {
        match self {
            Self::Sprite {
                sprite,
                transform,
                animation,
                ..
            } => {
                let mut entity = commands.entity(entity);
                entity.insert_if_neq(sprite).insert_if_neq(transform);
                if let Some(animation) = animation {
                    entity.insert_if_neq(animation);
                } else {
                    entity.remove::<AnimatedTexture>();
                }
            }
            Self::Overlay { material, .. } => {
                commands.entity(entity).insert_if_neq(MeshMaterial2d(material));
            }
        }
    }
}

/// Attach the visual children the planet determines for every visible tile.
///
/// This is registered at the end of [`crate::planet::PlanetSimulation`] and,
/// for action-time planet updates and viewport changes, in `Update`.
pub(crate) fn attach_tile_children(
    mut commands: Commands,
    planet: Res<Planet>,
    assets: VisualAssets,
    meshes: Res<TileMeshes>,
    range: Res<InScreenTileRange>,
    layer: Res<State<OverlayLayerKind>>,
    opts: Res<DisplayOpts>,
    counter: Res<AnimationCounter>,
    tiles: Query<(Entity, &TileView, Option<&Children>)>,
    keys: Query<&VisualKey>,
) {
    let converter = CoordsConverter::new(&planet);
    let layers = BiomeLayers::new(&planet, &assets.params, &range);
    let state = *layer.get();

    for (tile_entity, view, children) in &tiles {
        let p = converter
            .conv(view.pos)
            .expect("visible tile must belong to the planet");
        let tile = &planet.map[p];
        // TODO: is this effectively global state or no?
        let mut desired: Vec<(VisualKey, VisualSpec)> = Vec::new();

        layers
            .pieces(&planet, p, &assets, state != OverlayLayerKind::None)
            .into_iter()
            .enumerate()
            .for_each(|(index, piece)| {
                desired.push((
                    VisualKey::Terrain {
                        index,
                        mono: state != OverlayLayerKind::None,
                    },
                    piece.into(),
                ));
            });

        let (structure, icon) =
            assets.structure(tile, view.pos.1, &opts, state != OverlayLayerKind::None);
        if let Some(structure) = structure {
            desired.push((
                VisualKey::Structure {
                    mono: state != OverlayLayerKind::None,
                },
                structure.into(),
            ));
        }
        if let Some(icon) = icon {
            desired.push((
                VisualKey::Icon {
                    mono: state != OverlayLayerKind::None,
                },
                icon.into(),
            ));
        }
        if let Some(animal) = assets.animal(tile, &opts, state != OverlayLayerKind::None, &counter)
        {
            desired.push((
                VisualKey::Animal {
                    mono: state != OverlayLayerKind::None,
                },
                animal.into(),
            ));
        }
        if let Some(event) = assets.event(tile, state != OverlayLayerKind::None, &counter) {
            desired.push((
                VisualKey::Event {
                    mono: state != OverlayLayerKind::None,
                },
                event.into(),
            ));
        }

        if state != OverlayLayerKind::None {
            desired.push((
                VisualKey::Overlay(state),
                VisualSpec::Overlay {
                    mesh: meshes.0.clone(),
                    material: assets.colors.get_handle(&planet, p, state, &assets.params),
                },
            ));
        }

        let existing: Vec<(Entity, VisualKey)> = children
            .into_iter()
            .flat_map(|children| children.iter())
            .filter_map(|child| keys.get(child).ok().map(|key| (child, *key)))
            .collect();

        let keep: Vec<VisualKey> = desired.iter().map(|(key, _)| *key).collect();
        for (key, spec) in desired {
            match existing.iter().find(|(_, existing)| *existing == key) {
                Some((entity, _)) => spec.refresh(&mut commands, *entity),
                None => spec.spawn(&mut commands, tile_entity, key),
            }
        }
        for (child, key) in existing {
            if !keep.contains(&key) {
                commands.entity(child).despawn();
            }
        }
    }
}

/// Render components for one visual slot; these values are never cached outside ECS.
struct SpriteVisual {
    sprite: Sprite,
    transform: Transform,
    animation: Option<AnimatedTexture>,
}

impl From<(Sprite, Transform)> for SpriteVisual {
    fn from((sprite, transform): (Sprite, Transform)) -> Self {
        Self {
            sprite,
            transform,
            animation: None,
        }
    }
}

impl From<SpriteVisual> for VisualSpec {
    fn from(val: SpriteVisual) -> Self {
        VisualSpec::Sprite {
            sprite: val.sprite,
            transform: val.transform,
            animation: val.animation,
        }
    }
}

#[derive(SystemParam)]
pub(crate) struct VisualAssets<'w> {
    params: Res<'w, Params>,
    biomes: Res<'w, BiomeTextures>,
    structures: Res<'w, StructureTextures>,
    textures: Res<'w, TextureHandles>,
    colors: Res<'w, ColorMaterials>,
}

impl VisualAssets<'_> {
    fn structure(
        &self,
        tile: &Tile,
        row: i32,
        opts: &DisplayOpts,
        monochrome: bool,
    ) -> (Option<SpriteVisual>, Option<SpriteVisual>) {
        if let Some(structure) = &tile.structure
            && let settlement = match structure {
                Structure::Settlement(settlement) => {
                    if !opts.cities || tile.tile_events.contains(TileEventKind::Exodus) {
                        return (None, None);
                    }
                    Some(settlement)
                }
                _ if !opts.structures => return (None, None),
                _ => None,
            }
        {
            let kind = StructureKind::from(structure);
            let attrs = &self.params.structures[&kind];
            let placement = attrs.placement(row);
            let icon = settlement.filter(|_| opts.city_icons).map(|settlement| {
                let texture = &self.textures.animals[&settlement.id];
                let offset = texture.icon_placement(placement.translation.z);
                (
                    texture.sprite(2),
                    Transform::from_translation(placement.translation + offset.translation),
                )
                    .into()
            });
            let sprite = Sprite::from_atlas_image(
                self.structures.get(kind),
                TextureAtlas {
                    index: attrs.frame(settlement, tile.biome.is_sea(), monochrome),
                    layout: self.textures.structure_layouts[&kind].clone(),
                },
            );
            (Some((sprite, placement).into()), icon)
        } else {
            (None, None)
        }
    }

    fn animal(
        &self,
        tile: &Tile,
        opts: &DisplayOpts,
        monochrome: bool,
        counter: &AnimationCounter,
    ) -> Option<SpriteVisual> {
        if !opts.animals
            || match tile.structure {
                Some(Structure::Settlement(_)) => opts.cities,
                Some(_) => opts.structures,
                None => false,
            }
            || tile
                .tile_events
                .list()
                .iter()
                .any(|event| matches!(event, TileEvent::Vehicle { .. } | TileEvent::Troop { .. }))
        {
            return None;
        }
        let texture = &self.textures.animals[&tile.largest_animal()?.id];
        let animation = AnimatedTexture {
            speed: AnimatedTextureSpeed::Slow,
            n_frame: 2,
            start: 0,
            monochrome_shift: 3,
            monochrome,
        };
        let mut sprite = texture.sprite(animation.index(counter.slow));
        sprite.color = Color::srgba(
            1.0,
            1.0,
            1.0,
            if tile.biome == Biome::Ocean { 0.7 } else { 1.0 },
        );
        Some(SpriteVisual {
            sprite,
            transform: Coords(0, 0).center(Z_ANIMAL),
            animation: Some(animation),
        })
    }

    fn event(
        &self,
        tile: &Tile,
        monochrome: bool,
        counter: &AnimationCounter,
    ) -> Option<SpriteVisual> {
        let event = tile
            .tile_events
            .list()
            .iter()
            .filter(|event| event.draw_priority() > 0)
            .max_by_key(|event| event.draw_priority())?;
        let texture = self.textures.tile_animations.get(event.kind().as_ref())?;
        let mut animation = AnimatedTexture::from((event, tile));
        animation.monochrome = monochrome;
        Some(SpriteVisual {
            sprite: texture.sprite(animation.index(counter.fast)),
            transform: Coords(0, 0).center(Z_TILE_EVENT),
            animation: Some(animation),
        })
    }
}

struct BiomeLayers(HashMap<(i32, i32), ArrayVec<Biome, 9>>);

impl BiomeLayers {
    fn new(planet: &Planet, params: &Params, range: &InScreenTileRange) -> Self {
        let converter = CoordsConverter::new(planet);
        let mut layers = HashMap::new();
        for y in (range.from.1 - 1)..=(range.to.1 + 1) {
            for x in (range.from.0 - 1)..=(range.to.0 + 1) {
                let Some(p) = converter.conv(Coords(x, y)) else {
                    continue;
                };
                layers
                    .entry((p.0, p.1))
                    .or_insert_with(|| Self::at(planet, params, p));
            }
        }
        Self(layers)
    }

    fn at(planet: &Planet, params: &Params, p: Coords) -> ArrayVec<Biome, 9> {
        let converter = CoordsConverter::new(planet);
        let mut layers = ArrayVec::new();
        let biome = planet.map[p].biome;
        layers.push(biome);
        let z = params.biomes[&biome].z;
        for d in Direction::EIGHT_DIRS {
            let Some(q) = converter.conv(p + d.as_coords()) else {
                continue;
            };
            let neighbor = planet.map[q].biome;
            if params.biomes[&neighbor].z < z && !layers.contains(&neighbor) {
                layers.push(neighbor);
            }
        }
        layers
    }

    fn pieces(
        &self,
        planet: &Planet,
        p: Coords,
        assets: &VisualAssets,
        monochrome: bool,
    ) -> Vec<SpriteVisual> {
        let converter = CoordsConverter::new(planet);
        self.0[&(p.0, p.1)]
            .iter()
            .flat_map(|&biome| {
                let converter = &converter;
                CORNERS
                    .into_iter()
                    .zip(CORNER_PIECE_GRID)
                    .map(move |(corner, grid)| {
                        (
                            Sprite::from_atlas_image(
                                assets.biomes.get(biome),
                                TextureAtlas {
                                    index: self
                                        .piece_index(converter, p, biome, corner, grid, monochrome),
                                    layout: assets.textures.biome_layouts[&biome].clone(),
                                },
                            ),
                            corner.biome_corner(&assets.params.biomes[&biome]),
                        )
                            .into()
                    })
            })
            .collect()
    }

    fn piece_index(
        &self,
        converter: &CoordsConverter,
        p: Coords,
        biome: Biome,
        corner: Coords,
        grid: (usize, usize),
        monochrome: bool,
    ) -> usize {
        let contains = |pos| {
            converter.conv(pos).is_none_or(|q| {
                self.0
                    .get(&(q.0, q.1))
                    .is_some_and(|layers| layers.contains(&biome))
            })
        };
        let a = contains(p + (corner.0, 0));
        let b = contains(p + (0, corner.1));
        let c = contains(p + corner);
        let index = match (a, b, c) {
            (true, true, true) => 0,
            (true, false, _) => 1,
            (false, true, _) => 2,
            (false, false, _) => 3,
            (true, true, false) => 4,
        };
        let x = (index % 3) * 2 + grid.0;
        let y = (index / 3) * 2 + grid.1 + if monochrome { 4 } else { 0 };
        x + y * 6
    }
}
impl AnimatedTexture {
    fn index(&self, counter: usize) -> usize {
        self.start as usize
            + counter % self.n_frame as usize
            + if self.monochrome {
                self.monochrome_shift as usize
            } else {
                0
            }
    }
    fn update(
        mut counter: ResMut<AnimationCounter>,
        mut query: Query<(&AnimatedTexture, &mut Sprite)>,
    ) {
        counter.tick();

        for (animated_texture, sprite) in &mut query {
            let counter = match animated_texture.speed {
                AnimatedTextureSpeed::Fast => counter.fast,
                AnimatedTextureSpeed::Slow => counter.slow,
            };
            sprite
                .map_unchanged(|sprite| &mut sprite.texture_atlas.as_mut().unwrap().index)
                .set_if_neq(animated_texture.index(counter));
        }
    }
}
impl AnimationCounter {
    fn tick(&mut self) {
        self.fast = self.fast.wrapping_add(1);
        if self.fast.is_multiple_of(2) {
            self.slow = self.slow.wrapping_add(1);
        }
    }
}
impl From<(&TileEvent, &Tile)> for AnimatedTexture {
    fn from((tile_event, tile): (&TileEvent, &Tile)) -> Self {
        match tile_event {
            TileEvent::Vehicle {
                kind,
                age,
                direction,
                ..
            } => {
                let start = match kind {
                    VehicleKind::Ship => {
                        if *age <= CivilizationAge::Iron {
                            0
                        } else {
                            4
                        }
                    }
                    VehicleKind::AirPlane => 8,
                };
                let start = if direction.0 < 0 { start } else { start + 2 };
                AnimatedTexture {
                    speed: AnimatedTextureSpeed::Fast,
                    n_frame: 2,
                    monochrome_shift: 12,
                    start,
                    monochrome: false,
                }
            }
            TileEvent::Troop { age, .. } => {
                let mut start = 0;
                if tile.biome.is_sea() {
                    start += 2;
                }
                if *age >= CivilizationAge::Industrial {
                    start += 4;
                }
                AnimatedTexture {
                    speed: AnimatedTextureSpeed::Fast,
                    n_frame: 2,
                    monochrome_shift: 4,
                    start,
                    monochrome: false,
                }
            }
            TileEvent::NuclearExplosion { .. } => AnimatedTexture {
                speed: AnimatedTextureSpeed::Fast,
                n_frame: 3,
                monochrome_shift: 3,
                start: 0,
                monochrome: false,
            },
            _ => AnimatedTexture {
                speed: AnimatedTextureSpeed::Fast,
                n_frame: 2,
                monochrome_shift: 2,
                start: 0,
                monochrome: false,
            },
        }
    }
}
impl TileEvent {
    fn draw_priority(&self) -> usize {
        match self {
            TileEvent::Fire => 90,
            TileEvent::BlackDust { .. } => 10,
            TileEvent::AerosolInjection { .. } => 20,
            TileEvent::Plague { cured, .. } => {
                if *cured {
                    0
                } else {
                    31
                }
            }
            TileEvent::Vehicle { .. } => 40,
            TileEvent::Decadence { cured } => {
                if *cured {
                    0
                } else {
                    30
                }
            }
            TileEvent::War { .. } => 32,
            TileEvent::NuclearExplosion { .. } => 90,
            TileEvent::Troop { .. } => 41,
            TileEvent::Exodus { .. } => 90,
            TileEvent::VolcanicEruption { .. } => 90,
            TileEvent::SolarRay { .. } => 95,
        }
    }
}
