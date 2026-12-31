use super::*;
use crate::sim::civilization::civ::Civs;
use crate::sim::resources::Resources;
use crate::world::Planet;
use bevy::{diagnostic::DiagnosticsStore, ecs::system::SystemParam, prelude::*};
use bevy_egui::{EguiContexts, egui};
use geom::Coords;

use crate::{
    audio::SoundEffectPlayer,
    draw::{MapLayer, Overlay},
    screen::{CursorMode, OccupiedScreenSpace, ScreenConfig},
    text::WithUnitDisplay,
    ui::misc::LabelWithIcon,
};

pub const TILE_INFO_INDICATOR_WIDTH: f32 = 196.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OverlaySelection {
    Off,
    Layer(MapLayer),
}

#[derive(SystemParam)]
pub struct IndicatorData<'w> {
    planet: Res<'w, Planet>,
    res: Res<'w, Resources>,
    civs: Res<'w, Civs>,
    textures: Res<'w, UiTextures>,
    conf: Res<'w, ScreenConfig>,
}
///TODO: Urgent to split this up. Massive bottleneck, probably.
pub fn indicators(
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    overlay: Res<State<Overlay>>,
    mut next_overlay: ResMut<NextState<Overlay>>,
    cursor_mode: Res<State<CursorMode>>,
    data: IndicatorData,
    mut se_player: SoundEffectPlayer,
    inspected: Local<Option<Entity>>,
    diagnostics_store: Res<DiagnosticsStore>,
) {
    let IndicatorData { conf, .. } = data;
    let ctx = egui_ctxs.ctx_mut().unwrap();
    let visuals = &ctx.global_style().visuals;
    let frame = egui::Frame::default()
        .fill(visuals.window_fill.gamma_multiply(0.92))
        .stroke(visuals.window_stroke)
        .inner_margin(egui::Margin::same(4));

    let mut y = occupied_screen_space.toolbar_height;
    // Information about the hovered tile
    let rect = egui::Window::new("hover-tile-indicator")
        .vscroll(false)
        .resizable(false)
        .title_bar(false)
        .default_width(TILE_INFO_INDICATOR_WIDTH)
        .frame(frame)
        .anchor(egui::Align2::RIGHT_TOP, [0.0, y])
        .show(ctx, |ui| {
            todo!("structure is now a Settlement component");
        })
        .unwrap()
        .response
        .rect;
    y += rect.height();
    occupied_screen_space.push_egui_window_rect(rect);

    // Information about selected tool
    if *cursor_mode.get() != CursorMode::Normal {
        let rect = egui::Window::new("cursor-mode-indicator")
            .vscroll(false)
            .resizable(false)
            .title_bar(false)
            .frame(frame)
            .anchor(egui::Align2::RIGHT_TOP, [0.0, y])
            .show(ctx, |ui| {
                //       cursor_mode_indicator(ui, &cursor_mode, &textures, &res, &params, cost_list);
            })
            .unwrap()
            .response
            .rect;
        occupied_screen_space.push_egui_window_rect(rect);
        y += rect.height();
    }

    // FPS indicator
    const FPS: bevy::diagnostic::DiagnosticPath =
        bevy::diagnostic::DiagnosticPath::const_new("fps");
    if conf.show_fps {
        let rect = egui::Window::new("fps-indicator")
            .vscroll(false)
            .resizable(false)
            .title_bar(false)
            .frame(frame)
            .anchor(egui::Align2::RIGHT_TOP, [0.0, y])
            .show(ctx, |ui| {
                if let Some(fps) = diagnostics_store.get(&FPS).and_then(|d| d.average()) {
                    ui.label(format!("FPS: {fps:.2}"));
                }
            })
            .unwrap()
            .response
            .rect;
        occupied_screen_space.push_egui_window_rect(rect);
    }
}

fn cursor_mode_indicator(
    ui: &mut egui::Ui,
    cursor_mode: &CursorMode,
    textures: &UiTextures,
    res: &Resources,
    cost_list: super::CostList,
) {
    // let cost_list = crate::action::cursor_action_cost(res, cursor_mode);

    ui.label(egui::RichText::new(cursor_mode.to_string()).color(egui::Color32::WHITE));

    let texture: SizedTexture = todo!();
    let s: String = default();

    ui.horizontal(|ui| {
        cost_list.into_iter().for_each(|entry| {
            if entry.affordable {
                ui.add(LabelWithIcon::new(
                    texture,
                    egui::RichText::new(s.clone()).color(egui::Color32::RED),
                ));
            } else {
                ui.add(LabelWithIcon::new(texture, s.clone()));
            }
        });
    });
}

