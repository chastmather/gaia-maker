use crate::reporting::achievement::Achievement;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use compact_str::format_compact;
use strum::IntoEnumIterator;

use super::{UiTextures, WindowsOpenState};
use crate::{achievement_save::UnlockedAchievements, screen::OccupiedScreenSpace};

pub(super) fn achievements_window(
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    unlocked_achievements: Res<UnlockedAchievements>,
    textures: Res<UiTextures>,
) {
    let ctx = egui_ctxs.ctx_mut().unwrap();
    let rect = egui::Window::new(t!("achievements"))
        .constrain_to(super::misc::constrain_to_rect(
            ctx,
            occupied_screen_space.toolbar_height,
        ))
        .resizable(egui::Vec2b::new(false, false))
        .open(&mut wos.achievements)
        .show(ctx, |ui| {
            {
                let description_width = 220.0;
                let layout = egui::Layout::left_to_right(egui::Align::Min);
                Achievement::iter()
                    .collect::<Vec<_>>()
                    .chunks(6)
                    .for_each(|achievement_chunk| {
                        ui.with_layout(layout, |ui| {
                            for achievement in achievement_chunk {
                                let unlocked = unlocked_achievements.contains(achievement);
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
                    });
            };
        })
        .unwrap()
        .response
        .rect;
    occupied_screen_space.push_egui_window_rect(rect);
}
