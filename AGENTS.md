# gaia-maker

Gaia Maker is a Rust planet and terraforming simulation game. It simulates climate,
water, biomes, animals, buildings, and civilizations. Native and WebAssembly
platform implementations share the game and simulation code.

## Working Style Notes

- **Stop and ask at an unnamed replacement.** If an instruction removes, renames, or moves a symbol, resource, module, or condition and a caller or behavior that depended on it needs a replacement the instruction does not name, ask before editing. Ask one question naming the removed item, the affected call site or behavior, and the default you would pick; make no edits while it is unanswered.
- **Deletion, move, and copy-paste instructions cover only the named change.** They do not authorize a new type, resource, helper, central list, or aggregate-plugin block. Do not relocate a deleted central mechanism into another owner to make the tree compile.
- **A rule covers the mechanism class.** Deleting a global readiness resource also rules out a hardcoded `contains_resource` gate, a resource-presence list, or any other shared readiness check. If a proposed replacement has the same shape as the removed mechanism, ask instead of writing it.
- **"Clean up" never deletes items with explicit `todo!()`s.** No cleanup, deletion, or simplification instruction authorizes removing code that contains an explicit `todo!()`. Leave it in place and name it in the report instead.

- Before adding any tests, you MUST describe the behavior that it intends to pin so that the project does not accumulate tests that pin implementations rather than behaviors.

- Tests MUST be implemented via cfg-gated additions to the relevant plugin. A "test plugin" means one centralized plugin for testing, and tests of individual plugins should generally be one function that loads the plugin once and then does the necessary worlds/updates — NOT functions that exercise basic data handling.

- A function must be either a Bevy system or a plain function; do not mix system parameters with regular function parameters. System parameters (`Res`, `ResMut`, `Query`, `Commands`, `On`, `Single`, `Local`, `SystemParam` structs, and similar ECS access types) belong only to systems, and systems should take only system parameters. Plain functions take only ordinary values and references. Decide which kind a function is and follow that pattern consistently: if shared logic is needed, extract values in the system and pass ordinary values to the plain function instead of passing ECS parameters through.

- Never turn an ECS resource into a plain reference, whether at the top of a system or at a call site: no `let x = &*x;` or `let x = &mut *x;` for `Res`/`ResMut` (or `&mut **x`, `Res::into_inner`, or similar). This is an enormous anti-pattern. Keep `Res`/`ResMut` as the access point. `&mut *x` on a `ResMut` calls `DerefMut`, which marks the resource changed before any work happens, and hiding the wrapper behind `&T`/`&mut T` erases the resource from helper signatures, so the system's resource access is no longer visible from the functions it calls. Pass only the specific values or narrow slices a helper needs, and split the work into separate systems when a loop needs many mutable resources.

- Do not write a system that only forwards its system parameters to a series of plain functions or methods. Split the actions into separate systems and register them as a tuple so Bevy can schedule them. Do not add `.chain()` just because systems look related or touch the same state: source inspection is not confirmation of a scheduling dependency. Run a test that demonstrates order-dependent behavior, cite it, and obtain permission before adding `.chain()`.

- Do not query for entity IDs. Entities are bookkeeping, which means that if you are tracking them you are doing unnecessary bookkeeping.
- 
How you loop over a query affects both CPU cache performance and multi-threading:
• Prefer .iter() / .iter_mut() over .get() in loops: Calling query.get(entity) inside a loop forces Bevy to perform an EntityLocation indirection lookup and archetype bounds check on every single iteration. Whenever possible, filter at the query level (With<T>, Without<T>, Changed<T>) and iterate linearly over contiguous BlobVec slices.
• Use .par_iter() / .par_iter_mut() for heavy per-entity math: Bevy’s Query::par_iter splits matched tables into chunks across its compute task pool. Only reach for it when each entity does meaningful work (e.g., complex physics, pathfinding, or procedural generation); for simple additions or flag checks, thread-synchronization overhead outweighs the speedup.
• Use .iter_many() / .iter_many_mut() when you already have an Entity list: If you have a Vec<Entity> or HashSet<Entity> (such as targets in an explosion radius), query.iter_many(&entities) avoids redundant query validation compared to calling .get() repeatedly.
• Use .single() / .single_mut() for unique entities: When querying a singleton entity like a primary camera or player (Query<&Transform, With<Player>>), .single() expresses intent clearly and avoids loop boilerplate.

