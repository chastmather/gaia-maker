use crate::sim::new::GeneratePlanet;
use crate::sim::terrain::map_generator::StartPlanets;
use bevy::app::AppExit;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use strum::IntoEnumIterator;

use crate::GameState;
use crate::assets::CreditsAsset;
use crate::audio::SoundEffectPlayer;
use crate::manage_planet::{
    GlobalData, LoadPlanetRequested, ManagePlanetError, NewPlanetRequested, SaveState,
};

use crate::text_assets::{Lang, TextConfig, Translations};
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
    translations: Res<Translations>,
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
                    cmd.trigger(LoadPlanetRequested {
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
                    .selected_text(selected.to_string())
                    .show_ui(ui, |ui| {
                        Lang::iter().for_each(|lang| {
                            if ui
                                .selectable_value(&mut selected, lang, lang.to_string())
                                .clicked()
                            {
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
                    if default_name {
                        draft.name = translations
                            .text(selected, "new-planet")
                            .unwrap_or_else(|| "new-planet".into());
                    }
                }
            });
        });
    Ok(())
}

fn start_tutorial(mut cmd: Commands, mut next: ResMut<NextState<MainMenuMode>>) {
    next.set(MainMenuMode::Menu);
    cmd.trigger(NewPlanetRequested {
        name: t!(TUTORIAL_PLANET),
        start: GeneratePlanet::Preset(TUTORIAL_PLANET.into()),
    });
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
    use crate::saveload::SavedTime;

    fn menu_test_app() -> App {
        let mut app = crate::build();
        app.finish();
        app.cleanup();
        let start = std::time::Instant::now();
        while app.world().resource::<State<GameState>>().get() != &GameState::MainMenu {
            app.update();
            assert!(start.elapsed().as_secs() < 10, "timed out loading assets");
            std::thread::yield_now();
        }
        app
    }

    #[test]
    fn draft_survives_submenus_and_resets_when_returning_from_gameplay() {
        let mut app = menu_test_app();
        let presets = app.world().resource::<StartPlanets>();
        assert!(presets.iter().map(|p| p.id.as_str()).eq([
            "continental",
            "tutorial",
            "archipelago",
            "ice",
            "desert",
            "barren",
        ]));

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
        app.world_mut().trigger(NewPlanetRequested {
            name: "Kepler".into(),
            start: GeneratePlanet::Preset("continental".into()),
        });
        app.world_mut().flush();
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(100),
        ));
        for _ in 0..40 {
            app.update();
            if *app.world().resource::<State<GameState>>().get() == GameState::InGame {
                break;
            }
        }
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::InGame
        );
        {
            use crate::{
                GameSpeed,
                sim::{RefreshPlanet, resources::Resources},
                world::Planet,
            };
            let world = app.world_mut();
            assert_eq!(world.resource::<Planet>().cycles, 0);
            assert_eq!(*world.resource::<GameSpeed>(), GameSpeed::Paused);
            let material = world.resource::<Resources>().material;
            world.resource_mut::<Resources>().diff_material = 2.0;
            world.resource_mut::<Resources>().diff_gene_point = 123.0;
            world.trigger(RefreshPlanet);
            world.flush();
            world.run_schedule(FixedUpdate);
            assert_eq!(world.resource::<Planet>().cycles, 0);
            assert_eq!(world.resource::<Resources>().material, material);
            assert_ne!(world.resource::<Resources>().diff_gene_point, 123.0);
            *world.resource_mut::<GameSpeed>() = GameSpeed::Fast;
            world.run_schedule(FixedUpdate);
            assert_eq!(world.resource::<Planet>().cycles, 1);
            assert_eq!(world.resource::<Resources>().material, material + 2.0);
        }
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
    #[ignore = "wasm save-dir limit path is not exercised; native SAVE_DIRS_LIMIT is false"]
    fn tutorial_waits_for_a_save_slot() {
        let mut app = menu_test_app();
        app.world_mut()
            .resource_mut::<SaveState>()
            .dirs
            .push_back((SavedTime::now(), "existing".into()));
        app.world_mut()
            .resource_mut::<NextState<MainMenuMode>>()
            .set(MainMenuMode::Tutorial);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<MainMenuMode>>().get(),
            MainMenuMode::Tutorial
        );
        app.world_mut().resource_mut::<SaveState>().dirs.clear();
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<MainMenuMode>>().get(),
            MainMenuMode::Menu
        );
    }

    #[test]
    fn menu_error_is_cleared_on_dismissal() {
        let mut app = menu_test_app();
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
