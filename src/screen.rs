use super::*;
use crate::buildings::structure::Structure;
use crate::civilization::civ::Age;
use crate::draw::TileWorld;
use crate::ecology::animal::AnimalId;
use crate::terrain::biome::Biome;
use crate::ui::WindowsOpenState;
use crate::world::Planet;
use crate::{GameSpeed, GameState, GameSystemSet};
use bevy::window::WindowResized;
use bevy::{
    math::{Rect, Vec3Swizzles},
    prelude::*,
};

use derive_more::{Constructor, From};
use geom::Coords;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Resource)]
pub struct ScreenConfig {
    pub camera_move_speed: f32,
    pub screen_refresh_rate: HighLow3,
    pub show_fps: bool,
}

impl Default for ScreenConfig {
    fn default() -> Self {
        Self {
            camera_move_speed: 48.0,
            screen_refresh_rate: HighLow3::Medium,
            show_fps: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
#[derive(Serialize, Deserialize, AsRefStr, EnumIter)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
pub enum HighLow3 {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Clone, Copy, Debug)]
pub struct ScreenPlugin;

#[derive(Clone, Copy, Debug, Event, From, Constructor)]
pub struct Centering(Vec2);

#[derive(States, Clone, Default, Debug, PartialEq, Eq, Hash, strum::Display)]
#[strum(serialize_all = "kebab-case")]
pub enum CursorMode {
    #[default]
    Normal,
    Demolition,
    Civilize,
    Build(Structure),
    CauseEvent,
    SpawnAnimal(AnimalId),
    EditBiome(Biome),
    ChangeHeight(isize),
    PlaceSettlement(AnimalId, Age),
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Hash, EnumIter, AsRefStr)]
pub enum CauseEventKind {
    #[default]
    Decadence,
    CivilWar,
    NuclearExplsion,
}

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .init_resource::<OccupiedScreenSpace>()
            .init_resource::<crate::draw::ZoomLevel>()
            .init_state::<CursorMode>()
            .add_systems(Startup, set_window_icon)
            .add_systems(
                OnEnter(GameState::InGame),
                set_scale_factor_to_occupied_screen_space,
            )
            .add_observer(on_recenter)
            .add_systems(
                Update,
                (on_resize)
                    .run_if(in_state(GameState::InGame))
                    .after(crate::manage_planet::ManagePlanetSystemSet)
                    .before(GameSystemSet::Draw),
            )
            //         .add_systems(Update, mouse_event.run_if(in_state(GameState::InGame)))
            .add_systems(Update, keyboard_input.run_if(in_state(GameState::InGame)));
    }
}

pub fn setup(mut commands: Commands) {
    commands.spawn((Camera2d, SpritePickingCamera));
}

fn set_scale_factor_to_occupied_screen_space(
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    conf: Res<crate::ui::UiConfig>,
) {
    occupied_screen_space.scale_factor = conf.scale_factor;
}

// fn mouse_event(
//     zoom: Res<crate::draw::ZoomLevel>,
//     mut cmd: Commands,
//     window: Single<&Window, With<PrimaryWindow>>,
//     mouse_button_input: Res<ButtonInput<MouseButton>>,
//     camera_query: Query<(&Projection, &Transform)>,
//     mut evr_scroll: MessageReader<bevy::input::mouse::MouseWheel>,
//     mut cursor_mode: ResMut<NextState<CursorMode>>,
// ) {
//     let pos = if let Some(pos) = window.cursor_position() {
//         Vec2::new(pos.x, window.height() - pos.y)
//     } else {
//         return;
//     };

//     // Clear current selected tool
//     if mouse_button_input.just_pressed(MouseButton::Right) {
//         cursor_mode.set(CursorMode::Normal)
//     }

//     // Centering
//     if mouse_button_input.just_pressed(MouseButton::Middle) {
//         let transform = camera_query.single().unwrap().1;
//         let mut translation = transform.translation.xy();

//         let camera_scale: f32 = zoom.scale();

//         let d = Vec2::new(pos.x - window.width() / 2.0, pos.y - window.height() / 2.0);

//         translation += d * camera_scale;

//         cmd.trigger(Centering::new(translation));
//     }

