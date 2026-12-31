use crate::sim::resources::Resources;
use crate::world::Planet;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use super::{Dialog, OccupiedScreenSpace, WindowsOpenState};
use crate::{audio::SoundEffectPlayer, manage_planet::ManagePlanetError};

pub fn dialogs(
    mut commands: Commands,
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    mut planet: ResMut<Planet>,
    mut res: ResMut<Resources>,
    mut civs: ResMut<crate::sim::civilization::civ::Civs>,
    mut se_player: SoundEffectPlayer,
    mut dialogs: Local<Vec<Dialog>>,
) {
    egui::Modal::new("civilize-animal".into()).show(egui_ctxs.ctx_mut().unwrap(), |ui| {
        ui.vertical_centered(|ui| {
            if ui.button(t!("ok")).clicked() {
                //TODO: Obviously this is an event and its handler
                // planet.try_civilize_animal(&mut tiles, *p, *id, &params, &mut res, &mut civs);
                // commands.run_schedule(PlanetRefresh);
                // close = true;
                // se_player.play_with_priority("civilize", true);
            }
            if ui.button(t!("cancel")).clicked() {
                se_player.play("window-close");
            }
        });
    });
}

trait DialogUi {
    fn labels(&mut self, dialog: Dialog);
}

impl DialogUi for egui::Ui {
    fn labels(&mut self, dialog: Dialog) {
        self.label(t!("msg/civilize-animal"));
        let animal = dialog.to_string();
        self.label(t!("animal", animal));
        self.separator();
    }
}

pub fn error_popup(
    on: On<ManagePlanetError>,
    state: Res<State<crate::GameState>>,
    mut next: ResMut<NextState<super::MainMenuMode>>,
    mut commands: Commands,
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
) {
    if *state == crate::GameState::MainMenu {
        commands.insert_resource(on.event().clone());
        next.set(super::MainMenuMode::Error);
        return;
    }
    occupied_screen_space.opening_modal = true;

    egui::Modal::new("error_popup".into()).show(egui_ctxs.ctx_mut().unwrap(), |ui| {
        ui.vertical_centered(|ui| {
            ui.label(on.event().description());
            ui.separator();
            if ui.button(t!("close")).clicked() {
                occupied_screen_space.opening_modal = false;
                ui.close()
            }
        });
    });
}

impl ManagePlanetError {
    pub(super) fn description(&self) -> String {
        match self {
            Self::Decode => t!("msg/loading-failed-desc-decode-error"),
            Self::Other => t!("msg/loading-failed-desc-not-found"),
        }
    }
}
