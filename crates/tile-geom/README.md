# tile-geom (vendored)

Vendored from <https://github.com/garkimasera/tile-geom> at commit
`ed1a5750f0e0638ea9c261b1502fb907fb6c1e48`, MIT licensed (see `LICENSE`).

Local changes relative to upstream:

- Coordinate indexing checks both axes in release builds as well as debug builds,
  preventing an invalid column from aliasing the following row. Cyclic conversion
  uses Euclidean remainders and rejects empty or unrepresentable dimensions.

- Removed the unused `pathfinding` module and its `PathFinding` BFS helper.
- Removed the `rayon` module and the `rayon` dependency. Parallel iteration is
  driven through Bevy's task pool instead.
- Removed `Coords::FromStr`, `CoordsParseError`, and the `thiserror`
  dependency (unused by gaia-maker).
- Added `AsRef<[T]>`/`AsMut<[T]>` so grid storage can be processed in chunks by
  `bevy_tasks::ParallelSliceMut`, and `Deref`/`DerefMut` to `[T]` plus
  `IntoIterator` for `&Array2d`/`&mut Array2d` so row-major slice iteration is
  available through standard traits.
- Removed `From<(usize, usize)> for Coords`; callers construct `Coords` at the
  boundary instead of narrowing and widening indices. Added flat
  `Index<usize>`/`IndexMut<usize>` for `Array2d`, and `iter_with_idx` walks the
  row-major slice directly.

The serialized layout of `Array2d` and `Coords` is unchanged so existing saves
and benchmark fixtures remain loadable.
