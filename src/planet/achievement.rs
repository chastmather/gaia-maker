use fnv::FnvHashSet;
use strum::{AsRefStr, EnumIter, EnumString};

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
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

pub static ACHIEVEMENTS: std::sync::LazyLock<Vec<Achievement>> =
    std::sync::LazyLock::new(|| Achievement::iter().collect());

impl Achievement {
    pub fn upper_snake_case(&self) -> String {
        let s: &str = self.as_ref();
        s.replace('-', "_").to_uppercase()
    }
}

pub fn check_achievements(
    planet: &Planet,
    res: &Resources,
    unlocked_achievements: &FnvHashSet<Achievement>,
    new_achievements: &mut FnvHashSet<Achievement>,
    params: &Params,
    sim: &Sim,
) {
    for achievement in Achievement::iter() {
        if !unlocked_achievements.contains(&achievement)
            && achievement.check(planet, res, params, sim)
        {
            new_achievements.insert(achievement);
        }
    }
}

impl Achievement {
    fn check(self, planet: &Planet, res: &Resources, params: &Params, sim: &Sim) -> bool {
        match self {
            Achievement::Grasslands => Requirement::BiomeTiles {
                biomes: vec![Biome::Grassland],
                n: 10,
            }
            .check(planet),
            Achievement::Forests => Requirement::BiomeTiles {
                biomes: vec![
                    Biome::BorealForest,
                    Biome::TemperateForest,
                    Biome::TropicalRainforest,
                ],
                n: 50,
            }
            .check(planet),
            Achievement::Animals => planet
                .map
                .iter()
                .flat_map(|tile| &tile.animal)
                .any(|animal| animal.is_some()),
            Achievement::Civilize => planet
                .map
                .iter()
                .any(|tile| matches!(tile.structure, Some(Structure::Settlement(_)))),
            Achievement::GreenPlanet => planet.stat.sum_biomass > 2_000_000.0,
            Achievement::MeltedIce => {
                planet.basics.origin == "ice"
                    && planet
                        .map
                        .iter()
                        .filter(|tile| matches!(tile.biome, Biome::IceSheet | Biome::SeaIce))
                        .count()
                        == 0
            }
            Achievement::DesertGreening => {
                planet.basics.origin == "desert" && planet.stat.sum_biomass > 600_000.0
            }
            Achievement::ArtificialBlueSky => {
                planet.basics.origin == "barren" && planet.atmo.atm() >= 1.0
            }
            Achievement::OceanParadise => {
                planet.basics.origin == "archipelago"
                    && planet
                        .map
                        .iter()
                        .filter(|tile| {
                            if tile.biome.is_land() {
                                return false;
                            }
                            for animal in tile.animal {
                                let Some(animal) = animal else {
                                    continue;
                                };
                                let Some(animal_attr) = params.animals.get(&animal.id) else {
                                    continue;
                                };
                                if animal_attr.habitat.match_biome(Biome::Ocean) {
                                    return true;
                                }
                            }
                            false
                        })
                        .count()
                        > (planet.map.sides().0 * planet.map.sides().1 / 2)
            }
            Achievement::IndustrialRevolution => planet.map.iter().any(|tile| {
                if let Some(Structure::Settlement(settlement)) = &tile.structure {
                    settlement.age >= CivilizationAge::Industrial
                } else {
                    false
                }
            }),
            Achievement::Pandemic => {
                planet
                    .map
                    .iter()
                    .filter(|tile| tile.tile_events.find(TileEventKind::Plague).is_some())
                    .count()
                    > 1000
            }
            Achievement::StepTowardEcumenopolis => {
                planet
                    .map
                    .iter()
                    .filter(|tile| matches!(tile.structure, Some(Structure::Settlement(_))))
                    .count()
                    > (planet.map.sides().0 * planet.map.sides().1 / 2)
                    && planet.civs.iter().map(|civ| civ.1.total_pop).sum::<f32>() > 7500000.0
            }
            Achievement::MagicalEnergy => planet.civs.iter().any(|(_, civ)| {
                civ.current_age() == CivilizationAge::Iron
                    && civ.total_energy_consumption[EnergySource::Gift as usize] > 1.0
            }),
            Achievement::AbundantPower => res.power >= 30000.0,
            Achievement::GiantMirror => Requirement::SpaceBuildingBuilt {
                kind: SpaceBuilding::OrbitalMirror,
                n: 1,
            }
            .check(planet),
            Achievement::LowCarbonDioxide => {
                planet.atmo.partial_pressure(GasKind::CarbonDioxide) < 30.0 * 1.0e-6
            }
            Achievement::DestroyPlanet => {
                if planet.stat.sum_biomass < 1.0 && planet.civs.is_empty() {
                    if let Some(record) = planet.stat.record(3000, params) {
                        record.biomass > 500_000.0 && record.pop.values().sum::<f32>() > 1000.0
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            Achievement::DarkClouds => planet.cloud_albedo(params) >= 0.79,
            Achievement::Deforestation => {
                let biomass_consumption_on_land = planet
                    .map
                    .iter_idx()
                    .map(|p| {
                        if planet.map[p].biome.is_land() {
                            sim.biomass_consumption[p] as f64
                        } else {
                            0.0
                        }
                    })
                    .sum::<f64>();
                biomass_consumption_on_land > 10000.0
            }
            Achievement::ThreeWayDeadlock => {
                planet
                    .civs
                    .iter()
                    .filter(|(_, civ)| civ.total_pop > 3000000.0)
                    .count()
                    == 3
            }
            _ => false,
        }
    }
}
