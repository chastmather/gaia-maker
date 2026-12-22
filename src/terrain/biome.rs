use crate::buildings::structure::BuildingEffect;
use crate::civilization::civ::Settlement;
use crate::climate::atmosphere::GasKind;
use crate::sim::params::{ByAge, PLCurve, Probability};
use crate::support::serde_with_types::CelsiusCurve;
use crate::world::{AttrMap, Attributes, CONTROL_DEFAULT, Planet, Tile};
use bevy::prelude::*;
use geom::Array2d;
use std::ops::Range;

use bevy::ecs::system::{Res, ResMut};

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
    Resource
)]
#[serde(transparent)]
pub struct Forestation(pub i32);

impl Default for Forestation {
    fn default() -> Self {
        Self(CONTROL_DEFAULT)
    }
}

#[derive(Clone, Debug, Resource)]
pub struct BiomeState {
    pub fertility_value_and_effect: Array2d<(f32, f32)>,
    pub diff_biomass: Array2d<f32>,
    pub biomass_consumption: Array2d<f32>,
}

impl BiomeState {
    pub fn new(size: (usize, usize)) -> Self {
        Self {
            fertility_value_and_effect: Array2d::new(size.0, size.1, (0.0, 0.0)),
            diff_biomass: Array2d::new(size.0, size.1, 0.0),
            biomass_consumption: Array2d::new(size.0, size.1, 0.0),
        }
    }
}

const FERTILITY_MAX: f32 = 100.0;
const FERTILITY_MIN: f32 = 0.0;

#[derive(
    Component,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Default,
    Debug,
    Serialize,
    Deserialize,
    strum::EnumString,
    strum::Display,
    strum::EnumIter,
    strum::AsRefStr,
    strum::EnumIs
)]
#[strum(serialize_all = "kebab-case")]
//#[repr(u8)]
#[derive(TypePath)]
pub enum Biome {
    #[default]
    // Barren
    Rock = 1,
    IceSheet,
    Desert,
    // Water
    Ocean = 21,
    SeaIce,
    // Grassland
    Grassland = 41,
    Tundra,
    // Forest
    BorealForest = 61,
    TemperateForest,
    TropicalRainforest,
}

impl Biome {
    pub fn is_land(&self) -> bool {
        !self.is_sea()
    }

    pub fn is_sea(&self) -> bool {
        matches!(*self, Biome::Ocean | Biome::SeaIce)
    }

    pub fn z(&self, attrs: &AttrMap<Self>) -> f32 {
        attrs.get(self).unwrap().z
    }
}

/// Biome attributes from `assets/biomes/list.biomes.ron`.
#[derive(Clone, Default, Debug, Serialize, Deserialize, Resource)]
pub struct BiomeAttrs {
    #[serde(default)]
    pub kind: Biome,
    pub z: f32,
    pub albedo: f32,
    pub revaporization_ratio: f32,
    pub priority: usize,
    pub mean_transition_time: f32,
    pub requirements: BiomeRequirements,
    pub color: [u8; 3],
}

impl Attributes for Biome {
    type Attrs = BiomeAttrs;
}

/// Biome requirements from `requirements` in `assets/biomes/list.biomes.ron`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Resource)]
pub struct BiomeRequirements {
    /// Required temperature [°C]
    pub temp: Range<f32>,
    /// Required rainfall [mm/year]
    pub rainfall: Range<f32>,
    /// Required fertility [%]
    pub fertility: f32,
    /// Required carbon biomass [kg/m2]
    pub biomass: f32,
}

type SettlementFertility = ByAge<f32>;

#[derive(Component)]
struct FertilityEffect(BuildingEffect);

impl std::ops::AddAssign<BuildingEffect> for FertilityEffect {
    fn add_assign(&mut self, rhs: BuildingEffect) {
        if let BuildingEffect::Fertilize { increment, .. } = rhs {
            let Self(BuildingEffect::Fertilize {
                increment: me, max, ..
            }) = self
            else {
                unreachable!()
            };
            *me = (*me + increment).clamp(0.0, *max);
        }
    }
}

impl TryFrom<BuildingEffect> for FertilityEffect {
    type Error = BevyError;

    fn try_from(value: BuildingEffect) -> Result<Self> {
        value.is_fertilize().then_some(Self(value)).ok_or(
            "only BuildingEffect::Fertility should be used to create a local FertilityEffect"
                .into(),
        )
    }
}

