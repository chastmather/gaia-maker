use super::*;
use crate::{
    GameSpeed,
    action::{ActionPlugin, CursorAction},
    config::Config,
    draw::TileWorld,
    planet::*,
    screen::{OccupiedScreenSpace, ScreenPlugin},
};
use bevy::{
    asset::{AssetApp, AssetPlugin},
    camera::{CameraProjection, RenderTarget, RenderTargetInfo},
    input::{ButtonState, InputPlugin, mouse::MouseButtonInput},
    picking::{
        DefaultPickingPlugins,
        pointer::{Location, PointerLocation},
    },
    sprite::{Anchor, SpritePickingPlugin},
    state::app::StatesPlugin,
    window::{ExitCondition, WindowPlugin, WindowRef, WindowResolution},
};
use geom::Coords;

#[derive(Resource, Default)]
struct Actions(Vec<CursorAction>);

fn app() -> (App, Entity) {
    let mut app = App::new();
    let params = crate::planet::test_params();
    let (planet, map, res, civs, events) = Planet::new(&params.default_start_params, &params);
    let sim = Sim::new_from_map(&planet, &map, &params);
    let cache = CycleCache::new(&planet);
    let tile_entities = TileEntities::spawn_in_world(app.world_mut(), &map);
    app.add_plugins(SimulationPlugin)
        .insert_resource(tile_entities)
        .insert_resource(planet)
        .insert_resource(res)
        .insert_resource(civs)
        .insert_resource(events)
        .insert_resource(sim)
        .insert_resource(cache)
        .insert_resource(params)
        .insert_resource(crate::assets::SoundEffectSources {
            sound_effects: default(),
        })
        .init_resource::<crate::audio::AudioChannelSE>()
        .init_resource::<crate::audio::SoundEffectState>();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        StatesPlugin,
        TransformPlugin,
        InputPlugin,
        WindowPlugin {
            primary_window: Some(Window {
                resolution: WindowResolution::new(128, 128),
                ..default()
            }),
            exit_condition: ExitCondition::DontExit,
            ..default()
        },
        DefaultPickingPlugins,
        SpritePickingPlugin,
    ))
    .init_asset::<Image>()
    .init_asset::<TextureAtlasLayout>()
    .init_state::<GameState>()
    .init_resource::<GameSpeed>()
    .init_resource::<crate::ui::WindowsOpenState>()
    .init_resource::<Actions>()
    .insert_resource(
        toml::from_str::<Config>(include_str!("../../../assets/default.config.toml")).unwrap(),
    )
    .insert_resource(UiAssets {
        font: default(),
        ui_imgs: default(),
        start_planet: default(),
        animal_imgs: default(),
        tile_colored: default(),
    })
    .insert_resource(SpritePickingSettings {
        picking_mode: SpritePickingMode::BoundingBox,
        require_markers: true,
    })
    .add_plugins((ScreenPlugin, TilePickingPlugin, ActionPlugin))
    .add_observer(|on: On<CursorAction>, mut actions: ResMut<Actions>| actions.0.push(*on.event()));
    app.update();
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<bevy::window::PrimaryWindow>>()
        .single(app.world())
        .unwrap();
    camera(&mut app, Vec2::ZERO, 1.0);
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::InGame);
    app.update();
    (app, window)
}

// Supply the camera/visibility data normally maintained by the renderer, while
// exercising Bevy's real ray construction, sprite backend, and hover resolution.
fn camera(app: &mut App, center: Vec2, scale: f32) {
    let world = app.world_mut();
    let mut query = world.query::<(&mut Camera, &mut Projection, &mut Transform)>();
    let (mut camera, mut projection, mut transform) = query.single_mut(world).unwrap();
    let Projection::Orthographic(ortho) = &mut *projection else {
        panic!()
    };
    ortho.scale = scale;
    ortho.update(128.0, 128.0);
    camera.computed.clip_from_view = ortho.get_clip_from_view();
    camera.computed.target_info = Some(RenderTargetInfo {
        physical_size: UVec2::splat(128),
        scale_factor: 1.0,
    });
    transform.translation = center.extend(0.0);
}

fn tile(app: &mut App, x: i32, canonical: i32) -> Entity {
    let pos = geom::Coords(x, 0);
    app.world_mut()
        .spawn((
            TilePosition {
                pos,
                canonical: Coords(canonical, 0),
            },
            pos.origin(),
            Sprite::from_color(Color::NONE, Vec2::splat(TILE_SIZE)),
            Anchor::BOTTOM_LEFT,
            Pickable::default(),
            ViewVisibility::VISIBLE,
        ))
        .id()
}

fn pointer(app: &mut App, window: Entity, world_pos: Option<Vec2>) {
    let position = world_pos.map(|p| Vec2::new(64.0 + p.x, 64.0 - p.y));
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(position);
    let target = RenderTarget::Window(WindowRef::Entity(window))
        .normalize(Some(window))
        .unwrap();
    let world = app.world_mut();
    world
        .query::<&mut PointerLocation>()
        .single_mut(world)
        .unwrap()
        .location = position.map(|position| Location { target, position });
}

fn button(app: &mut App, window: Entity, state: ButtonState) {
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Left,
        state,
        window,
    });
}

fn cursors(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    world
        .query_filtered::<Entity, With<TileCursor>>()
        .iter(world)
        .collect()
}

#[test]
fn clicking_ui_preserves_a_new_tool_selected_in_that_frame() {
    let (mut app, window) = app();
    tile(&mut app, 0, 0);
    app.update();
    app.add_systems(
        Update,
        |mut mode: ResMut<NextState<CursorMode>>, mut screen: ResMut<OccupiedScreenSpace>| {
            mode.set(CursorMode::Build(StructureKind::Heater));
            screen.opening_modal = true;
        },
    );
    pointer(&mut app, window, Some(Vec2::splat(1.0)));
    button(&mut app, window, ButtonState::Pressed);
    app.update();
    assert!(matches!(
        app.world().resource::<NextState<CursorMode>>(),
        NextState::Pending(CursorMode::Build(StructureKind::Heater))
    ));
    assert!(app.world().resource::<Actions>().0.is_empty());
}
