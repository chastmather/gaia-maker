use crate::buildings::structure::{
    BuildingAttrs, SpaceBuilding, SpaceBuildingAttrMap, StructureAttrMap,
};
use crate::sim::resources::{Cost, Resources};
use crate::sim::simulation::PlanetRefresh;
use crate::world::{BuildingControlValue, Planet};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{self, epaint, load::SizedTexture},
};
use compact_str::format_compact;
use strum::IntoEnumIterator;

use super::{
    HELP_TOOLTIP_WIDTH, OccupiedScreenSpace, UiTextures, WindowsOpenState, help::HelpItem,
};
use crate::audio::SoundEffectPlayer;

const BUILDING_BACKGROUND_SIZE: (usize, usize) = (336, 48);

pub fn space_buildings_window(
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    mut planet: ResMut<Planet>,
    res: Res<Resources>,
    mut commands: Commands,
    window: bevy::prelude::Query<
        &mut bevy::window::Window,
        bevy::prelude::With<bevy::window::PrimaryWindow>,
    >,
    textures: Res<UiTextures>,
    structures: Res<StructureAttrMap>,
    space_buildings: Res<SpaceBuildingAttrMap>,
    mut se_player: SoundEffectPlayer,
) {
    if !wos.space_building {
        return;
    }
    let window_width = window.single().unwrap().width();
    let ctx = egui_ctxs.ctx_mut().unwrap();

    let rect = egui::Window::new("space-buildings-window")
        .anchor(
            egui::Align2::LEFT_TOP,
            [
                occupied_screen_space.tools_expander_width,
                occupied_screen_space.toolbar_height,
            ],
        )
        .title_bar(false)
        .resizable(egui::Vec2b::new(false, true))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("◀").clicked() {
                    wos.space_building = false;
                }
                ui.heading(t!("space-buildings"));
            });
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, kind) in SpaceBuilding::iter().enumerate() {
                    if i != 0 {
                        ui.separator();
                    }
                    ui.vertical(|ui| {
                        buildng_row(
                            ui,
                            kind,
                            &mut planet,
                            &res,
                            &mut commands,
                            &textures,
                            &structures,
                            &space_buildings,
                            &space_buildings[&kind],
                            window_width,
                            &mut se_player,
                        );
                    });
                }
            });
        })
        .unwrap()
        .response
        .rect;
    occupied_screen_space.push_egui_window_rect(rect);
}

pub fn buildng_row(
    ui: &mut egui::Ui,
    kind: SpaceBuilding,
    planet: &mut Planet,
    res: &Resources,
    commands: &mut Commands,
    textures: &UiTextures,
    structures: &StructureAttrMap,
    space_buildings: &SpaceBuildingAttrMap,
    attrs: &BuildingAttrs,
    window_width: f32,
    se_player: &mut SoundEffectPlayer,
) {
    let build_max = attrs.build_max.unwrap();
    let cannot_build_reason = if build_max <= planet.space_building(kind).n {
        Some(CannotBuildReason::Limit)
    } else if let std::ops::ControlFlow::Break(cost) = attrs.buildable(res) {
        Some(CannotBuildReason::Cost(cost))
    } else {
        None
    };
    let building = planet.space_building_mut(kind);
    let n = building.n;

    ui.horizontal(|ui| {
        let building_text = format!("{} ({}/{})", t!(kind), building.n, build_max);
        ui.add(egui::Label::new(building_text).extend());
    });

    let response = ui.add(BuildingImage::new(kind, building.n, textures));
    if response.hovered() {
        let help_item = HelpItem::SpaceBuildings(kind);
        let right_top = response.rect.right_top();
        let pos = if right_top.x + HELP_TOOLTIP_WIDTH < window_width {
            right_top
        } else {
            response.rect.left_top() + egui::vec2(-HELP_TOOLTIP_WIDTH - 20.0, 0.0)
        };

        super::misc::show_tooltip_at(&response.ctx, response.layer_id, response.id, pos, |ui| {
            ui.set_max_width(HELP_TOOLTIP_WIDTH);
            help_item.ui(ui, textures, structures, space_buildings);
        });
    }

    ui.horizontal(|ui| {
        if let Some(cannot_build_reason) = cannot_build_reason {
            ui.add_enabled(false, egui::Button::new("+1"))
                .on_disabled_hover_ui(|ui| cannot_build_reason.ui(ui, textures));
        } else if ui.button("+1").clicked() {
            commands.run_system_cached_with(SpaceBuilding::build, kind);
            commands.run_schedule(PlanetRefresh);
            se_player.play("build-space");
        }

        if build_max >= 5 {
            if let Some(cannot_build_reason) = cannot_build_reason {
                ui.add_enabled(false, egui::Button::new("+5"))
                    .on_disabled_hover_ui(|ui| cannot_build_reason.ui(ui, textures));
            } else if ui.button("+5").clicked() {
                for _ in 0..5 {
                    commands.run_system_cached_with(SpaceBuilding::build, kind);
                    commands.run_schedule(PlanetRefresh);
                }
                se_player.play("build-space");
            }
        }

        if attrs.power < 0.0 {
            if n > 0 {
                if ui.button("-1").clicked() {
                    commands.run_system_cached_with(SpaceBuilding::demolish, (kind, 1));
                    commands.run_schedule(PlanetRefresh);
                    se_player.play("demolish");
                }
                if build_max >= 5 && ui.button("-5").clicked() {
                    commands.run_system_cached_with(SpaceBuilding::demolish, (kind, 5));
                    commands.run_schedule(PlanetRefresh);
                    se_player.play("demolish");
                }
            } else {
                ui.add_visible(false, egui::Button::new("-1"));
                if build_max >= 5 {
                    ui.add_visible(false, egui::Button::new("-5"));
                }
            }
        }
    });

    let building = planet.space_building_mut(kind);
    match &mut building.control {
        BuildingControlValue::AlwaysEnabled => {}
        BuildingControlValue::IncreaseRate(rate) => {
            ui.spacing_mut().slider_width = 220.0;
            if ui
                .add(egui::Slider::new(rate, -100..=100).suffix("%"))
                .changed()
            {
                commands.run_schedule(PlanetRefresh);
                se_player.play_if_stopped("slider");
            }
        }
    }
}

