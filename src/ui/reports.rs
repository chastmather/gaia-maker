use crate::{reporting::report::Reporting, world::Planet};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::{
    draw::TileWorld,
    screen::{Centering, OccupiedScreenSpace},
};

use super::{UiTextures, WindowsOpenState};

const DEFAULT_WINDOW_WIDTH: f32 = 220.0;
const DEFAULT_WINDOW_HEIGHT: f32 = 105.0;

pub fn reports_window(
    _: On<Add<Planet>>,
    cmd: Commands,
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    textures: Res<UiTextures>,
    reports: Res<Reporting>,
    // mut se_player: SoundEffectPlayer,
    // mut n_items_prev: Local<Option<usize>>,
) {
    // if er_switch_planet.read().last().is_some() {
    //     *n_items_prev = None;
    // }

    if !wos.reports {
        let rect = egui::Window::new("reports-expander")
            .anchor(
                egui::Align2::LEFT_BOTTOM,
                [occupied_screen_space.stat_width, 0.0],
            )
            .frame(super::misc::small_window_frame(
                egui_ctxs.ctx_mut().unwrap(),
            ))
            .resizable(false)
            .title_bar(false)
            .show(egui_ctxs.ctx_mut().unwrap(), |ui| {
                if ui
                    .add(super::image_button(textures.get("ui/icon-reports")))
                    .on_hover_text(t!("reports"))
                    .clicked()
                {
                    wos.reports = true;
                }
            })
            .unwrap()
            .response
            .rect;
        occupied_screen_space.push_egui_window_rect(rect);
        return;
    }

    let rect = egui::Window::new("reports-window")
        .anchor(
            egui::Align2::LEFT_BOTTOM,
            [occupied_screen_space.stat_width, 0.0],
        )
        .title_bar(false)
        .default_width(DEFAULT_WINDOW_WIDTH)
        .default_height(DEFAULT_WINDOW_HEIGHT)
        .show(egui_ctxs.ctx_mut().unwrap(), |ui| {
            ui.horizontal(|ui| {
                if ui.button("▼").clicked() {
                    wos.reports = false;
                }
                ui.heading(t!("reports"));
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .auto_shrink(egui::Vec2b::new(false, false))
                .show(ui, |ui| {
                    report_list(ui, &reports, cmd);
                });
        })
        .unwrap()
        .response
        .rect;
    occupied_screen_space.push_egui_window_rect(rect);
}

pub fn report_list(ui: &mut egui::Ui, reports: &Reporting, mut cmd: Commands) {
    for report in reports {
        let (style, text) = report.1.text();
        ui.horizontal(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.label(style.icon());
            if let Some(pos) = report.1.content.pos() {
                if ui.link(text).clicked() {
                    cmd.trigger(Centering::new(pos.origin().translation.truncate()));
                }
            } else {
                ui.label(text);
            }
        });
    }
}
