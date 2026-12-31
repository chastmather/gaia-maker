use crate::sim::buildings::{
    BuildingAttrs, BuildingEffect, SpaceBuilding, SpaceBuildingAttrMap, Structure, StructureAttrMap,
};
use crate::sim::civilization::civ::Age;
use crate::sim::civilization::civ_energy::EnergySource;
use crate::sim::climate::atmosphere::GasKind;
use crate::sim::terrain::biome::Biome;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use strum::{AsRefStr, EnumDiscriminants, EnumIter, IntoEnumIterator};

use super::{UiTextures, WindowsOpenState, misc::label_with_icon};
use crate::audio::SoundEffectPlayer;

use crate::screen::OccupiedScreenSpace;
use crate::text::WithUnitDisplay;

use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, EnumDiscriminants)]
#[strum_discriminants(name(ItemGroup))]
#[strum_discriminants(derive(PartialOrd, Ord, Hash, EnumIter, AsRefStr))]
#[strum_discriminants(strum(serialize_all = "kebab-case"))]
pub enum HelpItem {
    Basics(&'static str),
    Facilities(Structure),
    SpaceBuildings(SpaceBuilding),
    Biomes(Biome),
    Atmosphere(GasKind),
    CivilizationAges(Age),
    EnergySources(EnergySource),
    Glossary(&'static str),
}

impl AsRef<str> for HelpItem {
    fn as_ref(&self) -> &str {
        match self {
            HelpItem::Basics(basic_items) => basic_items,
            HelpItem::Facilities(structure_kind) => structure_kind.as_ref(),
            HelpItem::SpaceBuildings(space_building_kind) => space_building_kind.as_ref(),
            HelpItem::Biomes(biome) => biome.as_ref(),
            HelpItem::Atmosphere(gas_kind) => gas_kind.as_ref(),
            HelpItem::CivilizationAges(age) => match age {
                Age::Stone => "age/stone",
                Age::Bronze => "age/bronze",
                Age::Iron => "age/iron",
                Age::Industrial => "age/industrial",
                Age::Atomic => "age/atomic",
                Age::EarlySpace => "age/early-space",
            },
            HelpItem::EnergySources(energy_source) => match energy_source {
                EnergySource::Biomass => "energy_source/biomass",
                EnergySource::SolarWind => "energy_source/solar-wind",
                EnergySource::HydroGeothermal => "energy_source/hydro-geothermal",
                EnergySource::FossilFuel => "energy_source/fossil-fuel",
                EnergySource::Nuclear => "energy_source/nuclear",
                EnergySource::Gift => "energy_source/gift",
            },
            HelpItem::Glossary(word) => word,
        }
    }
}

const BASIC_ITEMS: &[&str] = &["concept", "player", "terraforming"];
const GLOSSARY_ITEMS: &[&str] = &["biomass", "civilization", "fertility", "solar-constant"];

#[allow(clippy::derivable_impls)]
impl Default for ItemGroup {
    fn default() -> Self {
        ItemGroup::Basics
    }
}

impl Default for HelpItem {
    fn default() -> Self {
        HelpItem::Basics("concept")
    }
}

impl From<ItemGroup> for HelpItem {
    fn from(group: ItemGroup) -> HelpItem {
        ITEM_LIST[&group][0]
    }
}

static ITEM_LIST: LazyLock<BTreeMap<ItemGroup, Vec<HelpItem>>> = LazyLock::new(|| {
    let mut map = BTreeMap::new();

    map.insert(
        ItemGroup::Basics,
        BASIC_ITEMS.iter().map(|item| HelpItem::Basics(item)).collect(),
    );
    map.insert(
        ItemGroup::Facilities,
        Structure::iter().map(HelpItem::Facilities).collect(),
    );
    map.insert(
        ItemGroup::SpaceBuildings,
        SpaceBuilding::iter().map(HelpItem::SpaceBuildings).collect(),
    );
    map.insert(
        ItemGroup::Biomes,
        Biome::iter().map(HelpItem::Biomes).collect(),
    );
    map.insert(
        ItemGroup::Atmosphere,
        GasKind::iter().map(HelpItem::Atmosphere).collect(),
    );
    map.insert(
        ItemGroup::CivilizationAges,
        Age::iter().map(HelpItem::CivilizationAges).collect(),
    );
    map.insert(
        ItemGroup::EnergySources,
        EnergySource::iter().map(HelpItem::EnergySources).collect(),
    );
    map.insert(
        ItemGroup::Glossary,
        GLOSSARY_ITEMS
            .iter()
            .map(|item| HelpItem::Glossary(item))
            .collect(),
    );

    map
});

pub fn help_window(
    mut egui_ctxs: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut wos: ResMut<WindowsOpenState>,
    textures: Res<UiTextures>,
    structures: Res<StructureAttrMap>,
    space_buildings: Res<SpaceBuildingAttrMap>,
    mut se_player: SoundEffectPlayer,
    mut current_item: Local<HelpItem>,
) {
    if !wos.help {
        return;
    }
    let ctx = egui_ctxs.ctx_mut().unwrap();
    let rect = egui::Window::new(t!("help"))
        .constrain_to(super::misc::constrain_to_rect(
            ctx,
            occupied_screen_space.toolbar_height,
        ))
        .open(&mut wos.help)
        .vscroll(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ScrollArea::vertical()
                    .min_scrolled_height(300.0)
                    .show(ui, |ui| {
                        ui.set_min_width(150.0);
                        ui.set_min_height(300.0);
                        ui.vertical(|ui| {
                            for item_group in ItemGroup::iter() {
                                if ui
                                    .collapsing(t!(item_group), |ui| {
                                        for item in &ITEM_LIST[&item_group] {
                                            if ui
                                                .selectable_value(
                                                    &mut *current_item,
                                                    *item,
                                                    t!(item),
                                                )
                                                .changed()
                                            {
                                                se_player.play("select-item");
                                            }
                                        }
                                    })
                                    .header_response
                                    .changed()
                                {
                                    se_player.play("select-item");
                                }
                            }
                        });
                    });
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_min_width(300.0);
                    ui.set_min_height(300.0);
                    ui.heading(t!(*current_item));
                    ui.separator();
                    current_item.ui(ui, &textures, &structures, &space_buildings);
                });
            });
        })
        .unwrap()
        .response
        .rect;
    occupied_screen_space.push_egui_window_rect(rect);
}

