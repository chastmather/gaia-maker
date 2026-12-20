//! Observer-driven tile presentation. Only `bridge` reads the legacy planet resource.

mod bridge;
mod convert;
mod overlay;
mod picking;
mod terrain;
#[cfg(test)]
mod tests;

use crate::{GameState, assets::*};
use crate::{GameSystemSet, planet::*};
use bevy::ecs::{schedule::SystemCondition, system::EntityCommands};
use bevy::prelude::State;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::sprite_render::SpriteMaterial;
use compact_str::CompactString;
use convert::{StructureVisuals, TextureVisuals, TileWorld};
use geom::{Coords, CyclicMode};
pub(crate) use overlay::ColorMaterials;
use overlay::*;
pub(crate) use picking::{TilePickingPlugin, TilePickingSystems};
use std::marker::PhantomData;
use strum::{AsRefStr, EnumIter};
use terrain::{TerrainLayer, TerrainNeighborhood, TerrainPiece};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, AsRefStr, Default, EnumIter, States)]
pub enum Overlay {
    On,
    #[default]
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, AsRefStr, Default, EnumIter, SubStates)]
#[strum(serialize_all = "kebab-case")]
#[source (Overlay=Overlay::On)]
pub enum DrawMapLayer {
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
        app.init_resource::<DisplayOpts>()
            .init_resource::<TileEntities>()
            .init_resource::<ZoomLevel>()
            .init_state::<Overlay>()
            .add_sub_state::<DrawMapLayer>()
            .add_plugins((OverlayPlugin, bridge::PlanetBridgePlugin))
            .init_resource::<AnimationCounter>()
            .add_observer(TilePosition::attach)
            .add_observer(TilePosition::refresh)
            .add_observer(event_component_removed::<TileFire>)
            .add_observer(event_component_removed::<TileBlackDust>)
            .add_observer(event_component_removed::<TileAerosolInjection>)
            .add_observer(event_component_removed::<TilePlague>)
            .add_observer(event_component_removed::<TileVehicle>)
            .add_observer(event_component_removed::<TileDecadence>)
            .add_observer(event_component_removed::<TileWar>)
            .add_observer(event_component_removed::<TileNuclearExplosion>)
            .add_observer(event_component_removed::<TileTroop>)
            .add_observer(event_component_removed::<TileExodus>)
            .add_observer(event_component_removed::<TileVolcanicEruption>)
            .add_observer(event_component_removed::<TileSolarRay>)
            .add_observer(TerrainLayer::attach)
            .add_observer(TerrainPiece::attach)
            .add_observer(Visual::<StructureLayer>::attach)
            .add_observer(Visual::<IconLayer>::attach)
            .add_observer(Visual::<AnimalLayer>::attach)
            .add_observer(Visual::<EventLayer>::attach)
            .add_observer(Visual::<OverlayLayer>::attach)
            .add_systems(Startup, init_tile_meshes)
            .add_systems(OnEnter(GameState::InGame), PlanetView::spawn)
            .add_systems(
                Update,
                (
                    RefreshVisual::request.run_if(
                        resource_changed::<DisplayOpts>
                            .or_eager(resource_exists_and_changed::<Params>)
                            .or_eager(resource_changed::<TileEntities>)
                            .or_eager(state_changed::<DrawMapLayer>)
                            .or_eager(state_changed::<Overlay>),
                    ),
                    AnimationCounter::advance.run_if(bevy::time::common_conditions::on_timer(
                        std::time::Duration::from_millis(500),
                    )),
                )
                    .chain()
                    .after(bridge::PublishTiles)
                    .run_if(in_state(GameState::InGame))
                    .in_set(GameSystemSet::Draw),
            )
            .add_systems(
                Update,
                (sync_tile_changes, sync_event_changes)
                    .after(bridge::PublishTiles)
                    .run_if(in_state(GameState::InGame))
                    .in_set(GameSystemSet::Draw),
            );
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
}

#[derive(Debug, Default, Resource)]
pub(crate) struct AnimationCounter {
    fast: usize,
    slow: usize,
}

const Z_ANIMAL: f32 = 400.0;
const Z_TILE_EVENT: f32 = 500.0;
const Z_OVERLAY: f32 = 800.0;

/// State-scoped root of the planet presentation hierarchy. Its children are
/// one [`TilePosition`] per retained unwrapped coordinate. Each tile owns terrain
/// layers and the five object/overlay layers.
#[derive(Component)]
#[require(Transform, Visibility)]
struct PlanetView;