// pub fn sim_biome(
//     mut planet: ResMut<Planet>,
//     mut stats: ResMut<PlanetStats>,
//     mut sim: ResMut<Sim>,
//     cache: Res<CycleCache>,
//     params: Res<Params>,
//     mut tiles: Tiles,
//     buildings: Query<&Building>,
// ) {
//     let size = tiles.sides();
//     //HACK
//     // Fertility
//     // use BuildingEffect::*;
//     // for (Tile {  fertility, .. }, &child) in tiles.iter_data() {
//     //     for Building { effects } in buildings.iter_many(child.collection()).matched()
//     //     {
//     //         if let Some(Fertilize { increment, max, range }) = effects.iter().find(|v|v.is_fertilize()) {
//     //         for p in ChebyshevDisc::new(p, range) {
//     //                 && tiles.get(p).fertility < max
//     //             {
//     //                 *effect += increment;
//     //             }
//     //         }
//     //         }
//     //     } else if let Some(Structure::Settlement(Settlement { age, .. })) = &tiles.get(p).structure
//     //     {
//     //         *effect -= tiles.get(p).fertility * params.sim.biome.fertility_settlement_impact[*age];
//     //     }
//     // }

//     let nitrogen_factor = params
//         .sim
//         .nitrogen_fertility_table
//         .sample(planet.atmo.partial_pressure(GasKind::Nitrogen));
//     {
//         let humidity = &sim.humidity;
//         let par_iter = sim.biome.fertility_value_and_effect.iter_mut().enumerate();
//         par_iter.for_each(|(i, (new_value, effect))| {
//             let p = Coords::from_index_size(i, size);
//             let tile = tiles.get_idx(i);
//             let temp_factor = params.sim.biome.temperature_fertility_table.sample(tile.temp);
//             let rainfall_factor = params.sim.biome.humidity_fertility_table.sample(humidity[i]);
//             let max_fertility = 100.0 * temp_factor * rainfall_factor * nitrogen_factor;

//             let fertility = tile.fertility;
//             let diff = max_fertility - fertility;

//             let diff = if diff > 0.0 {
//                 let fertility_from_adjacent_tiles = Direction::FOUR_DIRS
//                     .iter()
//                     .filter_map(|dir| {
//                         let p_adj = coords_converter.conv(p + dir.as_coords());
//                         if let Some(p_adj) = p_adj {
//                             if tiles.in_range(p_adj) {
//                                 Some((tiles.get(p_adj).fertility - fertility).max(0.0))
//                             } else {
//                                 None
//                             }
//                         } else {
//                             None
//                         }
//                     })
//                     .sum::<f32>()
//                     * params.sim.biome.fertility_adjacent_factor;
//                 let fertility_growth_from_biomass = params
//                     .sim
//                     .fertility_growth_from_biomass_table
//                     .sample(tile.biomass);

//                 fertility_from_adjacent_tiles + fertility_growth_from_biomass
//             } else {
//                 diff * params.sim.biome.fertility_base_decrement
//             };

//             let sea_effect = if tile.biome.is_sea() {
//                 -params.sim.biome.sea_fertility_attenuation_factor * fertility
//             } else {
//                 0.0
//             };

//             *new_value = (fertility + diff + sea_effect).clamp(FERTILITY_MIN, FERTILITY_MAX);
//             if *new_value < max_fertility {
//                 *new_value = (*new_value + *effect).min(max_fertility);
//             }
//         });
//     }

//     // f64 accumulator: this feeds the atmosphere nitrogen adjustment below.
//     let mut sum_diff = 0.0;
//     for p in map_iter_idx {
//         let new_value = sim.biome.fertility_value_and_effect[p].0;
//         let mut tile = tiles.get_mut(p);
//         sum_diff += (new_value - tile.fertility) as f64;
//         tile.fertility = new_value;
//     }
//     planet.atmo.add(
//         GasKind::Nitrogen,
//         -sum_diff * params.sim.biome.soil_nitrogen as f64 * sim.tile_area as f64,
//     );

