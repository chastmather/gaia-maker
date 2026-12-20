//! Regression tests for the ECS render bridge.
//!
//! Covered: retained child slots and world positions, display/animation updates
//! without respawning slots, no-op sync when nothing relevant changed, and
//! cleanup when leaving `GameState::InGame`, and component-driven rendering
//! without the legacy `Planet` resource.

use super::*;
use crate::screen::InScreenTileRange;
use bevy::{
    asset::{AssetApp, AssetPlugin},
    state::app::StatesPlugin,
    time::TimeUpdateStrategy,
};
use compact_str::CompactString;
use std::time::Duration;

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        StatesPlugin,
        TransformPlugin,
    ))
    .init_state::<GameState>()
    .init_resource::<Assets<Mesh>>()
    .init_resource::<Assets<ColorMaterial>>()
    .init_asset::<TextureAtlasLayout>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        500,
    )))
    .add_plugins(DrawPlugin);

    // Loading and menus must work before any planet or texture resources exist.
    assert!(!app.world().contains_resource::<Params>());
    app.update();
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::MainMenu);
    app.update();

    let params = test_params();
    let (planet, mut map, res, civs, events) = Planet::new(&params.default_start_params, &params);
    for tile in map.iter_mut() {
        *tile = Tile::default();
    }
    map[Coords(0, 0)].structure = Some(Structure::Settlement(Settlement::default()));
    let (width, height) = map.sides();
    let index = TileEntities::spawn_in_world(app.world_mut(), &map);
    app.insert_resource(index);
    app.insert_resource(InScreenTileRange {
        from: Coords(0, 0),
        to: Coords(width as i32 - 1, height as i32 - 1),
        ..default()
    });
    let texture = LoadedTexture {
        image: default(),
        layout: default(),
        width: 24,
        height: 20,
    };
    app.insert_resource(BiomeTextures {
        textures: params.biomes.keys().map(|&key| (key, default())).collect(),
    })
    .insert_resource(StructureTextures {
        textures: params.structures.keys().map(|&key| (key, default())).collect(),
    })
    .insert_resource(TextureHandles::<Biome>::new(
        params.biomes.keys().map(|&key| (key, default())).collect(),
    ))
    .insert_resource(TextureHandles::<StructureKind>::new(
        params.structures.keys().map(|&key| (key, default())).collect(),
    ))
    .insert_resource(TextureHandles::<AnimalId, LoadedTexture>::new(
        [(AnimalId::default(), texture.clone())].into_iter().collect(),
    ))
    .insert_resource(TextureHandles::<CompactString, LoadedTexture>::new(
        [
            ("fire".into(), texture.clone()),
            ("nuclear-explosion".into(), texture),
        ]
        .into_iter()
        .collect(),
    ))
    .insert_resource(params)
    .insert_resource(res)
    .insert_resource(civs)
    .insert_resource(events)
    .insert_resource(planet);
    app
}

fn entities<T: Component>(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    world.query_filtered::<Entity, With<T>>().iter(world).collect()
}

fn visible_entities<T: Component>(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    world
        .query_filtered::<(Entity, &Visibility), With<T>>()
        .iter(world)
        .filter_map(|(entity, visibility)| (*visibility != Visibility::Hidden).then_some(entity))
        .collect()
}

fn map_tile_count(app: &App) -> usize {
    app.world().resource::<TileEntities>().len()
}

fn entity_at(app: &App, p: Coords) -> Entity {
    app.world().resource::<TileEntities>().entity(p).unwrap()
}

fn tile_mut(app: &mut App, p: Coords) -> bevy::ecs::change_detection::Mut<'_, Tile> {
    let entity = entity_at(app, p);
    app.world_mut().get_mut::<Tile>(entity).unwrap()
}

fn enter_game(app: &mut App) {
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::InGame);
    app.update();
}

fn show_overlay(app: &mut App, layer: DrawMapLayer) {
    app.world_mut()
        .resource_mut::<NextState<Overlay>>()
        .set(Overlay::On);
    app.update();
    app.world_mut()
        .resource_mut::<NextState<DrawMapLayer>>()
        .set(layer);
    app.update();
}

