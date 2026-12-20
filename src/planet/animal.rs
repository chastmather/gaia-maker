use arrayvec::ArrayVec;
use bevy::prelude::{Res, ResMut};
use geom::Direction;
use misc::{calc_congestion_rate, range_to_livability_trapezoid};

use super::*;

impl Tile {
    pub fn largest_animal(&self) -> Option<&Animal> {
        match self.animal {
            [_, _, Some(ref animal)] => Some(animal),
            [_, Some(ref animal), None] => Some(animal),
            [Some(ref animal), None, None] => Some(animal),
            _ => None,
        }
    }
}

pub fn sim_animal(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    cache: Res<CycleCache>,
    params: Res<Params>,
    mut civs: ResMut<Civs>,
    mut tiles: Tiles,
) {
    let planet = &mut *planet;
    let sim = &mut *sim;
    let cache = &*cache;
    let params = &*params;
    if planet.cycles % params.sim.animal_sim_interval as u64 != 0 {
        return;
    }

    for p in tiles.iter_idx() {
        for size in AnimalSize::iter() {
            process_each_animal(planet, &mut tiles, sim, cache, p, size, params, &mut civs);
        }
    }

    // Count
    for n in planet.stat.animals.values_mut() {
        *n = 0.0;
    }

    for p in tiles.iter_idx() {
        for size in AnimalSize::iter() {
            if let Some(animal) = &tiles.get(p).animal[size as usize] {
                *planet.stat.animals.entry(animal.id).or_default() += animal.n;
            }
        }
    }
}

fn process_each_animal(
    planet: &mut Planet,
    tiles: &mut Tiles,
    sim: &mut Sim,
    cache: &CycleCache,
    p: Coords,
    size: AnimalSize,
    params: &Params,
    civs: &mut Civs,
) {
    let Some(animal) = tiles.get(p).animal[size as usize] else {
        return;
    };
    let animal_id = animal.id;
    let attr = &params.animals[&animal_id];
    let n = animal.n;
    let planet_size = tiles.sides();

    // Animal growth
    let growth_speed = params.sim.animal_growth_speed;
    let cap = calc_cap(planet, tiles, p, attr, params);
    let ratio = n / cap;
    let dn = growth_speed * ratio * (-ratio + 1.0);
    let dn = dn.clamp(
        -params.sim.animal_growth_speed_max,
        params.sim.animal_growth_speed_max,
    );
    let new_n = (n + dn).min(1.0);

    if new_n < params.sim.animal_extinction_threshold {
        tiles.get_mut(p).animal[size as usize] = None;
        return;
    }

    tiles.get_mut(p).animal[size as usize].as_mut().unwrap().n = new_n;

    // Fission
    let cr = calc_congestion_rate(p, planet_size, |p| {
        if let Some(other_animal) = &tiles.get(p).animal[size as usize] {
            if animal_id == other_animal.id {
                1.0
            } else {
                let other_attr = &params.animals[&other_animal.id];
                if attr
                    .habitat
                    .compete_at_biome(&other_attr.habitat, tiles.get(p).biome)
                {
                    params.sim.animal_congestion_weight_by_other_animals
                } else {
                    0.0
                }
            }
        } else {
            0.0
        }
    });
    let prob = (params.sim.coef_animal_fisson_a * (params.sim.coef_animal_fisson_b * new_n - cr))
        .clamp(0.0, 1.0);
    if sim.rng.random_bool(prob.into()) {
        let mut target_tiles: ArrayVec<Coords, 8> = ArrayVec::new();
        for d in Direction::EIGHT_DIRS {
            if let Some(p_next) = sim.convert_p_cyclic(p + d.as_coords())
                && can_fission_to(tiles, p_next, attr, params, sim)
                && calc_cap(planet, tiles, p_next, attr, params)
                    > params.sim.animal_extinction_threshold
            {
                target_tiles.push(p_next);
            }
        }
        if let Some(p_target) = target_tiles.choose(&mut sim.rng) {
            let animal = {
                let mut tile = tiles.get_mut(p);
                let animal = tile.animal[size as usize].as_mut().unwrap();
                animal.n /= 2.0;
                *animal
            };
            tiles.get_mut(*p_target).animal[size as usize] = Some(animal);
        }
    }

    // Evolution
    let animal_evolution = planet.animal_evolution();
    let animal = {
        let mut tile = tiles.get_mut(p);
        let animal = tile.animal[size as usize].as_mut().unwrap();
        animal.evo_exp += animal.n;
        *animal
    };
    if animal.evo_exp >= params.sim.needed_evo_exp_to_evolve {
        let mut animal = animal;
        animal.evo_exp = 0.0;
        tiles.get_mut(p).animal[size as usize] = Some(animal);
        let evolve_prob = params.sim.base_evolution_prob.get() * (animal_evolution as f32 / 100.0);
        if sim.rng.random_bool(evolve_prob.into())
            && let Some(evolve_to) = sim.animal_evolution_table.evolve_to(&animal.id, &mut sim.rng)
        {
            for &d in [Coords(0, 0)]
                .iter()
                .chain(geom::CHEBYSHEV_DISTANCE_1_COORDS)
                .chain(geom::CHEBYSHEV_DISTANCE_2_COORDS)
            {
                let Some(p_adj) = sim.convert_p_cyclic(p + d) else {
                    continue;
                };
                let target_attr = &params.animals[&evolve_to];
                let cap = calc_cap(planet, tiles, p_adj, target_attr, params);
                if cap > 0.0 {
                    tiles.get_mut(p_adj).animal[target_attr.size as usize] = Some(Animal {
                        id: evolve_to,
                        n: 1.0,
                        evo_exp: 0.0,
                    });
                    if !planet.stat.animals.contains_key(&evolve_to) {
                        planet.reports.append(
                            planet.cycles,
                            ReportContent::EventAnimalBorn {
                                animal: evolve_to,
                                pos: p,
                            },
                        );
                    }
                    break;
                }
            }

            return;
        } else if sim
            .rng
            .random_bool(calc_civ_prob(planet, attr, params, civs).into())
        {
            // Civilize
            if cache.domain[p].is_none() {
                super::civ::civilize_animal(planet, tiles, params, p, animal_id, false, civs);
            }
        }
    }

    // Random kill by congestion
    let prob = (params.sim.coef_animal_kill_by_congestion_a
        * (cr - params.sim.coef_animal_kill_by_congestion_b))
        .clamp(0.0, 1.0);
    if sim.rng.random_bool(prob.into()) {
        tiles.get_mut(p).animal[size as usize] = None;
        return;
    }

    // Random walk
    if sim.rng.sample(params.sim.animal_move_weight) {
        let dir = *Direction::EIGHT_DIRS.choose(&mut sim.rng).unwrap();
        if let Some(p_dest) = sim.convert_p_cyclic(p + dir.as_coords()) {
            // If the destination is empty
            if tiles.get(p_dest).animal[size as usize].is_none() {
                let cap_dest = calc_cap(planet, tiles, p_dest, attr, params);
                let move_probability = (cap_dest / (cap + 0.001)).clamp(0.0, 1.0);
                if sim.rng.random_bool(move_probability.into()) {
                    let animal = tiles.get_mut(p).animal[size as usize].take();
                    tiles.get_mut(p_dest).animal[size as usize] = animal;
                }
            }
        }
    }
}

