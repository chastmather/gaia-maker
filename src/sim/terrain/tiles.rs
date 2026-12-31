//! Canonical tile components and their spatial relationships.
use super::*;
use crate::sim::climate::heat_transfer::ClimateState;
use crate::world::{AirTemperature, Planet, PlanetMap, SeaTemperature, Tile};
use bevy::ecs::template::{SceneEntityReference, TemplateContext};
use bevy::prelude::*;
use bevy::scene::{ResolveContext, ResolveSceneError, ResolvedScene};
use geom::{Coords, CyclicMode, Direction};

/// Canonical map coordinate of a [`Tile`] entity.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct TileCoords {
    coords: Coords,
    lat_long: (f32, f32),
}

impl TileCoords {
    pub fn coords(&self) -> Coords {
        self.coords
    }

    pub fn lat_long(&self) -> (f32, f32) {
        self.lat_long
    }

    pub fn lat(&self) -> f32 {
        self.lat_long.0
    }

    pub fn long(&self) -> f32 {
        self.lat_long.1
    }
}

/// Adjacent canonical tile entities indexed in `Direction::EIGHT_DIRS` order.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileNeighbors([Option<Entity>; 8]);

pub struct NeighborIter {
    inner: std::array::IntoIter<Option<Entity>, 8>,
    remaining: usize,
}

impl Iterator for NeighborIter {
    type Item = Entity;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let entity = self.inner.by_ref().flatten().next()?;
        self.remaining -= 1;
        Some(entity)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl ExactSizeIterator for NeighborIter {
    #[inline]
    fn len(&self) -> usize {
        self.remaining
    }
}

impl std::iter::FusedIterator for NeighborIter {}

impl TileNeighbors {
    #[inline]
    pub fn iter(&self) -> NeighborIter {
        let remaining = self.0.iter().flatten().count();
        NeighborIter {
            inner: self.0.into_iter(),
            remaining,
        }
    }

    pub(crate) fn directions(&self) -> impl Iterator<Item = (Direction, Entity)> {
        Direction::EIGHT_DIRS
            .into_iter()
            .zip(self.0)
            .filter_map(|(dir, entity)| entity.map(|e| (dir, e)))
    }

    pub fn get(&self, direction: Direction) -> Option<Entity> {
        self.directions()
            .find_map(|(dir, e)| (dir == direction).then_some(e))
    }

    pub fn cardinal(&self) -> impl Iterator<Item = Entity> {
        self.directions()
            .filter_map(|(dir, e)| (dir.hdir.is_none() || dir.vdir.is_none()).then_some(e))
    }
}

struct TileReference(SceneEntityReference);

impl Scene for TileReference {
    fn resolve(
        self,
        _context: &mut ResolveContext,
        scene: &mut ResolvedScene,
    ) -> core::result::Result<(), ResolveSceneError> {
        scene.entity_references.push(self.0);
        Ok(())
    }
}

struct TileNeighborsTemplate([Option<SceneEntityReference>; 8]);

impl Template for TileNeighborsTemplate {
    type Output = TileNeighbors;

    fn build_template(&self, context: &mut TemplateContext) -> Result<Self::Output> {
        let slots = self.0;
        Ok(TileNeighbors(slots.map(|reference| {
            reference.map(|reference| context.get_entity(reference))
        })))
    }

    fn clone_template(&self) -> Self {
        Self(self.0)
    }
}

fn tile_reference(index: usize) -> SceneEntityReference {
    SceneEntityReference::new((file!(), line!() as usize, column!() as usize), index, 0)
}

fn tile_scene(
    coords: TileCoords,
    tile: Tile,
    neighbors: TileNeighborsTemplate,
    reference: SceneEntityReference,
) -> impl Scene {
    bsn! {
        @{ TileReference(reference) }
        coords
        ClimateState
        tile
        AirTemperature
        SeaTemperature
        ~{ neighbors }
    }
}

/// Build one canonical tile entity scene per map tile.
pub(crate) fn tile_scenes(map: PlanetMap<Tile>, planet: &Planet) -> impl SceneList + use<> {
    let size = map.sides();
    map.into_iter()
        .enumerate()
        .map(|(index, tile)| {
            let p = Coords::from_index_size(index, size);
            let mut neighbors = [None; 8];
            for (slot, direction) in neighbors.iter_mut().zip(Direction::EIGHT_DIRS) {
                *slot = CyclicMode::X
                    .convert_coords(size, p + direction.as_coords())
                    .map(|q| tile_reference(q.1 as usize * size.0 + q.0 as usize));
            }
            let coords = TileCoords {
                coords: p,
                lat_long: planet.calc_lat_long(p),
            };
            tile_scene(
                coords,
                tile,
                TileNeighborsTemplate(neighbors),
                tile_reference(index),
            )
        })
        .collect::<Vec<_>>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::entity::EntityIndex;

    #[test]
    fn neighbors_yields_all_occupied_entries() {
        fn test_ns(app: &mut App, f: impl Fn(usize) -> bool) -> TileNeighbors {
            app.world_mut().spawn_batch([(); 8]);
            TileNeighbors(std::array::from_fn(|n| {
                f(n).then_some(Entity::from_index(
                    EntityIndex::from_raw_u32(n as u32).unwrap(),
                ))
            }))
        }
        let mut app = crate::build();
        let evens = |n: usize| (n % 2) == 0;
        let odds = |n| !evens(n);
        let app = &mut app;

        let ns_even = test_ns(app, evens);
        let ns_odd = test_ns(app, odds);

        assert_eq!(ns_even.iter().len(), 4);
        assert_eq!(ns_odd.iter().len(), 4);
    }
}
