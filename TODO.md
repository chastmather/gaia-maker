# TODO: Decoupling `Sim`

Goal: replace the single 32-field `ResMut<Sim>` with resources split along
**lifetime and producer**, so each stage's real dependencies are visible in its
signature. This is a legibility and safety refactor. It is **not** a parallelism
effort: `simulation::schedule()` keeps `.chain()`, and every stage still writes
something.

Reference: `AGENTS.md` > Current Architecture. The serializable boundary is
`Planet` (`rmp_serde`); nothing here may change it.

## Progress metric

Count of systems in `simulation::schedule()` holding `ResMut` over a multi-stage
resource.

- Baseline: 10 of 12 systems hold both `ResMut<Planet>` and `ResMut<Sim>`.
  (`atmo::sim_atmosphere` and `record_stats` hold neither.)
- Aim after Phase 1: no system holds `ResMut<Sim>` solely to read `domain` /
  `settlement_cr` / `working_buildings` / `energy_eff`.
- Aim after Phase 3: `civ_sum` and the other accumulators are not reachable from
  a stage that is not a declared producer.

## Phase 0 — Baseline and guardrails

- [ ] Record a numeric baseline so the refactor can be proven behavior-neutral:
      run headless cycles and dump a few scalar summaries (cycles, total pop,
      total settlements, mean temp, mean biomass) to a fixture.
- [ ] Add or extend a headless test that runs the shared schedule for N cycles
      and asserts the baseline values (extend the existing
      `warmup_and_headless_cycles_run_the_same_simulation` test rather than
      adding a parallel harness).
- [ ] Confirm `cargo test --bin gaia-maker` and
      `cargo clippy -- -D warnings` are clean before starting.

Note: `Sim::rng` makes exact reproducibility dependent on call order. Any change
in the *order* of `random_*` calls will move the numbers. Every phase below is
meant to be order-preserving; if a phase is not, treat a baseline diff as a bug,
not an acceptable delta.

## Phase 1 — Single-writer derived caches → `CycleCache` — DONE

Status: implemented. `CycleCache` lives in `src/planet/sim.rs` and is re-exported
from `planet.rs`. Phase 0 was not run (the numeric-baseline idea was dropped as
unsound); behavior was verified with `cargo check`, `cargo test --bin gaia-maker`,
and `cargo clippy` instead.

Result: `update_civ_energy`, `begin_cycle`, `sim_civs` (writes `energy_eff` via
`process_settlement_energy`), and the action-time paths take `ResMut<CycleCache>`.
`sim_animal`, `sim_biome`, `tile_event::advance`, `buildings::advance`, and the
map/debug UI take `Res<CycleCache>`. Two parameters disappeared entirely:
`buildings::update` no longer takes `Sim`, and `ui::map` no longer takes `Sim`.

Target fields (each currently has exactly one writer):

| Field | Producer | Consumers |
|---|---|---|
| `domain` | `civ_energy::update_civ_domain` | `biome`, `animal`, `civ_energy` |
| `settlement_cr` | `civ_energy::update_civ_energy` | `civ`, `tile_event` |
| `working_buildings` | `buildings::update` (via `Planet::update`) | `buildings::advance` |
| `energy_eff` | `civ_energy::process_settlement_energy` | `civ`, `war`, `debug` |
| `energy_hydro_geothermal` | `civ_energy::update_civ_energy` | `civ_energy` |
| `energy_wind_solar` | `civ_energy::update_civ_energy` | `civ_energy` |

- [x] Introduce `CycleCache` as a `Resource` in `src/planet/sim.rs`, allocated
      from the planet's map size.
- [x] Move the six fields out of `Sim` into `CycleCache` with no logic changes.
- [x] Update producers to take `ResMut<CycleCache>` and consumers to take
      `Res<CycleCache>`.
- [x] Insert `CycleCache` at every site that inserts `Sim` as a resource
      (`new.rs` warm-up world, `manage_planet` load path, and both tests).
- [ ] ~~Verify the baseline from Phase 0 is unchanged.~~ Phase 0 was skipped.

Do **not** move `civ_sum`, `new_achievements`, `war_counter`, or
`war_target_settlements` in this phase. They have multiple writers and belong to
Phase 3.

## Phase 2 — Split `update_civ_domain`

`civ_energy::update_civ_domain` currently does two things for two lifetimes:

1. rebuilds the cycle-scoped `domain` cache (`fill(None)` then one pass);
2. increments `civ_sum.total_pop_prev`, a cross-stage accumulator.

It is called from `Planet::update` (action path **and** `begin_cycle`) and from
`update_civ_energy`. Consequences today:

- `domain` is built twice per normal cycle.
- On the action path, the `total_pop_prev` half is accumulated and then discarded
  by `civ_sum.reset` at the start of the next `update_civ_energy`.

- [ ] Rename the spatial half to `update_domain` and make it touch only
      `CycleCache::domain`.