- Prefer the plain declarative over speech-polarized constructions that edited prose rarely uses, such as 'what X does is Y' and 'Y is what X does' (wh- and inverted pseudoclefts); they are at home in speech and rare in written replies.

## Review Workflow

- Feature branch notes in `AGENTS.md` may contain local detail; do not update them when the diff shows their deviations will be deleted after merge.
- Create feature branches with the Zed task `git: create agent branch` (`.zed/tasks.json`), not raw git commands. It configures the `merge.ours` driver, adds `AGENTS.md`, `CLAUDE.md`, `.agents/**` and `.claude/**` to `.gitattributes` as `merge=ours`, and creates `agent/<author-slug>/<topic>` from `origin/refactor`, where `<author-slug>` comes from the git author identity (`git var GIT_AUTHOR_IDENT`, e.g. `zed-agent` in the agent terminal). Merges keep the current branch's copy of those agent files, so they stay local to each branch while remaining tracked.
- Treat `refactor` as the integration branch. Keep the local `refactor` branch tracking `origin/refactor`; do not commit directly to it. To align a stale local base, run `git fetch origin` and `git branch -f refactor origin/refactor` only when the work is already preserved on a topic branch.
- Group related changes into one topic branch created from `origin/refactor` and one PR. Do not open a new PR for every small change or follow-up fix: add follow-up commits to the current topic branch/PR. Create a new branch and PR only for a separate logical change. Do not create a separate review copy branch or duplicate commits.
- Review through the GitHub PR diff (`Files changed` or commit-by-commit under `Commits`). Leave inline comments or a Comment review there. Do not generate temporary diff files or check out another branch for review.
- For local inspection, compare branches by name after aligning `refactor`, for example `git diff refactor...<topic-branch>`. Use Zed for viewing and editing files while the PR page carries the review discussion.
- This is a solo repository, so GitHub will not allow approving your own PR when the agent commits with your credentials. A Comment review followed by merge is the approval step; do not enable required PR approvals on `refactor`.
- After approval, merge with `gh pr merge <number> --merge --delete-branch`, switch to `refactor`, run `git pull --ff-only`, and delete the local topic branch.

## Feature Branches

New branches follow `agent/<author-slug>/<topic>` and are created by the `git: create agent branch` Zed task.

- `agent/localization-migration` — Migrate `text_assets` localization to Fluent with `bevy_fluent`. Note: FTL resources live under `assets/locales/<lang>` with `main.ftl.yml` manifests; `Lang` remains the config/menu enum, `Translations` holds one `BundleAsset` per `Lang`, and `t!` formats through the selected global bundle.
- `agent/assets-distribution` — Asset distribution work.
- `agent/random-names-toml` — Load random names from TOML text assets and use resource language state.
- `agent/tile-scenes` — Tile scenes work.

## Current Architecture

Bevy runs the application, asset loading, rendering, input, UI integration, and
simulation scheduling. `Planet`, `Resources`, `Sim`, and `Params` are ECS resources. The
`PlanetSimulation` schedule executes an ordered chain of simulation systems.
Gameplay invokes it from `FixedUpdate` after the speed and modal-window gates.
Planet generation runs the same schedule in a temporary headless `World`.

`Resources` owns power, material, gene points and their per-cycle income independently
of `Planet`. Generation returns `(Planet, Resources)`; new/load installs both in
ECS, and systems request `Res<Resources>` or `ResMut<Resources>` explicitly.
`planet::save` combines them only at the persistence boundary, preserving the
legacy MessagePack field order for existing saves and benchmark fixtures.

Simulation tiles remain an `Array2d<Tile>` inside `Planet`; the render bridge
mirrors the full map into retained `TilePosition` entities as `Tile` components.
Horizontal wrapping adds retained columns as needed; Bevy handles offscreen
visibility, and camera movement does not rebuild existing tile hierarchies.
Civilizations and events remain planet-owned collections. Planet tiles are not
individual simulation entities. Further entity/component migration must account
for spatial indexing, neighbor calculations, shared scratch buffers, and save
compatibility.