//     // Biomass
//    // calc_biomass_consumption_dist_by_settlements(&tiles, sim);
//     // f64 accumulators: `PlanetStats` stores the resulting totals as f32.
//     let mut sum_biomass = 0.0;
//     let mut sum_buried_carbon = 0.0;
//     let density_to_mass = sim.biomass_density_to_mass();
//     let speed_factor_by_atmo = params
//         .sim
//         .biomass_growth_speed_atm_table
//         .sample(planet.atmo.atm())
//         .min(
//             params
//                 .sim
//                 .biomass_growth_speed_co2_table
//                 .sample(planet.atmo.partial_pressure(GasKind::CarbonDioxide)),
//         );
//     let biomass_to_buried_carbon_ratio = params
//         .sim
//         .biomass_to_buried_carbon_ratio_o2_table
//         .sample(planet.atmo.partial_pressure(GasKind::Oxygen))
//         .min(
//             params
//                 .sim
//                 .biomass_to_buried_carbon_ratio_co2_table
//                 .sample(planet.atmo.partial_pressure(GasKind::CarbonDioxide)),
//         );

//     // let max_biomass_density_planet_factor = calc_max_biomass_density_planet_factor(planet, params);

//     // // Calculate biomass diff map
//     // {
//     //     let humidity = &sim.humidity;
//     //     let par_iter = sim.biome.diff_biomass.iter_mut().enumerate();
//     //     par_iter.for_each(|(i, diff_biomass)| {
//     //         let p = Coords::from_index_size(i, size);
//     //         let max = calc_tile_max_biomass_density(
//     //             &tiles,
//     //             humidity,
//     //             params,
//     //             i,
//     //             p,
//     //             coords_converter,
//     //             max_biomass_density_planet_factor,
//     //         );
//     //         let biomass = tiles.get_idx(i).biomass;
//     //         let diff_to_max = max - biomass;
//     //         let diff = if diff_to_max > 0.0 && speed_factor_by_atmo > 0.0 {
//     //             crate::support::crate::support::misc::apply_control_value(
//     //                 params.sim.biome.base_biomass_increase_speed * speed_factor_by_atmo,
//     //                 params.sim.biome.biomass_increase_speed_control_ratio,
//     //                 planet.forestation_speed(),
//     //             )
//     //         } else {
//     //             diff_to_max * params.sim.biome.base_biomass_decrease_speed
//     //         };
//     //         let diff = (diff - sim.biome.biomass_consumption[i] / density_to_mass).max(-biomass);
//     //         let diff = if diff > 0.0 && cache.domain[i].is_some() {
//     //             diff * params.sim.biome.biomass_increase_speed_factor_by_settlements
//     //         } else {
//     //             diff
//     //         };
//     //         *diff_biomass = diff;
//     //     });
//     // }

//     // Apply biomass diff and carbon exchange with atmosphere
//     for p in map_iter_idx {
//         let diff = sim.biome.diff_biomass[p];
//         let carbon_weight = density_to_mass * diff.abs();
//         let mut tile = tiles.get_mut(p);
//         if diff > 0.0 {
//             if planet.atmo.remove_carbon(carbon_weight) {
//                 tile.biomass += diff;
//             }
//             sum_biomass += tile.biomass as f64;
//         } else {
//             let (o2, co2) = planet
//                 .atmo
//                 .to_o2_and_co2(carbon_weight * (1.0 - biomass_to_buried_carbon_ratio));
//             planet.atmo.add(GasKind::Oxygen, o2);
//             planet.atmo.add(GasKind::CarbonDioxide, co2);
//             tile.biomass += diff;
//             sum_biomass += tile.biomass as f64;
//             tile.buried_carbon += carbon_weight * biomass_to_buried_carbon_ratio;
//         }
//         sum_buried_carbon += tile.buried_carbon as f64;
//     }
//     stats.sum_biomass = sum_biomass as f32 * density_to_mass;
//     stats.sum_buried_carbon = sum_buried_carbon as f32;

//     // Biome transistion
//     process_biome_transition(planet, &mut tiles, sim, params, &tile_events);
// }

// fn process_biome_transition(
//     planet: &mut Planet,
//     tiles: &mut Tiles,
//     sim: &Sim,
//     params: &Params,
// ) {
//     let cycles = planet.cycles;
//     let seed = sim.seed;
//     let before_start = sim.before_start;
//     for (index, p) in tiles.iter_idx().enumerate() {
//         let entity = tiles.entity(p);
//         let mut rng = crate::support::misc::get_tile_rng(seed, cycles, index);
//         let fire_or_nuclear = tile_events.has_fire_or_nuclear(entity);
//         let mut tile = tiles.get_mut(p);
//         let current_biome = tile.biome;
//         let current_priority = if check_requirements(&tile, current_biome, params) {
//             params.biomes[&current_biome].priority
//         } else {
//             0
//         };

