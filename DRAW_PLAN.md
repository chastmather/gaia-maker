# Declarative draw lifecycle

## Summary

Make `DrawPlugin` the sole owner of presentation. Build the view hierarchy from
component lifecycle events, then let systems query each visual directly and read
its owner through `ChildOf`. Remove entity inventories, child reconciliation,
numeric terrain slots, and the viewport biome cache.

This plan is based on the current, dirty working tree. Implementation must preserve
the ongoing migration and the serialized `Planet::map` boundary. Only this plan
is being written now; no implementation or build validation has been performed.

## Findings from the current code

- `PlanetView::sync_visible_tiles` scans all existing views for every requested
  coordinate. This replaces a collected map with an O(V²) search but still
  reconciles an entity inventory manually.
- Each `sync_*_visuals` function searches `Children` to find its own visual and
  repeats the existing/desired spawn/update/despawn state machine.
- `TerrainIndex` encodes a layer ordinal and corner ordinal. `BiomeLayers::slots`
  uses `enumerate`, multiplication, and remainder to recover semantic identity.
  Its caller also uses `layers.piece_count(p)`, whose definition is absent in the
  inspected file. This is a source-level finding, not a reported compiler run.
- `update_terrain_visual` runs on insertion of `TerrainPiece`, not automatically
  when its `Biome`, `Mono`, index, neighbors, or asset resources change. The sync
  system reinserts the marker to simulate invalidation. A neighbor-only change
  can therefore leave an existing corner's atlas frame stale.
- The draw pipeline is registered in both `Update` and `PlanetSimulation`.
  `SimulationPlugin` also initializes the view-only `BiomeLayers` resource.
- `sync_tile_components` unconditionally replaces each `Tile` snapshot whenever
  its enclosing pipeline runs, including display-option and overlay changes.
- Several tests and module comments describe earlier lifecycle policies. The
  existing tests expect despawning on option changes and retained overlapping
  views during camera movement; the proposed policies below deliberately change
  those identity expectations while preserving the image on screen.

## Implementation Plan

1. **Give presentation one schedule owner.**

   **Files:** `src/draw.rs`, `src/planet/simulation.rs`, `AGENTS.md`.

   In `SimulationPlugin::build`, `PlanetStage`, and `simulation::schedule`, remove
   the draw imports, `BiomeLayers` initialization, `PlanetStage::Draw`, and render
   systems. Keep all physics/ecology stage ordering and the shared headless
   schedule intact.

   Register the complete presentation pipeline once in `DrawPlugin::build`, in
   `Update` under `GameSystemSet::Draw`, gated by `GameState::Running`.
   `FixedUpdate` advances simulation; presentation consumes its final state once
   per application update. Player actions and planet loading already declare
   ordering before `GameSystemSet::Draw`; preserve those edges. Make
   `screen::centering` run after `ManagePlanetSystemSet` as well, so planet
   replacement is applied before its centering message is consumed.

   Use ordered phases for view creation, tile snapshots, terrain activation,
   visual updates, and animation. Let Bevy apply deferred commands between
   dependent phases. Test this through `App::update`, including commands emitted
   by observers; do not rely on sibling observer execution order or manual calls
   from gameplay into draw functions.

2. **Replace viewport inventory reconciliation with a declarative subtree.**

   **Files:** `src/draw.rs`; ordering adjustment in `src/screen.rs`.

   Keep the state-scoped `PlanetView` root and add an immutable, comparable
   `ViewArea` component containing the requested inclusive tile bounds and map
   dimensions. These values describe the current view, not a previous-frame
   ledger. A small system queries the root and uses `insert_if_neq` to publish
   the current bounds from `InScreenTileRange` and dimensions from `Planet`.

   Register one plugin-level `On<Insert<ViewArea>>` observer. It calls Bevy's
   `despawn_children()` on that root, then spawns its new tiles directly from
   `RectIter`, filtering invalid latitudes through `CoordsConverter`. Each tile
   carries its unwrapped position and `ChildOf(root)`. Do not collect positions,
   query whether each position already exists, retain an entity map, calculate
   incoming/outgoing strips, or maintain a free list.

   This deliberately rebuilds the visible subtree only when integer bounds or
   map dimensions actually change. It retains the root and preserves all view
   entities during ordinary simulation, option, overlay, and animation updates.
   Replacing a same-sized planet at the same bounds refreshes the existing
   views through the changed `Planet`; a different size rebuilds the subtree.

   Keep longitude unwrapped for placement and wrapped for simulation lookup.
   Support negative longitudes, viewports wider than the planet, clipped polar
   rows, and empty ranges. State exit removes the root and descendants through
   Bevy's hierarchy hooks. On re-entry, inserting the first `ViewArea` builds the
   hierarchy without a `State<GameState>` dirty flag.