impl PlanetView {
    fn spawn(mut commands: Commands) {
        commands.spawn((Self, DespawnOnExit(GameState::InGame)));
    }
}

/// One map tile in the presentation hierarchy. Canonical state lives on the
/// tile entity referenced by `canonical`; this view entity and its wrapped
/// copies only reference it through [`TileEntities`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Transform, Visibility, Children)]
struct TilePosition {
    pos: Coords,
    canonical: Coords,
}

impl TilePosition {
    fn attach(on: On<Add<Self>>, mut commands: Commands) {
        commands
            .entity(on.entity)
            .observe(Self::refresh)
            .insert((
                Sprite::from_color(Color::NONE, Vec2::splat(TILE_SIZE)),
                Anchor::BOTTOM_LEFT,
                Pickable::default(),
            ))
            .with_children(|parent| {
                TerrainLayer::spawn(parent);
                parent.spawn((Visual::<StructureLayer>::new(), Sprite::default()));
                parent.spawn((Visual::<IconLayer>::new(), Sprite::default()));
                parent.spawn((Visual::<AnimalLayer>::new(), Sprite::default()));
                parent.spawn((Visual::<EventLayer>::new(), Sprite::default()));
                parent.spawn(Visual::<OverlayLayer>::new());
            });
    }

    fn refresh(
        on: On<Insert<TerrainNeighborhood>>,
        children: Query<&Children>,
        mut commands: Commands,
    ) {
        children.get(on.entity).into_iter().flatten().for_each(|child| {
            commands.trigger(RefreshVisual(*child));
        });
    }
}

/// Each layer attaches its own synchronization observer when its marker is added.
pub(crate) trait VisualLayer: Send + Sync + Sized + 'static {
    fn observe(owner: &mut EntityCommands);
}

#[derive(Component, Default)]
struct VisualOwner;

#[derive(EntityEvent)]
struct RefreshVisual(Entity);

impl RefreshVisual {
    // Resources do not have component lifecycle events. This system only
    // dispatches requests; the attached observers own all render mutations.
    fn request(owners: Query<Entity, With<VisualOwner>>, mut commands: Commands) {
        for entity in &owners {
            commands.trigger(Self(entity));
        }
    }
}

/// Stable owner of a layer's render components and attached observers.
#[derive(Component)]
#[require(Transform, Visibility = Visibility::Hidden, VisualOwner)]
pub(crate) struct Visual<L: VisualLayer>(PhantomData<L>);

impl<L: VisualLayer> Visual<L> {
    pub(crate) const fn new() -> Self {
        Self(PhantomData)
    }

    fn attach(on: On<Add<Self>>, mut commands: Commands) {
        let mut owner = commands.entity(on.entity);
        L::observe(&mut owner);
        owner.observe(Self::remove);
        // Initialize after attachment: the Add event that installed these
        // observers has already fired.
        owner.trigger(RefreshVisual);
    }

    fn remove(on: On<Remove<Self>>, mut commands: Commands) {
        if on.trigger().new_archetype.is_some() {
            commands
                .entity(on.entity)
                .insert_if_neq(Visibility::Hidden)
                .remove::<AnimatedTexture>();
        }
    }
}

/// Owns the structure sprite for one tile, including settlements.
pub(crate) struct StructureLayer;

/// Owns the optional city icon for one tile.
pub(crate) struct IconLayer;

/// Owns the animated animal sprite for one tile.
pub(crate) struct AnimalLayer;

/// Owns the highest-priority animated tile event sprite for one tile.
pub(crate) struct EventLayer;

/// Owns the colored overlay mesh for one tile while an overlay layer is active.
pub(crate) struct OverlayLayer;

impl VisualLayer for StructureLayer {
    fn observe(owner: &mut EntityCommands) {
        owner.observe(Self::sync);
    }
}

impl VisualLayer for IconLayer {
    fn observe(owner: &mut EntityCommands) {
        owner.observe(Self::sync);
    }
}

impl VisualLayer for AnimalLayer {
    fn observe(owner: &mut EntityCommands) {
        owner.observe(Self::sync).observe(AnimatedTexture::update);
    }
}

impl VisualLayer for EventLayer {
    fn observe(owner: &mut EntityCommands) {
        owner.observe(Self::sync).observe(AnimatedTexture::update);
    }
}

