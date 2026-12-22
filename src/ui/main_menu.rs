use crate::sim::new::StartParams;
use crate::terrain::map_generator::StartPlanets;
use bevy::app::AppExit;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use strum::IntoEnumIterator;

use crate::GameState;
use crate::assets::CreditsAsset;
use crate::audio::SoundEffectPlayer;
use crate::manage_planet::{GlobalData, ManagePlanet, ManagePlanetError, SaveState};

use crate::text_assets::{Lang, TextConfig};
use crate::tutorial::TUTORIAL_PLANET;

use super::{new_planet, new_planet::NewPlanetState, saveload};

#[derive(SubStates, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[source(GameState = GameState::MainMenu)]
pub(crate) enum MainMenuMode {
    #[default]
    Menu,
    Tutorial,
    NewPlanet,
    Load,
    Credit,
    Error,
}

pub(super) struct MainMenuPlugin {
    pub limit_save_dirs: bool,
}

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        let limited = self.limit_save_dirs;
        let at_limit = move |saves: Res<SaveState>| limited && !saves.dirs.is_empty();

        app.add_sub_state::<MainMenuMode>()
            .add_systems(OnEnter(GameState::MainMenu), new_planet::init_draft)
            .add_systems(OnExit(GameState::MainMenu), |mut commands: Commands| {
                commands.remove_resource::<NewPlanetState>();
            })
            .add_systems(OnExit(MainMenuMode::NewPlanet), new_planet::reset_ime)
            .add_systems(OnExit(MainMenuMode::Error), |mut commands: Commands| {
                commands.remove_resource::<ManagePlanetError>();
            })
            .add_systems(
                Update,
                start_tutorial.run_if(in_state(MainMenuMode::Tutorial).and_then(not(at_limit))),
            )
            .add_systems(
                EguiPrimaryContextPass,
                (
                    (
                        menu,
                        display_version,
                        display_web_limit_warning.run_if(move || limited),
                    )
                        .run_if(in_state(MainMenuMode::Menu)),
                    new_planet::new_planet
                        .run_if(in_state(MainMenuMode::NewPlanet).and_then(not(at_limit))),
                    saveload::check_save_limit.run_if(
                        in_state(MainMenuMode::Tutorial)
                            .or_else(in_state(MainMenuMode::NewPlanet))
                            .and_then(at_limit),
                    ),
                    saveload::load_window.run_if(in_state(MainMenuMode::Load)),
                    credits.run_if(in_state(MainMenuMode::Credit)),
                    error_window.run_if(in_state(MainMenuMode::Error)),
                ),
            );
    }
}

fn menu(
    mut cmd: Commands,
    mut egui_ctxs: EguiContexts,
    mut next: ResMut<NextState<MainMenuMode>>,
    global_data: Res<GlobalData>,
    saves: Res<SaveState>,
    mut text: ResMut<TextConfig>,
    mut draft: ResMut<NewPlanetState>,
    mut exit: MessageWriter<AppExit>,
    mut se_player: SoundEffectPlayer,
) -> Result {
    egui::Window::new(t!("menu"))
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::new(0.0, 127.0))
        .default_width(150.0)
        .resizable(false)
        .show(egui_ctxs.ctx_mut()?, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                if let Some((dir, auto, n)) = &global_data.latest_save_dir_file
                    && saves.dirs.iter().any(|(_, name)| name == dir)
                    && ui.button(t!("resume")).clicked()
                {
                    cmd.trigger(ManagePlanet::Load {
                        sub_dir_name: dir.clone(),
                        auto: *auto,
                        n: *n,
                    });
                }
                if ui.button(t!("new")).clicked() {
                    next.set(MainMenuMode::NewPlanet);
                    se_player.play("window-open");
                }
                if ui.button(t!(TUTORIAL_PLANET)).clicked() {
                    next.set(MainMenuMode::Tutorial);
                }
                if ui.button(t!("load")).clicked() {
                    next.set(MainMenuMode::Load);
                    se_player.play("window-open");
                }
                if ui.button(t!("credits")).clicked() {
                    next.set(MainMenuMode::Credit);
                    se_player.play("window-open");
                }
                if ui.button(t!("exit")).clicked() {
                    exit.write(AppExit::Success);
                    crate::platform::window_close();
                }

                ui.separator();
                let mut selected = text.lang;
                let response = egui::ComboBox::from_label("")
                    .selected_text(selected.name())
                    .show_ui(ui, |ui| {
                        Lang::iter().for_each(|lang| {
                            if ui.selectable_value(&mut selected, lang, lang.name()).clicked() {
                                se_player.play("select-item");
                            }
                        });
                    });
                if response.response.clicked() {
                    se_player.play("select-item");
                }
                if selected != text.lang {
                    let default_name = draft.name == t!("new-planet");
                    text.lang = selected;
                    crate::text_assets::set_lang(selected);
                    if default_name {
                        draft.name = t!("new-planet");
                    }
                }
            });
        });
    Ok(())
}

