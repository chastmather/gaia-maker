//! Steady-state throughput of one `PlanetSimulation` cycle, per pre-built planet.
//!
//! Run with:
//!
//! ```sh
//! cargo bench --bench sim_cycles
//! ```
//!
//! Each iteration builds a fresh `App` from an identical cloned planet, then runs
//! exactly one cycle. Setup, including app construction and settlement placement,
//! is excluded by [`criterion::Bencher::iter_batched`], so the measurement is
//! stationary.
//!
//! ## Fixtures
//!
//! Planets are loaded from `benches/fixtures/*.msgpack`. They are generated from
//! the game's pre-built start planets by:
//!
//! ```sh
//! cargo run --example generate_bench_fixtures
//! ```
//!
//! The files are committed, so every run starts from a byte-identical planet.
//! Together with the fixed [`SIM_SEED`], this makes runs comparable.
//!
//! Per-tile RNG streams are derived from [`SIM_SEED`] and the cycle, so runs are
//! reproducible, including biome transitions.
//!
//! ## Comparing builds
//!
//! ```sh
//! cargo bench --bench sim_cycles -- --save-baseline before
//! cargo bench --bench sim_cycles -- --baseline before
//! ```

#[path = "common/mod.rs"]
#[allow(dead_code)] // shared with the fixture generator, which uses more of it
mod common;

use std::hint::black_box;
use std::time::Duration;

use bevy::prelude::*;
use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use gaia_maker::planet::*;
use rand::{SeedableRng, rngs::SmallRng};

/// Seed for the simulation RNG. Fixed so fixture runs are reproducible.
const SIM_SEED: u64 = 0x5EED_C0DE;

fn build_app(
    params: &Params,
    template: &(Planet, PlanetMap<Tile>, Resources, Civs, Events),
) -> App {
    let (planet, map, res, civs, events) = template.clone();

    let mut sim = Sim::new_from_map(&planet, &map, params);
    sim.rng = SmallRng::seed_from_u64(SIM_SEED);
    sim.seed = SIM_SEED;
    let cache = CycleCache::new(&planet);

    let mut app = App::new();
    app.add_plugins(SimulationPlugin);
    let tiles = TileEntities::spawn_in_world(app.world_mut(), &map);
    app.insert_resource(tiles)
        .insert_resource(planet)
        .insert_resource(res)
        .insert_resource(civs)
        .insert_resource(events)
        .insert_resource(sim)
        .insert_resource(cache)
        .insert_resource(params.clone());
    app
}

fn load_fixtures() -> Vec<(String, (Planet, PlanetMap<Tile>, Resources, Civs, Events))> {
    let entries = std::fs::read_dir("benches/fixtures").expect(
        "benches/fixtures not found: run `cargo run --example generate_bench_fixtures` from the package root",
    );

    let mut fixtures = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(id) = name.strip_suffix(".msgpack") else {
            continue;
        };
        let bytes =
            std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        let planet = save::from_slice(&bytes)
            .unwrap_or_else(|e| panic!("invalid planet fixture {}: {e}", path.display()));
        fixtures.push((id.to_string(), planet));
    }

    fixtures.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(!fixtures.is_empty(), "no planet fixtures found");
    fixtures
}

fn bench_planet_cycles(c: &mut Criterion) {
    let params = common::load_params();
    let fixtures = load_fixtures();

    let mut group = c.benchmark_group("planet");
    group.warm_up_time(Duration::from_secs(2));
    group.measurement_time(Duration::from_secs(5));

    for (id, mut template) in fixtures {
        let placed = common::place_settlements(&mut template.1, &mut template.3, &params);
        println!("fixture {id}: {placed} settlements");

        group.bench_function(&id, |b| {
            b.iter_batched(
                || build_app(&params, &template),
                |mut app| {
                    app.world_mut().run_schedule(PlanetSimulation);
                    black_box(app.world().resource::<Planet>().cycles);
                },
                BatchSize::SmallInput,
            );
        });
    }

    group.finish();
}

criterion_group!(benches, bench_planet_cycles);
criterion_main!(benches);
