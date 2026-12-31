use crate::climate::atmosphere::GasKind;
use crate::manage_planet::NewPlanetRequested;
use crate::sim::new::StartDefaults;
use crate::terrain::map_generator::{PlanetHabitability, PresetPlanet, StartPlanets};
use crate::world::PlanetIdentity;
use bevy::{prelude::*, window::PrimaryWindow};
use bevy_egui::{EguiContexts, egui};
use rand::seq::IndexedRandom;
use serde::{Deserialize, Serialize};

use crate::{
    audio::SoundEffectPlayer,
    text_assets::{RandomNameListMap, TextConfig},
    tutorial::TUTORIAL_PLANET,
};

use super::{MainMenuMode, UiTextures};

/// A ranged option in `assets/params/default.custom_planet.ron`.
#[derive(Clone, Debug, Serialize, Deserialize, FromWorld)]
pub struct NewPlanetRangedParam {
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

/// A percentage option in `assets/params/default.custom_planet.ron`.
#[derive(Clone, Debug, Serialize, Deserialize, FromWorld)]
pub struct NewPlanetPercentageParam {
    pub default_percentage: f32,
    pub max: f32,
}

/// Custom planet options from `assets/params/default.custom_planet.ron`.
#[derive(Clone, Debug, Serialize, Deserialize, Resource, Asset, TypePath)]
pub struct CustomPlanetParams {
    pub solar_constant: NewPlanetRangedParam,
    pub difference_in_elevation: NewPlanetRangedParam,
    pub water_volume: NewPlanetPercentageParam,
    pub nitrogen: NewPlanetPercentageParam,
    pub carbon_dioxide: NewPlanetPercentageParam,
}

#[derive(Resource)]
pub(super) struct NewPlanetState {
    planet: NewPlanetKind,
    pub(super) name: String,
    solar_constant: f32,
    difference_in_elevation: f32,
    water: f32,
    nitrogen: f32,
    carbon_dioxide: f32,
}

#[derive(PartialEq, Eq)]
enum NewPlanetKind {
    Id(String),
    Custom,
}

pub(super) fn init_draft(
    mut commands: Commands,
    presets: Res<StartPlanets>,
    custom: Res<CustomPlanetParams>,
) {
    let planet = presets
        .iter()
        .find(|planet| planet.id != TUTORIAL_PLANET)
        .map(|planet| NewPlanetKind::Id(planet.id.clone()))
        .unwrap_or(NewPlanetKind::Custom);

    commands.insert_resource(NewPlanetState {
        planet,
        name: t!("new-planet"),
        solar_constant: custom.solar_constant.default,
        difference_in_elevation: custom.difference_in_elevation.default,
        water: custom.water_volume.default_percentage,
        nitrogen: custom.nitrogen.default_percentage,
        carbon_dioxide: custom.carbon_dioxide.default_percentage,
    });
}

pub(super) fn reset_ime(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    window.ime_enabled = false;
}

pub(super) fn new_planet(
    mut cmd: Commands,
    mut egui_ctxs: EguiContexts,
    start_planets: Res<StartPlanets>,
    defaults: Res<StartDefaults>,
    custom: Res<CustomPlanetParams>,
    mut draft: ResMut<NewPlanetState>,
    mut next: ResMut<NextState<MainMenuMode>>,
    textures: Res<UiTextures>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    text_config: Res<TextConfig>,
    random_name_list_map: Res<RandomNameListMap>,
    mut se_player: SoundEffectPlayer,
) -> Result {
    let mut start = false;
    egui::Window::new(t!("search-new-planet"))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::new(0.0, 0.0))
        .default_width(0.0)
        .resizable(false)
        .collapsible(false)
        .min_size((500.0, 400.0))
        .show(egui_ctxs.ctx_mut()?, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                // Planet select panel
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_min_height(200.0);
                        for planet in start_planets.iter() {
                            if planet.id == TUTORIAL_PLANET {
                                continue;
                            }
                            if ui
                                .selectable_value(
                                    &mut draft.planet,
                                    NewPlanetKind::Id(planet.id.clone()),
                                    t!("planet", planet.id),
                                )
                                .clicked()
                            {
                                se_player.play("select-item");
                            }
                        }
                        if ui
                            .selectable_value(
                                &mut draft.planet,
                                NewPlanetKind::Custom,
                                t!("planet/custom"),
                            )
                            .clicked()
                        {
                            se_player.play("select-item");
                        }
                    });

                    ui.separator();

                    ui.vertical(|ui| match &draft.planet {
                        NewPlanetKind::Id(id) => {
                            if let Some(planet) = start_planets.iter().find(|p| p.id == *id) {
                                planet_desc(
                                    ui,
                                    planet,
                                    textures.get(format!("start_planets/{id}")),
                                );
                            }
                        }
                        NewPlanetKind::Custom => {
                            let mut slider = |slider: egui::Slider<'_>| {
                                if ui.add(slider).changed() {
                                    se_player.play_if_stopped("slider");
                                }
                            };
                            let solar = &custom.solar_constant;
                            let elevation = &custom.difference_in_elevation;
                            slider(
                                egui::Slider::new(&mut draft.solar_constant, solar.min..=solar.max)
                                    .text(format!("{} [W/m²]", t!("solar-constant"))),
                            );
                            slider(
                                egui::Slider::new(
                                    &mut draft.difference_in_elevation,
                                    elevation.min..=elevation.max,
                                )
                                .text(format!("{} [m]", t!("difference-in-elevation"))),
                            );
                            slider(
                                egui::Slider::new(&mut draft.water, 0.0..=100.0)
                                    .show_value(false)
                                    .text(t!("water")),
                            );
                            slider(
                                egui::Slider::new(&mut draft.nitrogen, 0.0..=100.0)
                                    .show_value(false)
                                    .text(t!("nitrogen")),
                            );
                            slider(
                                egui::Slider::new(&mut draft.carbon_dioxide, 0.0..=100.0)
                                    .show_value(false)
                                    .text(t!("carbon-dioxide")),
                            );
                        }
                    });
                });

                ui.separator();

                ui.vertical(|ui| {
                    ui.label(t!("planet-name"));
                    ui.horizontal(|ui| {
                        window.ime_enabled = false;
                        let result =
                            ui.add(egui::TextEdit::singleline(&mut draft.name).char_limit(30));
                        if result.has_focus() {
                            window.ime_enabled = true;
                            window.ime_position =
                                bevy::math::Vec2::new(result.rect.left(), result.rect.top());
                        }

                        if let Some(random_name_list) =
                            random_name_list_map.0.get(&text_config.lang)
                            && !random_name_list.0.is_empty()
                            && ui.button(t!("random-name")).clicked()
                        {
                            draft.name = random_name_list
                                .0
                                .choose(&mut rand::rng())
                                .map(|name| name.to_owned())
                                .unwrap();
                            se_player.play("select-item");
                        }
                    });
                });

                ui.separator();

                if ui.button(t!("cancel")).clicked() {
                    next.set(MainMenuMode::Menu);
                    se_player.play("window-close");
                }

                start = ui
                    .add_enabled(!draft.name.is_empty(), egui::Button::new(t!("start")))
                    .clicked();
            });
        });

    if !start {
        return Ok(());
    }
    let mut start_params = match &draft.planet {
        NewPlanetKind::Id(id) => defaults.for_preset(id, start_planets.as_slice()),
        NewPlanetKind::Custom => {
            let mut params = defaults.0.clone();
            params.identity = PlanetIdentity {
                solar_constant: draft.solar_constant,
                origin: "custom".into(),
                ..params.identity
            };
            params.initial.atmo.insert(
                GasKind::Nitrogen,
                (custom.nitrogen.max * draft.nitrogen) as f64 / 100.0,
            );
            params.initial.atmo.insert(
                GasKind::CarbonDioxide,
                (custom.carbon_dioxide.max * draft.carbon_dioxide) as f64 / 100.0,
            );
            params.geometry.difference_in_elevation = draft.difference_in_elevation;
            params.initial.water_volume = custom.water_volume.max * draft.water / 100.0;
            params
        }
    };

    start_params.identity.name = draft.name.clone();

    cmd.trigger(NewPlanetRequested {
        start: start_params,
    });
    Ok(())
}

fn planet_desc(ui: &mut egui::Ui, start_planet: &PresetPlanet, image: egui::load::SizedTexture) {
    let id = &start_planet.id;
    let color = match start_planet.habitability {
        PlanetHabitability::Ideal => egui::Color32::from_rgb(0x46, 0xCC, 0xFF),
        PlanetHabitability::Adequate => egui::Color32::GREEN,
        PlanetHabitability::Poor => egui::Color32::YELLOW,
        PlanetHabitability::Hostile => egui::Color32::RED,
    };

    ui.horizontal(|ui| {
        ui.image(image);
        ui.heading(t!("planet", id));
    });

    ui.horizontal(|ui| {
        ui.label(format!("{}: ", t!("habitability")));
        ui.label(
            egui::RichText::new(t!("habitability", start_planet.habitability))
                .strong()
                .color(color),
        );
    });

    ui.label(t!("planet/desc", id));
}

pub(super) fn assets(app: &mut App) {
    crate::assets::ron_resource::<CustomPlanetParams>(app, "params/default.custom_planet.ron");
}
