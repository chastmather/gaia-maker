use crate::{
    sim::civilization::civ::Civs,
    sim::civilization::civ_energy::CycleCache,
    sim::terrain::biome::Biome,
    sim::{
        Sim,
        params::{ByAge, ByAnimalSize, Probability},
    },
    support::serde_with_types::{Celsius, Percent},
    world::{
        AirTemperature, Attributes, CONTROL_DEFAULT, KELVIN_CELSIUS, Planet, Rng, SeaTemperature,
        Temperature,
    },
};

use super::*;

use num_derive::FromPrimitive;
use rand::distr::Distribution;
use strum::{AsRefStr, FromRepr};

use std::{collections::BTreeMap, sync::LazyLock};

/// Animal attributes from `assets/animals/*.animal.ron`.
#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, Asset, TypePath)]
pub struct AnimalAttr {
    pub size: AnimalSize,
    #[serde(rename = "cost")]
    pub spawn_cost: f32,
    pub habitat: AnimalHabitat,
    #[serde(default = "animal_ratio_attr_default")]
    #[serde_as(as = "Percent")]
    pub growth_speed: f32,
    /// Livable temperature range
    #[serde_as(deserialize_as = "serde_with::FromInto<(f32, f32)>")]
    pub(crate) temp: Habitability<LivingTemp>,
    /// Livable oxygen range
    #[serde_as(deserialize_as = "serde_with::FromInto<(f32, f32)>")]
    livable_oxygen_range: Habitability<Oxygen>,
    /// Settlement effect to livability
    pub settlement_effect: f32,
    pub civ_prob: f32,
    pub color: [u8; 3],
    #[serde(default)]
    pub evolve_from: Vec<(AnimalId, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub(crate) enum LivingTemp {
    Water(SeaTemperature),
    Air(AirTemperature),
}

impl std::fmt::Display for LivingTemp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.temp().fmt(f)
    }
}

impl num_traits::AsPrimitive<f32> for LivingTemp {
    fn as_(self) -> f32 {
        match self {
            Self::Water(temperature) => temperature.as_kelvin() as f32,
            Self::Air(temperature) => temperature.as_kelvin() as f32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub(crate) struct Oxygen(f32);

impl num_traits::AsPrimitive<f32> for Oxygen {
    fn as_(self) -> f32 {
        self.0
    }
}

fn animal_ratio_attr_default() -> f32 {
    1.0
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde_as]
pub(crate) enum Habitability<T> {
    Range(std::ops::Range<T>),
    Exact(T),
}

impl From<(f32, f32)> for Habitability<LivingTemp> {
    fn from((low, high): (f32, f32)) -> Self {
        let air = |c| LivingTemp::Air(Temperature::Celsius(c).into());
        Self::Range(air(low)..air(high))
    }
}

impl From<(f32, f32)> for Habitability<Oxygen> {
    fn from((low, high): (f32, f32)) -> Self {
        Self::Range(Oxygen(low)..Oxygen(high))
    }
}

impl<T: num_traits::AsPrimitive<f32>> Habitability<T> {
    pub(crate) fn livability(&self, value: T, bonus: f32) -> f32 {
        let x = value.as_();
        let (low, high) = match self {
            Self::Exact(v) => (v.as_(), v.as_()),
            Self::Range(range) => (range.start.as_(), range.end.as_()),
        };
        let margin = (high - low + 2.0 * bonus) / 5.0;
        let distance = (x - low + bonus).min(high + bonus - x);
        if margin <= 0.0 {
            return f32::from(distance >= 0.0);
        }
        (0.5 + distance / (2.0 * margin)).clamp(0.0, 1.0)
    }
}

impl AnimalAttr {
    pub(crate) fn oxygen_livability(&self, pressure: f32) -> f32 {
        self.livable_oxygen_range.livability(Oxygen(pressure), 0.0)
    }
}

impl std::fmt::Display for Habitability<LivingTemp> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Habitability::Range(r) => {
                write!(f, "{} - {}", r.start.to_string(), r.end.to_string())
            }
            Habitability::Exact(v) => write!(f, "{}°C", v.to_string(),),
        }
    }
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Debug,
    Serialize,
    Deserialize,
    AsRefStr,
    strum::EnumCount,
    PartialOrd,
    Ord,
    FromPrimitive,
    FromRepr
)]
#[strum(serialize_all = "kebab-case")]
#[repr(u8)]
pub enum AnimalSize {
    Small = 0,
    Medium = 1,
    Large = 2,
}

