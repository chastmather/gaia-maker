//! Asset loading shared by the benchmark and the fixture generator.
//!
//! Included by both targets with `#[path]`; it lives in a subdirectory so Cargo
//! does not auto-discover it as a benchmark target.

use std::collections::HashMap;

use gaia_maker::planet::debug::PlanetDebug;
use gaia_maker::planet::*;

/// Settlements placed on a fixture so the civilization stages do work.
const SETTLEMENTS: usize = 8;

pub fn load_params() -> Params {
    let mut params: Params = ron::from_str(include_str!("../../assets/planet.params.ron"))
        .expect("invalid planet params");

    let biomes: fnv::FnvHashMap<String, BiomeAttrs> =
        ron::from_str(include_str!("../../assets/biomes/list.biomes.ron")).expect("invalid biomes");
    params.biomes = biomes
        .into_iter()
        .map(|(name, attrs)| (name.parse().unwrap(), attrs))
        .collect();

    params.structures = ron::from_str(include_str!("../../assets/structures/list.structures.ron"))
        .expect("invalid structures");

    params.animals = load_animals();

    params.default_start_params.size = (16, 8);
    params.default_start_params.cycles_before_start = 2;
    params.history.interval_cycles = 1;
    params
}

/// Animal definitions are read from the asset directory rather than embedded, so
/// there is no build script or hand-maintained file list.
fn load_animals() -> HashMap<AnimalId, AnimalAttr> {
    let mut animals = HashMap::new();
    let Ok(entries) = std::fs::read_dir("assets/animals") else {
        panic!("assets/animals not found: run cargo from the package root");
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(id) = file_name.strip_suffix(".animal.ron") else {
            continue;
        };
        let (Ok(animal_id), Ok(text)) = (AnimalId::from(id), std::fs::read_to_string(&path)) else {
            continue;
        };
        let attr = ron::from_str::<AnimalAttr>(&text)
            .unwrap_or_else(|e| panic!("invalid animal asset {}: {e}", path.display()));
        animals.insert(animal_id, attr);
    }

    assert!(!animals.is_empty(), "no animal assets loaded");
    animals
}

/// Loads the pre-built start planets used by the new-planet screen.
///
/// Returns `(id, start params)` pairs sorted by id. `start_planet_to_start_params`
/// samples each fixture's ranges, so the result is meant to be baked into a
/// fixture rather than regenerated per run.
pub fn load_start_planets(params: &mut Params) -> Vec<(String, StartParams)> {
    let entries = std::fs::read_dir("assets/start_planets")
        .expect("assets/start_planets not found: run cargo from the package root");

    let mut planets = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !name.ends_with(".start_planet.ron") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        let planet: StartPlanet = ron::from_str(&text)
            .unwrap_or_else(|e| panic!("invalid start planet {}: {e}", path.display()));
        planets.push(planet);
    }

    planets.sort_by(|a, b| a.id.cmp(&b.id));
    assert!(!planets.is_empty(), "no start planet assets found");

    planets
        .into_iter()
        .map(|planet| {
            let id = planet.id.clone();
            params.start_planets.push(planet);
            let start_params = start_planet_to_start_params(&id, params);
            (id, start_params)
        })
        .collect()
}

/// Places settlements on land tiles. Picks the lexicographically smallest animal
/// whose habitat matches each tile so the workload is reproducible. Returns how
/// many were placed; a fixture with no habitable land simply yields 0.
pub fn place_settlements(planet: &mut Planet, civs: &mut Civs, params: &Params) -> usize {
    let mut ids: Vec<AnimalId> = params.animals.keys().copied().collect();
    ids.sort();

    let age = Age::Industrial;
    let pop = params.sim.settlement_max_pop[age] * 0.5;
    let mut placed = 0;

    for p in planet.map.iter_idx() {
        if placed == SETTLEMENTS {
            break;
        }
        if !planet.map[p].biome.is_land() || planet.map[p].structure.is_some() {
            continue;
        }

        let biome = planet.map[p].biome;
        let Some(id) = ids
            .iter()
            .find(|id| params.animals[*id].habitat.match_biome(biome))
            .copied()
        else {
            continue;
        };

        planet.place_settlement(
            p,
            Settlement {
                id,
                age,
                pop,
                ..Default::default()
            },
            civs,
        );
        placed += 1;
    }

    placed
}