- [ ] Move the `total_pop_prev` accumulation into `update_civ_energy`, *after*
      `civ_sum.reset`, so `reset → accumulate` stays in one place and one order.
- [ ] Decide a single owner for the per-cycle rebuild. Recommended: `Planet::update`
      keeps it (the action path needs a fresh `domain`), and `update_civ_energy`
      stops recomputing it. Confirm that no stage between `begin_cycle` and
      `update_civ_energy` mutates settlements — currently only `atmo` runs there.
- [ ] Add a comment at the call site stating why the rebuild in `Planet::update`
      is sufficient for both entry points.
- [ ] Verify the baseline.

## Phase 3 — Accumulators get an explicit lifecycle

These have many writers and one reconciliation point. The coupling is real, so
the fix is a named contract rather than a signature change.

### `civ_sum`

Writers: `civ_energy` (reset, pop/energy), `tile_event`, `war`, `exodus`,
`civ`. Reconciled into `planet.civs` in `civ::sim_civs` (~L120-143).

- [ ] Add a doc comment to `CivSum` stating the two-phase lifecycle:
      *reset at cycle start → accumulate → reconcile at end of `sim_civs`*.
- [ ] Extract the reconciliation block from `sim_civs` into a named function
      (e.g. `civ::reconcile_civ_totals`) so "finalize the cycle's totals" is one
      call instead of an inline loop.
- [ ] Note in that function's docs that it must run after every writer, i.e. it
      is the reason `civ::sim_civs` is ordered after `civ_energy`, `tile_event`,
      and `war`.
- [ ] Choose whether `CivSum` moves out of `Sim` into `CycleCache` (it is
      cycle-scoped) or becomes its own `CivTotals` resource. Either is fine; the
      requirement is that a reader must not be able to observe a partial sum
      without the doc saying so.
- [ ] Verify the baseline.

### `new_achievements`

Insert-only from `war`, `exodus`, `tile_event` (four sites), drained outside
the simulation schedule in `achievement_save.rs` (~L113), where it is also
`extend`ed from the platform achievement check (~L109).

- [ ] Treat this as a push channel from simulation to presentation, not a
      cycle-scoped cache: it has no producer and no in-schedule reader. Document
      it that way at the field, and decide whether the drain stays outside the
      schedule (current behavior) or becomes an explicit `record_achievements`
      step after `civ::sim_civs`.
- [ ] Do not fold it into `CycleCache` unless the drain moves into the schedule.

### `war_counter` / `war_target_settlements`

- [ ] Document the producer→consumer edge (`tile_event` clears
      `war_counter`, `war.rs` clears and fills `war_target_settlements`).
      `event::advance` reads `war_counter`, which is the non-obvious part.

## Phase 4 — Immutable geometry and config

- [ ] Introduce `PlanetGeometry` (or reuse `CoordsConverter` + a new struct) for
      `size`, `tile_area`, `n_tiles`, `planet_area_factor`,
      `geothermal_power_per_tile`, `before_start`. Take it as `Res<...>`.
- [ ] Move `animal_evolution_table` out of `Sim` into `Params`. It is built from
      `params.animals` in `Sim::new` and only read via `evolve_to`. This makes
      `Params` match its actual role (immutable for the run) and removes an
      `RwLock`-guarded read from a `ResMut` resource.
- [ ] Verify the baseline.

## Phase 5 — Deferred: cross-cycle climate state

`atemp`/`atemp_new`, `stemp`, `atmo_heat_cap`, `sea_heat_cap`, `albedo`,
`vapor`/`vapor_new`, `humidity`, `insolation`, `solar_constant_before` are
**derived planet state**, not scratch. They belong on `Planet` conceptually.

Do not start this phase as part of the current work. It changes the MessagePack
save format and needs an explicit migration decision (e.g. `#[serde(default)]`
plus a recompute-on-load path), and it interacts with the headless warm-up.

- [ ] Write a short design note before implementing: which fields persist, how
      old saves load, and whether load recomputes or deserializes them.

## Explicitly out of scope

- Tiles, settlements, or civilizations as ECS entities. Spatial indexing,
  neighbor math, shared scratch buffers, and the save boundary all argue against
  it, and nothing above depends on it.
- Per-stage seeded RNG streams. `Sim::rng` is the largest single coupling (about
  50 call sites) but re-seeding changes the numeric trajectory and breaks
  continuation from saves.
- Removing `.chain()` in `schedule()`. Ordering is load-bearing; a bus or
  ordering primitive would only hide the dependency.
- Any change to `Params` asset loading or default values.

## Exit criteria

- No stage holds `ResMut` over a resource it only reads.
- Each of the six Phase 1 caches has exactly one producer, enforced by the
  producer taking `ResMut` and all consumers taking `Res`.
- `update_civ_domain` no longer mixes a rebuilt cache with a running total.
- The Phase 0 baseline is unchanged at every phase boundary.
- `cargo test --bin gaia-maker`, `cargo fmt --all -- --check`, and
  `cargo clippy -- -D warnings` pass.
