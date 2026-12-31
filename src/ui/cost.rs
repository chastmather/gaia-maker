use crate::sim::buildings::StructureAttrMap;
use crate::sim::ecology::animal::AnimalAttrMap;
use crate::sim::events::EventParams;
use crate::sim::resources::{Cost, Resources};
use bevy_egui::egui::{self, Color32, load::SizedTexture};

use crate::{screen::CursorMode, text::WithUnitDisplay};

use super::*;

#[derive(Clone, Copy, Debug)]
pub struct CostEntry {
    pub cost: Cost,
    pub affordable: bool,
}

/// The costs charged by the current cursor mode, resolved against the current
/// resources. Derived state: never store this in a resource.
#[derive(Debug, Default, derive_more::IntoIterator)]
#[into_iterator(owned, ref)]
pub struct CostList(Vec<CostEntry>);

impl CostList {
    pub fn for_mode(
        res: &Resources,
        structures: &StructureAttrMap,
        animals: &AnimalAttrMap,
        events: &EventParams,
        mode: &CursorMode,
    ) -> Self {
        let mut entries = Vec::new();
        let mut push = |cost: Cost| {
            entries.push(CostEntry {
                cost,
                // One source of truth for affordability.
                affordable: res.enough_to_consume(cost),
            });
        };

        match mode {
            CursorMode::Build(kind) => {
                let Some(building) = structures.get(kind).map(|a| &a.building) else {
                    return Self::default();
                };
                // These are independent: every buildable structure has both
                // a power upkeep and a material cost.
                if building.power < 0.0 {
                    push(Cost::Power {
                        min_cost: -building.power,
                        cycles: 0,
                    });
                }
                if building.cost > 0.0 {
                    push(Cost::Material {
                        min_cost: building.cost,
                    });
                }
            }
            CursorMode::SpawnAnimal(id) => push(Cost::GenePoint {
                min_cost: animals[id].spawn_cost,
            }),
            CursorMode::CauseEvent => {}
            CursorMode::Civilize => push(Cost::GenePoint {
                min_cost: events.civilize_cost,
            }),
            _ => {}
        }
        Self(entries)
    }

    pub fn any_unmet(&self) -> bool {
        self.0.iter().any(|entry| !entry.affordable)
    }

    /// Hover tooltip: only what is missing, icons only.
    pub fn draw_unmet(&self, ui: &mut egui::Ui, textures: &UiTextures) {
        for entry in self.0.iter().filter(|entry| !entry.affordable) {
            ui.image(CostPresentation::from((textures, &entry.cost)).texture);
        }
    }

    /// Indicator: every cost, with unmet ones in red.
    pub fn draw_entries(&self, ui: &mut egui::Ui, textures: &UiTextures) {
        for entry in &self.0 {
            let presentation = CostPresentation::from((textures, &entry.cost));
            let text = egui::RichText::new(presentation.text);
            let text = if entry.affordable {
                text
            } else {
                text.color(Color32::RED)
            };
            ui.add(misc::LabelWithIcon::new(presentation.texture, text));
        }
    }
}

/// Local newtype is what makes this impl legal; the old
/// `impl From<(&UiTextures, Cost)> for (SizedTexture, String)` targets foreign
/// types and cannot be written.
struct CostPresentation {
    texture: SizedTexture,
    text: String,
}

impl From<(&UiTextures, &Cost)> for CostPresentation {
    fn from((textures, cost): (&UiTextures, &Cost)) -> Self {
        match cost {
            Cost::Power { min_cost, .. } => Self {
                texture: textures.get("ui/icon-power"),
                text: WithUnitDisplay::Power(*min_cost).to_string(),
            },
            Cost::Material { min_cost } => Self {
                texture: textures.get("ui/icon-material"),
                text: WithUnitDisplay::Material(*min_cost).to_string(),
            },
            Cost::GenePoint { min_cost } => Self {
                texture: textures.get("ui/icon-gene"),
                text: WithUnitDisplay::GenePoint(*min_cost).to_string(),
            },
        }
    }
}