3. **Make adding `TileView` sufficient to construct its visual owners.**

   **File:** `src/draw.rs` — `TileView`, `attach_tile_snapshot`, visual markers,
   `sync_tile_components`.

   Make `TileView` position immutable for its lifetime. Keep required transform
   and visibility components; let `ChildOf` maintain `Children` automatically.
   Register the construction observer once in `DrawPlugin`, instead of attaching
   a separate observer entity in every spawn call.

   On `Add<TileView>`, resolve its simulation position, attach the initial `Tile`
   snapshot and origin transform, and spawn one structure, icon, animal, event,
   and overlay owner with `children!`/`with_children`. These owners live for the
   tile's lifetime and start hidden until populated. Also spawn one lightweight
   `TerrainLayer` owner for each `Biome::iter()` value, carrying that biome and
   `ChildOf(tile)`. Do not create duplicate visual variants.

   Restrict `sync_tile_components` to actual `Planet` change detection; the add
   observer handles new views even when the planet has not changed. The snapshot
   remains a derived copy, not simulation authority. `Tile` currently has no
   `PartialEq`: do not assume `set_if_neq` works on it, add deep equality across
   the domain, or serialize/compare bytes just to suppress a change tick.
   Downstream render components use equality-aware writes so a spurious mutable
   borrow of `Planet` does not rewrite sprites.

4. **Replace terrain slots with biome owners and semantic corners.**

   **Files:** `src/draw.rs`, `src/draw/convert.rs`.

   Delete `TerrainIndex`, `BiomeLayers`, `refresh_biome_layers`, `slots`, the
   missing `piece_count` call, and the two parallel corner arrays. Give
   `TerrainPiece` a semantic `Corner` enum with the four named corners. Put each
   corner's neighbor offset, atlas quadrant, and local placement in exhaustive
   matches in `convert.rs`; never infer them from an entity ordinal.

   Replace the materialized biome stack with a pure predicate:

   - A layer contains the tile's own biome.
   - It also contains a candidate biome when that biome occurs in any of the
     eight valid neighbors and has lower z than the tile's own biome.

   Iterate `Direction::EIGHT_DIRS` directly. This is equivalent to membership in
   the current `BiomeLayers::at` result, with no `ArrayVec`, de-duplication list,
   hash map, or intermediate collection. Evaluating each enum biome once also
   prevents duplicate layers when several neighbors share a biome.

   Query `TerrainLayer` entities directly, join their tile through `ChildOf`, and
   add/remove an `ActiveTerrain` marker only when that predicate changes. Use
   `Has<ActiveTerrain>` to test presence; no child search is needed. Run this on
   added layers and changes to `Planet` or biome parameters.

   An `Add<ActiveTerrain>` observer spawns exactly four named corner children.
   A `Remove<ActiveTerrain>` observer clears that layer's children using
   `despawn_children()`. Skip this queued cleanup when the layer itself is being
   despawned, using the lifecycle trigger's surviving-archetype check already
   used by the current removal observers. Recursive hierarchy cleanup owns that
   case. Use `Add`, not `Insert`, so reinserting an active marker cannot duplicate
   its corners.

   Each corner-update system queries the piece, its layer, and its owning tile.
   Compute its frame using the membership predicate at the three adjacent
   positions, preserving the current out-of-latitude-as-connected rule. Since
   each adjacent membership examines its own neighbors, this depends on a
   two-tile neighborhood, not just the central tile's biome. Reevaluate existing
   pieces on `Planet` changes, overlay changes, and relevant parameter/texture
   resource changes, plus every newly added piece. Use equality-aware writes to
   keep unaffected `Sprite` and `Transform` ticks stable.

   Remove `Mono` and the `update_terrain_visual` insertion hook. Read the overlay
   state directly; do not reinsert markers as refresh commands. Atlas frame math
   belongs in a pure conversion function, separate from entity lifecycle.