impl VisualLayer for OverlayLayer {
    fn observe(owner: &mut EntityCommands) {
        owner.observe(Self::sync);
    }
}

/// Render components for one visual slot; these values are never cached outside ECS.
pub(crate) struct SpriteVisual {
    sprite: Sprite,
    transform: Transform,
    animation: Option<AnimatedTexture>,
    desaturation: Option<Handle<DesaturationMaterial>>,
}

impl From<(Sprite, Transform)> for SpriteVisual {
    fn from((sprite, transform): (Sprite, Transform)) -> Self {
        Self {
            sprite,
            transform,
            animation: None,
            desaturation: None,
        }
    }
}

fn event_component_removed<T: Component>(
    on: On<Remove<T>>,
    index: Res<TileEntities>,
    positions: Query<(&TilePosition, &Children)>,
    mut commands: Commands,
) {
    let Some(coord) = index.coords(on.entity) else {
        return;
    };
    for (position, children) in &positions {
        if position.canonical == coord {
            for child in children.iter() {
                commands.trigger(RefreshVisual(child));
            }
        }
    }
}

fn sync_tile_changes(
    changed: Query<&TileCoords, Changed<Tile>>,
    mut positions: Query<(&TilePosition, &mut TerrainNeighborhood, &Children)>,
    index: Res<TileEntities>,
    tiles: Query<&Tile>,
    mut commands: Commands,
) {
    let changed: Vec<Coords> = changed.iter().map(|coords| coords.0).collect();
    if changed.is_empty() {
        return;
    }
    let size = index.sides();
    for (position, mut neighborhood, children) in positions.iter_mut() {
        let near = changed.iter().any(|changed| {
            let dx = (changed.0 - position.canonical.0).abs();
            let dx = dx.min(size.0 as i32 - dx);
            let dy = (changed.1 - position.canonical.1).abs();
            dx <= 2 && dy <= 2
        });
        if !near {
            continue;
        }
        let new_neighborhood = TerrainNeighborhood(std::array::from_fn(|y| {
            std::array::from_fn(|x| {
                CyclicMode::X
                    .convert_coords(size, position.canonical + (x as i32 - 2, y as i32 - 2))
                    .and_then(|neighbor| index.entity(neighbor))
                    .and_then(|entity| tiles.get(entity).ok().map(|tile| tile.biome))
            })
        }));
        if *neighborhood != new_neighborhood {
            *neighborhood = new_neighborhood;
        }
        for child in children.iter() {
            commands.trigger(RefreshVisual(child));
        }
    }
}

fn sync_event_changes(
    changed: Query<
        &TileCoords,
        Or<(
            Changed<TileFire>,
            Changed<TileBlackDust>,
            Changed<TileAerosolInjection>,
            Changed<TilePlague>,
            Changed<TileVehicle>,
            Changed<TileDecadence>,
            Changed<TileWar>,
            Changed<TileNuclearExplosion>,
            Changed<TileTroop>,
            Changed<TileExodus>,
            Changed<TileVolcanicEruption>,
            Changed<TileSolarRay>,
        )>,
    >,
    positions: Query<(&TilePosition, &Children)>,
    mut commands: Commands,
) {
    let changed: Vec<Coords> = changed.iter().map(|coords| coords.0).collect();
    if changed.is_empty() {
        return;
    }
    for (position, children) in &positions {
        if changed.contains(&position.canonical) {
            for child in children.iter() {
                commands.trigger(RefreshVisual(child));
            }
        }
    }
}

fn animal_visible(opts: &DisplayOpts, tile: &Tile, has_vehicle_or_troop: bool) -> bool {
    if !opts.animals {
        return false;
    }
    let structure_visible = match tile.structure {
        Some(Structure::Settlement(_)) => opts.cities,
        Some(_) => opts.structures,
        None => false,
    };
    !structure_visible && !has_vehicle_or_troop && tile.largest_animal().is_some()
}