impl AnimalSize {
    pub const LEN: usize = <AnimalSize as strum::EnumCount>::COUNT;

    pub fn iter() -> [Self; Self::LEN] {
        [Self::Small, Self::Medium, Self::Large]
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum AnimalHabitat {
    Land,
    Sea,
    Biomes(Vec<Biome>),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
#[derive(serde_with::SerializeDisplay, serde_with::DeserializeFromStr)]
#[derive(TypePath)]
pub struct Animal(usize);
pub type AnimalId = Animal;

// Keep numeric IDs internal. Asset and save keys use the stable animal slug.
static ANIMAL_NAMES: LazyLock<Vec<String>> = LazyLock::new(|| {
    let resource = fluent_syntax::parser::parse_runtime(include_str!(
        "../../../assets/locales/en/animals.ftl"
    ))
    .expect("animal names should parse");
    let mut names: Vec<String> = resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            fluent_syntax::ast::Entry::Message(message) => {
                message.id.name.strip_prefix("animal-").map(str::to_owned)
            }
            _ => None,
        })
        .collect();
    names.sort();
    names
});

impl std::str::FromStr for Animal {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        ANIMAL_NAMES
            .binary_search_by(|key| key.as_str().cmp(name))
            .map(Self)
            .map_err(|_| format!("unknown animal {name}"))
    }
}

impl AsRef<str> for Animal {
    fn as_ref(&self) -> &str {
        &ANIMAL_NAMES[self.0]
    }
}

impl std::fmt::Display for Animal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_ref())
    }
}

impl Attributes for Animal {
    type Attrs = AnimalAttr;
}

#[derive(Default)]
pub struct AnimalEvolutionTable(
    HashMap<AnimalId, (Vec<AnimalId>, rand::distr::weighted::WeightedIndex<f32>)>,
);

impl AnimalEvolutionTable {
    fn new(animals: &AnimalAttrMap) -> Self {
        let mut map: HashMap<AnimalId, Vec<(AnimalId, f32)>> = HashMap::default();

        for (id, animal_attr) in animals.iter() {
            for (evolve_from, w) in &animal_attr.evolve_from {
                map.entry(*evolve_from).or_default().push((*id, *w));
            }
        }

        let map = map
            .into_iter()
            .map(|(id, v)| {
                let weights: Vec<f32> = v.iter().map(|a| a.1).collect();
                let evolve_to_list: Vec<AnimalId> = v.into_iter().map(|a| a.0).collect();

                (
                    id,
                    (
                        evolve_to_list,
                        rand::distr::weighted::WeightedIndex::new(weights)
                            .expect("invalid evolve list"),
                    ),
                )
            })
            .collect();

        Self(map)
    }

    pub fn evolve_to(&self, id: &AnimalId, rng: &mut Rng) -> Option<AnimalId> {
        if let Some((list, weights)) = self.0.get(id) {
            let i = weights.sample(rng);
            Some(list[i])
        } else {
            None
        }
    }
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Debug,
    Serialize,
    Deserialize,
    derive_more::From,
    derive_more::Into,
    derive_more::Deref,
    derive_more::DerefMut,
    bevy::prelude::Resource
)]
#[serde(transparent)]
pub struct AnimalEvolution(pub i32);

impl Default for AnimalEvolution {
    fn default() -> Self {
        Self(CONTROL_DEFAULT)
    }
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Debug,
    Serialize,
    Deserialize,
    derive_more::From,
    derive_more::Into,
    derive_more::Deref,
    derive_more::DerefMut,
    bevy::prelude::Resource
)]
#[serde(transparent)]
pub struct CivProb(pub i32);

impl Default for CivProb {
    fn default() -> Self {
        Self(CONTROL_DEFAULT)
    }
}

#[derive(Resource)]
pub struct AnimalState {
    pub evolution_table: AnimalEvolutionTable,
}

impl AnimalState {
    pub fn new(animals: &AnimalAttrMap) -> Self {
        Self {
            evolution_table: AnimalEvolutionTable::new(animals),
        }
    }
}

