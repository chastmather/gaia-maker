use crate::buildings::requirement::Requirement;
use crate::buildings::structure::{
    SpaceBuilding, SpaceBuildingAttrMap, Structure, StructureAttrMap,
};
use crate::civilization::civ::Civs;
use crate::ecology::animal::{AnimalEvolution, AnimalId, CivProb};
use crate::sim::simulation::PlanetRefresh;
use crate::terrain::biome::Forestation;
use crate::world::{BuildingControlValue, Planet};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use strum::{AsRefStr, EnumIter, IntoEnumIterator};

use crate::{audio::SoundEffectPlayer, screen::OccupiedScreenSpace};

use super::{HELP_TOOLTIP_WIDTH, UiTextures, WindowsOpenState, help::HelpItem};

const SLIDER_WIDTH: f32 = 250.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, AsRefStr, EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Panel {
    #[default]
    Planet,
    Civilization,
}

pub fn control_window(
    mut commands: Commands,
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    mut planet: ResMut<Planet>,
    mut forestation: ResMut<Forestation>,
    mut animal_evolution: ResMut<AnimalEvolution>,
    mut civ_prob: ResMut<CivProb>,
    structures: Res<StructureAttrMap>,
    space_buildings: Res<SpaceBuildingAttrMap>,
    textures: Res<UiTextures>,
    mut current_panel: Local<Panel>,
    mut current_civ_id: Local<Option<AnimalId>>,
    mut se_player: SoundEffectPlayer,
    mut civs: ResMut<Civs>,
) {
    if !wos.control {
        return;
    }

    let ctx = egui_ctxs.ctx_mut().unwrap();
    let rect = egui::Window::new("control-window")
        .anchor(
            egui::Align2::LEFT_TOP,
            [
                occupied_screen_space.tools_expander_width,
                occupied_screen_space.toolbar_height,
            ],
        )
        .title_bar(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("◀").clicked() {
                    wos.control = false;
                }
                ui.heading(t!("control"));
            });
            ui.separator();

            ui.horizontal(|ui| {
                for panel in Panel::iter() {
                    if ui
                        .selectable_value(&mut *current_panel, panel, t!(panel))
                        .clicked()
                    {
                        se_player.play("select-item");
                    }
                }
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .auto_shrink(egui::Vec2b::new(false, false))
                .show(ui, |ui| match *current_panel {
                    Panel::Planet => planet_control(
                        ui,
                        &textures,
                        &mut planet,
                        &mut forestation,
                        &mut animal_evolution,
                        &mut civ_prob,
                        &mut se_player,
                        &mut commands,
                        &civs,
                    ),
                    Panel::Civilization => civ_control(
                        ui,
                        &textures,
                        &mut civs,
                        &structures,
                        &space_buildings,
                        &mut current_civ_id,
                        &mut se_player,
                    ),
                });
        })
        .unwrap()
        .response
        .rect;
    occupied_screen_space.push_egui_window_rect(rect);
}

fn planet_control(
    ui: &mut egui::Ui,
    textures: &UiTextures,
    planet: &mut Planet,
    forestation: &mut Forestation,
    animal_evolution: &mut AnimalEvolution,
    civ_prob: &mut CivProb,
    se_player: &mut SoundEffectPlayer,
    commands: &mut Commands,
    civs: &Civs,
) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    ui.spacing_mut().slider_width = SLIDER_WIDTH;

    // Orbital mirror
    ui.horizontal(|ui| {
        ui.heading(t!("orbital-mirror"));
        ui.image(textures.get("ui/icon-help"))
            .on_hover_text(t!("help/control/orbital-mirror"));
    });
    let building = planet.space_building_mut(SpaceBuilding::OrbitalMirror);
    if building.n > 0 {
        if let BuildingControlValue::IncreaseRate(rate) = &mut building.control
            && ui
                .add(egui::Slider::new(rate, -100..=100).suffix("%"))
                .changed()
        {
            commands.run_schedule(PlanetRefresh);
            se_player.play_if_stopped("slider");
        }
    } else {
        ui.horizontal(|ui| {
            ui.image(textures.get("ui/icon-cross"));
            ui.label(t!("msg/control-need-orbital-mirror"));
        });
    }
    ui.separator();

    // Forestation speed
    ui.horizontal(|ui| {
        ui.heading(t!("forestation-speed"));
        ui.image(textures.get("ui/icon-help"))
            .on_hover_text(t!("help/control/forestation-speed"));
    });
    let requirement = Requirement::StructureBuilt {
        kind: Structure::FertilizationPlant,
        n: 1,
    };
    if requirement.check(planet, civs) {
        if ui
            .add(egui::Slider::new(&mut forestation.0, 0..=100).suffix("%"))
            .changed()
        {
            se_player.play_if_stopped("slider");
        }
    } else {
        ui.horizontal(|ui| {
            ui.image(textures.get("ui/icon-cross"));
            ui.label(t!("msg/control-need-fertilization-plant"));
        });
    }

    // Animal Evolution
    ui.horizontal(|ui| {
        ui.heading(t!("animal-evolution"));
        ui.image(textures.get("ui/icon-help"))
            .on_hover_text(t!("help/control/animal-evolution"));
    });
    if ui
        .add(egui::Slider::new(&mut animal_evolution.0, 0..=200).suffix("%"))
        .changed()
    {
        se_player.play_if_stopped("slider");
    }

    // Civilization Probability
    ui.horizontal(|ui| {
        ui.heading(t!("civ-probability"));
        ui.image(textures.get("ui/icon-help"))
            .on_hover_text(t!("help/control/civ-probability"));
    });
    if ui
        .add(egui::Slider::new(&mut civ_prob.0, 0..=200).suffix("%"))
        .changed()
    {
        se_player.play_if_stopped("slider");
    }
}