impl SpriteVisual {
    fn refresh(visual: Option<Self>, mut owner: EntityCommands) {
        let Some(visual) = visual else {
            owner
                .insert_if_neq(Visibility::Hidden)
                .remove::<AnimatedTexture>();
            return;
        };
        owner
            .insert_if_neq(visual.sprite)
            .insert_if_neq(visual.transform)
            .insert_if_neq(Visibility::Inherited);
        if let Some(animation) = visual.animation {
            owner.insert_if_neq(animation);
        } else {
            owner.remove::<AnimatedTexture>();
        }
        if let Some(material) = visual.desaturation {
            owner.insert_if_neq(SpriteMaterial(material));
        } else {
            owner.remove::<SpriteMaterial<DesaturationMaterial>>();
        }
    }
}

impl StructureLayer {
    fn sync(
        on: On<RefreshVisual>,
        owners: Query<&ChildOf, With<Visual<Self>>>,
        positions: Query<&TilePosition>,
        index: Res<TileEntities>,
        tiles: Query<&Tile>,
        tile_events: TileEventsView,
        mut commands: Commands,
        opts: Res<DisplayOpts>,
        params: Res<Params>,
        structures: Res<StructureTextures>,
        layouts: Res<TextureHandles<StructureKind>>,
        desaturation: Res<DesaturationMaterialHandle>,
    ) {
        let Ok(parent) = owners.get(on.0) else {
            return;
        };
        let Ok(position) = positions.get(parent.parent()) else {
            return;
        };
        let Some(canonical) = index.entity(position.canonical) else {
            return;
        };
        let Ok(tile) = tiles.get(canonical) else {
            return;
        };
        SpriteVisual::refresh(
            structure_sprite(
                &params,
                &structures,
                &layouts,
                &desaturation,
                tile,
                position.pos.1,
                &opts,
                tile_events.has_exodus(canonical),
            ),
            commands.entity(on.0),
        );
    }
}

impl IconLayer {
    fn sync(
        on: On<RefreshVisual>,
        owners: Query<&ChildOf, With<Visual<Self>>>,
        positions: Query<&TilePosition>,
        index: Res<TileEntities>,
        tiles: Query<&Tile>,
        tile_events: TileEventsView,
        mut commands: Commands,
        opts: Res<DisplayOpts>,
        params: Res<Params>,
        animal_textures: Res<TextureHandles<AnimalId, LoadedTexture>>,
    ) {
        let Ok(parent) = owners.get(on.0) else {
            return;
        };
        let Ok(position) = positions.get(parent.parent()) else {
            return;
        };
        let Some(canonical) = index.entity(position.canonical) else {
            return;
        };
        let Ok(tile) = tiles.get(canonical) else {
            return;
        };
        SpriteVisual::refresh(
            icon_sprite(
                &params,
                &animal_textures,
                tile,
                position.pos.1,
                &opts,
                tile_events.has_exodus(canonical),
            ),
            commands.entity(on.0),
        );
    }
}

impl AnimalLayer {
    fn sync(
        on: On<RefreshVisual>,
        owners: Query<&ChildOf, With<Visual<Self>>>,
        positions: Query<&TilePosition>,
        index: Res<TileEntities>,
        tiles: Query<&Tile>,
        tile_events: TileEventsView,
        mut commands: Commands,
        opts: Res<DisplayOpts>,
        counter: Res<AnimationCounter>,
        animal_textures: Res<TextureHandles<AnimalId, LoadedTexture>>,
        desaturation: Res<DesaturationMaterialHandle>,
    ) {
        let Ok(parent) = owners.get(on.0) else {
            return;
        };
        let Ok(position) = positions.get(parent.parent()) else {
            return;
        };
        let Some(canonical) = index.entity(position.canonical) else {
            return;
        };
        let Ok(tile) = tiles.get(canonical) else {
            return;
        };
        let visual = animal_visible(&opts, tile, tile_events.has_vehicle_or_troop(canonical))
            .then(|| animal_sprite(&animal_textures, &desaturation, tile, &opts, &counter))
            .flatten();
        SpriteVisual::refresh(visual, commands.entity(on.0));
    }
}

impl EventLayer {
    fn sync(
        on: On<RefreshVisual>,
        owners: Query<&ChildOf, With<Visual<Self>>>,
        positions: Query<&TilePosition>,
        index: Res<TileEntities>,
        tiles: Query<&Tile>,
        tile_events: TileEventsView,
        mut commands: Commands,
        counter: Res<AnimationCounter>,
        textures: Res<TextureHandles<CompactString, LoadedTexture>>,
        desaturation: Res<DesaturationMaterialHandle>,
    ) {
        let Ok(parent) = owners.get(on.0) else {
            return;
        };
        let Ok(position) = positions.get(parent.parent()) else {
            return;
        };
        let Some(canonical) = index.entity(position.canonical) else {
            return;
        };
        let Ok(tile) = tiles.get(canonical) else {
            return;
        };
        SpriteVisual::refresh(
            event_sprite(
                &textures,
                &desaturation,
                tile,
                &counter,
                &tile_events,
                canonical,
            ),
            commands.entity(on.0),
        );
    }
}