pub fn sim_animal(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    cache: Res<CycleCache>,
    params: Res<AnimalParams>,
    animal_attrs: Res<AnimalAttrMap>,
    mut civs: ResMut<Civs>,
) {
    todo!("structure is now a Settlement component");
    //     for p in tiles.iter_idx() {
    //         for size in AnimalSize::iter() {
    //             {
    //                 let tiles: &mut Tiles = &mut tiles;
    //                 let civs: &mut Civs = &mut civs;
    //                 let Some(animal) = tiles.get(p).animal[size as usize] else {
    //                     return;
    //                 };
    //                 let animal_id = animal.id;
    //                 let attr = &params.animals[&animal_id];
    //                 let n = animal.n;
    //                 let planet_size = tiles.sides();
    //                 let growth_speed = params.sim.animal_growth_speed;
    //                 let cap = {
    //                     let tile = tiles.get(p);

    //                     if !attr.habitat.match_biome(tile.biome) {
    //                         return 0.0;
    //                     }

    //                     let cap_biomass_or_fertility = if tile.biome.is_land() {
    //                         (tile.biomass / params.sim.animal_cap_max_biomass).clamp(0.0, 1.0)
    //                     } else {
    //                         tile.fertility.min(params.sim.animal_cap_max_fertility)
    //                             / params.sim.animal_cap_max_fertility
    //                     };

    //                     let settlement_effect =
    //                         if matches!(tile.structure, Some(Structure::Settlement(_))) {
    //                             attr.settlement_effect
    //                         } else {
    //                             1.0
    //                         };

    //                     cap_biomass_or_fertility
    //                         * {
    //                             let temp_bonus = 0.0;
    //                             let tile = tiles.get(p);
    //                             let cap_temp = range_to_livability_trapezoid(
    //                                 (attr.temp.0 - temp_bonus, attr.temp.1 + temp_bonus),
    //                                 5.0,
    //                                 tile.temp,
    //                             );
    //                             let cap_oxygen = range_to_livability_trapezoid(
    //                                 params.sim.livable_oxygen_range[attr.size],
    //                                 5.0,
    //                                 planet.atmo.partial_pressure(GasKind::Oxygen),
    //                             );
    //                             cap_temp * cap_oxygen
    //                         }
    //                         * settlement_effect
    //                 };
    //                 let ratio = n / cap;
    //                 let dn = growth_speed * ratio * (-ratio + 1.0);
    //                 let dn = dn.clamp(
    //                     -params.sim.animal_growth_speed_max,
    //                     params.sim.animal_growth_speed_max,
    //                 );
    //                 let new_n = (n + dn).min(1.0);
    //                 if new_n < params.sim.animal_extinction_threshold {
    //                     tiles.get_mut(p).animal[size as usize] = None;
    //                     return;
    //                 }
    //                 tiles.get_mut(p).animal[size as usize].as_mut().unwrap().n = new_n;
    //                 let cr = calc_congestion_rate(p, planet_size, |p| {
    //                     if let Some(other_animal) = &tiles.get(p).animal[size as usize] {
    //                         if animal_id == other_animal.id {
    //                             1.0
    //                         } else {
    //                             let other_attr = &params.animals[&other_animal.id];
    //                             if attr
    //                                 .habitat
    //                                 .compete_at_biome(&other_attr.habitat, tiles.get(p).biome)
    //                             {
    //                                 params.sim.animal_congestion_weight_by_other_animals
    //                             } else {
    //                                 0.0
    //                             }
    //                         }
    //                     } else {
    //                         0.0
    //                     }
    //                 });
    //                 let prob = (params.sim.coef_animal_fisson_a
    //                     * (params.sim.coef_animal_fisson_b * new_n - cr))
    //                     .clamp(0.0, 1.0);
    //                 if sim.rng.random_bool(prob.into()) {
    //                     let mut target_tiles: ArrayVec<Coords, 8> = ArrayVec::new();
    //                     for d in Direction::EIGHT_DIRS {
    //                         if let Some(p_next) = sim.convert_p_cyclic(p + d.as_coords())
    //                             && {
    //                                 let Some(other_animal) =
    //                                     &tiles.get(p_next).animal[attr.size as usize]
    //                                 else {
    //                                     return true;
    //                                 };

    //                                 if attr.evolve_from.iter().any(|(id, _)| *id == other_animal.id) {
    //                                     sim.rng.sample(params.sim.animal_fission_overwrite_prob)
    //                                 } else {
    //                                     false
    //                                 }
    //                             }
    //                             && ({
    //                                 let tile = tiles.get(p_next);

    //                                 if !attr.habitat.match_biome(tile.biome) {
    //                                     return 0.0;
    //                                 }

    //                                 let cap_biomass_or_fertility = if tile.biome.is_land() {
    //                                     (tile.biomass / params.sim.animal_cap_max_biomass)
    //                                         .clamp(0.0, 1.0)
    //                                 } else {
    //                                     tile.fertility.min(params.sim.animal_cap_max_fertility)
    //                                         / params.sim.animal_cap_max_fertility
    //                                 };

    //                                 let settlement_effect =
    //                                     if matches!(tile.structure, Some(Structure::Settlement(_))) {
    //                                         attr.settlement_effect
    //                                     } else {
    //                                         1.0
    //                                     };

    //                                 cap_biomass_or_fertility
    //                                     * {
    //                                         let temp_bonus = 0.0;
    //                                         let tile = tiles.get(p_next);
    //                                         let cap_temp = range_to_livability_trapezoid(
    //                                             (attr.temp.0 - temp_bonus, attr.temp.1 + temp_bonus),
    //                                             5.0,
    //                                             tile.temp,
    //                                         );
    //                                         let cap_oxygen = range_to_livability_trapezoid(
    //                                             params.sim.livable_oxygen_range[attr.size],
    //                                             5.0,
    //                                             planet.atmo.partial_pressure(GasKind::Oxygen),
    //                                         );
    //                                         cap_temp * cap_oxygen
    //                                     }
    //                                     * settlement_effect
    //                             }) > params.sim.animal_extinction_threshold
    //                         {
    //                             target_tiles.push(p_next);
    //                         }
    //                     }
    //                     if let Some(p_target) = target_tiles.choose(&mut sim.rng) {
    //                         let animal = {
    //                             let mut tile = tiles.get_mut(p);
    //                             let animal = tile.animal[size as usize].as_mut().unwrap();
    //                             animal.n /= 2.0;
    //                             *animal
    //                         };
    //                         tiles.get_mut(*p_target).animal[size as usize] = Some(animal);
    //                     }
    //                 }
    //                 let animal_evolution = planet.animal_evolution();
    //                 let animal = {
    //                     let mut tile = tiles.get_mut(p);
    //                     let animal = tile.animal[size as usize].as_mut().unwrap();
    //                     animal.evo_exp += animal.n;
    //                     *animal
    //                 };
    //                 if animal.evo_exp >= params.sim.needed_evo_exp_to_evolve {
    //                     let mut animal = animal;
    //                     animal.evo_exp = 0.0;
    //                     tiles.get_mut(p).animal[size as usize] = Some(animal);
    //                     let evolve_prob =
    //                         params.sim.base_evolution_prob.get() * (animal_evolution as f32 / 100.0);
    //                     if sim.rng.random_bool(evolve_prob.into())
    //                         && let Some(evolve_to) =
    //                             sim.animal_evolution_table.evolve_to(&animal.id, &mut sim.rng)
    //                     {
    //                         for &d in [Coords(0, 0)]
    //                             .iter()
    //                             .chain(geom::CHEBYSHEV_DISTANCE_1_COORDS)
    //                             .chain(geom::CHEBYSHEV_DISTANCE_2_COORDS)
    //                         {
    //                             let Some(p_adj) = sim.convert_p_cyclic(p + d) else {
    //                                 continue;
    //                             };
    //                             let target_attr = &params.animals[&evolve_to];
    //                             let cap = {
    //                                 let tile = tiles.get(p_adj);

    //                                 if !target_attr.habitat.match_biome(tile.biome) {
    //                                     return 0.0;
    //                                 }

    //                                 let cap_biomass_or_fertility = if tile.biome.is_land() {
    //                                     (tile.biomass / params.sim.animal_cap_max_biomass)
    //                                         .clamp(0.0, 1.0)
    //                                 } else {
    //                                     tile.fertility.min(params.sim.animal_cap_max_fertility)
    //                                         / params.sim.animal_cap_max_fertility
    //                                 };

    //                                 let settlement_effect =
    //                                     if matches!(tile.structure, Some(Structure::Settlement(_))) {
    //                                         target_attr.settlement_effect
    //                                     } else {
    //                                         1.0
    //                                     };

    //                                 cap_biomass_or_fertility
    //                                     * {
    //                                         let temp_bonus = 0.0;
    //                                         let tile = tiles.get(p_adj);
    //                                         let cap_temp = range_to_livability_trapezoid(
    //                                             (
    //                                                 target_attr.temp.0 - temp_bonus,
    //                                                 target_attr.temp.1 + temp_bonus,
    //                                             ),
    //                                             5.0,
    //                                             tile.temp,
    //                                         );
    //                                         let cap_oxygen = range_to_livability_trapezoid(
    //                                             params.sim.livable_oxygen_range[target_attr.size],
    //                                             5.0,
    //                                             planet.atmo.partial_pressure(GasKind::Oxygen),
    //                                         );
    //                                         cap_temp * cap_oxygen
    //                                     }
    //                                     * settlement_effect
    //                             };
    //                             if cap > 0.0 {
    //                                 tiles.get_mut(p_adj).animal[target_attr.size as usize] =
    //                                     Some(Animal {
    //                                         id: evolve_to,
    //                                         n: 1.0,
    //                                         evo_exp: 0.0,
    //                                     });
    //                                 if !planet.stat.animal_count.contains_key(&evolve_to) {
    //                                     planet.reports.append(
    //                                         planet.cycles,
    //                                         ReportContent::EventAnimalBorn {
    //                                             animal: evolve_to,
    //                                             pos: p,
    //                                         },
    //                                     );
    //                                 }
    //                                 break;
    //                             }
    //                         }

    //                         return;
    //                     } else if sim.rng.random_bool(
    //                         {
    //                             if !crate::tutorial::CIVILIZEABLE
    //                                 .load(std::sync::atomic::Ordering::Relaxed)
    //                             {
    //                                 return 0.0;
    //                             }

    //                             let mut existing_civ_factor = 1.0;
    //                             for civ in civs.iter() {
    //                                 existing_civ_factor *=
    //                                     params.sim.civ_prob_factor_by_existing_civs[civ.current_age()]
    //                             }

    //                             let biome_factor = if attr.habitat.match_biome(Biome::Ocean) {
    //                                 params.sim.civ_prob_aquatic
    //                             } else {
    //                                 1.0
    //                             };

    //                             params.sim.base_civ_prob.get()
    //                                 * (planet.civ_prob() as f32 / 100.0)
    //                                 * attr.civ_prob
    //                                 * biome_factor
    //                                 * params.sim.civ_prob_factor_by_size[attr.size]
    //                                 * existing_civ_factor
    //                         }
    //                         .into(),
    //                     ) {
    //                         // Civilize
    //                         if cache.domain[p].is_none() {
    //                             crate::civilization::crate::civilization::civ::civilize_animal(
    //                                 planet, tiles, params, p, animal_id, false, civs,
    //                             );
    //                         }
    //                     }
    //                 }
    //                 let prob = (params.sim.coef_animal_kill_by_congestion_a
    //                     * (cr - params.sim.coef_animal_kill_by_congestion_b))
    //                     .clamp(0.0, 1.0);
    //                 if sim.rng.random_bool(prob.into()) {
    //                     tiles.get_mut(p).animal[size as usize] = None;
    //                     return;
    //                 }
    //                 if sim.rng.sample(params.sim.animal_move_weight) {
    //                     let dir = *Direction::EIGHT_DIRS.choose(&mut sim.rng).unwrap();
    //                     if let Some(p_dest) = sim.convert_p_cyclic(p + dir.as_coords()) {
    //                         // If the destination is empty
    //                         if tiles.get(p_dest).animal[size as usize].is_none() {
    //                             let cap_dest = {
    //                                 let tile = tiles.get(p_dest);

    //                                 if !attr.habitat.match_biome(tile.biome) {
    //                                     return 0.0;
    //                                 }

    //                                 let cap_biomass_or_fertility = if tile.biome.is_land() {
    //                                     (tile.biomass / params.sim.animal_cap_max_biomass)
    //                                         .clamp(0.0, 1.0)
    //                                 } else {
    //                                     tile.fertility.min(params.sim.animal_cap_max_fertility)
    //                                         / params.sim.animal_cap_max_fertility
    //                                 };

    //                                 let settlement_effect =
    //                                     if matches!(tile.structure, Some(Structure::Settlement(_))) {
    //                                         attr.settlement_effect
    //                                     } else {
    //                                         1.0
    //                                     };

    //                                 cap_biomass_or_fertility
    //                                     * {
    //                                         let temp_bonus = 0.0;
    //                                         let tile = tiles.get(p_dest);
    //                                         let cap_temp = range_to_livability_trapezoid(
    //                                             (attr.temp.0 - temp_bonus, attr.temp.1 + temp_bonus),
    //                                             5.0,
    //                                             tile.temp,
    //                                         );
    //                                         let cap_oxygen = range_to_livability_trapezoid(
    //                                             params.sim.livable_oxygen_range[attr.size],
    //                                             5.0,
    //                                             planet.atmo.partial_pressure(GasKind::Oxygen),
    //                                         );
    //                                         cap_temp * cap_oxygen
    //                                     }
    //                                     * settlement_effect
    //                             };
    //                             let move_probability = (cap_dest / (cap + 0.001)).clamp(0.0, 1.0);
    //                             if sim.rng.random_bool(move_probability.into()) {
    //                                 let animal = tiles.get_mut(p).animal[size as usize].take();
    //                                 tiles.get_mut(p_dest).animal[size as usize] = animal;
    //                             }
    //                         }
    //                     }
    //                 }
    //             };
    //         }
    //     }

    //     // Count
    //     for n in planet.stat.animal_count.values_mut() {
    //         *n = 0.0;
    //     }

    //     for p in tiles.iter_data() {
    //         for size in AnimalSize::iter() {
    //             if let Some(animal) = p.1 {
    //                 *planet.stat.animal_count.entry(animal).or_default() += animal.n;
    //             }
    //         }
    //     }
}