// impl From<(&UiTextures, Cost)> for (egui::load::SizedTexture, String) {
//     fn from(textures: &UiTextures, cost: Cost) -> (egui::load::SizedTexture, String) {
//         let (texture, s) = match cost {
//             Cost::Power {
//                 min_cost: value,
//                 cycles: _,
//             } => (
//                 textures.get("ui/icon-power"),
//                 WithUnitDisplay::Power(value).to_string(),
//             ),
//             Cost::Material { min_cost: value } => (
//                 textures.get("ui/icon-material"),
//                 WithUnitDisplay::Material(value).to_string(),
//             ),
//             Cost::GenePoint { min_cost: value } => (
//                 textures.get("ui/icon-gene"),
//                 WithUnitDisplay::GenePoint(value).to_string(),
//             ),
//         };
//         (texture, s)
//     }
// }

pub fn power_indicator(ui: &mut egui::Ui, textures: &UiTextures, power: f32, used_power: f32) {
    ui.horizontal(|ui| {
        let texture = textures.get("ui/icon-power");
        ui.image(texture);
        let used_power = crate::text::format_float_1000(used_power, 1);
        let power = crate::text::format_float_1000(power, 1);
        ui.label(format!("{used_power} / {power} TW"));
    })
    .response
    .on_hover_text(t!("power"));
}

pub fn material_indicator(
    ui: &mut egui::Ui,
    textures: &UiTextures,
    material: f32,
    diff_material: f32,
) {
    ui.horizontal(|ui| {
        let texture = textures.get("ui/icon-material");
        ui.image(texture);
        ui.label(WithUnitDisplay::Material(material).to_string());
        ui.label(
            egui::RichText::new(format!("(+{})", WithUnitDisplay::Material(diff_material))).small(),
        );
    })
    .response
    .on_hover_text(t!("material"));
}

pub fn gene_point_indicator(
    ui: &mut egui::Ui,
    textures: &UiTextures,
    gene_point: f32,
    diff_gene_point: f32,
) {
    ui.horizontal(|ui| {
        let texture = textures.get("ui/icon-gene");
        ui.image(texture);
        ui.label(WithUnitDisplay::GenePoint(gene_point).to_string());
        ui.label(egui::RichText::new(format!("({diff_gene_point:+.2})")).small());
    })
    .response
    .on_hover_text(t!("gene-points"));
}