pub fn calc_cap_by_atmo_temp(
    planet: &Planet,
    tiles: &Tiles,
    p: Coords,
    attr: &AnimalAttr,
    params: &Params,
    temp_bonus: f32,
) -> f32 {
    let tile = tiles.get(p);

    let cap_temp = range_to_livability_trapezoid(
        (attr.temp.0 - temp_bonus, attr.temp.1 + temp_bonus),
        5.0,
        tile.temp,
    );
    let cap_oxygen = range_to_livability_trapezoid(
        params.sim.livable_oxygen_range[attr.size],
        5.0,
        planet.atmo.partial_pressure(GasKind::Oxygen),
    );

    cap_temp * cap_oxygen
}

fn calc_cap(planet: &Planet, tiles: &Tiles, p: Coords, attr: &AnimalAttr, params: &Params) -> f32 {
    let tile = tiles.get(p);

    if !attr.habitat.match_biome(tile.biome) {
        return 0.0;
    }

    let cap_biomass_or_fertility = if tile.biome.is_land() {
        (tile.biomass / params.sim.animal_cap_max_biomass).clamp(0.0, 1.0)
    } else {
        tile.fertility.min(params.sim.animal_cap_max_fertility)
            / params.sim.animal_cap_max_fertility
    };

    let settlement_effect = if matches!(tile.structure, Some(Structure::Settlement(_))) {
        attr.settlement_effect
    } else {
        1.0
    };

    cap_biomass_or_fertility
        * calc_cap_by_atmo_temp(planet, tiles, p, attr, params, 0.0)
        * settlement_effect
}

fn calc_civ_prob(planet: &Planet, attr: &AnimalAttr, params: &Params, civs: &Civs) -> f32 {
    if !crate::tutorial::CIVILIZEABLE.load(std::sync::atomic::Ordering::Relaxed) {
        return 0.0;
    }

    let mut existing_civ_factor = 1.0;
    for civ in civs.iter() {
        existing_civ_factor *= params.sim.civ_prob_factor_by_existing_civs[civ.current_age()]
    }

    let biome_factor = if attr.habitat.match_biome(Biome::Ocean) {
        params.sim.civ_prob_aquatic
    } else {
        1.0
    };

    params.sim.base_civ_prob.get()
        * (planet.civ_prob() as f32 / 100.0)
        * attr.civ_prob
        * biome_factor
        * params.sim.civ_prob_factor_by_size[attr.size]
        * existing_civ_factor
}

fn can_fission_to(
    tiles: &Tiles,
    p: Coords,
    attr: &AnimalAttr,
    params: &Params,
    sim: &mut Sim,
) -> bool {
    let Some(other_animal) = &tiles.get(p).animal[attr.size as usize] else {
        return true;
    };

    if attr.evolve_from.iter().any(|(id, _)| *id == other_animal.id) {
        sim.rng.sample(params.sim.animal_fission_overwrite_prob)
    } else {
        false
    }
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