//     // Zoom in or Zoom out
//     while let Some(scroll) = evr_scroll.read().last() {
//         let translation = camera_query.single().unwrap().1.translation.xy();
//         if scroll.y > 0.0 {
//             cmd.trigger(Centering::new(translation));
//         } else if scroll.y < -0.0 {
//             cmd.trigger(Centering::new(translation));
//         }
//     }
// }

pub fn visible_tile_bounds(
    camera: &Camera,
    camera_transform: &GlobalTransform,
) -> Option<(Coords, Coords)> {
    let viewport = camera.logical_viewport_rect()?;
    let corner = camera
        .viewport_to_world_2d(camera_transform, viewport.min)
        .ok()?;
    let opposite = camera
        .viewport_to_world_2d(camera_transform, viewport.max)
        .ok()?;
    let margin = Coords(1, 1);
    Some((
        <Coords as TileWorld>::from_world(corner.min(opposite)) - margin,
        <Coords as TileWorld>::from_world(corner.max(opposite)) + margin,
    ))
}

pub(crate) fn on_recenter(
    on: On<Centering>,
    zoom: Res<crate::draw::ZoomLevel>,
    screen: Res<OccupiedScreenSpace>,
    planet: Res<Planet>,
    mut camera_query: Single<(&mut Projection, &mut Transform)>,
) {
    let camera_scale = zoom.scale();
    let center = on.event().0;
    let (mut proj, mut trans) = camera_query.into_inner();
    if let Projection::Orthographic(ortho) = &mut *proj {
        ortho.scale = camera_scale;
    }

    let wrap_width = Coords(planet.sides().0 as i32, 0).origin().translation.x;
    trans.translation.x = center.x.rem_euclid(wrap_width);
    trans.translation.y = center.y.clamp(
        Coords(0, -1).origin().translation.y,
        Coords(0, planet.sides().1 as i32 + 1).origin().translation.y,
    );

    let space_adjust = Vec2::new(
        screen.occupied_left - screen.occupied_right,
        screen.occupied_buttom - screen.occupied_top(),
    ) / 2.0;
    trans.translation.x -= space_adjust.x;
    trans.translation.y -= space_adjust.y;
}

#[derive(Clone, Default, Debug, Resource)]
pub struct OccupiedScreenSpace {
    pub toolbar_height: f32,
    pub occupied_buttom: f32,
    pub occupied_left: f32,
    pub occupied_right: f32,
    pub window_rects: Vec<Rect>,
    pub opening_modal: bool,
    pub stat_width: f32,
    pub tools_expander_width: f32,
    pub scale_factor: f32,
}

impl OccupiedScreenSpace {
    pub fn occupied_top(&self) -> f32 {
        self.toolbar_height * self.scale_factor
    }

    /// Test top-left logical window coordinates, matching Bevy and scaled egui rects.
    pub fn check(&self, w: f32, h: f32, p: Vec2) -> bool {
        let available = Rect::new(
            self.occupied_left,
            self.occupied_top(),
            w - self.occupied_right,
            h - self.occupied_buttom,
        );
        !self.opening_modal
            && available.contains(p)
            && !self.window_rects.iter().any(|rect| rect.contains(p))
    }

    pub fn push_egui_window_rect(&mut self, rect: bevy_egui::egui::Rect) {
        let rect = Rect {
            min: Vec2::new(
                rect.left() * self.scale_factor,
                rect.top() * self.scale_factor,
            ),
            max: Vec2::new(
                rect.right() * self.scale_factor,
                rect.bottom() * self.scale_factor,
            ),
        };
        self.window_rects.push(rect);
    }

    pub fn reset(&mut self) {
        self.window_rects.clear();
        self.opening_modal = false;
    }
}

fn on_resize(
    mut resizes: MessageReader<WindowResized>,
    mut cmd: Commands,
    camera_query: Single<&Transform, With<Projection>>,
    screen: Res<OccupiedScreenSpace>,
) {
    let transform = &camera_query.into_inner();
    for e in resizes.read() {
        let mut translation = transform.translation.xy();

        let d = Vec2::new(
            screen.occupied_left - screen.occupied_right,
            screen.occupied_buttom - screen.occupied_top(),
        ) / 2.0;
        translation += d;
        cmd.trigger(Centering::new(translation));
    }
}