The project is actively migrating away from monolithic state toward more
decoupled and compositional systems. Avoid adding new responsibilities to
`Planet`; prefer narrow resources, explicit system inputs, and derived or
view-scoped data kept out of serialized state. When touching a partially
migrated area, leave it more decoupled or isolate the change rather than
reinforcing the old shape.

`src/lib.rs` holds the CLI, application plugins and game state and exposes
`planet` as the public API; `src/main.rs` is a thin binary that calls
`gaia_maker::run()`. The split exists so `benches/` can link the simulation:
Cargo benchmark targets can use a package's library, not its binary.

`Sim` holds long-lived simulation state (climate working set, RNG seed and
streams, and accumulators). `CycleCache` holds values rebuilt at the start of each cycle:
`domain`, `settlement_cr`, `working_buildings`, `energy_eff` and the two sparse
energy fields. Each `CycleCache` field has exactly one producer; read-only
stages take `Res<CycleCache>`. The `PlanetRefresh` schedule reads both because
the action-time path also rebuilds `domain` and `working_buildings`.

## Quick Start

Run commands from the repository root:

- Fetch dependencies: `cargo fetch` (includes Git dependencies).
- Run the game: `cargo run`.
- Show command-line options: `cargo run -- --help`.
- Run tests: `cargo test --lib` (the game logic is a library; `src/main.rs` is a thin entry point).
- Run benchmarks: `cargo bench --bench sim_cycles`.
- Regenerate benchmark fixtures: `cargo run --example generate_bench_fixtures`
  (only when planet generation or the start-planet assets change).
- Check compilation: `cargo check`.
- Build a release executable: `cargo build --release`.
- Format: `cargo fmt --all`.
- Lint: `cargo clippy -- -D warnings`.

Use `--offline` on Cargo commands when all dependencies are cached. Cargo can use a shared target directory
outside this checkout; sandbox permissions may be needed for build commands.

## Project Structure

```text
src/
├── lib.rs            # CLI, application plugins, game state and speed
├── main.rs           # Binary entry point
├── planet.rs         # Planet resource and action-time updates
├── planet/           # Physics, ecology, civilizations and simulation schedule
├── manage_planet.rs  # Cycle gating, new/load/save/delete, reports and autosave
├── assets.rs         # Simulation parameters and texture asset assembly
├── draw.rs           # Planet rendering and redraw requests
├── screen.rs         # Camera, cursor, tile lookup and UI hit testing
├── action.rs         # Player action systems
├── ui.rs / ui/       # egui windows, controls, reports and dialogs
├── platform.rs       # Platform abstraction
├── platform/         # Native, WebAssembly and launcher integration
└── saveload.rs       # Save format and save metadata
assets/               # RON parameters, Fluent locale assets, images and audio
benches/              # Criterion benchmark, shared loaders and committed planet fixtures
crates/tile-geom/     # Vendored grid geometry (MIT); see its README for local changes
examples/             # Benchmark fixture generator
.cargo/config.toml    # Default asset root for Cargo launches
```

## Tech Stack

- **Language**: Rust, edition 2024.
- **Framework**: Bevy 0.20; bevy_egui 0.43; bevy_kira_audio 0.27.
- **Package Manager / Build Tool**: Cargo with a committed `Cargo.lock`.
- **Data**: Serde, RON, TOML, MessagePack; the vendored `crates/tile-geom` supplies grid geometry.
- **Tests**: Rust unit tests inside source modules; headless Bevy apps/worlds.
- **Benchmarks**: Criterion (`cargo bench`); fixtures are committed MessagePack planets.
- **Lint / Format**: Clippy and rustfmt with root configuration files.

## Conventions

- **Code Style**: Follow rustfmt and existing module conventions. Keep changes focused.
- **Naming**: Rust snake_case functions/modules and PascalCase types. Preserve existing
  serialized names, including legacy wire and save names kept for compatibility.
- **Imports**: Explicit imports or the existing Bevy/domain preludes; avoid extra wrappers
  around APIs already provided by Bevy.
