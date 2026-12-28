use crate::manage_planet::{DeleteSaveRequested, LoadPlanetRequested, SaveState};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use super::{MainMenuMode, OccupiedScreenSpace, WindowsOpenState};
use crate::{
    audio::SoundEffectPlayer,
    saveload::{SaveSubDirItem, SavedTime},
};

#[derive(Default, Debug)]
pub(super) struct WindowState {
    need_init: NeedInit,
    planet_name: String,
    current_sub_dir: String,
    dirs: Vec<(SavedTime, String)>,
    file_list: Vec<SaveSubDirItem>,
    delete: bool,
    delete_modal: Option<DeleteModal>,
}

#[derive(Clone, Default, Debug)]
struct DeleteModal {
    sub_dir_name: String,
    all: bool,
    auto: bool,
    n: usize,
    time: Option<SavedTime>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum NeedInit {
    None,
    Files,
    #[default]
    All,
}

pub(super) fn load_window(
    mut egui_ctxs: EguiContexts,
    mut cmd: Commands,
    mut ws: Local<WindowState>,
    save_state: Res<SaveState>,
    mut se_player: SoundEffectPlayer,
    mut next: ResMut<NextState<MainMenuMode>>,
    game: Res<State<crate::GameState>>,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
) -> Result {
    let in_game = *game == crate::GameState::InGame;
    if in_game {
        debug_assert!(!(wos.save && wos.load));
        if !wos.load {
            return Ok(());
        }
        occupied_screen_space.opening_modal = true;
    }

    let ctx = egui_ctxs.ctx_mut()?;
    let playing_name = save_state.current_save_sub_dir.as_str();
    if let Some(delete) = ws.delete_modal.as_ref() {
        if let Some(confirmed) = delete.show(ctx) {
            if confirmed {
                cmd.trigger(DeleteSaveRequested {
                    sub_dir_name: delete.sub_dir_name.clone(),
                    all: delete.all,
                    auto: delete.auto,
                    n: delete.n,
                });
                ws.need_init = if delete.all {
                    NeedInit::All
                } else {
                    NeedInit::Files
                };
            }
            ws.delete_modal = None;
            se_player.play("select-item");
        }
        return Ok(());
    }

    if ws.need_init != NeedInit::None {
        if ws.need_init == NeedInit::All {
            ws.current_sub_dir = playing_name.to_owned();
            ws.dirs = crate::platform::save_sub_dirs()
                .map_err(|e| {
                    log::warn!("{:?}", e);
                })
                .unwrap_or_default();
        }
        if ws.current_sub_dir.is_empty() {
            ws.planet_name.clear();
            ws.file_list.clear();
        } else {
            let (list, planet_name) = crate::saveload::read_save_sub_dir(&ws.current_sub_dir);
            ws.planet_name = planet_name;
            ws.file_list = list;
        }
        ws.need_init = NeedInit::None;
    }

    let mut selected = None;
    let mut delete_all = false;
    let mut close = false;
    let load_or_delete = if ws.delete { t!("delete") } else { t!("load") };

    egui::Modal::new("load".into()).show(ctx, |ui| {
        ui.horizontal(|ui| {
            egui::ScrollArea::vertical()
                .min_scrolled_height(300.0)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_min_width(150.0);
                        ui.set_min_height(300.0);
                        let mut choice = None;
                        for (_, sub_dir) in &ws.dirs {
                            if ui
                                .selectable_label(*sub_dir == ws.current_sub_dir, sub_dir)
                                .clicked()
                            {
                                choice = Some(sub_dir.clone());
                            }
                        }
                        if let Some(sub_dir) = choice {
                            let (list, planet_name) = crate::saveload::read_save_sub_dir(&sub_dir);
                            ws.current_sub_dir = sub_dir;
                            ws.planet_name = planet_name;
                            ws.file_list = list;
                            se_player.play("select-item");
                        }
                    });
                });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_min_width(290.0);
                if ws.current_sub_dir.is_empty() {
                    return;
                }

                ui.heading(&ws.planet_name);
                ui.add_space(2.0);
                let enabled = if ws.delete {
                    ws.current_sub_dir != playing_name
                } else {
                    !ws.file_list.is_empty()
                };
                if ui
                    .add_enabled(enabled, egui::Button::new(load_or_delete.clone()))
                    .clicked()
                {
                    if ws.delete {
                        delete_all = true;
                    } else {
                        selected = ws.file_list.first().cloned();
                    }
                }
                ui.add_space(2.0);

                let row_height = egui::TextStyle::Body.resolve(ui.style()).size * 1.2;
                let table = egui_extras::TableBuilder::new(ui)
                    .striped(true)
                    .resizable(false)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(egui_extras::Column::auto().at_least(39.0))
                    .column(egui_extras::Column::auto().at_least(145.0))
                    .column(egui_extras::Column::auto().at_least(64.0))
                    .min_scrolled_height(0.0);

                table
                    .max_scroll_height(220.0)
                    .header(row_height, |mut header| {
                        header.col(|_ui| {});
                        header.col(|ui| {
                            ui.strong(t!("date-saved"));
                        });
                        header.col(|_ui| {});
                    })
                    .body(|mut body| {
                        for item in &ws.file_list {
                            body.row(row_height, |mut row| {
                                row.col(|ui| {
                                    if item.auto {
                                        ui.label("Auto");
                                    } else {
                                        ui.label("");
                                    }
                                });
                                row.col(|ui| {
                                    ui.label(item.time.to_string());
                                });
                                row.col(|ui| {
                                    let enabled = if ws.delete {
                                        ws.current_sub_dir != playing_name || ws.file_list.len() > 1
                                    } else {
                                        true
                                    };
                                    if ui
                                        .add_enabled(
                                            enabled,
                                            egui::Button::new(load_or_delete.clone()),
                                        )
                                        .clicked()
                                    {
                                        selected = Some(item.clone());
                                    }
                                });
                            });
                        }
                    });
            });
        });
        ui.add(egui::Separator::default().spacing(2.0).horizontal());
        ui.vertical_centered(|ui| {
            let response = ui.button(t!("cancel"));
            if response.clicked() {
                close = true;
                se_player.play("window-close");
            }
            let rect =
                egui::Rect::from_min_size(response.rect.right_top(), egui::Vec2::new(100.0, 10.0));
            if ui
                .put(rect, egui::Checkbox::new(&mut ws.delete, t!("delete")))
                .clicked()
            {
                se_player.play("select-item");
            }
        });
    });

    if let Some(selected) = selected {
        if ws.delete {
            ws.delete_modal = Some(DeleteModal {
                sub_dir_name: ws.current_sub_dir.clone(),
                auto: selected.auto,
                n: selected.n,
                all: ws.file_list.len() == 1,
                time: Some(selected.time),
            });
        } else {
            cmd.trigger(LoadPlanetRequested {
                sub_dir_name: ws.current_sub_dir.clone(),
                auto: selected.auto,
                n: selected.n,
            });
            close = true;
        }
        se_player.play("select-item");
    }
    if delete_all {
        ws.delete_modal = Some(DeleteModal {
            sub_dir_name: ws.current_sub_dir.clone(),
            all: true,
            ..Default::default()
        });
        se_player.play("select-item");
    }
    if close {
        ws.delete = false;
        ws.need_init = NeedInit::All;
        if in_game {
            wos.load = false;
        } else {
            next.set(MainMenuMode::Menu);
        }
    }
    Ok(())
}

