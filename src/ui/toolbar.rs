use crate::buildings::structure::{SpaceBuildingAttrMap, Structure, StructureAttrMap};
use crate::events::EventParams;
use crate::manage_planet::SavePlanetRequested;
use crate::sim::resources::Resources;
use crate::world::Planet;
use bevy::{app::AppExit, prelude::*};
use bevy_egui::{EguiContexts, egui};
use strum::IntoEnumIterator;

use crate::{
    GameSpeed, GameState,
    achievement_save::AchievementNotification,
    audio::SoundEffectPlayer,
    draw::DisplayOpts,
    screen::{CursorMode, OccupiedScreenSpace},
    text::WithUnitDisplay,
};

use super::{UiTextures, WindowsOpenState, help::HelpItem, misc::label_with_icon};

pub fn toolbar(
    mut cmd: Commands,
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    cursor_mode: ResMut<NextState<CursorMode>>,
    mut wos: ResMut<WindowsOpenState>,
    mut speed: ResMut<GameSpeed>,
    (mut app_exit_events, mut next_game_state): (
        MessageWriter<AppExit>,
        ResMut<NextState<GameState>>,
    ),
    achievement_notification: Option<Res<AchievementNotification>>,
    mut display_opts: ResMut<DisplayOpts>,
    (textures, planet): (Res<UiTextures>, Res<Planet>),
    structures: Res<StructureAttrMap>,
    space_buildings: Res<SpaceBuildingAttrMap>,
    event_params: Res<EventParams>,
    resources: Res<Resources>,
    mut se_player: SoundEffectPlayer,
    mut right_ui_width: Local<f32>,
) {
    occupied_screen_space.reset();
    let mut edited_display_opts = *display_opts;

    let ctx = egui_ctxs.ctx_mut().unwrap();
    let mut viewport_ui = egui::Ui::new(
        ctx.clone(),
        "viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    let height = egui::Panel::top("top_panel")
        .resizable(false)
        .show(&mut viewport_ui, |ui| {
            ui.horizontal(|ui| {
                toolbar_ui(
                    &mut cmd,
                    ui,
                    cursor_mode,
                    &mut wos,
                    &mut speed,
                    (&mut app_exit_events, &mut next_game_state),
                    &textures,
                    (&planet, &resources),
                    &structures,
                    &space_buildings,
                    &event_params,
                    achievement_notification.as_ref().map(|n| n.achievement),
                    &mut edited_display_opts,
                    &mut se_player,
                    &mut right_ui_width,
                );
            });
            ui.allocate_rect(ui.available_rect_before_wrap(), egui::Sense::hover());
        })
        .response
        .rect
        .height();

    display_opts.set_if_neq(edited_display_opts);
    occupied_screen_space.toolbar_height = height;
}

fn toolbar_ui(
    cmd: &mut Commands,
    ui: &mut egui::Ui,
    mut cursor_mode: ResMut<NextState<CursorMode>>,
    wos: &mut WindowsOpenState,
    speed: &mut GameSpeed,
    (app_exit_events, next_game_state): (&mut MessageWriter<AppExit>, &mut NextState<GameState>),
    textures: &UiTextures,
    (planet, resources): (&Planet, &Resources),
    structures: &StructureAttrMap,
    space_buildings: &SpaceBuildingAttrMap,
    event_params: &EventParams,
    achievement_notification: Option<crate::reporting::achievement::Achievement>,
    display_opts: &mut DisplayOpts,
    se_player: &mut SoundEffectPlayer,
    right_ui_width: &mut f32,
) {
    let panel_width = ui.max_rect().width();

    let res = ui.horizontal(|ui| {
        // Menu buttons
        let button = |ui: &mut egui::Ui, path: &str, s: &str| {
            ui.add(super::image_button(textures.get(path)))
                .on_hover_text(t!(s))
                .clicked()
        };
        let menu_button = |path: &str| {
            egui::Button::image(textures.get(path)).min_size(egui::Vec2::new(30.0, 24.0))
        };

        let menu_clicked =
            egui::containers::menu::MenuButton::from_button(menu_button("ui/icon-game-menu"))
                .ui(ui, |ui| {
                    game_menu(cmd, ui, wos, app_exit_events, next_game_state, se_player);
                })
                .0
                .clicked();

        ui.add(egui::Separator::default().spacing(2.0).vertical());

        let menu_clicked =
            egui::containers::menu::MenuButton::from_button(menu_button("ui/icon-build"))
                .ui(ui, |ui| {
                    build_menu(
                        ui,
                        &mut cursor_mode,
                        textures,
                        structures,
                        space_buildings,
                        se_player,
                    );
                })
                .0
                .clicked()
                | menu_clicked;

        let menu_clicked =
            egui::containers::menu::MenuButton::from_button(menu_button("ui/icon-action"))
                .ui(ui, |ui| {
                    action_menu(
                        ui,
                        &mut cursor_mode,
                        textures,
                        space_buildings,
                        event_params,
                        se_player,
                    );
                })
                .0
                .clicked()
                | menu_clicked;

        let menu_clicked =
            egui::containers::menu::MenuButton::from_button(menu_button("ui/icon-layers"))
                .ui(ui, |ui| {
                    layers_menu(ui, display_opts, se_player);
                })
                .0
                .clicked()
                | menu_clicked;

        if menu_clicked {
            wos.space_building = false;
            wos.animals = false;
            wos.control = false;
            se_player.play("select-item");
        }

        ui.add(egui::Separator::default().spacing(2.0).vertical());

        // Other windows
        let resp = ui.add(super::image_button(textures.get("ui/icon-achievements")));
        let resp = if let Some(achievement) = achievement_notification {
            resp.show_tooltip_ui(|ui| {
                ui.set_width(200.0);
                ui.strong(t!("new-achievement"));
                ui.horizontal(|ui| {
                    ui.image(textures.get(format!("ui/achievement-{}", achievement.as_ref())));
                    ui.label(t!("achievement", achievement.as_ref()));
                });
            });
            resp
        } else {
            resp.on_hover_text(t!("achievements"))
        };
        if resp.clicked() {
            cmd.remove_resource::<AchievementNotification>();
            wos.achievements = !wos.achievements;
        }

        if button(ui, "ui/icon-help", "help") {
            wos.help = !wos.help;
        }

        ui.add(egui::Separator::default().spacing(2.0).vertical());

        // Game speed selector
        let texture = if *speed == GameSpeed::Paused {
            "ui/icon-speed-paused-selected"
        } else {
            "ui/icon-speed-paused"
        };
        if button(ui, texture, "speed-paused") {
            *speed = GameSpeed::Paused;
            se_player.play("select-item");
        }

        let texture = if *speed == GameSpeed::Slow {
            "ui/icon-speed-slow-selected"
        } else {
            "ui/icon-speed-slow"
        };
        if button(ui, texture, "speed-slow") {
            *speed = GameSpeed::Slow;
            se_player.play("select-item");
        }

        let texture = if *speed == GameSpeed::Medium {
            "ui/icon-speed-medium-selected"
        } else {
            "ui/icon-speed-medium"
        };
        if button(ui, texture, "speed-medium") {
            *speed = GameSpeed::Medium;
            se_player.play("select-item");
        }

        let texture = if *speed == GameSpeed::Fast {
            "ui/icon-speed-fast-selected"
        } else {
            "ui/icon-speed-fast"
        };
        if button(ui, texture, "speed-fast") {
            *speed = GameSpeed::Fast;
            se_player.play("select-item");
        }

        let hover_text = t!("stat_item", "cycles");
        ui.image(textures.get("ui/icon-cycles"))
            .on_hover_text(&hover_text);
        ui.label(format!("{}", planet.cycles))
            .on_hover_text(&hover_text);
    });
    let left_ui_width = res.response.rect.width();

    // Center space
    ui.add_space((panel_width - *right_ui_width - left_ui_width - 10.0).max(0.0));

    // Resource indicators
    let res = ui.horizontal(|ui| {
        super::indicators::power_indicator(ui, textures, resources.power, resources.used_power);
        ui.separator();
        super::indicators::material_indicator(
            ui,
            textures,
            resources.material,
            resources.diff_material,
        );
        ui.separator();
        super::indicators::gene_point_indicator(
            ui,
            textures,
            resources.gene_point,
            resources.diff_gene_point,
        );
        ui.separator();
        ui.horizontal(|ui| {
            ui.set_max_width(240.0);
            ui.add(egui::Label::new(&planet.identity.name).truncate())
                .on_hover_text(t!("stat_item", "planet-name"));
        });
    });
    *right_ui_width = res.response.rect.width();
}

fn build_menu(
    ui: &mut egui::Ui,
    cursor_mode: &mut NextState<CursorMode>,
    textures: &UiTextures,
    structures: &StructureAttrMap,
    space_buildings: &SpaceBuildingAttrMap,
    se_player: &mut SoundEffectPlayer,
) {
    if ui.button(t!("demolition")).clicked() {
        cursor_mode.set(CursorMode::Demolition);
        ui.close();
        se_player.play("select-item");
    }
    ui.separator();
    let pos_tooltip = ui.response().rect.right_top() + egui::Vec2::new(16.0, 0.0);
    for kind in Structure::iter().filter(|kind| *kind != Structure::Settlement) {
        let response = ui.button(t!(kind));
        if response.clicked() {
            cursor_mode.set(CursorMode::Build(kind));
            ui.close();
            se_player.play("select-item");
        }
        if response.hovered() {
            super::misc::show_tooltip_at(
                &response.ctx,
                response.layer_id,
                response.id,
                pos_tooltip,
                |ui| {
                    ui.set_max_width(super::HELP_TOOLTIP_WIDTH);
                    HelpItem::Facilities(kind).ui(ui, textures, structures, space_buildings);
                },
            );
        }
        ui.end_row();
    }
}

fn action_menu(
    ui: &mut egui::Ui,
    cursor_mode: &mut NextState<CursorMode>,
    textures: &UiTextures,
    space_buildings: &SpaceBuildingAttrMap,
    event_params: &EventParams,
    se_player: &mut SoundEffectPlayer,
) {
    let pos_tooltip = ui.response().rect.right_top() + egui::Vec2::new(16.0, 0.0);

    let response = ui.button(t!("civilize"));
    if response.clicked() {
        cursor_mode.set(CursorMode::Civilize);
        ui.close();
        se_player.play("select-item");
    }
    if response.hovered() {
        super::misc::show_tooltip_at(
            &response.ctx,
            response.layer_id,
            response.id,
            pos_tooltip,
            |ui| {
                ui.set_max_width(super::HELP_TOOLTIP_WIDTH);
                ui.label(egui::RichText::new(t!("cost")).strong());
                label_with_icon(
                    ui,
                    textures,
                    "ui/icon-gene",
                    WithUnitDisplay::GenePoint(event_params.civilize_cost).to_string(),
                );
                ui.separator();
                ui.label(t!("help/civilize"));
            },
        );
    }
}

fn game_menu(
    cmd: &mut Commands,
    ui: &mut egui::Ui,
    wos: &mut WindowsOpenState,
    app_exit_events: &mut MessageWriter<AppExit>,
    next_game_state: &mut NextState<GameState>,
    se_player: &mut SoundEffectPlayer,
) {
    if ui.button(t!("save")).clicked() {
        cmd.trigger(SavePlanetRequested {
            auto: false,
            new_name: None,
        });
        ui.close();
        se_player.play("select-item");
    }
    // if ui.button(format!("{}...", t!("save-as"))).clicked() {
    //     wos.save = true;
    //     ui.close();
    // }
    if ui.button(format!("{}...", t!("load"))).clicked() {
        wos.load = true;
        ui.close();
    }
    ui.separator();
    if ui.button(format!("{}...", t!("preferences"))).clicked() {
        wos.preferences = true;
        ui.close();
    }
    ui.separator();
    if ui.button(t!("main-menu")).clicked() {
        next_game_state.set(GameState::MainMenu);
        ui.close();
    }
    ui.separator();
    if ui.button(t!("exit")).clicked() {
        app_exit_events.write(bevy::app::AppExit::Success);
        ui.close();
        crate::platform::window_close();
    }
}

fn layers_menu(
    ui: &mut egui::Ui,
    display_opts: &mut DisplayOpts,
    se_player: &mut SoundEffectPlayer,
) {
    if ui.checkbox(&mut display_opts.animals, t!("animal")).clicked() {
        se_player.play("select-item");
    }
    if ui.checkbox(&mut display_opts.cities, t!("cities")).clicked() {
        se_player.play("select-item");
    }
    if ui
        .checkbox(&mut display_opts.city_icons, t!("city-icons"))
        .clicked()
    {
        se_player.play("select-item");
    }
    if ui
        .checkbox(&mut display_opts.structures, t!("structures"))
        .clicked()
    {
        se_player.play("select-item");
    }
}
