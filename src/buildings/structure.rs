use crate::climate::atmosphere::GasKind;
use crate::ecology::animal::{AnimalAttrMap, AnimalId};
use crate::events::TileEventState;
use crate::sim::params::PLCurve;
use crate::sim::resources::{Cost, Resources};
use crate::world::{Attributes, BuildingControlValue, Planet};
use bevy::prelude::*;
use bevy::prelude::{Component, In, Res, ResMut};
use derive_more::IsVariant;
use geom::Coords;
use serde::{Deserialize, Serialize};
use std::ops::ControlFlow::{self, Break, Continue};
use strum::{AsRefStr, EnumIter, EnumString};

/// Structure attributes from `assets/structures/list.structures.ron`.
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
pub struct StructureAttrs {
    pub width: usize,
    pub height: usize,
    pub columns: usize,
    pub rows: usize,
    pub building: BuildingAttrs,
}

impl AsRef<BuildingAttrs> for StructureAttrs {
    fn as_ref(&self) -> &BuildingAttrs {
        &self.building
    }
}

impl Attributes for Structure {
    type Attrs = StructureAttrs;
}

#[derive(
    Component,
    Clone,
    Copy,
    Debug,
    Serialize,
    Deserialize,
    PartialEq,
    Eq,
    Hash,
    EnumIter,
    PartialOrd,
    Ord,
    AsRefStr,
    Default
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
#[derive(TypePath)]
pub enum Structure {
    #[default]
    OxygenGenerator,
    Rainmaker,
    FertilizationPlant,
    Heater,
    CarbonCapturer,
    GiftTower,
    /// Texture and attribute key for the separate Settlement component.
    Settlement,
}

#[derive(Default)]
enum Price {
    #[default]
    Free,
    Costs(f32),
}

/// Building attributes from `building` in `assets/structures/list.structures.ron`
/// and from `assets/structures/list.space_buildings.ron`.
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
pub struct BuildingAttrs {
    /// The power needed for a building, currently scoped via "free is negative."
    /// TODO: Replace with something like an Option-shaped enum, plus whatever else is ergonomic.
    #[serde(default)]
    pub power: f32,
    #[serde(default)]
    pub cost: f32,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub build_max: Option<usize>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub effect: Option<BuildingEffect>,
    #[serde(default)]
    pub control: BuildingControl,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
#[derive(Serialize, Deserialize, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
pub enum BuildingControl {
    #[default]
    AlwaysEnabled,
    IncreaseRate,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[derive(Serialize, Deserialize, EnumString, EnumIter, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "kebab-case")]
#[derive(TypePath)]
pub enum SpaceBuilding {
    FusionReactor,
    AsteroidMiningStation,
    DysonSwarmUnit,
    OrbitalMirror,
    IceImporter,
    NitrogenImporter,
    CarbonImporter,
    IonIrradiator,
}

impl Attributes for SpaceBuilding {
    type Attrs = BuildingAttrs;
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum BuildingTree {
    Structure(Structure),
    Space(SpaceBuilding),
}

impl From<Structure> for BuildingTree {
    fn from(kind: Structure) -> Self {
        BuildingTree::Structure(kind)
    }
}

impl<T: Into<SpaceBuilding>> From<T> for BuildingTree {
    fn from(kind: T) -> Self {
        BuildingTree::Space(kind.into())
    }
}

#[derive(Component, Clone, PartialEq, Debug, Serialize, Deserialize, AsRefStr, IsVariant)]
#[strum(serialize_all = "kebab-case")]
pub enum BuildingEffect {
    ProduceMaterial {
        mass: f32,
    },
    AdjustSolarPower,
    RemoveAtmo {
        mass: f32,
        efficiency_table: PLCurve,
    },
    SprayToAtmo {
        kind: GasKind,
        mass: f32,
        limit_atm: f32,
    },
    AddWater {
        value: f32,
    },
    Vapor {
        value: f32,
    },
    Heater {
        heat: f32,
    },
    Fertilize {
        increment: f32,
        max: f32,
        range: usize,
    },
    CaptureCarbonDioxide {
        mass: f32,
        limit_atm: f32,
    },
    SupplyEnergy {
        value: f32,
    },
}

impl BuildingAttrs {
    pub fn buildable(&self, res: &Resources) -> ControlFlow<Cost> {
        if res.surplus_power() + self.power < 0.0 {
            return Break(Cost::Power {
                min_cost: self.power,
                cycles: 0,
            });
        }
        if self.cost > res.material {
            return Break(Cost::Material {
                min_cost: self.cost,
            });
        }
        Continue(())
    }
}

impl Planet {
    pub fn place(
        &mut self,
        p: Coords,
        structure: Structure,
        structures: &StructureAttrMap,
        res: &mut Resources,
    ) {
        todo!("structure is now a Settlement component");
        //         assert!(self.placeable(tiles, p));
        //         let kind = structure;
        //         tiles.get_mut(p).structure = Some(structure);

        //         res.material -= structures[&kind].building.cost;
    }