- **Error Handling**: `anyhow` for fallible platform/persistence work, logging and game
  messages for recoverable errors; existing invariant checks use `expect`/`unwrap`.
- **Save Format**: Preserving existing saves is not a priority. The save format is
  pre-alpha and may change without migration; do not make refactor decisions around
  backward compatibility with old saves.
- **Testing**: Exercise generated worlds, resource availability, stage effects and game
  lifecycle behavior. Keep headless tests free of user save-directory writes.
- **Git / Commits**: Preserve existing user edits. No repository commit-message policy
  is specified. Do not commit or stage unrelated changes.

## Key Files

| File | Purpose |
|------|---------|
| `src/planet/simulation.rs` | Shared Bevy schedule and ordered cycle stages |
| `src/planet/resources.rs` | Independent economy resource and spending |
| `src/planet/save.rs` | Legacy MessagePack boundary for Planet and Resources |
| `src/planet/sim.rs` | Simulation state, `CycleCache`, RNG seed and spatial conversion |
| `src/planet/par.rs` | Row-chunked `Array2d` iteration on Bevy's `ComputeTaskPool` |
| `src/planet/new.rs` | Map generation, initial conditions and headless warm-up |
| `src/planet/defs.rs` | Simulation types and parameter schema |
| `src/manage_planet.rs` | Simulation timing and save/load lifecycle |
| `benches/sim_cycles.rs` | Criterion cycle benchmark, one case per pre-built planet |
| `benches/common/mod.rs` | Asset/fixture loading shared by the benchmark and generator |
| `benches/fixtures/*.msgpack` | Committed deterministic `Planet` fixtures |
| `examples/generate_bench_fixtures.rs` | Regenerates fixtures from `assets/start_planets` |
| `assets/planet.params.ron` | Default physics, events and start parameters |
| `assets/biomes/list.biomes.ron` | Biome attributes required by simulation |
| `assets/structures/list.structures.ron` | Structure and building attributes |

## Common Tasks

### Adding a Feature

1. Inspect the owning domain module and its callers.
2. For cycle logic, add or change a Bevy system and register it in
   `simulation::schedule()`. Preserve explicit ordering of dependent stages.
3. Keep action-time `Planet::update` separate from advancing a full cycle.
4. Update parameter assets or serialization deliberately and run relevant checks.

### Running Tests

```bash
cargo test --lib
cargo test --lib warmup_and_headless_cycles
cargo test --lib gameplay_gates_cycles
```

### Running Benchmarks

The crate is a library plus a thin binary so `benches/` can link the shared
simulation code. `benches/sim_cycles.rs` uses Criterion with `harness = false`.

```bash
cargo bench --bench sim_cycles
```

Each pre-built start planet in `assets/start_planets/` is a separate case
(`planet/<id>`). Planets are loaded from committed MessagePack fixtures in
`benches/fixtures/`, not generated at run time, so every run starts from a
byte-identical state. `Sim::rng` is seeded with a fixed `SIM_SEED`.

To compare a change:

```bash
cargo bench --bench sim_cycles -- --save-baseline before   # baseline revision
cargo bench --bench sim_cycles -- --baseline before        # changed revision
```

Regenerate the fixtures only when planet generation or the start-planet assets
change:

```bash
cargo run --example generate_bench_fixtures
```

Commit the regenerated files. The benchmark and the generator share
`benches/common/mod.rs`. The benchmark reads `assets/animals` and
`benches/fixtures` relative to the package root, so run Cargo from there.

`Sim::seed` seeds deterministic per-tile RNG streams (see
`misc::get_tile_rng`), so `process_biome_transition` is reproducible across runs
and independent of execution order. The benchmark overrides both `Sim::rng` and
`Sim::seed` with `SIM_SEED`.

### Debugging

```bash
cargo check --message-format short
cargo run -- --log-file /tmp/gaia-maker.log
```

The CLI also supports `--num-threads` and `--launcher-port`. The thread option
configures Bevy task pools. Tile loops use row-chunked tasks on
`ComputeTaskPool`; the cycle stages themselves still share mutable resources and
execute sequentially.

## Environment Variables