fn start_tutorial(
    mut cmd: Commands,
    mut next: ResMut<NextState<MainMenuMode>>,
    presets: Res<StartPlanets>,
    defaults: Res<StartParams>,
) {
    let mut params = defaults.for_preset(TUTORIAL_PLANET, &presets);
    params.basics.name = t!(TUTORIAL_PLANET);
    next.set(MainMenuMode::Menu);
    cmd.trigger(ManagePlanet::New(params));
}

fn display_version(mut contexts: EguiContexts) -> Result {
    egui::Window::new("cursor-mode-indicator")
        .vscroll(false)
        .resizable(false)
        .title_bar(false)
        .frame(Default::default())
        .anchor(egui::Align2::LEFT_TOP, [10.0, 10.0])
        .show(contexts.ctx_mut()?, |ui| {
            ui.label(crate::APP_NAME);
        });
    Ok(())
}

fn credits(
    mut contexts: EguiContexts,
    credits: Res<Assets<CreditsAsset>>,
    mut next: ResMut<NextState<MainMenuMode>>,
    mut se_player: SoundEffectPlayer,
) -> Result {
    egui::Window::new(t!("credits"))
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(500.0)
        .resizable(false)
        .show(contexts.ctx_mut()?, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading(t!("credits"));
                ui.add_space(8.0);
                ui.separator();
                for (section, items) in credits.iter().flat_map(|(_, credits)| &credits.0) {
                    ui.heading(section.as_ref());
                    for item in items {
                        ui.label(item);
                        ui.add_space(2.0);
                    }
                    ui.add_space(8.0);
                }
                ui.separator();
                if ui.button(t!("close")).clicked() {
                    next.set(MainMenuMode::Menu);
                    se_player.play("window-close");
                }
            });
        });
    Ok(())
}

fn display_web_limit_warning(mut contexts: EguiContexts) -> Result {
    egui::Window::new(t!("warn_web_limit"))
        .title_bar(false)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::Vec2::new(0.0, -10.0))
        .default_width(600.0)
        .resizable(false)
        .show(contexts.ctx_mut()?, |ui| {
            ui.label(egui::RichText::new(t!("msg", "web-limit-warning")).color(egui::Color32::RED));
        });
    Ok(())
}