fn keyboard_input(
    mut cmd: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut wos: ResMut<WindowsOpenState>,
    mut speed: ResMut<GameSpeed>,
    camera_query: Query<(&Projection, &mut Transform)>,
    screen: Res<OccupiedScreenSpace>,
    conf: Res<ScreenConfig>,
    mut old_gamespeed: Local<GameSpeed>,
) {
    // Shortcut keys

    // Pause by space
    if keys.just_pressed(KeyCode::Space) {
        match *speed {
            GameSpeed::Paused => {
                if *old_gamespeed == GameSpeed::Paused {
                    *old_gamespeed = GameSpeed::Slow;
                }
                std::mem::swap(&mut *speed, &mut *old_gamespeed);
            }
            _ => {
                *old_gamespeed = *speed;
                *speed = GameSpeed::Paused;
            }
        }
    }
    // Windows
    if keys.just_pressed(KeyCode::F1) {
        wos.space_building = !wos.space_building;
    }
    if keys.just_pressed(KeyCode::F2) {
        wos.animals = !wos.animals;
    }
    if keys.just_pressed(KeyCode::F5) {
        wos.map = !wos.map;
    }
    if keys.just_pressed(KeyCode::F6) {
        wos.stat = !wos.stat;
    }
    if keys.just_pressed(KeyCode::Escape) {
        wos.space_building = false;
        wos.animals = false;
        wos.control = false;
    }
    // Debug by Alt+F12
    if keys.just_pressed(KeyCode::F12)
        && (keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight))
    {
        wos.debug_tools = !wos.debug_tools;
    }

    // Keys for moving camera
    let direction = match (
        keys.pressed(KeyCode::ArrowUp) || keys.pressed(KeyCode::KeyW),
        keys.pressed(KeyCode::ArrowLeft) || keys.pressed(KeyCode::KeyA),
        keys.pressed(KeyCode::ArrowDown) || keys.pressed(KeyCode::KeyS),
        keys.pressed(KeyCode::ArrowRight) || keys.pressed(KeyCode::KeyD),
    ) {
        (true, false, false, false) => Some((0.0, 1.0)),
        (true, true, false, false) => Some((-1.0, 1.0)),
        (false, true, false, false) => Some((-1.0, 0.0)),
        (false, true, true, false) => Some((-1.0, -1.0)),
        (false, false, true, false) => Some((0.0, -1.0)),
        (false, false, true, true) => Some((1.0, -1.0)),
        (false, false, false, true) => Some((1.0, 0.0)),
        (true, false, false, true) => Some((1.0, 1.0)),
        _ => None,
    };

    if let Some((dx, dy)) = direction {
        let camera_pos = camera_query.single().unwrap().1.translation.xy();

        let space_adjust = Vec2::new(
            screen.occupied_left - screen.occupied_right,
            screen.occupied_buttom - screen.occupied_top(),
        ) / 2.0;
        let new_center = camera_pos + space_adjust + Vec2::new(dx, dy) * conf.camera_move_speed;
        cmd.trigger(Centering::new(new_center));
    }
}

// /// Adjust camera position to prevent pixel blurring
// pub fn adjust_camera_pos(x: &mut f32, y: &mut f32, w: f32, h: f32) {
//     let (x_fract, y_fract) = (x.fract(), y.fract());
//     if (w as usize) % 2 == 0 {
//         if x_fract > 0.0 {
//             *x = x.floor();
//         }
//     } else if x_fract == 0.0 {
//         *x += 0.5;
//     };
//     if (h as usize) % 2 == 0 {
//         if y_fract > 0.0 {
//             *y = y.floor();
//         }
//     } else if y_fract == 0.0 {
//         *y += 0.5;
//     };
// }

fn set_window_icon() {
    let image_bytes = include_bytes!("../icon.png");
    let image = image::load_from_memory_with_format(image_bytes, image::ImageFormat::Png)
        .unwrap()
        .into_rgba8();
    let (w, h) = image.dimensions();
    let bytes = image.into_raw();
    let icon = winit::window::Icon::from_rgba(bytes, w, h).unwrap();

    bevy::winit::WINIT_WINDOWS.with_borrow(|winit_windows| {
        for window in winit_windows.windows.values() {
            window.set_window_icon(Some(icon.clone()));
        }
    });
}