fn desaturation_amount(app: &App) -> f32 {
    let handle = &app.world().resource::<DesaturationMaterialHandle>().0;
    app.world()
        .resource::<Assets<DesaturationMaterial>>()
        .get(handle)
        .unwrap()
        .amount
        .x
}

#[test]
fn scene_retains_children_and_cleans_up_on_state_exit() {
    let mut app = test_app();
    assert!(entities::<PlanetView>(&mut app).is_empty());
    enter_game(&mut app);
    assert_eq!(entities::<PlanetView>(&mut app).len(), 1);
    let tiles = entities::<TilePosition>(&mut app);
    let sprites = entities::<Sprite>(&mut app);
    assert_eq!(tiles.len(), map_tile_count(&app));
    for &entity in &tiles {
        let tile = app.world().get::<TilePosition>(entity).unwrap();
        assert_eq!(tile.canonical, tile.pos);
        let sprite = app.world().get::<Sprite>(entity).unwrap();
        assert_eq!(sprite.color, Color::NONE);
        assert_eq!(sprite.custom_size, Some(Vec2::splat(TILE_SIZE)));
        assert_eq!(
            *app.world().get::<Anchor>(entity).unwrap(),
            Anchor::BOTTOM_LEFT
        );
        assert!(app.world().get::<Pickable>(entity).is_some());
    }
    assert!(!visible_entities::<Sprite>(&mut app).is_empty());

    app.update();
    assert_eq!(entities::<TilePosition>(&mut app), tiles);
    assert_eq!(entities::<Sprite>(&mut app), sprites);

    show_overlay(&mut app, DrawMapLayer::Height);
    assert_eq!(entities::<TilePosition>(&mut app), tiles);
    // Switching the overlay must keep the tile view and show an overlay visual.
    assert!(!visible_entities::<Visual<OverlayLayer>>(&mut app).is_empty());

    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::MainMenu);
    app.update();
    assert!(entities::<PlanetView>(&mut app).is_empty());
    assert!(entities::<TilePosition>(&mut app).is_empty());
    assert!(entities::<Sprite>(&mut app).is_empty());
    assert!(entities::<Visual<OverlayLayer>>(&mut app).is_empty());
    let counter = app.world().resource::<AnimationCounter>().fast;
    app.update();
    assert_eq!(app.world().resource::<AnimationCounter>().fast, counter);

    // Re-entry must render even when the planet has not changed.
    enter_game(&mut app);
    assert_eq!(entities::<PlanetView>(&mut app).len(), 1);
    assert_eq!(
        entities::<TilePosition>(&mut app).len(),
        map_tile_count(&app)
    );
}

