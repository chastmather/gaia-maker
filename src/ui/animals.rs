use super::{OccupiedScreenSpace, UiTextures, WindowsOpenState, misc::label_with_icon};
use crate::sim::ecology::animal::{
    AnimalAttrMap, AnimalHabitat, AnimalId, Habitability, LivingTemp,
};
use crate::world::Planet;
use crate::{audio::SoundEffectPlayer, screen::CursorMode, text::WithUnitDisplay};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use compact_str::format_compact;

impl From<Habitability<LivingTemp>> for egui::WidgetText {
    fn from(habitability: Habitability<LivingTemp>) -> Self {
        habitability.to_string().into()
    }
}

#[derive(Debug)]
pub(super) struct State {
    ordered_ids: Vec<AnimalId>,
    current: AnimalId,
    civ_default_name: String,
    civ_name: String,
}

fn animals_window(
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    mut cursor_mode: ResMut<NextState<CursorMode>>,
    planet: Res<Planet>,
    animals: Res<AnimalAttrMap>,
    textures: Res<UiTextures>,
    mut state: Local<Option<State>>,
    mut se_player: SoundEffectPlayer,
) {
    if !wos.animals {
        return;
    }
    if state.is_none() {
        *state = Some(State::new(&animals));
    }
    let state = state.as_mut().unwrap();
    let ctx = egui_ctxs.ctx_mut().unwrap();

    let rect = egui::Window::new("animal-window")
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
                    wos.animals = false;
                }
                ui.heading(t!("animals"));
            });
            ui.separator();

            ui.horizontal(|ui| {
                select_panel(ui, state, &mut se_player);
                ui.separator();
                ui.vertical(|ui| {
                    contents(
                        ui,
                        state,
                        &planet,
                        &animals,
                        &textures,
                        cursor_mode,
                        &mut se_player,
                    );
                });
            });
        })
        .unwrap()
        .response
        .rect;
    occupied_screen_space.push_egui_window_rect(rect);
}

fn contents(
    ui: &mut egui::Ui,
    state: &mut State,
    _planet: &Planet,
    animals: &AnimalAttrMap,
    textures: &UiTextures,
    mut cursor_mode: ResMut<NextState<CursorMode>>,
    se_player: &mut SoundEffectPlayer,
) {
    ui.horizontal(|ui| {
        ui.add(egui::Image::new(
            textures.get(format_compact!("animals/{}", state.current)),
        ));
        ui.heading(t!("animal", state.current));
    });

    let attr = animals.get(&state.current).unwrap();

    egui::Grid::new("table_atmo").striped(true).show(ui, |ui| {
        ui.label(t!("size"));
        ui.label(t!(attr.size));
        ui.end_row();

        ui.label(t!("cost"));
        label_with_icon(
            ui,
            textures,
            "ui/icon-gene",
            WithUnitDisplay::GenePoint(attr.spawn_cost).to_string(),
        );
        ui.end_row();

        ui.label(t!("habitat"));
        let s = match &attr.habitat {
            AnimalHabitat::Land => t!("land"),
            AnimalHabitat::Sea => t!("sea"),
            AnimalHabitat::Biomes(biomes) => biomes.iter().fold(String::new(), |s, biome| {
                if s.is_empty() {
                    t!(biome)
                } else {
                    format!("{}, {}", s, t!(biome))
                }
            }),
        };
        ui.label(s);
        ui.end_row();

        ui.label(t!("livable-temperature"));
        ui.label(attr.temp.clone());
        ui.end_row();

        ui.label(t!("civ-probability"));
        ui.label(format!("{:.0}%", attr.civ_prob * 100.0));
        ui.end_row();
    });

    ui.separator();
    ui.horizontal(|ui| {
        if ui.button(t!("spawn")).clicked() {
            cursor_mode.set(CursorMode::SpawnAnimal(state.current));
            se_player.play("select-item");
        }
    });
}

fn select_panel(ui: &mut egui::Ui, state: &mut State, se_player: &mut SoundEffectPlayer) {
    let before = state.current;
    egui::ScrollArea::vertical()
        .min_scrolled_height(200.0)
        .show(ui, |ui| {
            ui.set_min_width(80.0);
            ui.set_min_height(180.0);
            ui.vertical(|ui| {
                for id in &state.ordered_ids {
                    if ui
                        .selectable_value(&mut state.current, *id, t!("animal", id))
                        .clicked()
                    {
                        se_player.play("select-item");
                    }
                }
            });
        });

    // Selected animal changed
    if before != state.current {
        state.civ_default_name = t!("civ", state.current);
        state.civ_name = state.civ_default_name.clone();
    }
}

impl State {
    fn new(animals: &AnimalAttrMap) -> Self {
        let mut ids: Vec<_> = animals.keys().cloned().collect();
        ids.sort_unstable();
        let current = ids[0];
        Self {
            ordered_ids: ids,
            current,
            civ_default_name: String::new(),
            civ_name: String::new(),
        }
    }
}