impl OverlayLayer {
    fn sync(
        on: On<RefreshVisual>,
        owners: Query<&ChildOf, With<Visual<Self>>>,
        positions: Query<&TilePosition>,
        index: Res<TileEntities>,
        tiles: Query<&Tile>,
        mut commands: Commands,
        layer: Option<Res<State<DrawMapLayer>>>,
        meshes: Res<TileMeshes>,
        colors: Res<ColorMaterials>,
        params: Res<Params>,
    ) {
        let Ok(parent) = owners.get(on.0) else {
            return;
        };
        let Ok(position) = positions.get(parent.parent()) else {
            return;
        };
        let Some(canonical) = index.entity(position.canonical) else {
            return;
        };
        let Ok(tile) = tiles.get(canonical) else {
            return;
        };
        let mut owner = commands.entity(on.0);
        let Some(layer) = layer else {
            owner.insert_if_neq(Visibility::Hidden);
            return;
        };
        owner
            .insert_if_neq(Mesh2d(meshes.0.clone()))
            .insert_if_neq(MeshMaterial2d(colors.get_handle(
                tile,
                //       sea_level.0,
                *layer.get(),
                &params,
            )))
            .insert_if_neq(Coords(0, 0).center(Z_OVERLAY))
            .insert_if_neq(Visibility::Inherited);
    }
}

fn structure_context<'a>(
    params: &'a Params,
    tile: &'a Tile,
    opts: &DisplayOpts,
    has_exodus: bool,
) -> Option<(StructureKind, Option<&'a Settlement>, &'a StructureAttrs)> {
    let structure = tile.structure.as_ref()?;
    let settlement = match structure {
        Structure::Settlement(settlement) => {
            if !opts.cities || has_exodus {
                return None;
            }
            Some(settlement)
        }
        _ if !opts.structures => return None,
        _ => None,
    };
    let kind = StructureKind::from(structure);
    Some((kind, settlement, &params.structures[&kind]))
}

fn structure_sprite(
    params: &Params,
    structures: &StructureTextures,
    layouts: &TextureHandles<StructureKind>,
    desaturation: &DesaturationMaterialHandle,
    tile: &Tile,
    row: i32,
    opts: &DisplayOpts,
    has_exodus: bool,
) -> Option<SpriteVisual> {
    let (kind, settlement, attrs) = structure_context(params, tile, opts, has_exodus)?;
    let placement = attrs.placement(row);
    let sprite = Sprite::from_atlas_image(
        structures.get(kind),
        TextureAtlas {
            index: attrs.frame(settlement, tile.biome),
            layout: layouts[&kind].clone(),
        },
    );
    Some(SpriteVisual {
        sprite,
        transform: placement,
        animation: None,
        desaturation: Some(desaturation.0.clone()),
    })
}

fn icon_sprite(
    params: &Params,
    animal_textures: &TextureHandles<AnimalId, LoadedTexture>,
    tile: &Tile,
    row: i32,
    opts: &DisplayOpts,
    has_exodus: bool,
) -> Option<SpriteVisual> {
    let (_, settlement, attrs) = structure_context(params, tile, opts, has_exodus)?;
    let settlement = settlement.filter(|_| opts.city_icons)?;
    let texture = &animal_textures[&settlement.id];
    let placement = attrs.placement(row);
    let offset = texture.icon_placement(placement.translation.z);
    Some(
        (
            texture.sprite(2),
            Transform::from_translation(placement.translation + offset.translation),
        )
            .into(),
    )
}

fn animal_sprite(
    animal_textures: &TextureHandles<AnimalId, LoadedTexture>,
    desaturation: &DesaturationMaterialHandle,
    tile: &Tile,
    opts: &DisplayOpts,
    counter: &AnimationCounter,
) -> Option<SpriteVisual> {
    if !opts.animals {
        return None;
    }
    let texture = &animal_textures[&tile.largest_animal()?.id];
    let animation = AnimatedTexture {
        speed: AnimatedTextureSpeed::Slow,
        n_frame: 2,
        start: 0,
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
        desaturation: Some(desaturation.0.clone()),
    })
}