#[test]
fn children_preserve_world_positions_display_options_and_animation() {
    let mut app = test_app();
    let settlement = Settlement {
        age: Age::Industrial,
        ..default()
    };
    {
        let mut tile = tile_mut(&mut app, Coords(0, 0));
        tile.biome = Biome::Ocean;
        tile.structure = Some(Structure::Settlement(settlement));
        tile.animal[0] = Some(Animal {
            id: default(),
            n: 1.0,
            evo_exp: 0.0,
        });
    }
    app.world_mut().resource_mut::<DisplayOpts>().city_icons = true;
    enter_game(&mut app);
    assert!(entities::<AnimatedTexture>(&mut app).is_empty());
    let structure = visible_entities::<Visual<StructureLayer>>(&mut app)[0];
    let expected_frame = {
        let params = app.world().resource::<Params>();
        params.structures[&StructureKind::Settlement].frame(Some(&settlement), Biome::Ocean)
    };
    let sprite = app.world().get::<Sprite>(structure).unwrap();
    assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, expected_frame);
    assert!(
        app.world()
            .get::<SpriteMaterial<DesaturationMaterial>>(structure)
            .is_some()
    );
    assert_eq!(desaturation_amount(&app), 0.0);
    let icon = visible_entities::<Visual<IconLayer>>(&mut app)[0];
    assert!(
        app.world()
            .get::<SpriteMaterial<DesaturationMaterial>>(icon)
            .is_none()
    );
    let structure_pos = app
        .world()
        .get::<GlobalTransform>(structure)
        .unwrap()
        .translation();
    let icon_pos = app.world().get::<GlobalTransform>(icon).unwrap().translation();
    assert_eq!(structure_pos.x, TILE_SIZE / 2.0);
    assert_eq!(structure_pos.y, TILE_SIZE / 2.0);
    let texture = &app
        .world()
        .resource::<TextureHandles<AnimalId, LoadedTexture>>()[&AnimalId::default()];
    assert_eq!(
        icon_pos.x,
        structure_pos.x + (texture.width as f32 - TILE_SIZE) / 2.0
    );
    assert_eq!(
        icon_pos.y,
        structure_pos.y + (texture.height as f32 - TILE_SIZE) / 2.0
    );
    assert!(icon_pos.z > structure_pos.z);

    app.world_mut().resource_mut::<DisplayOpts>().cities = false;
    app.update();
    assert!(visible_entities::<Visual<StructureLayer>>(&mut app).is_empty());
    assert!(visible_entities::<Visual<IconLayer>>(&mut app).is_empty());
    assert!(app.world().get_entity(structure).is_ok());
    assert!(app.world().get_entity(icon).is_ok());
    let animal = entities::<AnimatedTexture>(&mut app)[0];
    let position = app
        .world()
        .get::<GlobalTransform>(animal)
        .unwrap()
        .translation();
    assert_eq!(position.x, TILE_SIZE / 2.0);
    assert_eq!(position.y, TILE_SIZE / 2.0);
    app.update();
    app.update();
    assert_eq!(entities::<AnimatedTexture>(&mut app), [animal]);
    let animal_sprite = app.world().get::<Sprite>(animal).unwrap();
    let animal_frames = app.world().get::<AnimatedTexture>(animal).unwrap().n_frame;
    assert!(animal_sprite.texture_atlas.as_ref().unwrap().index < animal_frames as usize);

    let event_entity = entity_at(&app, Coords(0, 0));
    app.world_mut().entity_mut(event_entity).insert((
        TileNuclearExplosion {
            remaining_cycles: 3,
        },
        TileFire,
    ));
    show_overlay(&mut app, DrawMapLayer::Height);
    assert_eq!(desaturation_amount(&app), 1.0);
    let event = visible_entities::<Visual<EventLayer>>(&mut app)[0];
    assert!(
        app.world()
            .get::<SpriteMaterial<DesaturationMaterial>>(event)
            .is_some()
    );
    let event_sprite = app.world().get::<Sprite>(event).unwrap();
    let event_frames = app.world().get::<AnimatedTexture>(event).unwrap().n_frame;
    assert!(event_sprite.texture_atlas.as_ref().unwrap().index < event_frames as usize);

    app.world_mut().resource_mut::<DisplayOpts>().animals = false;
    app.update();
    assert_eq!(entities::<AnimatedTexture>(&mut app).len(), 1);
    app.world_mut()
        .resource_mut::<NextState<Overlay>>()
        .set(Overlay::Off);
    app.update();
    assert_eq!(desaturation_amount(&app), 0.0);
    assert!(visible_entities::<Visual<OverlayLayer>>(&mut app).is_empty());
}

