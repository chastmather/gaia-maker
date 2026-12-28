# Test Failure Diagnosis

Command: `cargo test --lib` (20 tests; 14 passed, 6 failed).

`cargo test --doc` passes (1 doc test).

## Failing tests

| Test | Failure site | Error |
|---|---|---|
| `ui::main_menu::tests::draft_survives_submenus_and_resets_when_returning_from_gameplay` | `src/ui/main_menu.rs:310` | RON `ExpectedMap` at line 1, col 1 |
| `ui::main_menu::tests::menu_error_is_cleared_on_dismissal` | `src/ui/main_menu.rs:310` | RON `ExpectedMap` at line 1, col 1 |
| `ui::main_menu::tests::tutorial_waits_for_a_save_slot_then_starts_once` | `src/ui/main_menu.rs:310` | RON `ExpectedMap` at line 1, col 1 |
| `sim::params::tests::existing_assets_load_and_round_trip` | `src/assets.rs:292` | `timed out loading planet assets` |
| `terrain::tiles::tests::rainfall_crosses_the_seam_once_and_stops_at_the_poles` | `src/assets.rs:292` | `timed out loading planet assets` |
| `ui::map::tests::map_shows_current_components_at_their_geographic_positions` | `src/assets.rs:292` | `timed out loading planet assets` |

All six failures have one root cause.

## Root cause

`StartParams` in `src/sim/new.rs` now has three `#[serde(flatten)]` fields:

```rust
#[derive(Clone, Debug, Deserialize, Asset, TypePath)]
pub struct StartParams {
    pub identity: PlanetIdentity,
    #[serde(flatten)]
    pub geometry: PlanetGeometrySeed,
    #[serde(flatten)]
    pub initial: PlanetInitialState,
    #[serde(flatten)]
    pub warmup: PlanetWarmup,
}
```

`#[serde(flatten)]` makes the derived `Deserialize` call `deserialize_map` instead of
`deserialize_struct`. In `ron` 0.12.3, `deserialize_map` only accepts `{ ... }` output:
`Error::ExpectedMap` is formatted as `Expected opening \`{\`` and returned at line 1,
col 1 when the input starts with `(`.

`assets/params/default.start.ron` still uses RON struct syntax `( ... )`, so
deserializing it as `StartParams` fails immediately with `ExpectedMap`.

### Direct failures: the three `ui::main_menu` tests

Their `MenuTest` plugin parses the asset with:

```rust
ron::from_str::<crate::sim::new::StartParams>(include_str!(
    "../../assets/params/default.start.ron"
))
.unwrap(), // src/ui/main_menu.rs:310
```

The `ExpectedMap` error is the unwrap panic at `src/ui/main_menu.rs:310`.

### Cascade failures: the three `load_planet_assets` tests

`src/sim/new.rs:261` registers the same file as a Bevy asset:

```rust
let handle = crate::assets::ron_asset::<StartParams>(app, "params/default.start.ron");
```

The asset loader fails to deserialize it, so the handle never reaches a loaded state.
`planet_assets_ready` (`src/assets.rs:123`) requires
`server.is_loaded_with_dependencies(handle.id())` for every `LoadingAssets` entry, so it
stays false and `GameState::AssetLoading` never transitions to `MainMenu`.
`load_planet_assets` (`src/assets.rs:289`) loops on `app.update()` until that transition;
after 3 seconds it panics with `timed out loading planet assets` at `src/assets.rs:292`.

`existing_assets_load_and_round_trip`, `rainfall_crosses_the_seam_once_and_stops_at_the_poles`,
and `map_shows_current_components_at_their_geographic_positions` all call
`load_planet_assets`, which is why they fail at the timeout rather than at a parse error.

## Fix options

1. Make `assets/params/default.start.ron` a RON map with **quoted string keys**:

   ```ron
   {
       "identity": ( ... ),
       "size": (128, 64),
       "difference_in_elevation": 7000.0,
       ...
   }
   ```

   RON 0.12.3 has a `serde_flatten_canary` that allows map syntax for flattened structs,
   but map keys must be strings. Replacing only `(` / `)` with `{` / `}` while leaving
   bare identifier keys fails with `ExpectedString` at line 1, col 2. Quoting the keys
   was verified to make all 20 library tests pass.

2. Drop `#[serde(flatten)]` and either restore flat fields on `StartParams` or nest the
   RON fields under `geometry`, `initial`, and `warmup` keys to match the new struct
   layout.

## Evidence notes

- `ron` 0.12.3 source: `Error::ExpectedMap` is "Expected opening `{`"; `deserialize_map`
  requires `{`; the flatten canary only switches the map terminator to `MapAsStruct`,
  not the delimiters.
- The parse error occurs before any test-specific assertions; once the RON input is
  readable by `StartParams`, the `StartDefaults` resource is populated and asset loading
  completes.

## Test function index

Active library tests (20):

- `ui::main_menu::tests::draft_survives_submenus_and_resets_when_returning_from_gameplay` — `src/ui/main_menu.rs:253`
- `ui::main_menu::tests::tutorial_waits_for_a_save_slot` — `src/ui/main_menu.rs:299`
- `ui::main_menu::tests::menu_error_is_cleared_on_dismissal` — `src/ui/main_menu.rs:324`
- `ui::map::tests::map_shows_current_components_at_their_geographic_positions` — `src/ui/map.rs:598`
- `time::tests::formats_known_dates` — `src/time.rs:62`
- `time::tests::formats_iso_separator` — `src/time.rs:71`
- `support::misc::tests::tile_rng_is_deterministic_and_indexed` — `src/support/misc.rs:171`
- `terrain::tiles::tests::rainfall_crosses_the_seam_once_and_stops_at_the_poles` — `src/terrain/tiles.rs:206`
- `terrain::tiles::tests::neighbors_yields_all_occupied_entries` — `src/terrain/tiles.rs:211`
- `terrain::par::tests::map_rows_covers_every_tile_once` — `src/terrain/par.rs:87`
- `terrain::par::tests::map_rows_mut2_pairs_rows` — `src/terrain/par.rs:102`
- `sim::params::tests::enum_sampling_respects_bounds_and_preserves_seeded_draws` — `src/sim/params.rs:391`
- `sim::params::tests::weighted_enum_tables_sample_their_key_type` — `src/sim/params.rs:432`
- `sim::params::tests::collecting_enum_tables_requires_exactly_one_value_per_variant` — `src/sim/params.rs:460`
- `sim::params::tests::existing_assets_load_and_round_trip` — `src/sim/params.rs:469`
- `sim::params::tests::curves_reject_invalid_points_and_preserve_interpolation` — `src/sim/params.rs:507`
- `sim::params::tests::invalid_probabilities_and_ranges_fail_at_deserialization` — `src/sim/params.rs:529`
- `sim::params::tests::typed_sampling_preserves_seeded_draws` — `src/sim/params.rs:546`
- `sim::params::tests::enum_tables_and_population_preserve_the_wire_format` — `src/sim/params.rs:561`
- `sim::params::tests::age_transitions_handle_both_endpoints` — `src/sim/params.rs:583`

Commented-out test functions (not compiled):

- `manage_planet::tests::gameplay_gates_cycles_and_emits_autosave_after_simulation` — `src/manage_planet.rs:539`
- `manage_planet::tests::plugin_build_makes_save_state_available_to_systems` — `src/manage_planet.rs:592`
- `manage_planet::tests::loaded_params_are_available_after_deferred_insertion` — `src/manage_planet.rs:611`
- `manage_planet::tests::installing_a_loaded_planet_replaces_civs_events_and_scratch_state` — `src/manage_planet.rs:629`