5. **Update ordinary visuals through direct queries.**

   **File:** `src/draw.rs` — all five non-terrain `sync_*_visuals` functions,
   `SpriteVisual`, `OverlaySpec`, `VisualAssets`.

   Invert each sync system: query its visual marker, `ChildOf`, and its writable
   render components, then obtain `TileView`/`Tile` from the parent query.
   Use the existing `VisualAssets` selection/conversion functions to calculate
   the desired value. They may return a temporary `Option<SpriteVisual>`; they
   must not build lists of desired children or cache entity IDs.

   For a desired visual, update `Sprite`/`Transform` with `set_if_neq` and set
   `Visibility::Inherited`. For an absent visual, set `Visibility::Hidden` and
   remove any animation component. The owner stays in place. The overlay owner
   similarly retains its mesh and updates its material while active; `None`
   hides it without calling `ColorMaterials::get_handle(None)`.

   Consume `Ref<Tile>` change detection by joining to the parent; a
   `Changed<Tile>` filter on the child query would match the wrong entity.
   Include newly added visual owners and applicable global inputs independently
   of parent changes. Structure and animal updates depend on display options
   and overlay state; icons depend on display options; events depend on overlay
   state. Include their parameter/texture resource dependencies. Overlay updates
   must also observe `Planet` changes, including sea level, since material choice
   is not solely a function of the tile snapshot.

   Preserve settlement/exodus visibility, city/icon coupling, animal suppression
   by structures and vehicles/troops, ocean alpha, local/global positioning,
   event priority, and the existing last-event tie behavior.

   Remove the existing/desired match blocks, `iter_many(children)`, slot lookup,
   generic `SpriteVisual::spawn`/`refresh` lifecycle methods, and `OverlaySpec`
   spawning wrapper. Required components and the add observer own construction;
   query systems own values. Do not replace these with a generic reconciliation
   framework or custom relationship index.

6. **Make animation presence follow the visual's actual state.**

   **File:** `src/draw.rs` — `AnimatedTexture`, `AnimationCounter`, animation
   cleanup observers, animal/event update systems.

   Retain the shared fast/slow counter and timer, and query only entities carrying
   `AnimatedTexture`. Insert/update that component when an animal or event is
   drawable; remove it when hidden or no longer animated. Restore the current
   global frame when showing an owner again, so its animation does not restart.

   Ensure the sprite atlas is installed before attaching animation and that
   deferred animation changes are applied before the tick system. Maintain the
   present tick ordering after visual updates. Animation must not keep changing
   a hidden owner's sprite.

   Register validity/removal observers once at plugin scope with entity queries,
   instead of allocating observers on each child. If role removal is supported,
   clear animation and hide the surviving owner; on entity despawn, let Bevy own
   cleanup. Keep hook/observer work confined to lifecycle invariants. Ordinary
   `&mut` component changes and resource changes are handled by scheduled change
   detection, not by an assumed `On<Changed<T>>` event.

7. **Make registration, documentation, and tests describe the final model.**

   **Files:** `src/draw.rs`, `src/draw/tests.rs`, `src/planet/simulation.rs`,
   `src/screen.rs`, `AGENTS.md`.

   Remove render-only `pub(crate)` exposure where simulation no longer imports
   it. Keep narrow system inputs rather than making every system take all visual
   assets. Retain `ParallelCommands` only if a remaining structural phase needs
   it; ordinary mutable queries do not need command scopes for value updates.

   Replace stale module diagrams and REVIEW notes with the new ownership and
   invalidation rules. Update `AGENTS.md` to locate presentation entirely in
   `DrawPlugin`, with the simulation schedule remaining usable by warm-up and
   benchmarks without render resources.

   The toolbar runs in `EguiPrimaryContextPass`, a separate schedule. Document
   that changes are consumed on the next draw update; do not add a second draw
   registration or pretend `.after(UiWindowsSystemSet)` orders separate
   schedules. Keep the existing refresh-rate preference issue outside this
   refactor.

## Tests and validation

Update `src/draw/tests.rs` to exercise registered plugins and `App::update`, not
manually invoke construction or refresh helpers:

- Entering Running builds the entire hierarchy and correct initial image in one
  update. Asset loading and menus still work without planet/texture resources.
- Adding a `TileView` through its normal bundle builds its snapshot and owners;
  adding an active terrain layer builds four distinct semantic corners.
- Identical updates, repeated equal view-area insertion, and option toggles do
  not duplicate children. Unchanged sprites retain their change ticks, including
  when `Planet` is marked changed without a content edit.
- Structure/icon/animal/event/overlay owners retain entity identity across
  visibility changes. Assert drawable counts and values rather than the old
  expectation that hidden owners are despawned.