#[test]
fn idle_ui_and_unchanged_planet_do_not_rewrite_sprites() {
    use bevy_egui::egui;

    let mut app = test_app();
    // Exercise an egui pass with the same copy/edit/set_if_neq boundary as the toolbar.
    app.add_systems(
        PostUpdate,
        |mut opts: ResMut<DisplayOpts>, ctx: Local<egui::Context>| {
            let mut edited = *opts;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.checkbox(&mut edited.animals, "Animals");
                ui.checkbox(&mut edited.cities, "Cities");
            });
            // This headless pass has no renderer to upload egui's font textures.
            output.textures_delta.clear();
            opts.set_if_neq(edited);
        },
    );
    enter_game(&mut app);
    let ticks = |app: &mut App| {
        let world = app.world_mut();
        world
            .query::<(Entity, Ref<Sprite>)>()
            .iter(world)
            .map(|(entity, sprite)| (entity, sprite.last_changed()))
            .collect::<Vec<_>>()
    };
    let before = ticks(&mut app);
    let opts_tick = app
        .world()
        .get_resource_ref::<DisplayOpts>()
        .unwrap()
        .last_changed();
    app.update();
    app.update();
    assert_eq!(ticks(&mut app), before);
    assert_eq!(
        app.world()
            .get_resource_ref::<DisplayOpts>()
            .unwrap()
            .last_changed(),
        opts_tick
    );

    // Other UI windows may still mutably borrow Planet without changing its contents.
    app.world_mut().resource_mut::<Planet>().set_changed();
    app.update();
    assert_eq!(ticks(&mut app), before);

    tile_mut(&mut app, Coords(0, 0)).biome = Biome::Ocean;
    app.update();
    assert_eq!(
        entities::<TilePosition>(&mut app).len(),
        map_tile_count(&app)
    );
    assert_ne!(ticks(&mut app), before);
    tile_mut(&mut app, Coords(0, 0)).biome = Biome::Rock;
    app.update();
    assert_eq!(entities::<Sprite>(&mut app).len(), before.len());
    assert!(
        before
            .iter()
            .all(|(entity, _)| app.world().get_entity(*entity).is_ok())
    );
}

#[test]
fn attached_observers_sync_tiles_without_a_planet_resource() {
    use bevy::ecs::system::RunSystemOnce;

    let mut app = test_app();
    app.world_mut().remove_resource::<Planet>();
    let canonical = app
        .world_mut()
        .spawn((
            TileCoords(Coords(0, 0)),
            Tile {
                structure: Some(Structure::Settlement(Settlement::default())),
                ..default()
            },
        ))
        .id();
    let mut index = TileEntities::new((16, 8));
    index.insert(Coords(0, 0), canonical);
    app.insert_resource(index);
    let tile = app
        .world_mut()
        .spawn((
            TilePosition {
                pos: Coords(0, 0),
                canonical: Coords(0, 0),
            },
            TerrainNeighborhood([[Some(Biome::Rock); 5]; 5]),
        ))
        .id();
    app.world_mut().flush();
    let owners = app.world().get::<Children>(tile).unwrap().to_vec();
    assert_eq!(
        owners.len(),
        5 + app.world().resource::<Params>().biomes.len()
    );
    assert_eq!(
        visible_entities::<Visual<StructureLayer>>(&mut app).len(),
        1
    );

    // Changing canonical tile state and events refreshes the view owners.
    {
        let mut canonical_tile = app.world_mut().get_mut::<Tile>(canonical).unwrap();
        canonical_tile.structure = None;
        canonical_tile.animal[0] = Some(Animal {
            id: default(),
            n: 1.0,
            evo_exp: 0.0,
        });
    }
    app.world_mut().entity_mut(canonical).insert(TileFire);
    app.world_mut().run_system_once(sync_tile_changes).unwrap();
    app.world_mut().run_system_once(sync_event_changes).unwrap();
    app.world_mut().flush();
    assert!(visible_entities::<Visual<StructureLayer>>(&mut app).is_empty());
    let animal = visible_entities::<Visual<AnimalLayer>>(&mut app)[0];
    let event = visible_entities::<Visual<EventLayer>>(&mut app)[0];
    assert_eq!(entities::<AnimatedTexture>(&mut app).len(), 2);

    app.world_mut().resource_mut::<AnimationCounter>().slow = 1;
    app.world_mut().trigger(Animate(animal));
    assert_eq!(
        app.world()
            .get::<Sprite>(animal)
            .unwrap()
            .texture_atlas
            .as_ref()
            .unwrap()
            .index,
        1
    );

    // Resource notifications also reach the same owners without any simulation access.
    app.world_mut().resource_mut::<DisplayOpts>().animals = false;
    app.world_mut().run_system_once(RefreshVisual::request).unwrap();
    assert_eq!(entities::<AnimatedTexture>(&mut app), [event]);
    app.world_mut().resource_mut::<DisplayOpts>().animals = true;
    app.world_mut().run_system_once(RefreshVisual::request).unwrap();
    assert_eq!(visible_entities::<Visual<AnimalLayer>>(&mut app), [animal]);
    assert_eq!(app.world().get::<Children>(tile).unwrap().to_vec(), owners);
    assert!(!app.world().contains_resource::<Planet>());

    app.world_mut().entity_mut(tile).despawn();
    app.world_mut().flush();
    assert!(entities::<VisualOwner>(&mut app).is_empty());
}

