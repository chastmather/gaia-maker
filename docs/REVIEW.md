# Review notes: `refactor` branch

_Updated 2026-12-31. The `Stubbed items to restore` list is current for
`refactor` after merging `agent/assets-distribution`. Comparison baseline:
`origin/main` at `246ba31`. The sections above that list are the earlier
`refactor` review snapshot at `cd9e05d`._

## Table of contents

- [Review notes: `refactor` branch](#review-notes-refactor-branch)
  - [Current working tree](#current-working-tree)
  - [Comparison with origin/main](#comparison-with-originmain)
  - [Current draw implementation](#current-draw-implementation)
  - [Current simulation state](#current-simulation-state)
  - [Current inconsistencies](#current-inconsistencies)
  - [Tile visual relationship](#tile-visual-relationship)
  - [Validation](#validation)
  - [How to review](#how-to-review)
  - [Stubbed items to restore](#stubbed-items-to-restore)
    - [Simulation wiring (`SIM`, `WORLD`, `CLIMATE`)](#simulation-wiring-sim-world-climate)
    - [Civilization (`CIV`)](#civilization-civ)
    - [Events (`EVT`)](#events-evt)
    - [Buildings and ecology (`BUI`, `ECO`)](#buildings-and-ecology-bui-eco)
    - [Drawing and rendering (`DRW`)](#drawing-and-rendering-drw)
    - [UI (`UI`)](#ui-ui)
    - [Application, persistence, platform (`APP`, `SLV`, `PLT`)](#application-persistence-platform-app-slv-plt)
    - [Layout differences from origin/main (verify parity)](#layout-differences-from-originmain-verify-parity)

## Current working tree

Modified (unstaged):

- `.github/workflows/ci.yml` — adds a `check-silent` CI job running `cargo check`
  with `RUSTFLAGS: -Awarnings`.
- `Cargo.lock` — `proc-macro2` updated from `1.0.108` to `1.0.112`.
- `src/civilization/war.rs` — `get_enemies` is const-generic over
  `SmallVec<AnimalId, N>` and `choose_target` calls `get_enemies::<5>`.
- `src/events/tile/plague.rs` — `Plague`'s relationship target names
  `PlaguedBy`; `Plague` and `PlaguedBy` are `pub(in crate::events)`;
  `PlaguedBy(Entity)` has a `plague()` accessor.
- `src/events/tile.rs` — `Plague` is re-exported through
  `#[allow(unused)] pub(in crate::events) use plague::Plague;` while `TilePlague`
  remains `pub`.

Deleted at repository root (unstaged):

- `DRAW_PLAN.md`, `MODULE_TREE_PLAN.md`, `REVIEW.md`, `TILE_VISUAL_TODO.md`,
  `TODO.md`

Untracked:

- `docs/` containing `docs/REVIEW.md`
- `.zed/tasks.json`
- `.tmp_expr.rs`

## Comparison with origin/main

- `origin/main` has `src/planet.rs` and `src/planet/`. The working tree has
  top-level domain modules and no `planet` module or `crate::planet` references.
- Current module layout:

```text
src/
  world.rs                  # Planet, Tile, Basics, PlanetMap, AttrMap, Attributes,
                            # Building, BuildingControlValue, SpaceBuildingState,
                            # Animals, Rng, KELVIN_CELSIUS, CONTROL_DEFAULT
  climate.rs                # climate/{atmosphere,heat_transfer,water}.rs
  terrain.rs                # terrain/{biome,initial_conditions,map_generator,par,tiles}.rs
  buildings.rs              # buildings/{requirement,structure}.rs
  ecology.rs                # ecology/{animal,plague}.rs
  civilization.rs           # civilization/{civ,civ_energy,decadence,exodus,war}.rs
  events.rs                 # EventParams, TileEventState, TileEquivalent, burn_biomass,
                            # Empty, observe_removed, advance, assets;
                            # events/geological.rs; events/tile.rs declares
                            # events/tile/*.rs (aerosol_injection, black_dust, decadence,
                            # exodus, fire, nuclear_explosion, plague, solar_ray, troop,
                            # vehicle, war)
  sim.rs                    # sim/{new,params,resources,sim,simulation}.rs
  reporting.rs              # reporting/{achievement,monitoring,report,stat}.rs
  support.rs                # support/{curves,misc,serde_with_types}.rs
  assets.rs                 # AssetsPlugin, PlanetAssetsPlugin, PlanetFolders,
                            # load_planet_assets, ron_asset, ron_resource
```

- `src/lib.rs` declares `pub mod` for `buildings`, `civilization`, `climate`,
  `ecology`, `events`, `reporting`, `sim`, `terrain`, and `world`; private `mod`
  for `assets` and `support`. There is no `pub mod planet`.
- No `mod.rs` files exist under `src/`.
- `Offgassing` is `pub(crate)` in `src/climate/atmosphere.rs` and imported by
  `src/world.rs`; no `pub(in crate::planet)` remains.
- `origin/main` has `src/planet.rs`, `src/planet/`, `src/conf.rs`,
  `src/overlay.rs`, `src/ui/mod.rs`, `src/ui/debug_tools.rs`,
  `src/ui/hover_tile_tooltip.rs`, `src/image_assets.rs`, and
  `assets/planet.params.ron`. None of these paths exist in the working tree.
- `cargo fmt --all -- --check` passes.

## Current draw implementation

- **No presentation pipeline is registered.** `DrawPlugin::build` in
  `src/draw.rs` adds `OverlayPlugin`, initializes `DisplayOpts`, `ZoomLevel`, and
  `Overlay`, and leaves all six `redraw_*` observer registrations commented out;
  none of those redraw functions exists. No draw systems are registered.
  `VisualLayer`, `Visual<L>`, `Redraw`, and `request_redraws` exist but have no
  callers.
- **No view root or bounds-driven spawning.** `TilePosition` is a private
  `SceneComponent` in `src/draw.rs` holding `pos: Coords` and
  `render_ghosts: EntityHashSet`, with required `Transform`, `Visibility`, and
  `Children`. Its `scene()` builds a transparent `TILE_SIZE` sprite with
  `Anchor::BOTTOM_LEFT` and `Pickable::default()`; its
  `Children [ {TerrainLayer::batch()} ]` entry is commented out. No system
  creates a view root, publishes bounds, or spawns `TilePosition`.
  `screen::visible_tile_bounds` computes inclusive bounds and is used only by
  `ui::map::map_window`.
- **Terrain scaffolding is inert.** `src/draw/terrain.rs` defines `Corner`,
  `TerrainLayer(Biome)`, `TerrainPiece(Corner)`, `TerrainLayer::batch()`, and
  `TerrainNeighborhood` with `contains(offset, biome, &AttrMap<Biome>)`.
  `TerrainNeighborhood` is never constructed or queried, no code activates a
  layer or creates corner sprites outside `batch()`, and no system writes corner
  transforms or atlas frames.
- **Ordinary visual construction is unwired.** `structure_scene`, `icon_scene`,
  and `animal_scene` in `src/draw.rs` have no callers. `structure_scene` uses
  `StructureVisuals::frame`/`placement`; `icon_scene` hardcodes atlas index `2`
  and has no settlement/city-icon selection; `animal_scene` uses the supplied
  frame and ocean alpha and places at `Z_ANIMAL`; `animal_visible` is
  `todo!("structure is now a Settlement component")`. `Z_TILE_EVENT` and
  `Z_OVERLAY` are declared but unused; there is no event or overlay visual
  scene. `SpriteVisual`, `OverlaySpec`, `VisualAssets`, `AnimatedTexture`, and
  `AnimationCounter` are absent.
- **Overlay assets exist, overlay rendering does not.** `Overlay` is a `States`
  value (`On(MapLayer)`/`Off`); `draw::MapLayer` has six overlay layers.
  `src/draw/overlay.rs` registers `SpriteMaterialPlugin::<DesaturationMaterial>`
  for `assets/shaders/desaturation.wesl` and runs `prepare_color_materials` in
  `Startup`. `sync_desaturation` is commented out. `ColorMaterials::get_handle`
  and `get_rgb` take `(&Tile, MapLayer, carbon_threshold)`; `height_color` has
  its `sea_level` parameter commented out. No overlay owner/mesh system exists.
- **Picking/cursor is partially wired.** `TilePickingPlugin` only adds
  `tile_observers`, an `On<Add<TilePosition>>` observer attaching a per-entity
  `PointerOver` observer that copies the tile transform to `TileCursor`.
  `TileCursor` is a `SceneComponent` with
  `DespawnOnExit::<GameState>(GameState::InGame)`. `Cursor`/`CursorLook`/
  `CursorTint`, `CursorTooltip`, and `cost_tooltip` exist, but no caller spawns
  `TileCursor`, `CursorTooltip::scene()` is empty, `cost_tooltip` is not
  registered, its tooltip `show` call is commented out, and
  `screen::mouse_event` is commented out.
- **Schedule seams are partly present.** `GameSystemSet::Draw` exists in
  `src/lib.rs`; `screen::on_resize` runs in `Update` under `GameState::InGame`,
  `.after(ManagePlanetSystemSet)` and `.before(GameSystemSet::Draw)`.
  `ManagePlanetSystemSet` is declared in `src/manage_planet.rs` but no system is
  added to it. `TilePickingSystems` is declared in `src/draw/picking.rs`, and
  `action::TileStroke::dispatch` is ordered `.after(TilePickingSystems)`, but no
  system is added to that set. `SimulationPlugin` has no draw imports or draw
  stage.
- **Canonical tile entities and UI integration.** `terrain::tiles::tile_scenes`
  returns a BSN scene list whose entities carry `TileCoords`, `TileNeighbors`,
  `Tile`, and `ClimateState`. `TileCoords` exposes coords and lat/long; `TileNeighbors` holds
  eight neighbor entities in `Direction::EIGHT_DIRS` order, populated with
  `CyclicMode::X.convert_coords`. `Tile` has no `PartialEq` and no embedded
  structure; `Settlement` (`src/civilization/civ.rs`), `Structure`
  (`src/buildings/structure.rs`), and `Animals` (`src/world.rs`) are separate
  components. `ui::map::update_map_image` queries
  `(&TileCoords, &Tile, &TileDomain, Option<&Settlement>, Option<&Structure>)`.
  `UiPlugin` registers only `toolbar::toolbar` and the map systems in
  `EguiPrimaryContextPass`; the rest of the window tuple is commented out
  (`reports_window` and `error_popup` are observers). `ScreenConfig::screen_refresh_rate`
  remains serialized and rendered by the unregistered `preferences_window`, with
  no draw consumer.
- **Draw tests are absent.** There is no `src/draw/tests.rs`. Existing relevant
  coverage is
  `src/ui/map.rs::tests::map_shows_current_components_at_their_geographic_positions`
  (which registers `DrawPlugin` and `tile_scenes`) and the `src/terrain/tiles.rs`
  tests. `manage_planet` tests, including
  `gameplay_gates_cycles_and_emits_autosave_after_simulation`, are commented out.

## Current simulation state

- `Sim` in `src/sim/sim.rs` has 7 fields: `seed`, `rng`, `before_start`, `size`,
  `tile_area`, `n_tiles`, `planet_area_factor`. Most readers take `Res<Sim>`; 3
  systems take `ResMut<Sim>` for `rng` (`choose_destination`,
  `insert_random_eruption`, `advance_troops`).
- `src/sim/simulation.rs::schedule()` registers 17 active systems;
  `climate::heat_transfer::HeatTransfer` adds 8 systems to
  `PlanetStage::HeatTransfer`; `PlanetRefresh` has 2 systems invoked by
  `PlanetRefresh::run`. Among the 25 systems added to `PlanetSimulation`, 3 take
  `ResMut<Sim>`, 4 take `ResMut<Planet>` (`begin_cycle`, `sim_atmosphere`,
  `sim_update_sea_level`, `sim_snow_calc`), 1 takes `ResMut<CycleCache>`
  (`update_civ_energy`), 3 take `ResMut<CivHistory>` (`update_civ_energy`,
  `arrive_vehicles`, `settle_vehicles`), and 3 take `ResMut<PlanetStats>`
  (`sim_advance_rainfall_calc`, `record_stats`, `store_temperatures`).
- `CycleCache` in `src/sim/sim.rs` holds only `energy_wind_solar`, is
  `Default`-initialized in `src/lib.rs` and `src/sim/new.rs`, and is not
  allocated from map size. `domain`, `congestion`, and per-tile energy are
  components (`TileDomain`, `SettlementCongestion`, `TileEnergy`) required by
  `Tile` in `src/world.rs`. `settlement_cr` and `working_buildings` are absent;
  `buildings::update`/`buildings::advance` are not present.
  `civ_energy::process_settlement_energy` is `todo!()` and has no caller, so
  `TileEnergy.efficiency` has no active producer.
- `CivHistory` (`src/civilization/civ.rs`) is a `Resource` initialized by
  `SimulationPlugin`, mapping `AnimalId` to `CivHistoryValues` (`total_pop`,
  `total_pop_prev`, `total_settlement`, `total_energy_consumption`,
  `fossil_fuel_src_tiles`, `fossil_fuel_supply`, `gift_supply`, `n_moving`).
  `civ_energy::update_civ_energy` resets it and adds settlement values;
  `events::tile::vehicle::{arrive_vehicles, settle_vehicles}` add moving values.
  `update_civilizations` is commented out in `src/civilization/civ.rs` and
  `CivsPlugin::build` is `todo!()` and unregistered.
- `WarState` (`src/civilization/war.rs`) has `counter` and
  `target_settlements` and is not initialized by any plugin.
  `civilization::war::advance_troops` is registered and is `todo!()` when a
  troop or war exists; `cause_war_random`, `sim_war`, `spawn_troops`, and
  `update_target_settlements` are not in the active schedule.
- `AnimalEvolutionTable` lives on `ecology::animal::AnimalState`
  (`src/ecology/animal.rs`), constructed from `AnimalAttrMap` by
  `AnimalState::new`; `AnimalState` is never inserted and `sim_animal` is
  `todo!()`. `AnimalEvolution` is a registered control scalar used by
  `src/ui/control.rs`. There is no monolithic `Params` resource; tuning is split
  into per-module `*Params` resources and `AttrMap`s. No `PlanetGeometry` or
  `CoordsConverter` type exists.
- Climate state locations: `Tile` (`src/world.rs`) serializes `temp`, `sea_temp`,
  `vapor`, `rainfall`, `aerosol`, `ice`, `biomass`, `fertility`, `buried_carbon`.
  `ClimateState` (`src/climate/heat_transfer.rs`, required by `Tile`) holds
  `insolation`, `air_temp`, `atmo_heat_cap`, `water_temp`, `water_heat_cap`;
  `AtmosphereHeat` is a per-step accumulator. `WaterState`
  (`src/climate/water.rs`, required by `Tile`) holds `vapor_new` and `humidity`.
  `Albedo` and `CloudCover` are components in `src/climate/heat_transfer.rs`;
  `Atmosphere` and `Water` live on `Planet`; `SolarPower` is a `Resource`
  holding the solar multiplier; `sea_heat_cap` is
  `HeatTransferParams.sea_heat_cap`.
- `ClimateState`, `WaterState`, `Albedo`, `CloudCover`, `AtmosphereHeat`,
  `TileDomain`, `SettlementCongestion`, and `TileEnergy` have no serde derives.
  `Planet`, `Atmosphere`, `Water`, and `Tile` derive serialization, but
  `src/saveload.rs` and the `manage_planet` save/load path are commented out.
  Warm-up runs the shared `PlanetSimulation` schedule in a temporary world
  (`Planet::new` in `src/sim/new.rs`).
- Active stage systems: `civ_energy::update_civ_domain` rebuilds `TileDomain`
  and `Resources::update_gene_income` runs in `PlanetRefresh`; `PlanetRefresh`
  also runs from `PlanetStage::BeginCycle` and from UI code
  (`src/ui/control.rs`, `src/ui/space_buildings.rs`). `update_civ_energy` does
  not rebuild `TileDomain`. Between `BeginCycle` and `CivEnergy`, the only other
  active system is `sim_atmosphere` in `PlanetStage::Atmosphere`. Stage order is
  expressed only by `PlanetStage` sets; no active `.chain()` enforces it.
  `Sim::rng` makes reproducibility dependent on call order; per-tile RNG streams
  use `Sim::seed` via `support::misc::get_tile_rng` (`src/support/misc.rs`),
  whose only caller is commented code in `src/terrain/biome.rs`.

## Current inconsistencies

- `DisplayOpts` in `src/draw.rs` derives both `Resource` and `SubStates` under
  `GameState::InGame`, carries `TODO: SLOP: IS IT A RESOURCE OR A SUBSTATE. PICK
  ONE.`, is initialized with `init_resource` in `DrawPlugin`, and is mutated by
  `src/ui/toolbar.rs`. `ZoomLevel` is initialized with `init_resource` in both
  `DrawPlugin` and `ScreenPlugin`.
- `draw::MapLayer` has six overlay variants. `src/ui/map.rs` defines a separate
  ten-variant `ui::map::MapLayer` resource (adding Biome/Cities/Civilizations/
  Structures) and aliases `draw::MapLayer` as `OverlayLayer` for color lookup.
  No conversion exists between the two.
- `src/ui/indicators.rs` imports `draw::Overlay` and `draw::MapLayer`, defines
  `OverlaySelection`, and has `Res<State<Overlay>>` / `NextState<Overlay>` in
  `indicators`; the indicator systems are not registered in `src/ui.rs` and
  their bodies are stubbed (`todo!()`).
- `screen_refresh_rate` is serialized in `src/screen.rs` (`ScreenConfig`),
  present in `assets/default.conf.toml`, and editable in
  `src/ui/preferences.rs`; the preferences window is commented out of
  `src/ui.rs` and no render path reads the value.
- `GameSystemSet::Draw` has no systems; `TilePickingSystems` has no systems;
  `ManagePlanetSystemSet` is applied to no system. Ordering edges reference
  these sets in `src/screen.rs`, `src/action.rs`, and `src/manage_planet.rs`.
- `src/draw/convert.rs` module docs begin `REVIEW: new in the uncommitted ECS
  render-bridge migration. Check the depth constants and icon placement against
  the previous draw.rs.`; no ECS render-bridge migration or `src/draw/bridge.rs`
  is present in the working tree.

- `src/events/tile.rs` has `#[allow(unused)] pub(in crate::events) use
  plague::Plague;` and `TilePlague` remains publicly re-exported.
- `src/events/tile/plague.rs` line 39 reports
  `expected usize, found (fn PlaguedBy(Entity) -> PlaguedBy, i32)` in
  `diagnostics`. This is a rust-analyzer false positive for Bevy's generated
  `offset_of!(Self, 0)` on the tuple relationship struct; `cargo expand` and
  rustc accept the expansion.

## Tile visual relationship

Canonical tile entities carry `Tile` (`src/world.rs`) and
`TileCoords`/`TileNeighbors` from `tile_scenes` in `src/terrain/tiles.rs`.
There is no canonical-to-view relationship: `TilePosition` in `src/draw.rs`
stores `pos: Coords` and `render_ghosts: EntityHashSet`, neither has a live
producer or reader, `DrawPlugin` registers no tile spawn/redraw systems, no view
root exists, `TilePosition` does not require `ChildOf`, and `TilePosition` is
only observed by `tile_observers` in `src/draw/picking.rs`. Presentation cleanup
uses `DespawnOnExit::<GameState>(GameState::InGame)` (e.g. `TileCursor` in
`src/draw/picking.rs`).

## Validation

- `diagnostics` reports no errors or warnings in `src/events/tile.rs`.
- `src/events/tile/plague.rs` reports the line 39 rust-analyzer false positive
  described above; rustc accepts the expansion.
- Project-wide diagnostics report warnings for dead code, unused imports, and
  TODO markers from stubbed/commented-out code.
- `cargo fmt --all -- --check` passes. `cargo test --lib` and
  `cargo clippy -- -D warnings` have not been run for this working tree.
- Current test targets: no `src/draw/tests.rs`; `manage_planet` tests are
  commented out in `src/manage_planet.rs`; lib tests exist in
  `src/sim/params.rs`, `src/support/misc.rs`, `src/terrain/par.rs`,
  `src/terrain/tiles.rs`, `src/time.rs`, `src/ui/main_menu.rs`, and
  `src/ui/map.rs`.
- No `benches/` target or fixture exists in the working tree.

## How to review

Treat `refactor` as the integration branch. Keep local `refactor` tracking
`origin/refactor`; do not commit directly to it. Group related changes into one
topic branch created from `origin/refactor`, pushed as the same branch, with one
PR into `refactor`. Add follow-up commits to the current topic branch/PR; create
a new branch and PR only for a separate logical change. Do not create a separate
review copy branch or temporary diff files.

Review through the GitHub PR diff (`Files changed` or commit-by-commit under
`Commits`) and use Zed for viewing and editing files. For local inspection,
compare branches by name after aligning `refactor`:

```sh
git fetch origin
git branch -f refactor origin/refactor
git diff refactor...<topic-branch>
```

This is a solo repository, so GitHub does not allow approving your own PR. Leave
a Comment review and merge; do not enable required PR approvals on `refactor`.

```sh
gh pr merge <number> --merge --delete-branch
git switch refactor
git pull --ff-only
git branch -d <topic-branch>
```

## Stubbed items to restore

Comparison baseline: `origin/main` at `246ba31`. Current tree: `refactor` after merging `agent/assets-distribution`. Paths and line numbers below are from the current tree. Pre-existing gaps such as `Cost::Power => todo!()` are excluded from this list.

### Simulation wiring (`SIM`, `WORLD`, `CLIMATE`)

- **SIM-1** `src/sim.rs`, `src/sim/terrain/biome.rs:172-363`, `src/sim/ecology/animal.rs:333-341`, `src/sim/civilization/civ.rs:300-440`, `src/sim/events.rs:74` — stage systems remain commented out or unregistered. `TerrainPlugin` registers no biome systems; `EcologyPlugin` registers no animal or plague systems; `CivilizationPlugin` registers only `civ_energy::update_civ_energy`, `update_congestion`, `update_civ_domain`, and `war::advance_troops`; `EventsPlugin` registers only geological systems plus the no-op `advance`; no `TileEventState::tick` systems are registered.
- **SIM-2** `src/sim.rs:129-131`, `src/sim/resources.rs:109-120` — `advance_cycle` only increments `planet.cycles`. The reset/rebuild work formerly in `begin_cycle` is absent: `Resources::reset_before_update` does not exist, building power/material updates are not applied, and `SolarPower` has no reset or recalculation. `RefreshPlanet` only runs `civ_energy::update_civ_domain` (`src/sim/civilization.rs:22-24`) and `Resources::update_gene_income` (`src/sim/resources.rs:109-111`).
- **SIM-5** `src/sim/new.rs:249-264` — `finish_planet_generation` resets cycles and history and triggers `InstallPlanet` without calling `record_stats`; warm-up also lacks the `heat_transfer::fill_albedo(0.8)` pass for a `Snowball` initial condition (`fill_albedo` at `src/sim/climate/heat_transfer.rs:523` is private and unused).
- **SIM-6** `src/sim/resources.rs:26-52` — `power`, `used_power`, and `diff_material` are never cleared between cycles; `apply_diff` only adds `diff_material` and `diff_gene_point`.
- **TER-1** `src/sim/terrain/biome.rs:172-363` — `sim_biome` fully commented out (fertility, biomass, gas exchange, burial, transitions).
- **TER-2** `src/sim/terrain/biome.rs:366-442` — `process_biome_transition` commented out (ice, biome requirements, fire/nuclear forced transitions, seeded RNG).
- **TER-3** `src/sim/terrain/biome.rs:474-544` — `calc_tile_max_biomass_density` commented out; `calc_biomass_consumption_dist_by_settlements` only zeroes the array. `BiomeState` is never inserted.
- **TER-4** `src/sim/terrain/initial_conditions.rs:29-39` — `InitialCondition::Snowball` sets temperatures, biome, and ice but no longer clears `tile.vapor`.
- **CLI-1** `src/sim/climate/heat_transfer.rs:14-29,292-302` — `CloudCover` is never updated from atmosphere/clouds, so cloud albedo ignores simulation state.
- **CLI-2** `src/sim/events/tile/black_dust.rs:29-40` — `BlackDust` does not set a black-dust albedo.
- **CLI-3** `src/sim/climate/atmosphere.rs:158,325-331` — `Offgassing` and per-tile `Tile.aerosol` are never flushed into `Atmosphere`.
- **CLI-4** `src/sim/climate/heat_transfer.rs:536-558` — `SolarPower` multiplier has no producer; `multiplier_add_assign` and `set_multiplier` have no callers (`BuildingEffect::AdjustSolarPower` at `src/sim/buildings/structure.rs:147` is unused).

### Civilization (`CIV`)

- **CIV-1** `src/sim/civilization/civ.rs:292-298` — `CivsPlugin::build` is `todo!()`, not registered.
- **CIV-2** `src/sim/civilization/civ.rs:300-440` — `advance_settlements` and `update_civilizations` fully commented out (habitat checks, energy, growth, state, tech, spread, extinction, reports, civ totals).
- **CIV-3** `src/sim/civilization/civ.rs:441-559` — `Settlement::grow` and `update_state` commented out.
- **CIV-4** `src/sim/civilization/civ.rs:561-636` — `spread_settlement` commented out.
- **CIV-5** `src/sim/civilization/civ.rs:637-694` — `tech_exp` commented out.
- **CIV-6** `src/sim/civilization/civ.rs:695-703` — `random_event_turn` and `no_exodus` run conditions commented out.
- **CIV-7** `src/sim/civilization/civ.rs:704-789` — `spawn_vehicles` commented out.
- **CIV-8** `src/sim/civilization/civ.rs:790-831` — `civilize_animal` commented out.
- **CIV-9** `src/sim/civilization/civ.rs:832-890` — `Settlement::change_state`, `change_state_after_bad_event`, and `Civs::get_or_insert` commented out.
- **CIV-10** `src/sim/civilization/civ.rs` — missing `cause_random_events` and `settlement_blocked_by_tile_event` entirely.
- **CIV-11** `src/sim/civilization/civ.rs:891-903` — custom `Serialize`/`Deserialize` for `Civs` commented out (save/load path is commented out).
- **CIV-12** `src/sim/civilization/civ_energy.rs:166-327` — `process_settlement_energy` is `todo!()` and has no caller, so `Settlement::efficiency` (used by `Settlement::strength`) has no producer.
- **CIV-13** `src/sim/civilization/war.rs:106-108` — civil-war branch in `cause_war_random` is `todo!()` instead of `start_civil_war`.
- **CIV-14** `src/sim/civilization/war.rs:83-152` — nuclear-war initiation removed from `cause_war_random`; `NUCLEAR_WAR_PROB` and `NUCLEAR_WAR_INTERVAL_CYCLES` are unused.
- **CIV-15** `src/sim/civilization/war.rs:237-536` — `spawn_troops`, `update_target_settlements`, `start_civil_war`, and `advance_troops` are `todo!()` with bodies commented; `WarState` (`:38-41`) is never initialized; `cause_war_random`, `sim_war`, `sim_settlement_str`, and `spawn_troops` are not in the active schedule.
- **CIV-16** `src/sim/civilization/exodus.rs:28-38` — `delete_civ` only removes `Settlement`, not that civ's `Vehicle`/`Troop` events.
- **CIV-17** `src/sim/civilization/exodus.rs` — missing `sim_exodus` and `cause_exodus`; `EXODUS_PARAMS` is unused.
- **CIV-18** `src/sim/civilization/decadence.rs:15-179` — `cause_decadence_random`, `decadence_roll`, `cause_decadence`, and `sim_decadence` all commented out.
- **CIV-19** `src/sim/civilization/civ_energy.rs:329-350` — `consume_buried_carbon` is implemented but not registered in `CivilizationPlugin`.

### Events (`EVT`)

- **EVT-1** `src/sim/events.rs:13-17` — `EventParams` dropped `tile_event_costs` and `plague_list`; assets still contain them.
- **EVT-2** `src/sim/events.rs:63-65` — placeholder `Empty` component never inserted; every `Persist = Empty` tile event fails to match tiles.
- **EVT-3** `src/sim/events.rs:70-71` — `observe_removed` is an empty no-op registered for `Vehicle`, `TileTroop`, `TileWar`.
- **EVT-4** `src/sim/events.rs:73-74` — `advance()` is an empty no-op; per-event tick systems for Fire, BlackDust, AerosolInjection, SolarRay, War, NuclearExplosion, Plague, Decadence, Exodus, and Troop are not registered.
- **EVT-5** `src/sim/events.rs:188-229` — `cause_tile_event` fully commented out.
- **EVT-6** `src/sim/events/tile/fire.rs:20-53` — empty on-insert hook; `apply` omits `fire_aerosol`, settlement destruction, and animal clearing.
- **EVT-7** `src/sim/events/tile/black_dust.rs:12-13` — empty hook; albedo effect dead (see CLI-2).
- **EVT-8** `src/sim/events/tile/aerosol_injection.rs:17-18` — empty hook; writes per-tile aerosol instead of global atmosphere.
- **EVT-9** `src/sim/events/tile/solar_ray.rs:50-110` — `apply` omits settlement/animal removal, achievement, gases, water loss; height clamp reversed; on-insert hook empty; `observe_solar_ray` and `Planet::add_solar_ray_gases` commented out.
- **EVT-10** `src/sim/events/tile/nuclear_explosion.rs:32-52` — `apply` omits biomass burn, carbon release, settlement/animal removal; on-insert substitutes a one-cycle `Fire` instead of nuclear behavior.
- **EVT-11** `src/sim/events/tile/plague.rs:15-78` — on-insert empty; `Plague::apply` is `todo!()` with the old implementation commented. `Plague` is declared `pub` in `plague.rs`; `src/sim/events/tile.rs` re-exports `TilePlague` but not `Plague`.
- **EVT-12** `src/sim/events/tile/war.rs:32-47` — on-insert empty; `TileWar::apply` is `todo!()`.
- **EVT-13** `src/sim/events/tile/decadence.rs:37-52` — on-insert empty; `Decadence::apply` is `todo!()`.
- **EVT-14** `src/sim/events/tile/troop.rs:33-49` — on-insert empty; apply only decays strength, no movement/combat.
- **EVT-15** `src/sim/events/tile/exodus.rs:21-36` — countdown does not remove settlement/civ or complete event; on-insert empty.
- **EVT-16** `src/sim/civilization/vehicle.rs:139-160` — `Vehicle::is_compatible` is `todo!()`; `VehicleCommands::move_vehicle` and `cleanup_vehicles` have no callers, and `VehiclePlugin` only registers `choose_destination`, `arrive_vehicles`, and `settle_vehicles`.

### Buildings and ecology (`BUI`, `ECO`)

- **BUI-1** `src/sim/buildings/requirement.rs:46-47` — `Requirement::check` is `todo!()`; all variants commented out.
- **BUI-2** `src/sim/buildings/structure.rs:198-247` — `Planet::place`, `placeable`, `demolition`, and `animal_spawnable` are `todo!()`; `spawn_animal`, `civilize_animal`, and `find_upliftable` commented out.
- **BUI-3** `src/sim/buildings/structure.rs:227-234` — `begin_tile_event` has `//HACK` with consume/insert commented and no caller.
- **BUI-4** `src/sim/buildings/structure.rs` — missing `working_building_effect`, `update`/`update_working_buildings`, `advance`, and `process_building_on_tile` (power, material production, `RemoveAtmo`, `SprayToAtmo`, `AddWater`, carbon capture, orbital mirror).
- **ECO-1** `src/sim/ecology/animal.rs:333-341` — `sim_animal` is `todo!()`; whole loop commented and excluded from the schedule.
- **ECO-2** `src/sim/ecology/animal.rs` — missing helpers needed by animal sim: `process_each_animal`, `calc_cap_by_atmo_temp`, `calc_cap`, `calc_civ_prob`, `can_fisson_to`, and `Tile::largest_animal`.
- **ECO-3** `src/sim/ecology/plague.rs:1-142` — `cause_plague`/`sim_plague` commented against stale APIs; `cause_plague_random` absent; `sim_plague` removed from the schedule.

### Drawing and rendering (`DRW`)

- **DRW-1** `src/draw.rs:87-100` — `DrawPlugin::build` has all `redraw_*` observers commented out; no draw systems registered.
- **DRW-2** `src/draw.rs:126-145` — no `PlanetView`/`TilePosition` spawning or attach pipeline; tile terrain child attachment commented at `:142`.
- **DRW-3** `src/draw.rs:147-169` — `VisualLayer` trait, `Visual<L>`, `Redraw`, and `request_redraws` have no callers.
- **DRW-4** `src/sim/buildings/render.rs:8-39`, `src/sim/civilization/render.rs:4-28` — `structure_scene` and `icon_scene` are unregistered; they omit display-option filtering, exodus suppression, settlement texture selection, animation, saturation, and real icon placement.
- **DRW-5** `src/sim/ecology/render.rs:13-32` — `animal_visible` is `todo!()`; `animal_scene` omits largest-animal selection, animation, and desaturation.
- **DRW-6** `src/draw.rs` — tile-event and overlay mesh rendering/animation pipeline removed (`AnimatedTexture`, `AnimationCounter`, event/overlay layers).
- **DRW-7** `src/draw/overlay.rs:19-20,37-50` — `sync_desaturation` disabled; monochrome overlay wiring gone.
- **DRW-8** `src/draw/overlay.rs:72-180` — `sea_level` commented out of `ColorMaterials` height overlay; height colors/legend use raw height.
- **DRW-9** `src/draw/picking.rs:26-118` — cursor spawn and look/tint/leave behavior removed; `Cursor::spawn_cursor`/`follow`/`leave` have no callers and only a `PointerOver` observer remains.
- **DRW-10** `src/draw/picking.rs:124-189` — `CursorTooltip` scene empty and `cost_tooltip` never shows/registers (hover cost tooltip lost).
- **DRW-11** `src/sim/terrain/render.rs:15-61` — `TerrainNeighborhood` never populated/consumed; `TerrainLayer`/`TerrainPiece` have no observers or sprite sync.
- **DRW-12** `src/draw/convert.rs:1-18` — monochrome atlas variant selection and `TextureVisuals` sprite/icon-placement helpers removed; module docs still carry the REVIEW note.

### UI (`UI`)

- **UI-1** `src/ui.rs:145-163` — the `EguiPrimaryContextPass` window tuple is commented out; only toolbar/map run. Indicators, tools expander, space buildings, animals, control, stat, help, saveload, tutorial, achievements, dialogs, preferences, and debug tools never run.
- **UI-2** `src/ui.rs:70-85` — `WindowsOpenState` dropped `dialogs`/`error_popup` and manual defaults (`map`, `reports` start closed).
- **UI-3** `src/ui.rs:338-360` — `check_windows_open_state` and the open/close sound system are commented out.
- **UI-4** `src/ui.rs` — `reset_window_open_state` missing; IME reset runs on `NewPlanet` exit, while `origin/main` runs it on `GameState::MainMenu` exit.
- **UI-5** `src/ui/reports.rs:15-100` — reports window reduced to one-shot `On<Add<Planet>>` observer; live updates, `SwitchPlanet` reset, and report sound removed.
- **UI-6** `src/ui/indicators.rs:34-64` — `indicators` body is `todo!()` (hover tile tracking and indicator call missing).
- **UI-7** `src/ui/indicators.rs:72-81,111-137` — cursor-mode indicator call commented; cost rendering contains `todo!()` at `:122`, placeholder texture, inverted affordability condition.
- **UI-8** `src/ui/indicators.rs:208-217` — `tile_info_indicators` is `todo!()` with its body commented out; overlay radio, tile values, structure/settlement, animal, and event labels are absent.
- **UI-9** `src/ui/dialogs.rs:9-47` — dialog queue check removed; modal shown unconditionally; OK does nothing, cancel does not close, `opening_modal` never set.
- **UI-10** `src/ui/help.rs` — `HelpItem::TileEvents`, tile-event help group, and tile-event cost display removed.
- **UI-11** `src/ui/toolbar.rs` — action menu tile-event buttons removed with `CursorMode::TileEvent`; only civilize remains.
- **UI-12** `src/ui/cost.rs:41-94` — no `CursorMode::TileEvent` cost arm; `draw_unmet`/`draw_entries` unused.
- **UI-13** `src/ui/debug_tools.rs` — absent from the working tree (`origin/main` contains the module); `wos.debug_tools` and Alt+F12 remain in the working tree.
- **UI-14** `src/ui/hover_tile_tooltip.rs` — absent from the working tree (`origin/main` contains the module); `cost_tooltip` is unregistered and commented out.
- **UI-15** `origin/main` has `src/ui/achivements.rs`; the working tree has `src/ui/achievements.rs`, whose window is not registered in `UiPlugin` (UI-1).

### Application, persistence, platform (`APP`, `SLV`, `PLT`)

- **APP-1** `src/lib.rs:187-224` — `AssetPlugin::build` emptied; `asset_tar` archive loading and `deb` path commented out.
- **APP-2** `src/lib.rs:63-77` — `platform::init_rayon(args.num_threads)` not called; `TaskPoolOptions::with_num_threads(4)` hardcodes four threads.
- **APP-3** `src/action.rs:23-140` — `ActionPlugin` cursor-action observer commented out; `CursorAction::apply` fully commented out (demolish, civilize, build, spawn animal, edit biome/height, settlement/event actions).
- **APP-4** `src/action.rs:146-181` — `TileStroke::dispatch` does not read the hovered tile or trigger `CursorAction`; hover-coordinate plumbing is commented out.
- **APP-5** `src/screen.rs:113-156` — `mouse_event` system registration and body commented out (right-click reset, click/drag actions, middle-click centering, scroll zoom).
- **APP-6** `src/screen.rs:53` — `Centering` lost zoom delta; no system mutates `ZoomLevel`.
- **APP-7** `src/screen.rs:357-374` — `adjust_camera_pos` commented out and not applied in `on_recenter`/title screen.
- **APP-8** `src/manage_planet.rs:273-439` — `manage_planet` handler fully commented out and unregistered; New/Save/Load/Delete/resume/autosave/tutorial init/error handling are not restored by it. `on_load_planet`, `on_save_planet`, and `on_delete_save` are `todo!()` at `:221-258`.
- **APP-9** `src/manage_planet.rs:79-91,260-271` — `PendingPlanetInstall`/`PlanetInstall` are never populated; `install_planet` only centers the camera and sets `GameState::InGame`, without installing saved tile/map resources or restoring `Animals`/`Settlement`/event components.
- **APP-10** `src/manage_planet.rs:472-607` — test module commented out (cycle gating/autosave/save state/installation coverage removed).
- **APP-11** `src/manage_planet.rs` — `debug::clear_logs` call removed.
- **APP-12** `src/saveload.rs:57-113` — `save_to` and `load_from` fully commented out; save writing/loading and metadata round-trip gone.
- **APP-13** `src/title_screen.rs:69-125` — `enter_title_screen` and `on_resize` commented out/unregistered; camera reset and background resize handling lost.
- **APP-14** `src/achievement_save.rs:46-49,83-130` — `check_periodic` unregistered and unlock/drain/send/persist loop commented out.
- **APP-15** `src/reporting/achievement.rs:36-42,46-178` — stub `impl Plugin for Achievement` with `todo!()`; `Achievement::check` fully commented out.
- **APP-16** `src/reporting/report.rs:150-158` — `ReportContent::pos()` dropped `EventCivDecadence`.
- **APP-17** `src/lib.rs:51-61,63-161`, `src/main.rs` — CLI argument handling was dropped when `run()` was split into `build()`/`run(app)`: `Args` is unused; `--log-file`, `--launcher-port`, and `--num-threads` are not processed; `platform::init_log_file`, `platform::client::run_client`, and `platform::window_open` are not called; the `TextConfig` returned by `configure()` is discarded in favor of `init_resource::<TextConfig>()`.
- **APP-18** `src/ui/map.rs:512-515`, `src/ui/main_menu.rs:343-344`, `src/sim/params.rs` — tests lost when apps moved to `crate::build()`: `map_shows_current_components_at_their_geographic_positions` has an empty body (only `let mut app = crate::build();`); `tutorial_waits_for_a_save_slot` is `#[ignore]`d; `existing_assets_load_and_round_trip` and `enum_tables_and_population_preserve_the_wire_format` were removed.
- **APP-19** `src/reporting/stat.rs:76-79` — `Record::total_raw` is marked `#[deprecated = "to get compiling, delete ASAP"]` and is used by `src/ui/stat.rs:461`; replace the raw `usize` access with `Population`.
- **PLT-1** `src/platform/native.rs:21-28` — `addon_directory` commented out (pairs with APP-1).
- **PLT-2** `src/platform/native.rs:186-192` — `init_rayon` commented out.
- **PLT-3** `src/platform/wasm.rs` — `modify_conf` is absent, so wasm save-file limits are not clamped; `origin/main` clamps autosave/manual files to 1.
- **PLT-4** `src/config.rs:69-82` — `Config::load` does not call `platform::modify_conf` (see PLT-3).
- **PLT-5** `src/platform/client.rs:11-25` — launcher `Request`/`Response` differ from `origin/main`: `Start` is unit, and `UnlockAchievement` is a newtype/tuple rather than `UnlockAchivement { name: String }`/`Start {}`. Unlock dispatch is unreachable while APP-14 is disabled.
- **PLT-6** `Cargo.toml:40,113-116,125-132` — `bevy_asset_tar`, `asset_tar`/`deb` features commented out; release/profile settings commented out; `default = ["deprecated"]` added.
- **PLT-7** `src/image_assets.rs` — absent from the working tree; `origin/main` contains the custom `ImageLoader` generating grayscale overlay variants and `ImageAssetsPlugin` registration.
- **PLT-8** `src/assets.rs` — `tile_animations` folder loading and `TextureHandles` atlas assembly removed.

### Layout differences from origin/main (verify parity)

- `origin/main` has `src/planet.rs` and `src/planet/`. The current tree has `src/world.rs`, `src/reporting.rs`, and `src/sim/` containing `buildings/`, `civilization/`, `climate/`, `ecology/`, `events/`, `new.rs`, `params.rs`, `resources.rs`, `terrain/`; `src/sim/{buildings,civilization,ecology,terrain}/render.rs` hold rendering code moved out of `src/draw.rs`; `src/planet.rs`, `src/planet/`, `src/conf.rs`, `src/overlay.rs`, `src/ui/mod.rs`, `src/ui/debug_tools.rs`, `src/ui/hover_tile_tooltip.rs`, `src/image_assets.rs`, and `src/draw/terrain.rs` are absent.
- `src/lib.rs` declares `pub mod` for `reporting`, `sim`, and `world`; the old top-level `buildings`, `civilization`, `climate`, `ecology`, `events`, and `terrain` modules are now under `src/sim`.
- `assets/planet.params.ron` is absent; parameters are split across scoped assets. All referenced parameters exist in the new assets.
- Known deficiencies listed in `AGENTS.md` (`Cost::Power`, `apply_control_value`, `ManagePlanetError` unreachable, disabled map interactions) are present in the current tree and align with the stubs above.