struct BuildingImage {
    building: SizedTexture,
    background: SizedTexture,
    background_star: Option<SizedTexture>,
    left_padding: f32,
    n: usize,
}

impl BuildingImage {
    fn new(kind: SpaceBuilding, n: usize, textures: &UiTextures) -> Self {
        let (background_star, left_padding) = match kind {
            SpaceBuilding::DysonSwarmUnit => {
                let t = textures.get("ui/background-building-star");
                let left_padding = t.size.x;
                (Some(t), left_padding)
            }
            SpaceBuilding::OrbitalMirror => {
                (Some(textures.get("ui/background-building-planet")), 0.0)
            }
            SpaceBuilding::IonIrradiator => {
                let t = textures.get("ui/background-building-planet-left");
                let left_padding = t.size.x;
                (Some(t), left_padding)
            }
            _ => (None, 0.0),
        };
        Self {
            building: textures.get(format_compact!("ui/building-{}", kind.as_ref())),
            background: textures.get("ui/background-building-space"),
            background_star,
            left_padding,
            n,
        }
    }
}

impl egui::Widget for BuildingImage {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let size = egui::Vec2::new(
            BUILDING_BACKGROUND_SIZE.0 as _,
            BUILDING_BACKGROUND_SIZE.1 as _,
        );
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));

        if ui.is_rect_visible(response.rect) {
            let painter = ui.painter();
            painter.add(
                epaint::RectShape::filled(rect, 0, egui::Color32::WHITE)
                    .with_texture(self.background.id, uv),
            );

            if let Some(background_star) = &self.background_star {
                painter.add(
                    epaint::RectShape::filled(
                        egui::Rect::from_min_size(rect.min, background_star.size),
                        0,
                        egui::Color32::WHITE,
                    )
                    .with_texture(background_star.id, uv),
                );
            }

            let n = std::cmp::min(
                self.n,
                (rect.width() - self.left_padding) as usize / self.building.size.x as usize,
            );
            for i in 0..n {
                let v = egui::Vec2::new(
                    self.building.size.x * i as f32 + self.left_padding,
                    0.5 * (rect.height() - self.building.size.y),
                );
                painter.add(
                    epaint::RectShape::filled(
                        egui::Rect::from_min_size(rect.min + v, self.building.size),
                        0,
                        egui::Color32::WHITE,
                    )
                    .with_texture(self.building.id, uv),
                );
            }
        }
        response
    }
}

#[derive(Clone, Copy, Debug)]
enum CannotBuildReason {
    Limit,
    Cost(Cost),
}

impl CannotBuildReason {
    fn ui(&self, ui: &mut egui::Ui, textures: &UiTextures) {
        match self {
            Self::Limit => {
                ui.label(
                    egui::RichText::new(t!("building-limit-reached")).color(egui::Color32::RED),
                );
            }
            Self::Cost(cost) => {
                ui.horizontal_centered(|ui| {
                    ui.label(egui::RichText::new(t!("not-enough")).color(egui::Color32::RED));
                    let image = match cost {
                        Cost::Power {
                            min_cost: _,
                            cycles: _,
                        } => "ui/icon-power",
                        Cost::Material { min_cost: _ } => "ui/icon-material",
                        Cost::GenePoint { min_cost: _ } => "ui/icon-gene",
                    };
                    ui.image(textures.get(image));
                });
            }
        }
    }
}
