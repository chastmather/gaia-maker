use crate::overlay::{ColorMaterials, OverlayLayerKind};
use crate::screen::InScreenTileRange;
use crate::{GameState, assets::*};
use crate::{GameSystemSet, planet::*};
use arrayvec::ArrayVec;
use bevy::prelude::*;
use geom::{Coords, Direction, RectIter};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug)]
pub struct DrawPlugin;

#[derive(Clone, Copy, Default, Debug, Resource)]
pub struct UpdateDraw {
    need_update: bool,
}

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

impl UpdateDraw {
    pub fn update(&mut self) {
        self.need_update = true;
    }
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
}

#[derive(Debug, Default, Resource)]
struct AnimationCounter {
    fast: usize,
    slow: usize,
}

const CORNERS: [Coords; 4] = [Coords(-1, -1), Coords(-1, 1), Coords(1, 1), Coords(1, -1)];

const CORNER_PIECE_GRID: [(usize, usize); 4] = [(0, 1), (0, 0), (1, 0), (1, 1)];

impl Plugin for DrawPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UpdateDraw>()
            .init_resource::<DisplayOpts>()
            .init_resource::<AnimationCounter>()
            .add_systems(
                Update,
                (
                    spawn_map_textures,
                    spawn_structure_textures,
                    spawn_animal_textures,
                    spawn_tile_animation_textures,
                    spawn_overlay_meshes,
                )
                    .in_set(GameSystemSet::Draw)
                    .run_if(in_state(GameState::Running)),
            )
            .add_systems(Update, reset_update_draw.after(GameSystemSet::Draw))
            .add_systems(
                Update,
                update_animation.run_if(bevy::time::common_conditions::on_timer(
                    std::time::Duration::from_millis(500),
                )),
            );
    }
}

type TileKey = (i32, i32);

fn despawn_stale<K: Copy + Eq + std::hash::Hash, T>(
    commands: &mut Commands,
    drawn: &mut HashMap<K, T>,
    seen: &HashSet<K>,
    mut despawn: impl FnMut(&mut Commands, T),
) {
    for key in drawn.keys().copied().collect::<Vec<_>>() {
        if !seen.contains(&key)
            && let Some(entry) = drawn.remove(&key)
        {
            despawn(commands, entry);
        }
    }
}

