use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use super::{Dialog, OccupiedScreenSpace, WindowsOpenState};
use crate::{
    audio::SoundEffectPlayer,
    manage_planet::ManagePlanetError,
    planet::{Params, Planet, PlanetRefresh, Resources, Tiles},
};

pub fn dialogs(
    mut commands: Commands,
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    mut planet: ResMut<Planet>,
    mut res: ResMut<Resources>,
    mut civs: ResMut<crate::planet::Civs>,
    params: Res<Params>,
    mut se_player: SoundEffectPlayer,
    mut tiles: Tiles,
) {
    let Some(dialog) = wos.dialogs.last() else {
        return;
    };

    let mut close = false;

    let Dialog::Civilize { p, id } = dialog;

    occupied_screen_space.opening_modal = true;

    egui::Modal::new("civilize-animal".into()).show(egui_ctxs.ctx_mut().unwrap(), |ui| {
        ui.vertical_centered(|ui| {
            ui.label(t!("msg/civilize-animal"));
            ui.label(t!("animal", id));
            ui.separator();
            if ui.button(t!("ok")).clicked() {
                planet.civilize_animal(&mut tiles, *p, *id, &params, &mut res, &mut civs);
                commands.run_schedule(PlanetRefresh);
                close = true;
                se_player.play_with_priority("civilize", true);
            }
            if ui.button(t!("cancel")).clicked() {
                close = true;
                se_player.play("window-close");
            }
        });
    });

    if close {
        wos.dialogs.pop();
    }
}

pub fn error_popup(
    on: On<ManagePlanetError>,
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
) {
    occupied_screen_space.opening_modal = true;

    egui::Modal::new("error_popup".into()).show(egui_ctxs.ctx_mut().unwrap(), |ui| {
        ui.vertical_centered(|ui| {
            ui_management_planet_error(ui, on.event());
            ui.separator();
            if ui.button(t!("close")).clicked() {
                occupied_screen_space.opening_modal = false;
                ui.close()
            }
        });
    });
}

pub fn ui_management_planet_error(ui: &mut egui::Ui, e: &ManagePlanetError) {
    if matches!(e, ManagePlanetError::Decode) {
        ui.label(t!("msg/loading-failed-desc-decode-error"));
    } else {
        ui.label(t!("msg/loading-failed-desc-not-found"));
    }
}