//         if current_biome.is_sea() {
//             let sea_ice_temp = params.biomes[&Biome::SeaIce].requirements.temp.end;
//             let next_biome = if tile.temp < sea_ice_temp {
//                 Biome::SeaIce
//             } else {
//                 Biome::Ocean
//             };
//             if current_biome != next_biome {
//                 let transition_probability = if before_start {
//                     params.sim.biome.before_start_biome_transition_probability.get()
//                 } else {
//                     1.0 / params.biomes[&next_biome].mean_transition_time
//                 };
//                 if rng.random_bool(transition_probability as f64) {
//                     tile.biome = next_biome;
//                 }
//             }
//             continue;
//         }

//         if tile.ice >= params.sim.biome.ice_thickness_of_ice_sheet {
//             if current_biome != Biome::IceSheet {
//                 tile.biome = Biome::IceSheet;
//             }
//             continue;
//         }

//         let Some((_, next_biome)) = Biome::iter()
//             .filter_map(|biome| {
//                 let priority = params.biomes[&biome].priority;
//                 if biome != current_biome
//                     && priority > current_priority
//                     && check_requirements(&tile, biome, params)
//                 {
//                     Some((priority, biome))
//                 } else {
//                     None
//                 }
//             })
//             .max_by_key(|(priority, _)| *priority)
//         else {
//             continue;
//         };

//         // Specific tile events cause biome transition
//         let transition_probability = if fire_or_nuclear {
//             1.0
//         } else if before_start {
//             params.sim.biome.before_start_biome_transition_probability.get()
//         } else {
//             1.0 / params.biomes[&next_biome].mean_transition_time
//         };
//         if rng.random_bool(transition_probability as f64) {
//             tile.biome = next_biome;
//         }
//     }
// }

fn check_requirements(
    tile: &Tile,
    biome: Biome,
    params: &BiomeParams,
    biomes: &AttrMap<Biome>,
) -> bool {
    let Tile {
        biomass: biomass_1,
        fertility: fertility_1,
        temp: temp_1,
        rainfall: rainfall_1,
        ice,
        ..
    } = tile;

    if biome == Biome::IceSheet && ice <= &params.ice_thickness_of_ice_sheet {
        return false;
    }

    let BiomeRequirements {
        temp,
        rainfall,
        fertility,
        biomass,
    } = &biomes[&biome].requirements;

    temp.contains(temp_1)
        && rainfall.contains(rainfall_1)
        && fertility <= fertility_1
        && biomass <= biomass_1
}

// fn calc_tile_max_biomass_density(
//     tiles: &Tiles,
//     humidity: &Array2d<f32>,
//     params: &Params,
//     index: usize,
//     p: Coords,
//     coords_converter: CoordsConverter,
//     planet_factor: f32,
// ) {
//     for tile in tiles {
//         let max_by_fertility = params.sim.biome.max_biomass_fertility_table.sample(tile.fertility);
//         let max_by_humidity = params.sim.biome.max_biomass_humidity_table.sample(humidity[index]);
//         let land_or_sea_factor = if tile.biome.is_land() {
//             1.0
//         } else {
//             params.sim.biome.sea_biomass_factor
//         };
//         let max_by_pop_zero = params.sim.biome.max_biomass_pop_table.sample(0.0);
//         let mut max_by_pop =
//             if let Some(Structure::Settlement(Settlement { pop, .. })) = tile.structure {
//                 params.sim.biome.max_biomass_pop_table.sample(pop.into())
//             } else {
//                 f32::MAX
//             };
//         for p_adj in geom::CHEBYSHEV_DISTANCE_1_COORDS {
//             if let Some(p_adj) = coords_converter.conv(p + *p_adj)
//                 && let Some(Structure::Settlement(Settlement { pop, .. })) =
//                     tiles.get(p_adj).structure
//             {
//                 let diff = max_by_pop_zero - params.sim.biome.max_biomass_pop_table.sample(pop.into());
//                 let m = max_by_pop_zero - params.sim.biome.max_biomass_pop_adj_factor * diff;
//                 if m < max_by_pop {
//                     max_by_pop = m;
//                 }
//             }
//         }

//         (max_by_fertility * planet_factor * land_or_sea_factor)
//             .min(max_by_humidity)
//             .min(max_by_pop)
//     }
// }

fn calc_max_biomass_density_planet_factor(planet: &Planet, params: &BiomeParams) -> f32 {
    params
        .max_biomass_factor_o2_table
        .sample(planet.atmo.partial_pressure(GasKind::Oxygen))
}