#[test]
fn overlays_follow_sea_level_and_layer_changes_on_retained_owners() {
    use bevy::ecs::system::RunSystemOnce;

    let mut app = test_app();
    tile_mut(&mut app, Coords(0, 0)).height = 1500;
    enter_game(&mut app);
    show_overlay(&mut app, DrawMapLayer::Height);
    let overlays = entities::<Visual<OverlayLayer>>(&mut app);
    let overlay = overlays[0];
    let material = |app: &App| {
        app.world()
            .get::<MeshMaterial2d<ColorMaterial>>(overlay)
            .unwrap()
            .0
            .clone()
    };
    let height = material(&app);

    tile_mut(&mut app, Coords(0, 0)).height = 3500;
    app.update();
    assert_ne!(material(&app), height);
    let submerged = material(&app);

    // The view's sea-level input remains usable after removing the adapter's source.
    app.world_mut().remove_resource::<Planet>();
    app.world_mut().run_system_once(RefreshVisual::request).unwrap();
    assert_eq!(material(&app), submerged);
    app.world_mut()
        .insert_resource(State::new(DrawMapLayer::AirTemperature));
    app.world_mut().run_system_once(RefreshVisual::request).unwrap();
    assert_ne!(material(&app), height);
    assert_ne!(material(&app), submerged);
    app.world_mut().remove_resource::<State<DrawMapLayer>>();
    app.world_mut().run_system_once(RefreshVisual::request).unwrap();
    assert!(visible_entities::<Visual<OverlayLayer>>(&mut app).is_empty());
    assert_eq!(entities::<Visual<OverlayLayer>>(&mut app), overlays);
}