fn biome_layers_at(planet: &Planet, params: &Params, p: Coords) -> ArrayVec<Biome, 9> {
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

/// Biome layers for the visible window and its one-tile border.
fn visible_biome_layers(
    planet: &Planet,
    params: &Params,
    range: &InScreenTileRange,
) -> HashMap<TileKey, ArrayVec<Biome, 9>> {
    let mut layers = HashMap::new();
    let converter = CoordsConverter::new(planet);
    for y in (range.from.1 - 1)..=(range.to.1 + 1) {
        for x in (range.from.0 - 1)..=(range.to.0 + 1) {
            let Some(p) = converter.conv(Coords(x, y)) else {
                continue;
            };
            layers
                .entry((p.0, p.1))
                .or_insert_with(|| biome_layers_at(planet, params, p));
        }
    }
    layers
}

fn spawn_map_textures(
    mut commands: Commands,
    update_draw: Res<UpdateDraw>,
    params: Res<Params>,
    planet: Res<Planet>,
    biome_textures: Res<BiomeTextures>,
    texture_handles: Res<TextureHandles>,
    in_screen_tile_range: Res<InScreenTileRange>,
    current_layer: Res<OverlayLayerKind>,
    mut drawn: Local<HashMap<(i32, i32, Biome, u8), (Entity, usize)>>,
) {
    if !update_draw.need_update {
        return;
    }

    let monochrome = !matches!(*current_layer, OverlayLayerKind::None);
    let layers = visible_biome_layers(&planet, &params, &in_screen_tile_range);
    let converter = CoordsConverter::new(&planet);
    let mut seen = HashSet::new();

    for p_screen in RectIter::new(in_screen_tile_range.from, in_screen_tile_range.to) {
        let Some(p) = converter.conv(p_screen) else {
            continue;
        };
        let Some(tile_layers) = layers.get(&(p.0, p.1)) else {
            continue;
        };

        for tile_idx in tile_layers {
            for (corner_i, (corner, corner_piece_grid)) in
                CORNERS.into_iter().zip(CORNER_PIECE_GRID).enumerate()
            {
                let corner_index = corner_idx(
                    |pos| match converter.conv(pos) {
                        Some(q) => layers.get(&(q.0, q.1)).is_some_and(|l| l.contains(tile_idx)),
                        None => true,
                    },
                    p,
                    corner,
                );

                let grid_x = (corner_index % 3) * 2 + corner_piece_grid.0;
                let grid_y =
                    (corner_index / 3) * 2 + corner_piece_grid.1 + if monochrome { 4 } else { 0 };
                let index = grid_x + grid_y * 6;

                let key = (p_screen.0, p_screen.1, *tile_idx, corner_i as u8);
                seen.insert(key);

                if let Some((entity, stored_index)) = drawn.get_mut(&key) {
                    if *stored_index != index {
                        *stored_index = index;
                        commands.entity(*entity).insert(Sprite::from_atlas_image(
                            biome_textures.get(*tile_idx),
                            TextureAtlas {
                                index,
                                layout: texture_handles.biome_layouts[tile_idx].clone(),
                            },
                        ));
                    }
                    continue;
                }

                let x = p_screen.0 as f32 * TILE_SIZE
                    + PIECE_SIZE * ((corner.0 + 1) / 2) as f32
                    + PIECE_SIZE / 2.0;
                let y = p_screen.1 as f32 * TILE_SIZE
                    + PIECE_SIZE * ((corner.1 + 1) / 2) as f32
                    + PIECE_SIZE / 2.0;
                let tile_asset = &params.biomes[tile_idx];
                let entity = commands
                    .spawn((
                        Sprite::from_atlas_image(
                            biome_textures.get(*tile_idx),
                            TextureAtlas {
                                index,
                                layout: texture_handles.biome_layouts[tile_idx].clone(),
                            },
                        ),
                        Transform::from_xyz(x, y, tile_asset.z / 10.0),
                    ))
                    .id();
                drawn.insert(key, (entity, index));
            }
        }
    }

    despawn_stale(&mut commands, &mut drawn, &seen, |commands, (entity, _)| {
        commands.entity(entity).despawn();
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct StructureVisual {
    kind: StructureKind,
    index: usize,
    civ_icon: Option<AnimalId>,
}

struct DrawnStructure {
    entity: Entity,
    icon: Option<Entity>,
    visual: StructureVisual,
}

fn spawn_structure_textures(
    mut commands: Commands,
    update_draw: Res<UpdateDraw>,
    params: Res<Params>,
    structure_textures: Res<StructureTextures>,
    texture_handles: Res<TextureHandles>,
    in_screen_tile_range: Res<InScreenTileRange>,
    planet: Res<Planet>,
    (current_layer, display_opts): (Res<OverlayLayerKind>, Res<DisplayOpts>),
    mut drawn: Local<HashMap<TileKey, DrawnStructure>>,
) {
    if !update_draw.need_update {
        return;
    }

    let monochrome = !matches!(*current_layer, OverlayLayerKind::None);
    let mut seen = HashSet::new();

    for p_screen in RectIter::new(in_screen_tile_range.from, in_screen_tile_range.to) {
        let Some(p) = CoordsConverter::new(&planet).conv(p_screen) else {
            continue;
        };
        let tile = &planet.map[p];
        let Some(structure) = &tile.structure else {
            continue;
        };

        let kind: StructureKind = structure.into();
        let attrs = &params.structures[&kind];

        let (index, civ_icon) = if let Structure::Settlement(settlement) = structure {
            if !display_opts.cities {
                continue;
            }
            if tile.tile_events.contains(TileEventKind::Exodus) {
                continue;
            }
            let civ_icon = if display_opts.city_icons {
                Some(settlement.id)
            } else {
                None
            };
            let aquatic_shift = if tile.biome.is_sea() { 6 } else { 0 };
            (settlement.age as usize + aquatic_shift, civ_icon)
        } else {
            if !display_opts.structures {
                continue;
            }
            (0, None)
        };
        let index = if monochrome {
            index + attrs.columns
        } else {
            index
        };

        let key = (p_screen.0, p_screen.1);
        seen.insert(key);
        let visual = StructureVisual {
            kind,
            index,
            civ_icon,
        };
        if drawn.get(&key).is_some_and(|d| d.visual == visual) {
            continue;
        }
        if let Some(old) = drawn.remove(&key) {
            commands.entity(old.entity).despawn();
            if let Some(icon) = old.icon {
                commands.entity(icon).despawn();
            }
        }

        let x = p_screen.0 as f32 * TILE_SIZE + attrs.width as f32 / 2.0;
        let y = p_screen.1 as f32 * TILE_SIZE + attrs.height as f32 / 2.0;
        let entity = commands
            .spawn((
                Sprite::from_atlas_image(
                    structure_textures.get(kind),
                    TextureAtlas {
                        index,
                        layout: texture_handles.structure_layouts[&kind].clone(),
                    },
                ),
                Transform::from_xyz(x, y, 300.0 - p.1 as f32 / 256.0),
            ))
            .id();

        let icon = civ_icon.map(|id| {
            let t = &texture_handles.animals[&id];
            let x = x - (TILE_SIZE - t.width as f32) / 2.0;
            let y = y - (TILE_SIZE - t.height as f32) / 2.0;
            commands
                .spawn((
                    Sprite {
                        image: t.image.clone(),
                        texture_atlas: Some(TextureAtlas {
                            index: 2,
                            layout: t.layout.clone(),
                        }),
                        ..default()
                    },
                    Transform::from_xyz(x, y, 410.0),
                ))
                .id()
        });

        drawn.insert(
            key,
            DrawnStructure {
                entity,
                icon,
                visual,
            },
        );
    }

    despawn_stale(&mut commands, &mut drawn, &seen, |commands, d| {
        commands.entity(d.entity).despawn();
        if let Some(icon) = d.icon {
            commands.entity(icon).despawn();
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct AnimalVisual {
    id: AnimalId,
    ocean: bool,
    monochrome: bool,
}

struct DrawnAnimal {
    entity: Entity,
    visual: AnimalVisual,
}

fn spawn_animal_textures(
    mut commands: Commands,
    update_draw: Res<UpdateDraw>,
    texture_handles: Res<TextureHandles>,
    in_screen_tile_range: Res<InScreenTileRange>,
    planet: Res<Planet>,
    (current_layer, display_opts): (Res<OverlayLayerKind>, Res<DisplayOpts>),
    counter: Res<AnimationCounter>,
    mut drawn: Local<HashMap<TileKey, DrawnAnimal>>,
) {
    if !update_draw.need_update {
        return;
    }
    if !display_opts.animals {
        for (_, d) in drawn.drain() {
            commands.entity(d.entity).despawn();
        }
        return;
    }

    let monochrome = !matches!(*current_layer, OverlayLayerKind::None);
    let mut seen = HashSet::new();

    for p_screen in RectIter::new(in_screen_tile_range.from, in_screen_tile_range.to) {
        let Some(p) = CoordsConverter::new(&planet).conv(p_screen) else {
            continue;
        };
        let tile = &planet.map[p];

        if tile.structure.is_some() {
            if matches!(tile.structure, Some(Structure::Settlement(_))) {
                if display_opts.cities {
                    continue;
                }
            } else if display_opts.structures {
                continue;
            }
        }
        if tile
            .tile_events
            .list()
            .iter()
            .any(|te| matches!(te, TileEvent::Vehicle { .. } | TileEvent::Troop { .. }))
        {
            continue;
        }

        // Select the largest animal at this tile
        let Some(animal) = tile.largest_animal() else {
            continue;
        };

        let key = (p_screen.0, p_screen.1);
        seen.insert(key);
        let ocean = tile.biome == Biome::Ocean;
        let visual = AnimalVisual {
            id: animal.id,
            ocean,
            monochrome,
        };
        if drawn.get(&key).is_some_and(|d| d.visual == visual) {
            continue;
        }
        if let Some(old) = drawn.remove(&key) {
            commands.entity(old.entity).despawn();
        }

        let animated_texture = AnimatedTexture {
            speed: AnimatedTextureSpeed::Slow,
            n_frame: 2,
            start: 0,
            monochrome_shift: 3,
        };
        let index = animated_texture.index(counter.slow, monochrome);
        let alpha = if ocean { 0.7 } else { 1.0 };
        let t = &texture_handles.animals[&visual.id];

        let x = (p_screen.0 as f32 + 0.5) * TILE_SIZE;
        let y = (p_screen.1 as f32 + 0.5) * TILE_SIZE;
        let entity = commands
            .spawn((
                Sprite {
                    image: t.image.clone(),
                    texture_atlas: Some(TextureAtlas {
                        index,
                        layout: t.layout.clone(),
                    }),
                    color: Color::srgba(1.0, 1.0, 1.0, alpha),
                    ..default()
                },
                Transform::from_xyz(x, y, 400.0),
                animated_texture,
            ))
            .id();
        drawn.insert(key, DrawnAnimal { entity, visual });
    }

    despawn_stale(&mut commands, &mut drawn, &seen, |commands, d| {
        commands.entity(d.entity).despawn();
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TileAnimationVisual {
    kind: TileEventKind,
    animated_texture: AnimatedTexture,
    monochrome: bool,
}

struct DrawnTileAnimation {
    entity: Entity,
    visual: TileAnimationVisual,
}

fn spawn_tile_animation_textures(
    mut commands: Commands,
    update_draw: Res<UpdateDraw>,
    texture_handles: Res<TextureHandles>,
    in_screen_tile_range: Res<InScreenTileRange>,
    planet: Res<Planet>,
    current_layer: Res<OverlayLayerKind>,
    counter: Res<AnimationCounter>,
    mut drawn: Local<HashMap<TileKey, DrawnTileAnimation>>,
) {
    if !update_draw.need_update {
        return;
    }

    let monochrome = !matches!(*current_layer, OverlayLayerKind::None);
    let mut seen = HashSet::new();

    for p_screen in RectIter::new(in_screen_tile_range.from, in_screen_tile_range.to) {
        let Some(p) = CoordsConverter::new(&planet).conv(p_screen) else {
            continue;
        };
        let tile = &planet.map[p];

        let Some((_, tile_event)) = tile
            .tile_events
            .list()
            .iter()
            .filter_map(|e| {
                let key = tile_event_order_key(e);
                if key > 0 { Some((key, e)) } else { None }
            })
            .max_by_key(|(key, _)| *key)
        else {
            continue;
        };
        let kind = tile_event.kind();
        let Some(t) = texture_handles.tile_animations.get(kind.as_ref()) else {
            continue;
        };
        let animated_texture = tile_event_texture(tile_event, tile);
        let visual = TileAnimationVisual {
            kind,
            animated_texture,
            monochrome,
        };

        let key = (p_screen.0, p_screen.1);
        seen.insert(key);
        if drawn.get(&key).is_some_and(|d| d.visual == visual) {
            continue;
        }
        if let Some(old) = drawn.remove(&key) {
            commands.entity(old.entity).despawn();
        }

        let index = animated_texture.index(counter.fast, monochrome);
        let x = (p_screen.0 as f32 + 0.5) * TILE_SIZE;
        let y = (p_screen.1 as f32 + 0.5) * TILE_SIZE;
        let entity = commands
            .spawn((
                Sprite {
                    image: t.image.clone(),
                    texture_atlas: Some(TextureAtlas {
                        index,
                        layout: t.layout.clone(),
                    }),
                    ..default()
                },
                Transform::from_xyz(x, y, 500.0),
                animated_texture,
            ))
            .id();
        drawn.insert(key, DrawnTileAnimation { entity, visual });
    }

    despawn_stale(&mut commands, &mut drawn, &seen, |commands, d| {
        commands.entity(d.entity).despawn();
    });
}

struct DrawnOverlay {
    entity: Entity,
    material: Handle<ColorMaterial>,
}

fn spawn_overlay_meshes(
    mut commands: Commands,
    update_draw: Res<UpdateDraw>,
    mut meshes: ResMut<Assets<Mesh>>,
    color_materials: Res<ColorMaterials>,
    in_screen_tile_range: Res<InScreenTileRange>,
    (planet, params): (Res<Planet>, Res<Params>),
    current_layer: Res<OverlayLayerKind>,
    mut tile_mesh: Local<Option<Handle<Mesh>>>,
    mut drawn: Local<HashMap<TileKey, DrawnOverlay>>,
) {
    if !update_draw.need_update {
        return;
    }

    let mut seen = HashSet::new();

    if *current_layer != OverlayLayerKind::None {
        let tile_mesh = match tile_mesh.clone() {
            Some(tile_mesh) => tile_mesh,
            None => {
                let handle = meshes.add(Mesh::from(Rectangle::new(TILE_SIZE, TILE_SIZE)));
                *tile_mesh = Some(handle.clone());
                handle
            }
        };

        for p_screen in RectIter::new(in_screen_tile_range.from, in_screen_tile_range.to) {
            let Some(p) = CoordsConverter::new(&planet).conv(p_screen) else {
                continue;
            };
            let key = (p_screen.0, p_screen.1);
            seen.insert(key);
            let material = color_materials.get_handle(&planet, p, *current_layer, &params);

            if let Some(d) = drawn.get_mut(&key) {
                if d.material != material {
                    d.material = material.clone();
                    commands.entity(d.entity).insert(MeshMaterial2d(material));
                }
                continue;
            }

            let x = p_screen.0 as f32 * TILE_SIZE + TILE_SIZE / 2.0;
            let y = p_screen.1 as f32 * TILE_SIZE + TILE_SIZE / 2.0;
            let entity = commands
                .spawn((
                    Mesh2d(tile_mesh.clone()),
                    MeshMaterial2d(material.clone()),
                    Transform::from_xyz(x, y, 800.0),
                ))
                .id();
            drawn.insert(key, DrawnOverlay { entity, material });
        }
    }

    despawn_stale(&mut commands, &mut drawn, &seen, |commands, d| {
        commands.entity(d.entity).despawn();
    });
}

fn update_animation(
    mut counter: ResMut<AnimationCounter>,
    current_layer: Res<OverlayLayerKind>,
    mut query: Query<(&AnimatedTexture, &mut Sprite)>,
) {
    let monochrome = !matches!(*current_layer, OverlayLayerKind::None);

    counter.fast = counter.fast.wrapping_add(1);
    if counter.fast % 2 == 0 {
        counter.slow = counter.slow.wrapping_add(1);
    }

    for (animated_texture, mut sprite) in &mut query {
        let counter = match animated_texture.speed {
            AnimatedTextureSpeed::Fast => counter.fast,
            AnimatedTextureSpeed::Slow => counter.slow,
        };
        sprite.texture_atlas.as_mut().unwrap().index = animated_texture.index(counter, monochrome);
    }
}

fn corner_idx<F: Fn(Coords) -> bool>(f: F, pos: Coords, corner: Coords) -> usize {
    let a = f(pos + (corner.0, 0));
    let b = f(pos + (0, corner.1));
    let c = f(pos + corner);

    match (a, b, c) {
        (true, true, true) => 0,
        (true, false, _) => 1,
        (false, true, _) => 2,
        (false, false, _) => 3,
        (true, true, false) => 4,
    }
}

fn reset_update_draw(mut update_draw: ResMut<UpdateDraw>) {
    update_draw.need_update = false;
}

fn tile_event_order_key(tile_event: &TileEvent) -> u32 {
    match tile_event {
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

fn tile_event_texture(tile_event: &TileEvent, tile: &Tile) -> AnimatedTexture {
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
            }
        }
        TileEvent::NuclearExplosion { .. } => AnimatedTexture {
            speed: AnimatedTextureSpeed::Fast,
            n_frame: 3,
            monochrome_shift: 3,
            start: 0,
        },
        _ => AnimatedTexture {
            speed: AnimatedTextureSpeed::Fast,
            n_frame: 2,
            monochrome_shift: 2,
            start: 0,
        },
    }
}

impl AnimatedTexture {
    fn index(&self, counter: usize, monochrome: bool) -> usize {
        let index = self.start as usize + counter % self.n_frame as usize;
        if monochrome {
            index + self.monochrome_shift as usize
        } else {
            index
        }
    }
}