- Terrain activation adds four corners, deactivation removes them, and
  reactivation adds exactly four. Retained active layers keep their corners.
- Cover all corner masks, atlas quadrants, duplicate neighbor biomes, z ordering,
  polar boundaries, and horizontal wrapping. Include a
  neighbor-only and a distance-two change that alter a retained corner's frame.
- Camera movement, zoom, and resize rebuild the subtree only when integer bounds
  change; no old tile descendants survive a rebuild. Test negative and
  multi-world-width ranges and empty valid coverage.
- Replace planets with the same and different dimensions while already Running,
  including while paused. Verify snapshots, wrapping, terrain, and overlay
  colors without requiring a state transition. Test simultaneous load/centering.
- Preserve wrapped world positions, icon depth, largest-animal selection, ocean
  alpha, event ties, and fast/slow animation. Hiding or removing an animated role
  stops frame writes; showing it resumes at the global frame.
- State exit removes all descendants and stops animation; re-entry works with
  unchanged planet/range resources. Lifecycle cleanup must not issue commands
  against despawned entities.
- Headless warm-up and gameplay cycle-gating tests run without draw resources.
  Several simulation cycles followed by one update render their final result;
  paused player edits and display/overlay changes also render correctly.

After implementation, inspect Cargo configuration and active builds before
running the applicable checks:

```sh
cargo test --offline --lib draw::tests
cargo test --offline --lib warmup_and_headless_cycles
cargo test --offline --lib gameplay_gates_cycles
cargo test --offline --lib
cargo check --offline
cargo fmt --all -- --check
cargo clippy --offline -- -D warnings
git diff --check
```

Review the production diff for removal of `TerrainIndex`, `BiomeLayers`,
`enumerate`, entity `collect`s, parallel corner-array indexing, child searches,
per-entity observer allocation, and generic reconciliation helpers. Production
code should become smaller overall; moving bookkeeping to another file does not
satisfy the task. Test assertions may collect query results for comparisons.

Measure the draw update and entity count on a mixed-biome viewport, including
continuous panning/zooming and option toggles, before and after implementation.
The simulation benchmark does not measure the presentation workload. Perform a
native visual pass for seams, borders, overlays, placement, and animation; report
headless checks separately from visual verification.

## Decisions / assumptions

- **No simulation-storage migration.** Queries operate on view entities. Reading
  `Planet::map` by coordinates remains necessary while the simulation owns an
  `Array2d<Tile>`. Texture-atlas indices, animation-frame arithmetic, and asset
  lookup by biome/kind also remain domain operations. “Remove manual indexing”
  means removing entity/slot bookkeeping; it cannot mean removing the actual
  grid and atlas addressing without a separate renderer/storage redesign.
- **Viewport identity is expendable when bounds change.** Replacing a subtree
  removes the reconciliation algorithm completely but increases spawn/despawn
  work during camera movement. Retaining overlapping views efficiently would
  require a residency/spatial lookup policy. Do not silently reintroduce one if
  performance is poor; report the measurement and revisit this decision.
- **Stable semantic owners replace dynamic child inventories.** Each tile keeps
  five ordinary visual owners and ten lightweight biome-layer owners with the
  current enum. Only active terrain layers have their four corner sprites. The
  resulting bound is `1 + 5 + biome_count + 4 * active_layer_count` entities per
  tile, excluding the shared root. This trades some entity overhead for direct
  queries, stable owner identity, and no child matching. Measure that cost.
- **Terrain membership is computed, not cached.** Removing `BiomeLayers` avoids
  invalidation bookkeeping but repeats small neighbor checks. Start with the
  direct predicate and measure the actual render workload before adding storage.
- **Lifecycle events are not arbitrary mutation notifications.** Use immutable
  components for lifecycle-driven descriptors, required components for local
  prerequisites, and Bevy's built-in relationship hooks for ownership. Use
  scheduled queries/change detection for mutable values and resources. These
  distinctions are documented in Bevy's [observer reference](https://docs.rs/bevy_ecs/latest/bevy_ecs/observer/struct.Observer.html)
  and [component-hook example](https://github.com/bevyengine/bevy/blob/main/examples/ecs/component_hooks.rs).
  The concrete APIs above were also checked in the locally cached
  `bevy_ecs-0.20.0` source, including `insert_if_neq`, `despawn_children`, lifecycle
  semantics, and hierarchy ownership.

Implementation can proceed from this plan when requested.