#[test]
fn camera_movement_retains_tiles_and_snapshots_including_wrapped_copies() {
    let mut app = test_app();
    let (w, h) = app.world().resource::<Planet>().sides();
    *app.world_mut().resource_mut::<InScreenTileRange>() = InScreenTileRange {
        from: Coords(-(w as i32), -1),
        to: Coords(w as i32, 0),
        ..default()
    };
    enter_game(&mut app);
    assert_eq!(entities::<TilePosition>(&mut app).len(), (2 * w + 1) * h);
    let structures = visible_entities::<Visual<StructureLayer>>(&mut app);
    assert_eq!(structures.len(), 3);
    let mut positions: Vec<_> = structures
        .iter()
        .map(|&entity| {
            app.world()
                .get::<GlobalTransform>(entity)
                .unwrap()
                .translation()
                .x
        })
        .collect();
    positions.sort_by(f32::total_cmp);
    assert_eq!(
        positions,
        [
            -((w as f32) * TILE_SIZE) + TILE_SIZE / 2.0,
            TILE_SIZE / 2.0,
            w as f32 * TILE_SIZE + TILE_SIZE / 2.0
        ]
    );
    show_overlay(&mut app, DrawMapLayer::Height);
    assert_eq!(
        visible_entities::<Visual<OverlayLayer>>(&mut app).len(),
        (2 * w + 1) * h
    );
    assert_eq!(
        entities::<TerrainPiece>(&mut app).len(),
        (2 * w + 1) * h * 4
    );

    let tiles = entities::<TilePosition>(&mut app);
    let sprites = entities::<Sprite>(&mut app);
    let observers = entities::<bevy::ecs::observer::Observer>(&mut app);
    let snapshots = |app: &mut App| {
        let world = app.world_mut();
        let views = world
            .query::<(Entity, Ref<TerrainNeighborhood>)>()
            .iter(world)
            .map(|(entity, neighborhood)| (entity, neighborhood.last_changed()))
            .collect::<Vec<_>>();
        let tiles = world
            .query::<(Entity, Ref<Tile>)>()
            .iter(world)
            .map(|(entity, tile)| (entity, tile.last_changed()))
            .collect::<Vec<_>>();
        (views, tiles)
    };
    let before = snapshots(&mut app);
    // Scrolling, moving beyond a pole, and an empty viewport leave entities alone.
    for (from, to) in [
        (Coords(-1, h as i32 - 1), Coords(0, h as i32 + 1)),
        (Coords(0, h as i32), Coords(1, h as i32 + 2)),
        (Coords(1, 0), Coords(0, 0)),
    ] {
        {
            let mut range = app.world_mut().resource_mut::<InScreenTileRange>();
            range.from = from;
            range.to = to;
        }
        app.update();
        assert_eq!(entities::<TilePosition>(&mut app), tiles);
        assert_eq!(entities::<Sprite>(&mut app), sprites);
        assert_eq!(
            entities::<bevy::ecs::observer::Observer>(&mut app),
            observers
        );
        assert_eq!(snapshots(&mut app), before);
    }

    // A wider viewport adds wrapping columns without refreshing existing tiles.
    {
        let mut range = app.world_mut().resource_mut::<InScreenTileRange>();
        range.from = Coords(-(w as i32) - 1, 0);
        range.to = Coords(w as i32 + 1, h as i32 - 1);
    }
    app.update();
    assert_eq!(entities::<TilePosition>(&mut app).len(), (2 * w + 3) * h);
    let after = snapshots(&mut app);
    assert!(before.0.iter().all(|snapshot| after.0.contains(snapshot)));
    assert!(before.1.iter().all(|snapshot| after.1.contains(snapshot)));
    assert!(
        tiles
            .iter()
            .all(|&entity| app.world().get_entity(entity).is_ok())
    );
    assert!(
        app.world_mut()
            .query::<&TilePosition>()
            .iter(app.world())
            .all(|p| (0..h as i32).contains(&p.pos.1))
    );
}

#[test]
fn repeated_camera_laps_reuse_wrapped_tile_entities() {
    use crate::screen::{Centering, OccupiedScreenSpace, on_recenter};
    use bevy::window::PrimaryWindow;

    let mut app = test_app();
    let (width, height) = app.world().resource::<Planet>().sides();
    let world_width = width as f32 * TILE_SIZE;
    let sidebar_offset = TILE_SIZE;
    app.insert_resource(OccupiedScreenSpace {
        occupied_left: 2.0 * sidebar_offset,
        scale_factor: 1.0,
        ..default()
    })
    .add_observer(on_recenter);
    app.world_mut().spawn((
        Window {
            resolution: (384, 192).into(),
            ..default()
        },
        PrimaryWindow,
    ));
    let camera = app.world_mut().spawn(Camera2d).id();
    enter_game(&mut app);
    app.world_mut().trigger(Centering::new(Vec2::ZERO));
    // Exercise the widest supported zoom, including the sidebar adjustment.
    app.update();

    let retained_entities = |app: &mut App| {
        (
            entities::<TilePosition>(app),
            entities::<Sprite>(app),
            entities::<bevy::ecs::observer::Observer>(app),
        )
    };
    let mut baseline = None;
    for lap in 0..9 {
        let direction = if lap % 2 == 0 { 1.0 } else { -1.0 };
        for _ in 0..width {
            let position = app.world().get::<Transform>(camera).unwrap().translation;
            // Match keyboard movement: restore the logical center before moving.
            app.world_mut().trigger(Centering::new(Vec2::new(
                position.x + sidebar_offset + direction * TILE_SIZE,
                position.y,
            )));
            app.update();

            let x = app.world().get::<Transform>(camera).unwrap().translation.x;
            assert!((0.0..world_width).contains(&(x + sidebar_offset)));
            if let Some(expected) = &baseline {
                assert_eq!(&retained_entities(&mut app), expected);
            }
        }
        if baseline.is_none() {
            let retained = retained_entities(&mut app);
            assert!(
                retained.0.len() > width * height,
                "must exercise seam copies"
            );
            baseline = Some(retained);
        }
    }
}

