# Module tree refactor plan

Goal: remove the flat `planet` module (which held all simulation logic) and
organize the simulation into top-level domain modules. Preserve runtime
behavior, serde/MessagePack layout, RON asset schemas, and the message names in
`AGENTS.md`.

Style: no `mod.rs` files. A group module lives at `src/<group>.rs` and its
children live in `src/<group>/<child>.rs`.

## Target tree

```text
src/
  world.rs                  # Planet, Tile, Basics, PlanetMap, AttrMap, Building,
                            # SpaceBuildingState, Animals, Rng, KELVIN_CELSIUS,
                            # CONTROL_DEFAULT
  climate.rs                # climate/{atmosphere,heat_transfer,water}.rs
  terrain.rs                # terrain/{biome,tiles,map_generator,initial_conditions,par}.rs
  buildings.rs              # buildings/{structure,requirement}.rs
  ecology.rs                # ecology/{animal,plague}.rs
  civilization.rs           # civilization/{civ,civ_energy,war,exodus,decadence}.rs
  events.rs                 # events.rs owns EventParams, TileEventState, TileEquivalent,
                            # TileEventState helpers; events/geological.rs;
                            # events/tile.rs declares events/tile/*.rs
  sim.rs                    # sim/{sim,simulation,new,resources,params}.rs
  reporting.rs              # reporting/{report,stat,monitoring,achievement}.rs
  support.rs                # support/{misc,curves,serde_with_types}.rs
  assets.rs                 # PlanetAssetsPlugin, PlanetFolders, load_planet_assets
```

Removed:

- `src/planet.rs`
- `src/planet/` (including the uncompiled dead `src/planet/manage_planet.rs`)

Root `src/lib.rs` declares the new top-level modules and no longer declares
`pub mod planet`.

## Completed

1. All old `planet/*` and `planet/tile_event/*` files moved into the target tree.
2. `src/planet.rs` content split:
   - core types and constants moved to `src/world.rs`;
   - `PlanetAssetsPlugin`, `PlanetFolders`, `load_planet_assets` moved to `src/assets.rs`;
   - `StartParams::for_preset`, `start_planet_to_start_params`, `floor` moved
     to `src/sim/new.rs`;
   - `StructureAttrMap`, `SpaceBuildingAttrMap` moved to
     `src/buildings/structure.rs`;
   - `AnimalAttrMap` moved to `src/ecology/animal.rs`.
3. `src/planet.rs`, `src/planet/`, and `src/planet/manage_planet.rs` deleted.
4. `sim/params.rs` and other modules' `use super::*` replaced with explicit
   imports generated from the old `planet` namespace.
5. Consumer `use crate::planet::...` / `use crate::planet::*` imports rewritten
   to explicit domain paths.
6. Test modules in `support/misc.rs`, `terrain/tiles.rs`, `terrain/par.rs`,
   `sim/params.rs` had `use super::*;` restored after the bulk glob removal.
7. Fixed mangled imports created by the bulk consumer rewrite (notably files
   whose paths contain `manage_planet`, `new_planet`, `saveload`):
   - `src/ui/main_menu.rs`
   - `src/ui/dialogs.rs`
   - `src/ui/stat.rs`
   - `src/ui.rs`
   - `src/config.rs`
   - `src/tutorial.rs`
   - `src/ui/tutorial.rs`
8. Fixed repeated `crate::X::crate::X::` prefixes in `src/sim/new.rs` and
   `src/terrain/map_generator.rs`.

## Remaining work

1. Finish fixing compiler errors reported by `diagnostics`:
   - make moved items visible as `pub(crate)` where they were previously
     `pub(super)`/`pub(in crate::planet)` (already bulk-widened, verify);
   - add missing external imports (e.g. `DeferredWorld` and `HookContext` in
     `events/tile/*`);
   - remove any remaining self-imports or duplicate imports;
   - repair test-module visibility/imports in `terrain/tiles.rs`,
     `terrain/par.rs`, `support/misc.rs`, `sim/params.rs`;
   - inspect `sim/params.rs` (largest remaining error count) and any other
     domain file still reporting errors.
2. Confirm `world.rs` imports `Offgassing` from `climate::atmosphere` and that
   the visibility matches.
3. Deduplicate generated imports and fix unused-import warnings so
   `cargo clippy -- -D warnings` passes.
4. Run `cargo fmt --all`.
5. Validate with `diagnostics` (project-wide first, then per-file), then
   `cargo test --lib` and `cargo clippy -- -D warnings` once the language
   server analysis is clean.
6. Confirm no `mod.rs` files remain under `src/` and no references to
   `crate::planet` remain.

## Diagnostics workflow used

Terminal-driven edits are not immediately reflected by the `diagnostics` tool.
After editing through the terminal, wait briefly and call `diagnostics` with no
path to refresh the workspace snapshot, then request per-file diagnostics. Do
not trust an empty or unchanged result immediately after bulk edits; confirm the
expected files/line numbers appear.
