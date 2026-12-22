use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Event, Serialize, Deserialize)]
#[derive(AsRefStr, EnumString, EnumIter, num_derive::FromPrimitive)]
#[strum(serialize_all = "kebab-case")]
#[repr(u16)]
pub enum Achievement {
    Grasslands = 1,
    Forests,
    Animals,
    Civilize,
    GiantMirror,
    GreenPlanet,
    MeltedIce = 101,
    DesertGreening,
    ArtificialBlueSky,
    OceanParadise,
    IndustrialRevolution = 201,
    InterSpeciesWar,
    Pandemic,
    StepTowardEcumenopolis,
    MagicalEnergy,
    Exodus,
    AbundantPower = 301,
    LowCarbonDioxide,
    DestroyPlanet,
    DarkClouds,
    PlanetSculpting,
    Deforestation,
    HeavenlyFire,
    ThreeWayDeadlock,
}

impl Plugin for Achievement {
    fn build(&self, app: &mut App) {
        match self {
            _ => todo!(),
        }
    }
}

//TODO: [Achievement] should clearly be a supertrait of [Event] with a state resource

// impl Achievement {
//     fn check(
//         self,
//         planet: &Planet,
//         tiles: &Tiles,
//         res: &Resources,
//         params: &Params,
//         sim: &Sim,
//         civs: &Civs,
//     ) -> bool {
//         match self {
//             Achievement::Grasslands => Requirement::BiomeTiles {
//                 biomes: vec![Biome::Grassland],
//                 n: 10,
//             }
//             .check(planet, tiles, civs),
//             Achievement::Forests => Requirement::BiomeTiles {
//                 biomes: vec![
//                     Biome::BorealForest,
//                     Biome::TemperateForest,
//                     Biome::TropicalRainforest,
//                 ],
//                 n: 50,
//             }
//             .check(planet, tiles, civs),
//             Achievement::Animals => tiles.iter_data().any(|animal| animal.1.is_some()),
//             Achievement::Civilize => tiles.iter_data().any(|(_, sett, _, _)| sett.is_some()),
//             Achievement::GreenPlanet => planet.stat.sum_biomass > 2_000_000.0,
//             Achievement::MeltedIce => {
//                 planet.basics.origin == "ice"
//                     && tiles
//                         .iter_data()
//                         .filter(|(tile, _, _, _)| {
//                             matches!(tile.biome, Biome::IceSheet | Biome::SeaIce)
//                         })
//                         .count()
//                         == 0
//             }
//             Achievement::DesertGreening => {
//                 planet.basics.origin == "desert" && planet.stat.sum_biomass > 600_000.0
//             }
//             Achievement::ArtificialBlueSky => {
//                 planet.basics.origin == "barren" && planet.atmo.atm() >= 1.0
//             }
//             Achievement::OceanParadise => {
//                 let (w, h) = planet.sides();
//                 planet.basics.origin == "archipelago"
//                     && tiles
//                         .iter_data()
//                         .filter(|(tile, _, _, _)| {
//                             if tile.biome.is_land() {
//                                 return false;
//                             }
//                             for animal in tile.animal {
//                                 let Some(animal) = animal else {
//                                     continue;
//                                 };
//                                 let Some(animal_attr) = params.animals.get(&animal.id) else {
//                                     continue;
//                                 };
//                                 if animal_attr.habitat.match_biome(Biome::Ocean) {
//                                     return true;
//                                 }
//                             }
//                             false
//                         })
//                         .count()
//                         > (w * h / 2)
//             }
//             Achievement::IndustrialRevolution => tiles.iter_data().any(|(tile, _, _, _)| {
//                 if let Some(Structure::Settlement(settlement)) = &tile.structure {
//                     settlement.age >= Age::Industrial
//                 } else {
//                     false
//                 }
//             }),
//             Achievement::Pandemic => planet.plague_count() > 1000,
//             Achievement::StepTowardEcumenopolis => {
//                 let (w, h) = planet.sides();
//                 tiles
//                     .iter_data()
//                     .filter(|(tile, _, _, _)| {
//                         matches!(tile.structure, Some(Structure::Settlement(_)))
//                     })
//                     .count()
//                     > (w * h / 2)
//                     && civs.iter().map(|civ| civ.total_pop).sum::<f32>() > 7500000.0
//             }
//             Achievement::MagicalEnergy => civs.iter().any(|civ| {
//                 civ.current_age() == Age::Iron
//                     && civ.total_energy_consumption[EnergySource::Gift as usize] > 1.0
//             }),
//             Achievement::AbundantPower => res.power >= 30000.0,
//             Achievement::GiantMirror => Requirement::SpaceBuildingBuilt {
//                 kind: SpaceBuilding::OrbitalMirror,
//                 n: 1,
//             }
//             .check(planet, tiles, civs),
//             Achievement::LowCarbonDioxide => {
//                 planet.atmo.partial_pressure(GasKind::CarbonDioxide) < 30.0 * 1.0e-6
//             }
//             Achievement::DestroyPlanet => {
//                 if planet.stat.sum_biomass < 1.0 && civs.is_empty() {
//                     if let Some(record) = planet.stat.record(3000, params) {
//                         record.biomass > 500_000.0 && record.pop.values().sum::<f32>() > 1000.0
//                     } else {
//                         false
//                     }
//                 } else {
//                     false
//                 }
//             }
//             Achievement::DarkClouds => planet.cloud_albedo(params) >= 0.79,
//             Achievement::Deforestation => {
//                 let biomass_consumption_on_land = tiles
//                     .iter_idx()
//                     .map(|p| {
//                         if tiles.get(p).biome.is_land() {
//                             sim.biomass_consumption[p] as f64
//                         } else {
//                             0.0
//                         }
//                     })
//                     .sum::<f64>();
//                 biomass_consumption_on_land > 10000.0
//             }
//             Achievement::ThreeWayDeadlock => {
//                 civs.iter().filter(|civ| civ.total_pop > 3000000.0).count() == 3
//             }
//             _ => false,
//         }
//     }
// }
