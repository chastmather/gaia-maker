use std::ops::Range;

use bevy::ecs::system::{Res, ResMut};
use geom::{CDistRangeIter, Direction};
use sim::CoordsConverter;

use super::*;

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

pub fn sim_biome(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    cache: Res<CycleCache>,
    params: Res<Params>,
    mut tiles: Tiles,
    tile_events: TileEventsView,
) {
    let planet = planet.as_mut();
    let sim = sim.as_mut();
    let cache = &*cache;
    let size = tiles.sides();
    let map_iter_idx = tiles.iter_idx();
    let coords_converter = sim.coords_converter();
    let params: &Params = &params;

    // Fertility
    sim.fertility_value_and_effect.fill((0.0, 0.0));

    for p in map_iter_idx {
        let effect = &mut sim.fertility_value_and_effect[p].1;
        if let Some(&BuildingEffect::Fertilize {
            increment,
            max,
            range,
        }) = planet.working_building_effect(&tiles, p, params)
        {
            for (_, p) in CDistRangeIter::new(p, range as _) {
                if let Some(p) = coords_converter.conv(p)
                    && tiles.in_range(p)
                    && tiles.get(p).fertility < max
                {
                    *effect += increment;
                }
            }
        } else if let Some(Structure::Settlement(Settlement { age, .. })) = &tiles.get(p).structure
        {
            *effect -= tiles.get(p).fertility * params.sim.fertility_settlement_impact[*age];
        }
    }

    let nitrogen_factor = params
        .sim
        .nitrogen_fertility_table
        .sample(planet.atmo.partial_pressure(GasKind::Nitrogen));
    {
        let humidity = &sim.humidity;
        let par_iter = sim.fertility_value_and_effect.iter_mut().enumerate();
        par_iter.for_each(|(i, (new_value, effect))| {
            let p = Coords::from_index_size(i, size);
            let tile = tiles.get(p);
            let temp_factor = params.sim.temperature_fertility_table.sample(tile.temp);
            let rainfall_factor = params.sim.humidity_fertility_table.sample(humidity[p]);
            let max_fertility = 100.0 * temp_factor * rainfall_factor * nitrogen_factor;

            let fertility = tile.fertility;
            let diff = max_fertility - fertility;

            let diff = if diff > 0.0 {
                let fertility_from_adjacent_tiles = Direction::FOUR_DIRS
                    .iter()
                    .filter_map(|dir| {
                        let p_adj = coords_converter.conv(p + dir.as_coords());
                        if let Some(p_adj) = p_adj {
                            if tiles.in_range(p_adj) {
                                Some((tiles.get(p_adj).fertility - fertility).max(0.0))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    })
                    .sum::<f32>()
                    * params.sim.fertility_adjacent_factor;
                let fertility_growth_from_biomass = params
                    .sim
                    .fertility_growth_from_biomass_table
                    .sample(tile.biomass);

                fertility_from_adjacent_tiles + fertility_growth_from_biomass
            } else {
                diff * params.sim.fertility_base_decrement
            };

            let sea_effect = if tile.biome.is_sea() {
                -params.sim.sea_fertility_attenuation_factor * fertility
            } else {
                0.0
            };

            *new_value = (fertility + diff + sea_effect).clamp(FERTILITY_MIN, FERTILITY_MAX);
            if *new_value < max_fertility {
                *new_value = (*new_value + *effect).min(max_fertility);
            }
        });
    }

    // f64 accumulator: this feeds the atmosphere nitrogen adjustment below.
    let mut sum_diff = 0.0;
    for p in map_iter_idx {
        let new_value = sim.fertility_value_and_effect[p].0;
        let mut tile = tiles.get_mut(p);
        sum_diff += (new_value - tile.fertility) as f64;
        tile.fertility = new_value;
    }
    planet.atmo.add(
        GasKind::Nitrogen,
        -sum_diff * params.sim.soil_nitrogen as f64 * sim.tile_area as f64,
    );

    // Biomass
    calc_biomass_consumption_dist_by_settlements(&tiles, sim);
    // f64 accumulators: `Stat` stores the resulting totals as f32.
    let mut sum_biomass = 0.0;
    let mut sum_buried_carbon = 0.0;
    let density_to_mass = sim.biomass_density_to_mass();
    let speed_factor_by_atmo = params
        .sim
        .biomass_growth_speed_atm_table
        .sample(planet.atmo.atm())
        .min(
            params
                .sim
                .biomass_growth_speed_co2_table
                .sample(planet.atmo.partial_pressure(GasKind::CarbonDioxide)),
        );
    let biomass_to_buried_carbon_ratio = params
        .sim
        .biomass_to_buried_carbon_ratio_o2_table
        .sample(planet.atmo.partial_pressure(GasKind::Oxygen))
        .min(
            params
                .sim
                .biomass_to_buried_carbon_ratio_co2_table
                .sample(planet.atmo.partial_pressure(GasKind::CarbonDioxide)),
        );
    let max_biomass_density_planet_factor = calc_max_biomass_density_planet_factor(planet, params);

    // Calculate biomass diff map
    {
        let humidity = &sim.humidity;
        let par_iter = sim.diff_biomass.iter_mut().enumerate();
        par_iter.for_each(|(i, diff_biomass)| {
            let p = Coords::from_index_size(i, size);
            let max = calc_tile_max_biomass_density(
                &tiles,
                humidity,
                params,
                p,
                coords_converter,
                max_biomass_density_planet_factor,
            );
            let biomass = tiles.get(p).biomass;
            let diff_to_max = max - biomass;
            let diff = if diff_to_max > 0.0 && speed_factor_by_atmo > 0.0 {
                super::misc::apply_control_value(
                    params.sim.base_biomass_increase_speed * speed_factor_by_atmo,
                    params.sim.biomass_increase_speed_control_ratio,
                    planet.forestation_speed(),
                )
            } else {
                diff_to_max * params.sim.base_biomass_decrease_speed
            };
            let diff = (diff - sim.biomass_consumption[p] / density_to_mass).max(-biomass);
            let diff = if diff > 0.0 && cache.domain[p].is_some() {
                diff * params.sim.biomass_increase_speed_factor_by_settlements
            } else {
                diff
            };
            *diff_biomass = diff;
        });
    }

    // Apply biomass diff and carbon exchange with atmosphere
    for p in map_iter_idx {
        let diff = sim.diff_biomass[p];
        let carbon_weight = density_to_mass * diff.abs();
        let mut tile = tiles.get_mut(p);
        if diff > 0.0 {
            if planet.atmo.remove_carbon(carbon_weight) {
                tile.biomass += diff;
            }
            sum_biomass += tile.biomass as f64;
        } else {
            let (o2, co2) = planet
                .atmo
                .to_o2_and_co2(carbon_weight * (1.0 - biomass_to_buried_carbon_ratio));
            planet.atmo.add(GasKind::Oxygen, o2);
            planet.atmo.add(GasKind::CarbonDioxide, co2);
            tile.biomass += diff;
            sum_biomass += tile.biomass as f64;
            tile.buried_carbon += carbon_weight * biomass_to_buried_carbon_ratio;
        }
        sum_buried_carbon += tile.buried_carbon as f64;
    }
    planet.stat.sum_biomass = sum_biomass as f32 * density_to_mass;
    planet.stat.sum_buried_carbon = sum_buried_carbon as f32;

    // Biome transistion
    process_biome_transition(planet, &mut tiles, sim, params, &tile_events);
}

fn process_biome_transition(
    planet: &mut Planet,
    tiles: &mut Tiles,
    sim: &Sim,
    params: &Params,
    tile_events: &TileEventsView,
) {
    let cycles = planet.cycles;
    let seed = sim.seed;
    let before_start = sim.before_start;
    let width = tiles.sides().0;

    for p in tiles.iter_idx() {
        let entity = tiles.entity(p);
        let y = p.1 as usize;
        let x = p.0 as usize;
        let mut rng = misc::get_tile_rng(seed, cycles, y * width + x);
        let fire_or_nuclear = tile_events.has_fire_or_nuclear(entity);
        let mut tile = tiles.get_mut(p);
        let current_biome = tile.biome;
        let current_priority = if check_requirements(&tile, current_biome, params) {
            params.biomes[&current_biome].priority
        } else {
            0
        };

        if current_biome.is_sea() {
            let sea_ice_temp = params.biomes[&Biome::SeaIce].requirements.temp.end;
            let next_biome = if tile.temp < sea_ice_temp {
                Biome::SeaIce
            } else {
                Biome::Ocean
            };
            if current_biome != next_biome {
                let transition_probability = if before_start {
                    params.sim.before_start_biome_transition_probability.get()
                } else {
                    1.0 / params.biomes[&next_biome].mean_transition_time
                };
                if rng.random_bool(transition_probability as f64) {
                    tile.biome = next_biome;
                }
            }
            continue;
        }

        if tile.ice >= params.sim.ice_thickness_of_ice_sheet {
            if current_biome != Biome::IceSheet {
                tile.biome = Biome::IceSheet;
            }
            continue;
        }

        let Some((_, next_biome)) = Biome::iter()
            .filter_map(|biome| {
                let priority = params.biomes[&biome].priority;
                if biome != current_biome
                    && priority > current_priority
                    && check_requirements(&tile, biome, params)
                {
                    Some((priority, biome))
                } else {
                    None
                }
            })
            .max_by_key(|(priority, _)| *priority)
        else {
            continue;
        };

        // Specific tile events cause biome transition
        let transition_probability = if fire_or_nuclear {
            1.0
        } else if before_start {
            params.sim.before_start_biome_transition_probability.get()
        } else {
            1.0 / params.biomes[&next_biome].mean_transition_time
        };
        if rng.random_bool(transition_probability as f64) {
            tile.biome = next_biome;
        }
    }
}

fn check_requirements(tile: &Tile, biome: Biome, params: &Params) -> bool {
    let Tile {
        biomass: biomass_1,
        fertility: fertility_1,
        temp: temp_1,
        rainfall: rainfall_1,
        ice,
        ..
    } = tile;

    if biome == Biome::IceSheet && ice <= &params.sim.ice_thickness_of_ice_sheet {
        return false;
    }

    let BiomeRequirements {
        temp,
        rainfall,
        fertility,
        biomass,
    } = &params.biomes[&biome].requirements;

    temp.contains(temp_1)
        && rainfall.contains(rainfall_1)
        && fertility <= fertility_1
        && biomass <= biomass_1
}

fn calc_tile_max_biomass_density(
    tiles: &Tiles,
    humidity: &Array2d<f32>,
    params: &Params,
    p: Coords,
    coords_converter: CoordsConverter,
    planet_factor: f32,
) -> f32 {
    let tile = tiles.get(p);
    let max_by_fertility = params.sim.max_biomass_fertility_table.sample(tile.fertility);
    let max_by_humidity = params.sim.max_biomass_humidity_table.sample(humidity[p]);
    let land_or_sea_factor = if tile.biome.is_land() {
        1.0
    } else {
        params.sim.sea_biomass_factor
    };
    let max_by_pop_zero = params.sim.max_biomass_pop_table.sample(0.0);
    let mut max_by_pop = if let Some(Structure::Settlement(Settlement { pop, .. })) = tile.structure
    {
        params.sim.max_biomass_pop_table.sample(pop.into())
    } else {
        f32::MAX
    };
    for p_adj in geom::CHEBYSHEV_DISTANCE_1_COORDS {
        if let Some(p_adj) = coords_converter.conv(p + *p_adj)
            && let Some(Structure::Settlement(Settlement { pop, .. })) = tiles.get(p_adj).structure
        {
            let diff = max_by_pop_zero - params.sim.max_biomass_pop_table.sample(pop.into());
            let m = max_by_pop_zero - params.sim.max_biomass_pop_adj_factor * diff;
            if m < max_by_pop {
                max_by_pop = m;
            }
        }
    }

    (max_by_fertility * planet_factor * land_or_sea_factor)
        .min(max_by_humidity)
        .min(max_by_pop)
}

fn calc_max_biomass_density_planet_factor(planet: &Planet, params: &Params) -> f32 {
    params
        .sim
        .max_biomass_factor_o2_table
        .sample(planet.atmo.partial_pressure(GasKind::Oxygen))
}

fn calc_biomass_consumption_dist_by_settlements(tiles: &Tiles, sim: &mut Sim) {
    sim.biomass_consumption.fill(0.0);

    for p in tiles.iter_idx() {
        let Some(Structure::Settlement(Settlement {
            biomass_consumption,
            ..
        })) = tiles.get(p).structure
        else {
            continue;
        };

        // Consume biomass from a tile that has maximum biomass
        let mut p_max_biomass = p;
        let mut max_biomass = tiles.get(p).biomass;
        for p_adj in geom::CHEBYSHEV_DISTANCE_1_COORDS {
            if let Some(p_adj) = sim.convert_p_cyclic(p + *p_adj)
                && !matches!(tiles.get(p_adj).structure, Some(Structure::Settlement(_)))
            {
                let biomass = tiles.get(p_adj).biomass;
                if biomass > max_biomass {
                    max_biomass = biomass;
                    p_max_biomass = p_adj;
                }
            }
        }
        sim.biomass_consumption[p_max_biomass] += biomass_consumption;
    }
}
