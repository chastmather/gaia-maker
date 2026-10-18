use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use compact_str::format_compact;

use super::{UiTextures, WindowsOpenState};
use crate::{
    achievement_save::UnlockedAchievements, planet::ACHIEVEMENTS, screen::OccupiedScreenSpace,
};

pub fn achievements_window(
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    unlocked_achievements: Res<UnlockedAchievements>,
    textures: Res<UiTextures>,
) {
    if !wos.achievements {
        return;
    }

    let ctx = egui_ctxs.ctx_mut().unwrap();
    let rect = egui::Window::new(t!("achievements"))
        .constrain_to(super::misc::constrain_to_rect(ctx, &occupied_screen_space))
        .resizable(egui::Vec2b::new(false, false))
        .open(&mut wos.achievements)
        .show(ctx, |ui| {
            show_achievement_list(ui, &unlocked_achievements, &textures);
        })
        .unwrap()
        .response
        .rect;
    occupied_screen_space.push_egui_window_rect(rect);
}

fn show_achievement_list(
    ui: &mut egui::Ui,
    unlocked_achievements: &UnlockedAchievements,
    textures: &UiTextures,
) {
    let description_width = 220.0;

    let layout = egui::Layout::left_to_right(egui::Align::Min);
    for achievement_chunk in ACHIEVEMENTS.chunks(6) {
        ui.with_layout(layout, |ui| {
            for achievement in achievement_chunk {
                let unlocked = unlocked_achievements.0.contains(achievement);
                let texture_name = if unlocked {
                    format_compact!("ui/achievement-{}", achievement.as_ref())
                } else {
                    "ui/achievement-locked".into()
                };
                ui.image(textures.get(texture_name)).on_hover_ui(|ui| {
                    ui.set_min_width(description_width);
                    if unlocked {
                        ui.strong(t!("achievement", achievement.as_ref()));
                    } else {
                        ui.strong("???");
                    }
                    ui.label(t!("achievement/desc", achievement.as_ref()));
                });
            }
        });
    }
}