fn calc_biomass_consumption_dist_by_settlements(
    settlements: Query<(&Tile, &Settlement)>,
    mut state: ResMut<BiomeState>,
) {
    state.biomass_consumption.fill(0.0);

    for (tile, settlement) in &settlements {
        // Consume biomass from a tile that has maximum biomass
        //     let mut max_biomass = tile.biomass;
        //     for p_adj in geom::CHEBYSHEV_DISTANCE_1_COORDS {
        //         if let Some(p_adj) = sim.convert_p_cyclic(/*p*/ + *p_adj)
        //             && !matches!(tiles.get(p_adj).structure, Some(Structure::Settlement(_)))
        //         {
        //             let biomass = tiles.get(p_adj).biomass;
        //             if biomass > max_biomass {
        //                 max_biomass = biomass;
        //                 p_max_biomass = p_adj;
        //             }
        //         }
        //     }
        //     sim.biome.biomass_consumption[p_max_biomass] += biomass_consumption;
        // }
    }
}
use serde::{Deserialize, Serialize};
use serde_with::{DisplayFromStr, Same, serde_as};

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct BiomeParams {
    /// Max fertility table by temperature
    #[serde_as(as = "CelsiusCurve")]
    pub temperature_fertility_table: PLCurve,
    /// Max fertility table by humidity
    pub humidity_fertility_table: PLCurve,
    /// Max fertility table by nitrogen atm
    pub nitrogen_fertility_table: PLCurve,
    /// Fertility growth from biomass
    pub fertility_growth_from_biomass_table: PLCurve,
    /// Base decrement value of fertility
    pub fertility_base_decrement: f32,
    /// Factor of fertility from adjacent tiles
    pub fertility_adjacent_factor: f32,
    /// Fertility attenuation factor in sea
    pub sea_fertility_attenuation_factor: f32,
    /// Nitrogen in soil per area [m2] each percent
    pub soil_nitrogen: f32,
    /// Max biomass by fertility
    pub max_biomass_fertility_table: PLCurve,
    /// Max biomass by humidity
    pub max_biomass_humidity_table: PLCurve,
    /// Max biomass by O2
    pub max_biomass_factor_o2_table: PLCurve,
    /// Max biomass by settlement population
    pub max_biomass_pop_table: PLCurve,
    /// Max biomass by settlement population effect to adjacent tiles
    pub max_biomass_pop_adj_factor: f32,
    /// Base biomass increase speed
    pub base_biomass_increase_speed: f32,
    /// Base biomass decrease speed
    pub base_biomass_decrease_speed: f32,
    /// The controllable ratio of biomass increase speed by forestation speed
    pub biomass_increase_speed_control_ratio: f32,
    /// Biomass growth speed factor by atm
    pub biomass_growth_speed_atm_table: PLCurve,
    /// Biomass growth speed factor by CO2
    pub biomass_growth_speed_co2_table: PLCurve,
    /// Biomass increase penalty by adjacent settlements
    pub biomass_increase_speed_factor_by_settlements: f32,
    /// Table of decreased biomass to buried carbon ratio by oxygen atm
    pub biomass_to_buried_carbon_ratio_o2_table: PLCurve,
    /// Table of decreased biomass to buried carbon ratio by carbon dioxide atm
    pub biomass_to_buried_carbon_ratio_co2_table: PLCurve,
    /// Sea biomass factor compared to land
    pub sea_biomass_factor: f32,
    /// Required thickness of ice for ice sheet [m]
    pub ice_thickness_of_ice_sheet: f32,
    /// Biome transition probability before start simulation
    pub before_start_biome_transition_probability: Probability<f32>,
}

#[serde_as]
#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
#[serde(transparent)]
struct BiomeListAsset(
    #[serde_as(as = "std::collections::HashMap<DisplayFromStr, Same>")]
    std::collections::HashMap<Biome, BiomeAttrs>,
);

pub(crate) fn assets(app: &mut App) {
    let handle = crate::assets::ron_asset::<BiomeListAsset>(app, "biomes/list.biomes.ron");
    app.add_systems(
        OnExit(crate::GameState::AssetLoading),
        move |assets: Res<Assets<BiomeListAsset>>, mut commands: Commands| {
            let biomes = assets.get(&handle).expect("biomes must be loaded");
            commands.insert_resource(AttrMap::<Biome>::from_iter(biomes.0.clone()));
        },
    );
    crate::assets::ron_resource::<BiomeParams>(app, "params/default.biome.ron");
}
