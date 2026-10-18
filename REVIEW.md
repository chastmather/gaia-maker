# Dirty changes for review — 2026-10-18

These changes are intentionally **uncommitted** for review. Do not commit them
until the open questions below are resolved.

## Scope

- Replaced the manual `UpdateDraw` redraw latch and per-frame full rebuilds with
  an ECS render bridge:
  - `PlanetView` is the state-scoped root.
  - `TileView` is one entity per visible, unwrapped tile position.
  - The planet's update cycle attaches visual children: `attach_tile_children`
    runs at the end of `PlanetSimulation` and in `Update` for action-time planet
    updates, viewport changes, overlay state changes and `DisplayOpts` changes.
  - A child exists only while it is needed. Terrain pieces, structure, icon,
    animal, event and the active overlay mesh are spawned when needed, removed
    when not, and refreshed in place only while their planet-derived value is
    current (`insert_if_neq`).
  - The overlay layer is a `State`; switching it removes the normal children and
    attaches the mono set plus the selected overlay mesh.
  - Change detection on `Planet`, `InScreenTileRange`, `State<OverlayLayerKind>`,
    `DisplayOpts` and `State<GameState>` drives attachment in the registration.
  - Children are enumerated through their `Children` relationship, not a
    hand-built index.
- `OverlayLayerKind` is now a `States` type initialized by `OverlayPlugin`
  instead of a `Resource` initialized by `ui::UiPlugin`.
- Removed all `UpdateDraw` plumbing from `action`, `screen`, `manage_planet`,
  `lib`, `ui/indicators`, `ui/toolbar` and `ui/dialogs`.
- Added conversion traits in `src/draw/convert.rs` so tile-to-world and depth
  arithmetic is written once.
- Added regression tests in `src/draw/tests.rs`.

## Files

Modified:

- `src/draw.rs`
- `src/action.rs`
- `src/screen.rs`
- `src/manage_planet.rs`
- `src/lib.rs`
- `src/ui/indicators.rs`
- `src/ui/toolbar.rs`
- `src/ui/dialogs.rs`

New (intent-to-add, content unstaged):

- `src/draw/convert.rs`
- `src/draw/tests.rs`

Review notes:

- `REVIEW.md` (this file)

## In-code markers

Only the draw module carries the review markers:

- item 1: `PlanetView::sync_visible_tiles`
- item 3: `attach_tile_children`
- items 5 and 6: `DrawPlugin::build`
- item 2 is described in the `src/draw.rs` module docs; `config.rs` and
  `ui/preferences.rs` were intentionally left untouched.

Non-draw files below were changed only to remove `UpdateDraw` plumbing.

## Validation

- `cargo check` — passed
- `cargo clippy --all-targets -- -D warnings` — passed
- `cargo test --lib` — 14 passed
- `cargo fmt --all` — applied

## How to review

```sh
git status
git diff                 # modified files + intent-to-add files
```

`src/draw/` and `REVIEW.md` are marked intent-to-add so they appear in
`git diff` without staging their contents.

## Open questions for review

1. **Residency policy.** `InScreenTileRange` still decides which tile entities
   exist. Bevy culls rendering, so this is only an entity-count and wrap-seam
   policy (unwrapped positions duplicate tiles across the horizontal seam). Is
   viewport-exact residency acceptable, or should this become chunk retention?
2. **`screen_refresh_rate`.** It is still serialized and shown in preferences,
   but no longer limits rendering. Keep it for the simulation, repurpose it, or
   remove it from the UI/config?
   **Overlay state.** `OverlayLayerKind` derives `States` and is initialized by
   `OverlayPlugin`; the hover-tile radio buttons write `NextState`. The map
   window still keeps its own `Local<MapLayer>`, and the existing
   `From<MapLayer> for OverlayLayerKind` conversion has no callers. Should the
   map selection drive the overlay state?
3. **Terrain representation.** Terrain is still a hierarchy of biome corner
   sprites. Review whether a tilemap/mesh should replace it.
4. **Child replacement.** Switching overlay layer replaces the mono sprite
   children and the overlay mesh. This keeps one set of children per tile, at the
   cost of respawning the affected children on each switch. Review whether that
   is preferable to pre-attaching variants and toggling visibility.
5. **State condition.** `PlanetView::sync_visible_tiles` includes
   `resource_changed::<State<GameState>>` while `PlanetView` is also spawned on
   `OnEnter(Running)`. Confirm whether that condition is needed.
6. **Ordering.** Review the `Update` chain (residency, attachment, animation) and
   the extra attachment pass at the end of `PlanetSimulation`. The latter is the
   planet owning the child lifecycle; the former covers actions and the viewport.

## How to review

```sh
git status
git diff                 # modified files + intent-to-add files
```

`src/draw/` and `REVIEW.md` are marked intent-to-add so they appear in
`git diff` without staging their contents.