impl DeleteModal {
    fn show(&self, ctx: &egui::Context) -> Option<bool> {
        let mut confirmed = None;
        egui::Modal::new("delete-save".into()).show(ctx, |ui| {
            ui.label(t!("msg", "delete-save-data"));
            ui.add_space(5.0);
            let s = if let Some(time) = self.time.clone() {
                format!("{} ({})", time, self.sub_dir_name)
            } else {
                self.sub_dir_name.to_string()
            };
            ui.label(s);
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                if ui.button(t!("delete")).clicked() {
                    confirmed = Some(true);
                }
                if ui.button(t!("cancel")).clicked() {
                    confirmed = Some(false);
                }
            });
        });

        confirmed
    }
}

pub(super) fn check_save_limit(
    mut contexts: EguiContexts,
    mut cmd: Commands,
    saves: Res<SaveState>,
    mut next: ResMut<NextState<MainMenuMode>>,
) -> Result {
    let Some((_, name)) = saves.dirs.front() else {
        return Ok(());
    };
    let ctx = contexts.ctx_mut()?;
    egui::Modal::new("check-save-limit".into()).show(ctx, |ui| {
        ui.label(t!("msg", "save-limit"));
        ui.strong(t!("msg", "save-limit-strong"));
        ui.add_space(5.0);
        ui.strong(t!("msg", "save-limit-file"; name = name));
        ui.add_space(5.0);
        ui.label(t!("msg", "save-limit-supplement"));

        ui.horizontal(|ui| {
            if ui.button(t!("delete")).clicked() {
                cmd.trigger(DeleteSaveRequested {
                    sub_dir_name: name.clone(),
                    all: true,
                    auto: false,
                    n: 0,
                });
            }
            if ui.button(t!("cancel")).clicked() {
                next.set(MainMenuMode::Menu);
            }
        });
    });

    Ok(())
}