fn civ_control(
    ui: &mut egui::Ui,
    textures: &UiTextures,
    civs: &mut Civs,
    structures: &StructureAttrMap,
    space_buildings: &SpaceBuildingAttrMap,
    current_civ_id: &mut Option<AnimalId>,
    se_player: &mut SoundEffectPlayer,
) {
    let x_tooltip = ui.response().rect.right_top().x + 3.0;
    let Some(first) = civs.first() else {
        *current_civ_id = None;
        ui.label(t!("no-civilization"));
        return;
    };
    let mut selected = current_civ_id
        .filter(|id| civs.iter().any(|c| c.id == *id))
        .unwrap_or(first.id);
    ui.spacing_mut().slider_width = SLIDER_WIDTH;
    let response = egui::ComboBox::from_id_salt("select-civilization")
        .selected_text(civs.name(selected))
        .show_ui(ui, |ui| {
            for civ in civs.iter() {
                if ui
                    .selectable_value(&mut selected, civ.id, civs.name(civ.id))
                    .clicked()
                {
                    se_player.play("select-item");
                }
            }
        })
        .response;
    if response.clicked() {
        se_player.play("select-item");
    }
    *current_civ_id = Some(selected);
    let civ_control = &mut civs.iter_mut().find(|c| c.id == selected).unwrap().civ_control;

    ui.separator();

    // Population growth
    ui.horizontal(|ui| {
        ui.heading(t!("population-growth"));
        ui.image(textures.get("ui/icon-help"))
            .on_hover_text(t!("help/control/population-growth"));
    });
    if ui
        .add(egui::Slider::new(&mut civ_control.pop_growth, 0..=200).suffix("%"))
        .changed()
    {
        se_player.play_if_stopped("slider");
    }
    ui.separator();

    // Technology development
    ui.horizontal(|ui| {
        ui.heading(t!("technology-development"));
        ui.image(textures.get("ui/icon-help"))
            .on_hover_text(t!("help/control/technology-development"));
    });
    if ui
        .add(egui::Slider::new(&mut civ_control.tech_development, 0..=200).suffix("%"))
        .changed()
    {
        se_player.play_if_stopped("slider");
    }
    ui.separator();

    // Aggressiveness
    ui.horizontal(|ui| {
        ui.heading(t!("aggressiveness"));
        ui.image(textures.get("ui/icon-help"))
            .on_hover_text(t!("help/control/aggressiveness"));
    });
    if ui
        .add(egui::Slider::new(&mut civ_control.aggressiveness, 0..=200).suffix("%"))
        .changed()
    {
        se_player.play_if_stopped("slider");
    }
    ui.separator();

    // Energy source weight
    ui.horizontal(|ui| {
        ui.heading(t!("energy-source-weight"));
        ui.image(textures.get("ui/icon-help"))
            .on_hover_text(t!("help/control/energy-source-weight"));
    });
    for (energy_source, weight) in &mut civ_control.energy_weight {
        ui.horizontal(|ui| {
            ui.image(textures.get(format!("ui/icon-energy-source-{}", energy_source.as_ref())))
                .on_hover_text(t!("energy_source", energy_source));
            let response = ui.add(egui::Slider::new(weight, 0..=100).suffix("%"));
            if response.changed() {
                se_player.play_if_stopped("slider");
            }
            if response.hovered() {
                let help_item = HelpItem::EnergySources(*energy_source);
                let pos = egui::pos2(x_tooltip, response.rect.right_top().y);

                super::misc::show_tooltip_at(
                    &response.ctx,
                    response.layer_id,
                    response.id,
                    pos,
                    |ui| {
                        ui.set_max_width(HELP_TOOLTIP_WIDTH);
                        ui.strong(t!("energy_source", energy_source));
                        ui.separator();
                        help_item.ui(ui, textures, structures, space_buildings);
                    },
                );
            }
        });
    }
}