fn error_window(
    mut contexts: EguiContexts,
    error: Res<ManagePlanetError>,
    mut next: ResMut<NextState<MainMenuMode>>,
) -> Result {
    egui::Window::new(t!("msg/loading-failed"))
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(contexts.ctx_mut()?, |ui| {
            ui.label(error.description());
            ui.vertical_centered(|ui| {
                if ui.button(t!("close")).clicked() {
                    next.set(MainMenuMode::Menu);
                }
            });
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::map_generator::PresetPlanet;
    use crate::ui::new_planet::CustomPlanetParams;
    use crate::{
        assets::SoundEffectSources,
        audio::{AudioChannelSE, SoundEffectState},
        saveload::SavedTime,
        screen::OccupiedScreenSpace,
        text_assets::RandomNameListMap,
        title_screen::{TitleScreenBackground, TitleScreenLogo, TitleScreenPlugin},
        ui::{UiTextures, dialogs},
    };
    use bevy::{state::app::StatesPlugin, window::PrimaryWindow};
    use bevy_egui::{EguiUserTextures, PrimaryEguiContext, run_egui_context_pass_loop_system};

    #[derive(Default, Resource)]
    struct Starts(usize);

    struct MenuTest;

    impl Plugin for MenuTest {
        fn build(&self, app: &mut App) {
            let mut presets = Assets::<PresetPlanet>::default();
            for source in [
                include_str!("../../assets/start_planets/ice.start_planet.ron"),
                include_str!("../../assets/start_planets/tutorial.start_planet.ron"),
                include_str!("../../assets/start_planets/continental.start_planet.ron"),
            ] {
                let _ = presets.add(ron::from_str::<PresetPlanet>(source).unwrap());
            }
            let mut textures = UiTextures::default();
            textures.textures.insert(
                "start_planets/continental".into(),
                egui::load::SizedTexture::new(egui::TextureId::User(0), [32.0, 32.0]),
            );
            app.add_plugins(StatesPlugin)
                .init_state::<GameState>()
                .init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<ColorMaterial>>()
                .init_resource::<Assets<CreditsAsset>>()
                .insert_resource(textures)
                .init_resource::<GlobalData>()
                .init_resource::<SaveState>()
                .init_resource::<OccupiedScreenSpace>()
                .init_resource::<SoundEffectSources>()
                .init_resource::<AudioChannelSE>()
                .init_resource::<SoundEffectState>()
                .init_resource::<RandomNameListMap>()
                .init_resource::<EguiUserTextures>()
                .init_resource::<Starts>()
                .insert_resource(TextConfig {
                    lang: Lang::English,
                })
                .insert_resource(presets)
                .init_resource::<StartPlanets>()
                .insert_resource(
                    ron::from_str::<CustomPlanetParams>(include_str!(
                        "../../assets/params/default.custom_planet.ron"
                    ))
                    .unwrap(),
                )
                .insert_resource(
                    ron::from_str::<StartParams>(include_str!(
                        "../../assets/params/default.start.ron"
                    ))
                    .unwrap(),
                )
                .add_plugins((
                    TitleScreenPlugin,
                    MainMenuPlugin {
                        limit_save_dirs: true,
                    },
                ))
                .add_observer(dialogs::error_popup)
                .add_observer(|on: On<ManagePlanet>, mut starts: ResMut<Starts>| {
                    if let ManagePlanet::New(params) = on.event() {
                        assert_eq!(params.basics.origin, TUTORIAL_PLANET);
                        starts.0 += 1;
                    }
                })
                .add_systems(Startup, |mut commands: Commands| {
                    commands.spawn((Window::default(), PrimaryWindow));
                    commands.spawn(PrimaryEguiContext);
                })
                .add_systems(PostUpdate, run_egui_context_pass_loop_system)
                .add_systems(Last, (check_title, discard_textures));
            app.world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(GameState::MainMenu);
        }
    }

    // Headless egui runs without a renderer to consume its texture updates.
    fn discard_textures(mut output: Single<&mut bevy_egui::EguiFullOutput>) {
        if let Some(frame) = output.0.as_mut() {
            frame.textures_delta.clear();
        }
    }

    fn check_title(
        game: Res<State<GameState>>,
        mode: Option<Res<State<MainMenuMode>>>,
        logos: Query<(), With<TitleScreenLogo>>,
        backgrounds: Query<(), With<TitleScreenBackground>>,
    ) {
        let menu = *game == GameState::MainMenu;
        assert_eq!(mode.is_some(), menu);
        assert_eq!(backgrounds.iter().count(), usize::from(menu));
        let root = mode.is_some_and(|mode| *mode == MainMenuMode::Menu);
        assert_eq!(logos.iter().count(), usize::from(root));
    }

    #[test]
    fn draft_survives_submenus_and_resets_when_returning_from_gameplay() {
        let mut app = App::new();
        app.add_plugins(MenuTest);
        app.update();
        let presets = app.world().resource::<StartPlanets>();
        assert!(
            presets
                .iter()
                .map(|p| p.id.as_str())
                .eq(["continental", "tutorial", "ice"])
        );

        app.world_mut()
            .resource_mut::<NextState<MainMenuMode>>()
            .set(MainMenuMode::NewPlanet);
        app.update();
        app.world_mut().resource_mut::<NewPlanetState>().name = "Kepler".into();
        for mode in [
            MainMenuMode::Menu,
            MainMenuMode::Credit,
            MainMenuMode::NewPlanet,
        ] {
            app.world_mut()
                .resource_mut::<NextState<MainMenuMode>>()
                .set(mode);
            app.update();
            assert_eq!(app.world().resource::<NewPlanetState>().name, "Kepler");
        }
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::InGame);
        app.update();
        assert!(!app.world().contains_resource::<NewPlanetState>());
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::MainMenu);
        app.update();
        assert_eq!(
            *app.world().resource::<State<MainMenuMode>>().get(),
            MainMenuMode::Menu
        );
        assert_eq!(
            app.world().resource::<NewPlanetState>().name,
            t!("new-planet")
        );
    }

    #[test]
    fn tutorial_waits_for_a_save_slot_then_starts_once() {
        let mut app = App::new();
        app.add_plugins(MenuTest);
        app.update();
        app.world_mut()
            .resource_mut::<SaveState>()
            .dirs
            .push_back((SavedTime::now(), "existing".into()));
        app.world_mut()
            .resource_mut::<NextState<MainMenuMode>>()
            .set(MainMenuMode::Tutorial);
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Starts>().0, 0);
        app.world_mut().resource_mut::<SaveState>().dirs.clear();
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Starts>().0, 1);
        assert_eq!(
            *app.world().resource::<State<MainMenuMode>>().get(),
            MainMenuMode::Menu
        );
    }

    #[test]
    fn menu_error_is_cleared_on_dismissal() {
        let mut app = App::new();
        app.add_plugins(MenuTest);
        app.update();
        app.world_mut().trigger(ManagePlanetError::Decode);
        app.update();
        assert_eq!(
            *app.world().resource::<State<MainMenuMode>>().get(),
            MainMenuMode::Error
        );
        app.world_mut()
            .resource_mut::<NextState<MainMenuMode>>()
            .set(MainMenuMode::Menu);
        app.update();
        assert!(!app.world().contains_resource::<ManagePlanetError>());
    }
}
