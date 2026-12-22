use crate::buildings::structure::{SpaceBuilding, Structure};
use crate::civilization::civ::Civs;
use crate::climate::atmosphere::GasKind;
use crate::ecology::animal::AnimalId;
use crate::terrain::biome::Biome;
use crate::world::Planet;
use bevy::prelude::*;

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "req")]
pub enum Requirement {
    StructureBuilt {
        kind: Structure,
        n: usize,
    },
    SpaceBuildingBuilt {
        kind: SpaceBuilding,
        n: usize,
    },
    BiomeTiles {
        biomes: Vec<Biome>,
        n: usize,
    },
    PartialPressureHigherThan {
        kind: GasKind,
        value: f32,
    },
    AnimalTiles {
        n: usize,
    },
    Settlements {
        n: usize,
        animal_id: Option<AnimalId>,
    },
    CivPopGrowthAdjust {
        range: std::ops::RangeInclusive<i32>,
    },
    OrbitalMirrorAdjust {
        range: std::ops::RangeInclusive<i32>,
    },
}

impl Requirement {
    pub fn check(&self, planet: &Planet, civs: &Civs) -> bool {
        todo!("structure is now a Settlement component");
        //         match self {
        //             Self::StructureBuilt { kind, n } => {
        //                 tiles
        //                     .iter_data()
        //                     .filter(|tile| {
        //                         tile.2.as_ref().map(|structure| structure.kind()) == Some(*kind)
        //                     })
        //                     .count()
        //                     >= *n
        //             }
        //             Self::SpaceBuildingBuilt { kind, n } => planet.space_building(*kind).n >= *n,
        //             Self::BiomeTiles { biomes, n } => {
        //                 tiles.iter_data().filter(|tile| biomes.contains(&tile.biome)).count() >= *n
        //             }
        //             Self::PartialPressureHigherThan { kind, value } => {
        //                 planet.atmo.partial_pressure(*kind) >= *value
        //             }
        //             Self::AnimalTiles { n } => {
        //                 tiles
        //                     .iter_data()
        //                     .filter(|tile| tile.animal.iter().any(|animal| animal.is_some()))
        //                     .count()
        //                     >= *n
        //             }
        //             Self::Settlements { n, animal_id } => {
        //                 tiles
        //                     .iter_data()
        //                     .filter(|tile| {
        //                         if let Some(Structure::Settlement(settlement)) = tile.structure {
        //                             if let Some(animal_id) = animal_id
        //                                 && animal_id != &settlement.id
        //                             {
        //                                 return false;
        //                             }
        //                             true
        //                         } else {
        //                             false
        //                         }
        //                     })
        //                     .count()
        //                     >= *n
        //             }
        //             Self::CivPopGrowthAdjust { range } => civs
        //                 .iter()
        //                 .any(|civ| range.contains(&civ.civ_control.pop_growth)),
        //             Self::OrbitalMirrorAdjust { range } => {
        //                 match &planet.space_building(SpaceBuilding::OrbitalMirror).control {
        //                     BuildingControlValue::IncreaseRate(rate) => range.contains(rate),
        //                     _ => false,
        //                 }
        //             }
        //         }
    }
}