#[test]
fn all_corner_masks_select_the_original_atlas_quadrants() {
    use terrain::Corner::*;
    // Shapes: interior, horizontal edge, vertical edge, outer and inner corner.
    let cases = [
        ([true, true, true], [6, 0, 1, 7]),
        ([true, false, false], [8, 2, 3, 9]),
        ([true, false, true], [8, 2, 3, 9]),
        ([false, true, false], [10, 4, 5, 11]),
        ([false, true, true], [10, 4, 5, 11]),
        ([false, false, false], [18, 12, 13, 19]),
        ([false, false, true], [18, 12, 13, 19]),
        ([true, true, false], [20, 14, 15, 21]),
    ];
    for (mask, expected) in cases {
        assert_eq!(
            [SouthWest, NorthWest, NorthEast, SouthEast].map(|c| c.atlas_index(mask)),
            expected
        );
    }
}

#[test]
fn terrain_corners_refresh_for_distance_two_changes_across_the_seam() {
    use terrain::Corner;
    let mut app = test_app();
    let w = app.world().resource::<Planet>().sides().0 as i32;
    {
        let world = app.world_mut();
        let tile_entities: Vec<Entity> = world
            .query_filtered::<Entity, With<Tile>>()
            .iter(world)
            .collect();
        for entity in tile_entities {
            world.get_mut::<Tile>(entity).unwrap().biome = Biome::Ocean;
        }
        // Rock is lower than Ocean. A north neighbor activates the Rock layer
        // at (0,2), but does not initially connect its southwest diagonal.
        let entity = world.resource::<TileEntities>().entity(Coords(0, 3)).unwrap();
        world.get_mut::<Tile>(entity).unwrap().biome = Biome::Rock;
    }
    {
        let mut range = app.world_mut().resource_mut::<InScreenTileRange>();
        range.from = Coords(0, 2);
        range.to = Coords(0, 2);
    }
    enter_game(&mut app);
    let layer = {
        let world = app.world_mut();
        let tile = world
            .query::<(Entity, &TilePosition)>()
            .iter(world)
            .find(|(_, position)| position.pos == Coords(0, 2))
            .unwrap()
            .0;
        world
            .query::<(Entity, &TerrainLayer, &ChildOf)>()
            .iter(world)
            .find(|(_, layer, parent)| layer.0 == Biome::Rock && parent.parent() == tile)
            .unwrap()
            .0
    };
    let piece = app
        .world()
        .get::<Children>(layer)
        .unwrap()
        .iter()
        .find(|&e| app.world().get::<TerrainPiece>(e).unwrap().0 == Corner::SouthWest)
        .unwrap();
    let frame = |app: &App| {
        app.world()
            .get::<Sprite>(piece)
            .unwrap()
            .texture_atlas
            .as_ref()
            .unwrap()
            .index
    };
    assert_eq!(frame(&app), 8); // west connected, south disconnected
    let owners = app.world().get::<Children>(layer).unwrap().to_vec();
    tile_mut(&mut app, Coords(w - 2, 0)).biome = Biome::Rock;
    app.update();
    // Diagonal membership changed, but the two orthogonal connections did not.
    assert_eq!(frame(&app), 8);
    tile_mut(&mut app, Coords(0, 0)).biome = Biome::Rock;
    app.update();
    assert_eq!(frame(&app), 6); // all three adjacent layer memberships now connect
    assert_eq!(app.world().get::<Children>(layer).unwrap().to_vec(), owners);
    assert!(
        app.world()
            .get::<SpriteMaterial<DesaturationMaterial>>(piece)
            .is_some()
    );

    tile_mut(&mut app, Coords(0, 3)).biome = Biome::Ocean;
    app.update();
    assert!(
        app.world()
            .get::<Children>(layer)
            .is_none_or(|children| children.is_empty())
    );
    tile_mut(&mut app, Coords(0, 3)).biome = Biome::Rock;
    app.update();
    assert_eq!(app.world().get::<Children>(layer).unwrap().len(), 4);
}