| Variable | Required | Description |
|----------|----------|-------------|
| `BEVY_ASSET_ROOT` | For direct IDE/debugger launches outside the asset root | Absolute repository path; `.cargo/config.toml` supplies a default for Cargo launches |

## Known Deficiencies

- Gameplay advances the cycle by calling `world.run_schedule(PlanetSimulation)`
  from the exclusive `run_simulation` system in `src/manage_planet.rs`. This
  forces exclusive world access, prevents gating the cycle declaratively in
  `FixedUpdate`, and leaves the speed gate, cycle, and post-cycle work in a
  hand-piped chain.
- `PlanetRefresh::run` is a second exclusive `run_schedule`, invoked from
  `PlanetStage::BeginCycle` in `src/planet/simulation.rs`.
- `ManagePlanetSystemSet` is not applied to any system, so the ordering
  references in `src/audio.rs` and `src/screen.rs` are no-ops.
- `manage_planet::tests::gameplay_gates_cycles_and_emits_autosave_after_simulation`
  currently fails: the test registers only `SimulationPlugin`, so the
  `pause_on_switch` observer is absent when `SwitchPlanet` is triggered.
- Player map interactions are disabled: `ActionPlugin::build` registers nothing,
  so `CursorAction` events emitted by `screen::mouse_event` have no observer.
  `action::cursor_action` and its `fun_name*` helpers are dead code, and the
  build menu in `ui/toolbar.rs` is commented out.
- `Resources::consume` panics on `Cost::Power` (`todo!()`), and `ui/help.rs`
  has the same gap when rendering Power costs. `enough_to_consume` already
  treats Power as valid, so a Power-costed action would panic.
- `ManagePlanetError` is never constructed, so `dialogs::error_popup` and
  `MainMenuState::error` are unreachable; save/load failures only reach the log.
- `planet::misc::apply_control_value` carries an `XXX: Dubious, assess` marker;
  its sign and threshold behavior is unverified.
- `Tiles::to_map` in `src/planet/tiles.rs` exists only to lend canonical tile
  components as `PlanetMap<&Tile>` for the legacy MessagePack save layout. Save
  and load are currently commented out and `src/planet/manage_planet.rs` is not
  compiled, so it has no live callers. Remove it when the legacy map save format
  is retired instead of maintaining it.

## Gotchas & Tips

- `use super::*;` in a child module re-imports the parent module's private `use`
  bindings. A crate-root alias such as `use tile_geom as geom;` is therefore
  available to any descendant module that writes `use super::*;` along the
  module chain.
- `Params` requires biome, structure and animal assets in addition to
  `planet.params.ron` for full gameplay. Asset loading assembles these maps.
- `PlanetSimulation` runs one cycle, independent of game speed. Gameplay owns
  speed selection, modal pausing, monitoring, autosave and redraw throttling.
- Warm-up must use the shared schedule and reset cycles/history before play.
- Preserve the MessagePack planet boundary when changing ECS storage.
- Bevy cursor/window coordinates are logical top-left pixels. Use camera conversion
  APIs and apply egui zoom once when checking UI rectangles.
- Default features are empty. `asset_tar` enables archive loading; `deb` enables
  archive loading with the Debian installed asset path.
- The title screen uses text and a solid background. Distribution-only non-free
  assets are separate from this checkout; observe the README licensing terms.
- There is no remote CI workflow. Run `cargo check`, `cargo test`,
  `cargo fmt --all -- --check`, and `cargo clippy -- -D warnings` locally before
  merging. The previous Linux workflow was removed because development is
  macOS-only and its inherited `apt-get upgrade` step failed on runners.
- Benchmark fixtures use `planet::save`'s legacy planet record, including `Resources`.
  Preserve that wire layout when splitting runtime resources. Regenerate
  `benches/fixtures` when planet generation or start-planet assets change.
- `crates/tile-geom` is vendored. Keep the serde layout of `Array2d` and `Coords`
  unchanged, or existing saves and benchmark fixtures will stop deserializing.
- `assets/start_planets/*` are parameter presets, not height maps. Terrain is
  still Perlin-generated unless a fixture supplies `height_map`.
- Simulation performance work should use the fixtures for a before/after
  comparison rather than timing a single run.
