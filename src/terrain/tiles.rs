//! Canonical tile components and their spatial relationships.
use crate::climate::heat_transfer::ClimateState;
use crate::world::{Planet, PlanetMap, Tile};
use bevy::prelude::*;
use geom::Array2d;
use geom::Coords;
use geom::{CyclicMode, Direction};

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

/// Resolve the wrapped grid once, before the first simulation step.
pub fn spawn_tiles(In(map): In<PlanetMap<Tile>>, mut commands: Commands, planet: Res<Planet>) {
    let size = map.sides();
    let entities = Array2d::from_fn(size.0, size.1, |_| commands.spawn_empty().id());
    for ((p, &entity), tile) in entities.iter_with_idx().zip(map) {
        commands.entity(entity).insert((
            TileCoords {
                coords: p,
                lat_long: planet.calc_lat_long(p),
            },
            ClimateState::new(tile.temp),
            tile,
            TileNeighbors(Direction::EIGHT_DIRS.map(|dir| {
                CyclicMode::X
                    .convert_coords(size, p + dir.as_coords())
                    .map(|q| entities[q])
            })),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::load_planet_assets;
    use crate::climate::atmosphere::{AtmoParams, Atmosphere};
    use crate::climate::water::{Water, WaterParams};
    use crate::sim::new::StartParams;
    use crate::sim::simulation::SimulationPlugin;
    use crate::terrain::biome::Biome;
    use crate::world::AttrMap;
    use bevy::ecs::entity::EntityIndex;

    struct RainfallTest;

    impl Plugin for RainfallTest {
        fn build(&self, app: &mut App) {
            let mut assets = load_planet_assets();
            let start = StartParams {
                size: (16, 8),
                ..assets.world().resource::<StartParams>().clone()
            };
            let planet = Planet {
                cycles: 0,
                size: start.size,
                basics: start.basics.clone(),
                atmo: Atmosphere::new(
                    &start.atmo,
                    assets.world().resource::<AtmoParams>().mol_per_atm,
                ),
                water: Water::new(start.water_volume),
                space_buildings: default(),
                reports: default(),
                plague_count: 0,
            };
            let mut map: PlanetMap<Tile> =
                Array2d::new(start.size.0, start.size.1, Tile::default()).into();
            map[Coords(0, 0)].vapor = 8.0;
            let mut water = assets.world_mut().remove_resource::<WaterParams>().unwrap();
            water.n_loop_vapor_calc = 1;
            water.vapor_loss_ratio = 0.0;
            water.vapor_diffusion_factor = 1.0;
            app.add_plugins(SimulationPlugin)
                .insert_resource(planet)
                .insert_resource(water)
                .insert_resource(assets.world_mut().remove_resource::<AttrMap<Biome>>().unwrap())
                .add_systems(Startup, mark_west_neighbor)
                .add_systems(Update, crate::climate::water::sim_advance_rainfall_calc)
                .add_systems(PostUpdate, verify_rainfall);
            app.world_mut()
                .run_system_cached_with(spawn_tiles, map)
                .unwrap();
        }
    }

    #[derive(Component)]
    struct West;

    fn mark_west_neighbor(tiles: Query<(&TileCoords, &TileNeighbors)>, mut commands: Commands) {
        let (_, neighbors) = tiles.iter().find(|(p, _)| p.coords == Coords(0, 0)).unwrap();
        commands
            .entity(neighbors.get(Direction::W).unwrap())
            .insert(West);
    }

    fn verify_rainfall(
        planet: Res<Planet>,
        tiles: Query<(&TileCoords, &TileNeighbors, &Tile, Has<West>)>,
    ) {
        let (w, h) = planet.sides();
        assert_eq!(tiles.iter().count(), w * h);
        for (coords, neighbors, tile, west) in &tiles {
            let Coords(x, y) = coords.coords;
            let pole = y == 0 || y == h as i32 - 1;
            assert_eq!(neighbors.iter().len(), if pole { 5 } else { 8 });
            assert_eq!(neighbors.cardinal().count(), if pole { 3 } else { 4 });
            assert_eq!(west, x == w as i32 - 1 && y == 0);
            let expected = match (x, y) {
                (0, 0) => 8.0,
                (1, 0) | (0, 1) => 4.0,
                _ if west => 4.0,
                _ => 0.0,
            };
            assert_eq!(tile.vapor, expected, "vapor at {x}, {y}");
        }
    }

    #[test]
    fn rainfall_crosses_the_seam_once_and_stops_at_the_poles() {
        App::new().add_plugins(RainfallTest).update();
    }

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
        let mut app = App::new();
        let evens = |n: usize| (n % 2) == 0;
        let odds = |n| !evens(n);
        let app = &mut app;

        let ns_even = test_ns(app, evens);
        let ns_odd = test_ns(app, odds);

        assert_eq!(ns_even.iter().len(), 4);
        assert_eq!(ns_odd.iter().len(), 4);
    }
}
