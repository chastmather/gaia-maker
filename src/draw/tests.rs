//! Regression tests for the ECS render bridge.
//!
//! Covered: retained child slots and world positions, display/animation updates
//! without respawning slots, no-op sync when nothing relevant changed, and
//! cleanup when leaving `GameState::Running`.
//!
//! REVIEW: uncommitted. Extend with planet-switch and overlay-layer cases.

use super::*;
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use std::time::Duration;

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        TransformPlugin,
        crate::overlay::OverlayPlugin,
    ))
    .init_state::<GameState>()
    .init_resource::<Assets<Mesh>>()
    .init_resource::<Assets<ColorMaterial>>()
    .init_resource::<InScreenTileRange>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        500,
    )))
    .add_plugins(DrawPlugin);

    // Loading and menus must work before any planet or texture resources exist.
    app.update();
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::MainMenu);
    app.update();

    let params = test_params();
    let mut planet = Planet::new(&params.default_start_params, &params);
    for tile in planet.map.iter_mut() {
        *tile = Tile::default();
    }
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
    .insert_resource(TextureHandles {
        biome_layouts: params.biomes.keys().map(|&key| (key, default())).collect(),
        structure_layouts: params.structures.keys().map(|&key| (key, default())).collect(),
        animals: [(AnimalId::default(), texture.clone())].into_iter().collect(),
        tile_animations: [
            ("fire".into(), texture.clone()),
            ("nuclear-explosion".into(), texture),
        ]
        .into_iter()
        .collect(),
    })
    .insert_resource(params)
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

fn enter_game(app: &mut App) {
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Running);
    app.update();
}

#[test]
fn scene_retains_children_and_cleans_up_on_state_exit() {
    let mut app = test_app();
    assert!(entities::<PlanetView>(&mut app).is_empty());
    enter_game(&mut app);
    let root = entities::<PlanetView>(&mut app)[0];
    let tiles = entities::<TileView>(&mut app);
    let sprites = entities::<Sprite>(&mut app);
    assert_eq!(tiles.len(), 1);
    assert_eq!(visible_entities::<Sprite>(&mut app).len(), 4);
    assert_eq!(app.world().get::<ChildOf>(tiles[0]).unwrap().parent(), root);

    app.update();
    assert_eq!(entities::<TileView>(&mut app), tiles);
    assert_eq!(entities::<Sprite>(&mut app), sprites);

    app.world_mut()
        .resource_mut::<NextState<OverlayLayerKind>>()
        .set(OverlayLayerKind::Height);
    app.update();
    assert_eq!(entities::<TileView>(&mut app), tiles);
    // The mono children replace the normal children; the tile itself is kept.
    assert_eq!(entities::<Sprite>(&mut app).len(), sprites.len());
    assert_eq!(entities::<Mesh2d>(&mut app).len(), 1);
    for entity in visible_entities::<Sprite>(&mut app) {
        assert!(
            app.world()
                .get::<Sprite>(entity)
                .unwrap()
                .texture_atlas
                .as_ref()
                .unwrap()
                .index
                >= 24
        );
    }

    app.world_mut().resource_mut::<InScreenTileRange>().from = Coords(-1, -1);
    app.update();
    // Longitude wraps, latitude clips: only (-1, 0) and (0, 0) render.
    assert_eq!(entities::<TileView>(&mut app).len(), 2);
    assert_eq!(entities::<Mesh2d>(&mut app).len(), 2);
    assert!(app.world().get_entity(tiles[0]).is_ok());
    app.world_mut().resource_mut::<InScreenTileRange>().to = Coords(-1, 0);
    app.update();
    assert_eq!(entities::<TileView>(&mut app).len(), 1);
    assert!(app.world().get_entity(tiles[0]).is_err());
    assert!(
        sprites
            .iter()
            .all(|&entity| app.world().get_entity(entity).is_err())
    );

    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::MainMenu);
    app.update();
    assert!(entities::<PlanetView>(&mut app).is_empty());
    assert!(entities::<TileView>(&mut app).is_empty());
    assert!(entities::<Sprite>(&mut app).is_empty());
    assert!(entities::<Mesh2d>(&mut app).is_empty());
    let counter = app.world().resource::<AnimationCounter>().fast;
    app.update();
    assert_eq!(app.world().resource::<AnimationCounter>().fast, counter);

    // Re-entry must render even when the planet and viewport have not changed.
    enter_game(&mut app);
    assert_eq!(entities::<PlanetView>(&mut app).len(), 1);
    assert_eq!(entities::<TileView>(&mut app).len(), 1);
}

