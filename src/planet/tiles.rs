//! Authoritative per-tile ECS entities and the spatial index used to address them.

use super::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Commands, Entity, Mut, Query, Res, World};
use std::collections::BTreeMap;

/// Canonical map coordinate of a [`Tile`] entity.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileCoords(pub Coords);

/// Copyable row-major iterator over canonical map coordinates.
#[derive(Clone, Copy, Debug)]
pub struct TileIdxIter {
    w: usize,
    h: usize,
    x: usize,
    y: usize,
}

impl TileIdxIter {
    pub fn new(size: (usize, usize)) -> Self {
        Self {
            w: size.0,
            h: size.1,
            x: 0,
            y: 0,
        }
    }
}

impl Iterator for TileIdxIter {
    type Item = Coords;

    fn next(&mut self) -> Option<Coords> {
        if self.y >= self.h {
            return None;
        }
        let coords = Coords(self.x as i32, self.y as i32);
        self.x += 1;
        if self.x >= self.w {
            self.x = 0;
            self.y += 1;
        }
        Some(coords)
    }
}

/// Spatial index between canonical map coordinates and tile entities.
#[derive(Resource, Default, Clone, Debug)]
pub struct TileEntities {
    size: (usize, usize),
    by_coords: BTreeMap<Coords, Entity>,
    by_entity: FnvHashMap<Entity, Coords>,
}

impl TileEntities {
    pub fn new(size: (usize, usize)) -> Self {
        Self {
            size,
            by_coords: BTreeMap::new(),
            by_entity: FnvHashMap::default(),
        }
    }

    pub fn insert(&mut self, coords: Coords, entity: Entity) {
        if let Some(old) = self.by_coords.insert(coords, entity) {
            self.by_entity.remove(&old);
        }
        self.by_entity.insert(entity, coords);
    }

    pub fn sides(&self) -> (usize, usize) {
        self.size
    }

    pub fn len(&self) -> usize {
        self.by_coords.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_coords.is_empty()
    }

    pub fn in_range(&self, p: Coords) -> bool {
        self.by_coords.contains_key(&p)
    }

    pub fn entity(&self, p: Coords) -> Option<Entity> {
        self.by_coords.get(&p).copied()
    }

    pub fn coords(&self, entity: Entity) -> Option<Coords> {
        self.by_entity.get(&entity).copied()
    }

    pub fn iter_idx(&self) -> TileIdxIter {
        TileIdxIter::new(self.size)
    }

    /// Spawn one canonical tile entity per map coordinate in a world.
    pub fn spawn_in_world(world: &mut World, map: &PlanetMap<Tile>) -> Self {
        let mut index = Self::new(map.sides());
        for (p, tile) in map.iter_with_idx() {
            let entity = world.spawn((TileCoords(p), tile.clone())).id();
            index.insert(p, entity);
        }
        index
    }

    /// Spawn one canonical tile entity per map coordinate through a command buffer.
    pub fn spawn_with_commands(commands: &mut Commands, map: &PlanetMap<Tile>) -> Self {
        let mut index = Self::new(map.sides());
        for (p, tile) in map.iter_with_idx() {
            let entity = commands.spawn((TileCoords(p), tile.clone())).id();
            index.insert(p, entity);
        }
        index
    }

    /// Collect tile components directly from a world.
    pub fn extract_map_world(&self, world: &World) -> PlanetMap<Tile> {
        let (w, h) = self.size;
        let mut map = PlanetMap::from(Array2d::new(w, h, Tile::default()));
        for (p, entity) in &self.by_coords {
            if let Some(tile) = world.get::<Tile>(*entity) {
                map[*p] = tile.clone();
            }
        }
        map
    }
}

/// Tile access parameter backed by the canonical tile entities.
#[derive(SystemParam)]
pub struct Tiles<'w, 's> {
    index: Res<'w, TileEntities>,
    query: Query<'w, 's, &'static mut Tile>,
}

impl<'w, 's> Tiles<'w, 's> {
    pub fn sides(&self) -> (usize, usize) {
        self.index.sides()
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub fn in_range(&self, p: Coords) -> bool {
        self.index.in_range(p)
    }

    pub fn entity(&self, p: Coords) -> Entity {
        self.index
            .entity(p)
            .unwrap_or_else(|| panic!("no tile entity at {p}"))
    }

    pub fn try_entity(&self, p: Coords) -> Option<Entity> {
        self.index.entity(p)
    }

    pub fn coords(&self, entity: Entity) -> Option<Coords> {
        self.index.coords(entity)
    }

    pub fn get(&self, p: Coords) -> &Tile {
        let entity = self.entity(p);
        self.query
            .get(entity)
            .unwrap_or_else(|e| panic!("no tile component at {p}: {e}"))
    }

    pub fn get_mut(&mut self, p: Coords) -> Mut<'_, Tile> {
        let entity = self.entity(p);
        self.query
            .get_mut(entity)
            .unwrap_or_else(|e| panic!("no tile component at {p}: {e}"))
    }

    pub fn iter_idx(&self) -> TileIdxIter {
        self.index.iter_idx()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tile> + '_ {
        let size = self.index.sides();
        (0..size.0 * size.1).map(move |i| self.get(Coords::from_index_size(i, size)))
    }

    pub fn to_map(&self) -> PlanetMap<Tile> {
        let (w, h) = self.index.sides();
        let mut map = PlanetMap::from(Array2d::new(w, h, Tile::default()));
        for p in self.index.iter_idx() {
            map[p] = self.get(p).clone();
        }
        map
    }
}