pub fn tile_info_indicators(
    ui: &mut egui::Ui,
    p: Coords,
    planet: &Planet,
    textures: &UiTextures,
    selection: &mut OverlaySelection,
    se_player: &mut SoundEffectPlayer,
    civs: &Civs,
) {
    todo!("structure is now a Settlement component");
    //     let tile = tiles.get(p);
    //     ui.horizontal(|ui| {
    //         if ui
    //             .radio_value(selection, OverlaySelection::Off, "")
    //             .on_hover_text(t!("coordinates"))
    //             .clicked()
    //         {
    //             se_player.play("select-item");
    //         }
    //         ui.image(textures.get("ui/icon-coordinates"))
    //             .on_hover_text(t!("coordinates"));

    //         let (longitude, latitude) = planet.calc_longitude_latitude(p);
    //         ui.label(format!(
    //             "{:.0}°, {:.0}°",
    //             longitude * 180.0 * std::f32::consts::FRAC_1_PI,
    //             latitude * 180.0 * std::f32::consts::FRAC_1_PI,
    //         ))
    //         .on_hover_text(format!("{}, {}", t!("longitude"), t!("latitude")));

    //         ui.label(egui::RichText::new(format!("[{}, {}]", p.0, p.1)).small())
    //             .on_hover_text(t!("coordinates"));
    //     });

    //     let buried_carbon = if tile.buried_carbon > 5000.0 {
    //         format!("{:.1} Gt", tile.buried_carbon / 1000.0)
    //     } else {
    //         format!("{:.1} Mt", tile.buried_carbon)
    //     };

    //     let items: &[(DrawMapLayer, &str, String, &str)] = &[
    //         (
    //             DrawMapLayer::Height,
    //             "ui/icon-height",
    //             format!("{:.0} m", planet.height_above_sea_level(tile)),
    //             "height",
    //         ),
    //         (
    //             DrawMapLayer::AirTemperature,
    //             "ui/icon-air-temperature",
    //             format!("{:.1} °C", tile.temp - KELVIN_CELSIUS),
    //             "air-temperature",
    //         ),
    //         (
    //             DrawMapLayer::Rainfall,
    //             "ui/icon-rainfall",
    //             format!("{:.0} mm", tile.rainfall),
    //             "rainfall",
    //         ),
    //         (
    //             DrawMapLayer::Fertility,
    //             "ui/icon-fertility",
    //             format!("{:.0} %", tile.fertility),
    //             "fertility",
    //         ),
    //         (
    //             DrawMapLayer::Biomass,
    //             "ui/icon-biomass",
    //             format!("{:.1} kg/m²", tile.biomass),
    //             "biomass",
    //         ),
    //         (
    //             DrawMapLayer::BuriedCarbon,
    //             "ui/icon-carbon",
    //             buried_carbon,
    //             "buried-carbon",
    //         ),
    //     ];

    //     for (layer, icon, label, s) in items {
    //         let s = t!(s);
    //         ui.horizontal(|ui| {
    //             if ui
    //                 .radio_value(selection, OverlaySelection::Layer(*layer), "")
    //                 .on_hover_text(&s)
    //                 .clicked()
    //             {
    //                 se_player.play("select-item");
    //             }
    //             ui.image(textures.get(icon)).on_hover_text(&s);
    //             ui.label(label).on_hover_text(s);
    //         });
    //     }

    //     ui.separator();

    //     ui.label(t!(tile.biome));

    //     match &tile.structure {
    //         Some(Structure::Settlement(settlement)) => {
    //             let s = if settlement.pop >= Population::from(10.0) {
    //                 t!("city")
    //             } else {
    //                 t!("settlement")
    //             };
    //             ui.label(format!("{} ({})", s, t!("age", settlement.age),));
    //             ui.label(civs.name(settlement.id));
    //             ui.label(format!("{}: {:.1}", t!("population"), settlement.pop));
    //         }
    //         Some(structure) => {
    //             ui.label(t!(structure.kind().as_ref()));
    //         }
    //         None => (),
    //     }

    //     if let Some(animal) = tile.largest_animal() {
    //         ui.label(format!("{}: {}", t!("animal"), t!("animal", animal.id)));
    //     }

    //     for tile_event in tile_events.events(tiles.entity(p)) {
    //         match tile_event {
    //             EventsEnum::Fire => {
    //                 ui.label(t!("fire"));
    //             }
    //             EventsEnum::BlackDust { .. } => {
    //                 ui.label(t!("black-dust"));
    //             }
    //             EventsEnum::AerosolInjection { .. } => {
    //                 ui.label(t!("aerosol-injection"));
    //             }
    //             EventsEnum::Plague { cured, .. } => {
    //                 if !cured {
    //                     ui.label(t!("plague"));
    //                 }
    //             }
    //             EventsEnum::Vehicle { id, .. } => {
    //                 ui.label(format!("{} ({})", t!("vehicle"), civs.name(id)));
    //             }
    //             EventsEnum::Decadence { cured } => {
    //                 if !cured {
    //                     ui.label(t!("decadence"));
    //                 }
    //             }
    //             EventsEnum::War { .. } => {
    //                 ui.label(t!("war"));
    //             }
    //             EventsEnum::NuclearExplosion { .. } => {
    //                 ui.label(t!("nuclear-explosion"));
    //             }
    //             EventsEnum::Troop { id, .. } => {
    //                 ui.label(format!("{} ({})", t!("troop"), civs.name(id)));
    //             }
    //             EventsEnum::Exodus { .. } => {
    //                 ui.label(t!("exodus"));
    //             }
    //             EventsEnum::VolcanicEruption { .. } => {
    //                 ui.label(t!("volcanic-eruption"));
    //             }
    //             EventsEnum::SolarRay { .. } => {
    //                 ui.label(t!("solar-ray"));
    //             }
    //         }
    //     }
}