fn event_sprite(
    tile_animation_textures: &TextureHandles<CompactString, LoadedTexture>,
    desaturation: &DesaturationMaterialHandle,
    tile: &Tile,
    counter: &AnimationCounter,
    tile_events: &TileEventsView,
    entity: Entity,
) -> Option<SpriteVisual> {
    let event = tile_events
        .events(entity)
        .into_iter()
        .filter(|event| event.draw_priority() > 0)
        .max_by_key(|event| event.draw_priority())?;
    let texture = tile_animation_textures.get(event.kind().as_ref())?;
    let animation = AnimatedTexture::from((&event, tile));
    Some(SpriteVisual {
        sprite: texture.sprite(animation.index(counter.fast)),
        transform: Coords(0, 0).center(Z_TILE_EVENT),
        animation: Some(animation),
        desaturation: Some(desaturation.0.clone()),
    })
}

#[derive(EntityEvent)]
struct Animate(Entity);

impl AnimatedTexture {
    fn index(&self, counter: usize) -> usize {
        self.start as usize + counter % self.n_frame as usize
    }
    fn update(
        on: On<Animate>,
        counter: Res<AnimationCounter>,
        mut sprites: Query<(&AnimatedTexture, &mut Sprite)>,
    ) {
        let Ok((animation, sprite)) = sprites.get_mut(on.0) else {
            return;
        };
        let counter = match animation.speed {
            AnimatedTextureSpeed::Fast => counter.fast,
            AnimatedTextureSpeed::Slow => counter.slow,
        };
        sprite
            .map_unchanged(|sprite| &mut sprite.texture_atlas.as_mut().unwrap().index)
            .set_if_neq(animation.index(counter));
    }
}
impl AnimationCounter {
    fn advance(
        mut counter: ResMut<Self>,
        animated: Query<Entity, With<AnimatedTexture>>,
        mut commands: Commands,
    ) {
        counter.tick();
        for entity in &animated {
            commands.trigger(Animate(entity));
        }
    }

    fn tick(&mut self) {
        self.fast = self.fast.wrapping_add(1);
        if self.fast.is_multiple_of(2) {
            self.slow = self.slow.wrapping_add(1);
        }
    }
}
impl From<(&EventsEnum, &Tile)> for AnimatedTexture {
    fn from((tile_event, tile): (&EventsEnum, &Tile)) -> Self {
        match tile_event {
            EventsEnum::Vehicle {
                kind,
                age,
                direction,
                ..
            } => {
                let start = match kind {
                    VehicleKind::Ship => {
                        if *age <= Age::Iron {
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
                    start,
                }
            }
            EventsEnum::Troop { age, .. } => {
                let mut start = 0;
                if tile.biome.is_sea() {
                    start += 2;
                }
                if *age >= Age::Industrial {
                    start += 4;
                }
                AnimatedTexture {
                    speed: AnimatedTextureSpeed::Fast,
                    n_frame: 2,
                    start,
                }
            }
            EventsEnum::NuclearExplosion { .. } => AnimatedTexture {
                speed: AnimatedTextureSpeed::Fast,
                n_frame: 3,
                start: 0,
            },
            _ => AnimatedTexture {
                speed: AnimatedTextureSpeed::Fast,
                n_frame: 2,
                start: 0,
            },
        }
    }
}

impl EventsEnum {
    fn draw_priority(&self) -> usize {
        match self {
            EventsEnum::Fire => 90,
            EventsEnum::BlackDust { .. } => 10,
            EventsEnum::AerosolInjection { .. } => 20,
            EventsEnum::Plague { cured, .. } => {
                if *cured {
                    0
                } else {
                    31
                }
            }
            EventsEnum::Vehicle { .. } => 40,
            EventsEnum::Decadence { cured } => {
                if *cured {
                    0
                } else {
                    30
                }
            }
            EventsEnum::War { .. } => 32,
            EventsEnum::NuclearExplosion { .. } => 90,
            EventsEnum::Troop { .. } => 41,
            EventsEnum::Exodus { .. } => 90,
            EventsEnum::VolcanicEruption { .. } => 90,
            EventsEnum::SolarRay { .. } => 95,
        }
    }
}