#[test]
fn children_preserve_world_positions_display_options_and_animation() {
    let mut app = test_app();
    {
        let mut planet = app.world_mut().resource_mut::<Planet>();
        let tile = &mut planet.map[Coords(0, 0)];
        tile.biome = Biome::Ocean;
        tile.structure = Some(Structure::Settlement(Settlement {
            age: CivilizationAge::Industrial,
            ..default()
        }));
        tile.animal[0] = Some(Animal {
            id: default(),
            n: 1.0,
            evo_exp: 0.0,
        });
    }
    app.world_mut().resource_mut::<DisplayOpts>().city_icons = true;
    // Render a wrapped copy so local/global placement errors are visible.
    let width = app.world().resource::<Planet>().map.sides().0 as i32;
    *app.world_mut().resource_mut::<InScreenTileRange>() = InScreenTileRange {
        from: Coords(width, 0),
        to: Coords(width, 0),
        ..default()
    };
    enter_game(&mut app);
    assert!(entities::<AnimatedTexture>(&mut app).is_empty());
    let tile = entities::<TileView>(&mut app)[0];
    let structure = entities::<Sprite>(&mut app)
        .into_iter()
        .find(|&id| app.world().get::<Transform>(id).unwrap().translation.z == 300.0)
        .unwrap();
    assert_eq!(
        app.world().get::<ChildOf>(structure).unwrap().parent(),
        tile
    );
    let sprite = app.world().get::<Sprite>(structure).unwrap();
    assert_eq!(
        sprite.texture_atlas.as_ref().unwrap().index,
        CivilizationAge::Industrial as usize + 6
    );
    let icon = entities::<Sprite>(&mut app)
        .into_iter()
        .find(|&id| app.world().get::<Transform>(id).unwrap().translation.z == 410.0)
        .unwrap();
    let structure_pos = app
        .world()
        .get::<GlobalTransform>(structure)
        .unwrap()
        .translation();
    let icon_pos = app.world().get::<GlobalTransform>(icon).unwrap().translation();
    assert!(structure_pos.x >= width as f32 * TILE_SIZE);
    assert_eq!(
        icon_pos,
        Vec3::new(
            structure_pos.x - (TILE_SIZE - 24.0) / 2.0,
            structure_pos.y - (TILE_SIZE - 20.0) / 2.0,
            410.0
        )
    );

    app.world_mut().resource_mut::<DisplayOpts>().cities = false;
    app.update();
    // The settlement and its icon are no longer needed, so they are removed.
    assert!(app.world().get_entity(structure).is_err());
    assert!(app.world().get_entity(icon).is_err());
    let animal = entities::<AnimatedTexture>(&mut app)[0];
    let position = app
        .world()
        .get::<GlobalTransform>(animal)
        .unwrap()
        .translation();
    assert_eq!(
        position,
        Vec3::new((width as f32 + 0.5) * TILE_SIZE, TILE_SIZE / 2.0, 400.0)
    );
    assert_eq!(
        app.world().get::<Sprite>(animal).unwrap().color.alpha(),
        0.7
    );
    app.update();
    app.update();
    assert_eq!(entities::<AnimatedTexture>(&mut app), [animal]);
    let counter = app.world().resource::<AnimationCounter>();
    assert_eq!(
        app.world()
            .get::<Sprite>(animal)
            .unwrap()
            .texture_atlas
            .as_ref()
            .unwrap()
            .index,
        counter.slow % 2
    );

    app.world_mut().resource_mut::<Planet>().map[Coords(0, 0)]
        .tile_events
        .insert(TileEvent::NuclearExplosion {
            remaining_cycles: 3,
        });
    app.world_mut().resource_mut::<Planet>().map[Coords(0, 0)]
        .tile_events
        .insert(TileEvent::Fire);
    app.world_mut()
        .resource_mut::<NextState<OverlayLayerKind>>()
        .set(OverlayLayerKind::Height);
    app.update();
    // Equal priorities retain the last event, matching the existing selection rule.
    let event = entities::<AnimatedTexture>(&mut app)
        .into_iter()
        .find(|&id| app.world().get::<Transform>(id).unwrap().translation.z == 500.0)
        .unwrap();
    assert_eq!(
        app.world().get::<AnimatedTexture>(event).unwrap().n_frame,
        2
    );
    assert_eq!(
        app.world()
            .get::<Sprite>(event)
            .unwrap()
            .texture_atlas
            .as_ref()
            .unwrap()
            .index,
        app.world().resource::<AnimationCounter>().fast % 2 + 2
    );

    app.world_mut().resource_mut::<DisplayOpts>().animals = false;
    app.update();
    assert_eq!(entities::<AnimatedTexture>(&mut app).len(), 1);
    app.world_mut()
        .resource_mut::<NextState<OverlayLayerKind>>()
        .set(OverlayLayerKind::None);
    app.update();
    assert!(visible_entities::<Mesh2d>(&mut app).is_empty());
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

    app.world_mut().resource_mut::<Planet>().map[Coords(0, 0)].biome = Biome::Ocean;
    app.update();
    assert_eq!(entities::<TileView>(&mut app).len(), 1);
    assert_ne!(ticks(&mut app), before);
    app.world_mut().resource_mut::<Planet>().map[Coords(0, 0)].biome = Biome::Rock;
    app.update();
    assert_eq!(entities::<Sprite>(&mut app).len(), before.len());
    assert!(
        before
            .iter()
            .all(|(entity, _)| app.world().get_entity(*entity).is_ok())
    );
}