impl AnimalHabitat {
    pub fn match_biome(&self, biome: Biome) -> bool {
        match self {
            Self::Land => biome.is_land(),
            Self::Sea => biome.is_sea(),
            Self::Biomes(biomes) => biomes.contains(&biome),
        }
    }

    pub fn compete_at_biome(&self, other: &Self, biome: Biome) -> bool {
        self.match_biome(biome) && other.match_biome(biome)
    }
}

use serde::{Deserialize, Serialize};

use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub(super) struct AnimalParams {
    /// Animal simulation interval cycles
    pub animal_sim_interval: usize,
    /// Animal extinction threshold
    pub animal_extinction_threshold: f32,
    /// Basic animal growth speed
    pub animal_growth_speed: f32,
    /// Maximum animal growth speed
    pub animal_growth_speed_max: f32,
    /// Animal capacity effect by biomass
    pub animal_cap_max_biomass: f32,
    /// Animal capacity effect by fertility in sea tiles
    pub animal_cap_max_fertility: f32,
    /// Probability of animal moving
    pub animal_move_weight: Probability<f64>,
    /// Weight to calculate animal congestion rate by other animals
    pub animal_congestion_weight_by_other_animals: f32,
    /// Coefficent to calculate animal fission probability
    pub coef_animal_fisson_a: f32,
    /// Coefficent to calculate animal fission probability
    pub coef_animal_fisson_b: f32,
    /// Coefficent to calculate animal random kill probability by congestion rate
    pub coef_animal_kill_by_congestion_a: f32,
    /// Coefficent to calculate animal random kill probability by congestion rate
    pub coef_animal_kill_by_congestion_b: f32,
    /// Probability to overwrite other animals if the animal evolved from them
    pub animal_fission_overwrite_prob: Probability<f64>,
    /// Needed evolution experience to evolve
    pub needed_evo_exp_to_evolve: f32,
    /// Base evolution probability
    pub base_evolution_prob: Probability<f32>,
    /// Base civilization probability
    pub base_civ_prob: Probability<f32>,
    /// Civilization probability factor by animal size
    pub civ_prob_factor_by_size: ByAnimalSize<f32>,
    /// Civilization probability factor by existing civilizations
    pub civ_prob_factor_by_existing_civs: ByAge<f32>,
    /// Civilization probability factor by aquatic animal
    pub civ_prob_aquatic: f32,
}

pub(super) fn install_animals(
    folders: Res<crate::assets::PlanetFolders>,
    loaded: Res<Assets<bevy::asset::LoadedFolder>>,
    assets: Res<Assets<AnimalAttr>>,
    mut commands: Commands,
) {
    let folder = loaded.get(&folders.animals).expect("animals must be loaded");
    let animals = folder.handles.iter().filter_map(|handle| {
        let handle = handle.clone().try_typed::<AnimalAttr>().ok()?;
        let name = handle
            .path()?
            .path()
            .file_name()?
            .to_str()?
            .strip_suffix(".animal.ron")?;
        let id = name.parse().expect("unknown animal asset");
        Some((
            id,
            assets.get(&handle).expect("animal must be loaded").clone(),
        ))
    });
    let animals = AnimalAttrMap::from_iter(animals);
    commands.insert_resource(AnimalState::new(&animals));
    commands.insert_resource(animals);
}

pub(crate) type AnimalAttrMap = crate::world::AttrMap<AnimalId>;