impl HelpItem {
    pub fn ui(
        &self,
        ui: &mut egui::Ui,
        textures: &UiTextures,
        structures: &StructureAttrMap,
        space_buildings: &SpaceBuildingAttrMap,
    ) {
        if let Some(building_attrs) = match self {
            HelpItem::Facilities(kind) => Some(&structures[kind].building),
            HelpItem::SpaceBuildings(kind) => Some(&space_buildings[kind]),
            _ => None,
        } {
            ui_building_attr(ui, textures, building_attrs);
            ui.separator();
        }
        ui.label(t!("help", self));
    }
}

fn ui_building_attr(ui: &mut egui::Ui, textures: &UiTextures, attrs: &BuildingAttrs) {
    // Cost
    if attrs.cost > 0.0 {
        ui.label(egui::RichText::new(t!("cost")).strong());
        label_with_icon(
            ui,
            textures,
            "ui/icon-material",
            WithUnitDisplay::Material(attrs.cost).to_string(),
        );
    }
    // Upkeep
    if attrs.power < 0.0 {
        ui.label(egui::RichText::new(t!("upkeep")).strong());
        label_with_icon(
            ui,
            textures,
            "ui/icon-power",
            WithUnitDisplay::Power(-attrs.power).to_string(),
        );
    }
    // Produce
    if attrs.power > 0.0 {
        ui.label(egui::RichText::new(t!("produce")).strong());
        label_with_icon(
            ui,
            textures,
            "ui/icon-power",
            WithUnitDisplay::Power(attrs.power).to_string(),
        );
    } else if let Some(BuildingEffect::ProduceMaterial { mass }) = &attrs.effect {
        ui.label(egui::RichText::new(t!("produce")).strong());
        label_with_icon(
            ui,
            textures,
            "ui/icon-material",
            WithUnitDisplay::Material(*mass).to_string(),
        );
    }
}
