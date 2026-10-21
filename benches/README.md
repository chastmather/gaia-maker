# Benchmarks

`sim_cycles.rs` measures steady-state throughput of one `PlanetSimulation`
cycle with [Criterion](https://docs.rs/criterion).

## Running

From the package root (the benchmark reads `assets/animals` from the working
directory):

```sh
cargo bench --bench sim_cycles
```

Criterion prints a time interval for `planet/cycle` and writes reports to
`target/criterion/`.

## What is measured

Each iteration builds a fresh `App` from an identical cloned planet, then runs
exactly one cycle. Setup, including planet generation and settlement placement,
is excluded by `Bencher::iter_batched`. This keeps the measurement stationary:
the simulation cannot drift into a different workload while the benchmark runs.

## Fixtures

Every pre-built start planet in `assets/start_planets/*.start_planet.ron` is a
separate benchmark (`planet/<id>`). The planets are **not generated at run
time**: they are committed MessagePack planet records in `benches/fixtures/`, built
once through the game's normal `start_planet_to_start_params` path and then
serialized through `planet::save`. The loader restores `Planet` and `Resources`
separately into ECS while retaining the legacy fixture layout. Up to eight `Industrial` settlements are placed on land so the
civilization stages (`civ_energy`, `civ`, `war`) do real work; a fixture with no
habitable land falls back to a climate-only workload.

Regenerate the fixtures only when planet generation or the start-planet assets
change:

```sh
cargo run --example generate_bench_fixtures
```

Commit the regenerated files. The generator and the benchmark share
`benches/common/mod.rs`.

**Determinism:** the committed fixtures make the starting planet byte-identical
across runs, and `Sim::rng` is seeded with a fixed `SIM_SEED`. One entropy source
remains: `process_biome_transition` creates a fresh OS-seeded RNG per tile
(`src/planet/biome.rs`), so trajectories after the first cycle can still differ.
The starting state and every other RNG use are fixed.

## Comparing two builds

Criterion stores named baselines under `target/criterion/`. To compare a change:

```sh
# On the baseline revision
cargo bench --bench sim_cycles -- --save-baseline before

# On the changed revision
cargo bench --bench sim_cycles -- --baseline before
```

The second run prints the change with a confidence interval and a significance
test.

**Caveat:** the per-tile biome-transition entropy described above still adds
noise. Criterion compares the distributions, so a small reported change may be
that noise rather than a real effect. Treat differences below a few percent as
inconclusive.
