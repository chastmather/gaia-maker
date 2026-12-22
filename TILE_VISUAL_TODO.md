# TODO: Tile visual relationship

Link each canonical tile to its phantom sprite/view root with a bespoke Bevy
relationship, not `ChildOf`/`Children`.

- [ ] Define a relationship target on the canonical tile (collection form:
      `EntityHashSet`, or `Vec`/`EntityVec` if iteration order matters). Horizontal
      wrapping can create multiple phantom sprites per canonical tile; a
      single-`Entity` target would silently unlink earlier sprites.
- [ ] Put the relationship component on each phantom sprite/view root with a
      single `Entity` pointing at its canonical tile.
- [ ] Keep the phantom's own unwrapped position/transform and its `ChildOf` under
      the view hierarchy for placement and visibility. The relationship only
      provides canonical identity, refresh lookup, and lifecycle linkage.
- [ ] Decide lifetime ownership: use `linked_spawn` if despawning a canonical
      tile should despawn its phantoms, otherwise leave phantom cleanup to the
      view/state despawn path.
- [ ] Drive tile refreshes from the canonical tile's relationship target instead
      of scanning `TileEntities`/view positions.