    pub fn placeable(&self, p: Coords) -> bool {
        todo!("structure is now a Settlement component");
        //         if !tiles.in_range(p) {
        //             return false;
        //         }
        //         tiles.get(p).structure.is_none()
    }

    pub fn demolition(&mut self, p: Coords) -> bool {
        todo!("structure is now a Settlement component");
        //         tiles.get_mut(p).structure.take().is_some()
    }
}

pub(crate) fn begin_tile_event<T: TileEventState>(res: Res<Resources>) {
    if let Some(cost) = T::COST
        && res.enough_to_consume(cost)
    {
        //HACK
        // res.consume(cost);
        // cmd.insert_batch(tiles.iter().zip(tiles.iter().map(T::init)))
    }
}

impl Planet {
    pub fn animal_spawnable(
        &self,
        p: Coords,
        animal_id: AnimalId,
        animals: &AnimalAttrMap,
        res: &Resources,
    ) -> bool {
        let attr = &animals[&animal_id];
        todo!()
        // tiles.get(p).animal[attr.size as usize].is_none() && attr.cost <= res.gene_point
    }

    // pub fn spawn_animal(
    //     &mut self,
    //     tiles: &mut Tiles,
    //     p: Coords,
    //     animal_id: AnimalId,
    //     params: &Params,
    //     res: &mut Resources,
    // ) {
    //     assert!(self.animal_spawnable(tiles, p, animal_id, params, res));

    //     let attr = &params.animals[&animal_id];
    //     res.gene_point -= attr.cost;
    //     tiles.get_mut(p).animal[attr.size as usize] = Some(Animal {
    //         id: animal_id,
    //         n: 0.1,
    //         evo_exp: 0.0,
    //     });
    // }

    // pub fn civilize_animal(
    //     &mut self,
    //     tiles: &mut Tiles,
    //     p: Coords,
    //     animal_id: AnimalId,
    //     params: &Params,
    //     res: &mut Resources,
    //     civs: &mut Civs,
    // ) {
    //     res.consume(Cost::GenePoint {
    //         min_cost: params.event.civilize_cost,
    //     });
    //     crate::civilization::crate::civilization::civ::civilize_animal(self, tiles, params, p, animal_id, true, civs);
    // }
}

// pub fn find_upliftable<'a>(
//     tile: Entity,
//     animals: Query<&Animals, With<Tile>>,
// ) -> Option<&'a Animal> {
//     animals
//         .get(tile)
//         .expect("Tile component requires Animal component") //TODO: Find crate to handle max size hashmap
//         .into_iter()
//         .max_by_key(|(k, _)| k)
//         .and_then(|(_, v)| Some(v))
// }

impl SpaceBuilding {
    pub fn build(
        In(kind): In<Self>,
        mut planet: ResMut<Planet>,
        buildings: Res<SpaceBuildingAttrMap>,
        mut res: ResMut<Resources>,
    ) {
        let attrs = &buildings[&kind];
        if attrs.buildable(&res).is_break()
            || attrs
                .build_max
                .is_some_and(|max| planet.space_building(kind).n >= max)
        {
            return;
        }
        res.material -= attrs.cost;
        let building = planet.space_building_mut(kind);
        building.n += 1;

        if building.n == 1 {
            // Set initial control value at the first build
            match attrs.control {
                BuildingControl::AlwaysEnabled => (),
                BuildingControl::IncreaseRate => {
                    building.control = BuildingControlValue::IncreaseRate(0);
                }
            }
        }
    }

    pub fn demolish(In((kind, n)): In<(Self, usize)>, mut planet: ResMut<Planet>) {
        let building = planet.space_building_mut(kind);
        if building.n > n {
            building.n -= n;
        } else {
            building.n = 0;
        }

        if building.n == 0 {
            building.control = Default::default();
        }
    }
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<StructureAttrMap>(app, "structures/list.structures.ron");
    crate::assets::ron_resource::<SpaceBuildingAttrMap>(app, "structures/list.space_buildings.ron");
}

pub(crate) type StructureAttrMap = crate::world::AttrMap<Structure>;
pub(crate) type SpaceBuildingAttrMap = crate::world::AttrMap<SpaceBuilding>;
