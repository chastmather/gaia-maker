use bevy::prelude::*;

use crate::{GameState, ui::MainMenuMode};

#[derive(Clone, Copy, Debug)]
pub struct TitleScreenPlugin;

impl Plugin for TitleScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::MainMenu), spawn_background)
            .add_systems(OnEnter(MainMenuMode::Menu), spawn_logo);
        // .add_systems(OnEnter(GameState::MainMenu), enter_title_screen);
        //      .add_systems(Update, on_resize.run_if(in_state(GameState::MainMenu)))
    }
}

#[derive(Component, Default)]
#[require(Visibility::Visible)]
struct TitleScreen;

#[derive(Component)]
#[require(TitleScreen, DespawnOnExit::<MainMenuMode>(MainMenuMode::Menu))]
pub struct TitleScreenLogo;

#[derive(Component)]
#[require(TitleScreen, DespawnOnExit::<GameState>(GameState::MainMenu))]
pub struct TitleScreenBackground;

const LOGO_SIZE: (f32, f32) = (316.0, 250.0);
const BACKGROUND_SIZE: (f32, f32) = (1920.0, 896.0);

fn spawn_background(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    // Background
    let bg_material = materials.add(ColorMaterial {
        color: Srgba {
            red: 0.05,
            green: 0.05,
            blue: 0.05,
            alpha: 1.0,
        }
        .into(),
        ..default()
    });
    let bg_mesh = meshes.add(Mesh::from(Rectangle::new(100000.0, 100000.0)));
    commands.spawn((
        Mesh2d(bg_mesh),
        MeshMaterial2d(bg_material),
        Transform::from_xyz(0.0, 0.0, 990.0),
        TitleScreenBackground,
    ));
}

fn spawn_logo(mut commands: Commands) {
    commands.spawn((
        Text2d::new("GAIA MAKER"),
        TextFont {
            font_size: FontSize::Px(48.0),
            ..default()
        },
        Transform::from_xyz(0.0, LOGO_SIZE.1 / 2.0, 992.0),
        TitleScreenLogo,
    ));
}

// fn enter_title_screen(
//     camera_query: Single<(&mut Projection, &mut Transform), With<Camera2d>>,
//     //   mut meshes: Query<&mut Visibility, With<TitleScreen>>,
//     //    mut bg_transform: Query<&mut Transform, (With<TitleScreenBackground>, Without<Projection>)>,
//     //   window: Query<&Window, With<bevy::window::PrimaryWindow>>,
// ) {
//     if let (mut proj, mut trans) = camera_query.into_inner()
//         && let Projection::Orthographic(ortho) = proj.as_mut()
//     {
//         ortho.scale = 1.0;

//         // let cpos = &mut camera.1.translation;
//         // cpos.x = 0.0;
//         // cpos.y = 0.0;

//         // crate::screen::adjust_camera_pos(&mut cpos.x, &mut cpos.y, window.width(), window.height());

//         // for mut bg in meshes.iter_mut() {
//         //     *bg = Visibility::Visible;
//         // }

//         // let bg_scale = (window.width() / BACKGROUND_SIZE.0)
//         //     .max(window.height() / BACKGROUND_SIZE.1)
//         //     .max(1.0);
//         // let mut t = bg_transform.single_mut().unwrap();
//         // *t = t.with_scale(Vec3::new(bg_scale, bg_scale, 1.0));
//     }
// }

// fn on_resize(
//     mut er: MessageReader<bevy::window::WindowResized>,
//     mut camera_query: Query<(&Projection, &mut Transform)>,
//     mut bg_transform: Query<&mut Transform, (With<TitleScreenBackground>, Without<Projection>)>,
// ) {
//     let cpos = &mut camera_query.single_mut().unwrap().1.translation;
//     if let Some(e) = er.read().last() {
//         crate::screen::adjust_camera_pos(&mut cpos.x, &mut cpos.y, e.width, e.height);

//         let bg_scale = (e.width / BACKGROUND_SIZE.0)
//             .max(e.height / BACKGROUND_SIZE.1)
//             .max(1.0);
//         let mut t = bg_transform.single_mut().unwrap();
//         *t = t.with_scale(Vec3::new(bg_scale, bg_scale, 1.0));
//     }
// }
