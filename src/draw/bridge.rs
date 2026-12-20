//! Retained tile view construction from the canonical tile entity index.

use super::{PlanetView, TerrainNeighborhood, TilePosition, convert::TileWorld};
use crate::{
    GameState, GameSystemSet,
    planet::{Planet, Tile, TileEntities},
    screen::InScreenTileRange,
};
use bevy::{ecs::schedule::SystemCondition, prelude::*};
use geom::{Coords, CyclicMode, RectIter};

pub(super) struct PlanetBridgePlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct PublishTiles;

impl Plugin for PlanetBridgePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InScreenTileRange>()
            .add_observer(Self::attach)
            .add_systems(
                Update,
                Self::request
                    .run_if(
                        in_state(GameState::InGame).and_then(
                            resource_changed::<Planet>
                                .or_eager(resource_changed::<InScreenTileRange>)
                                .or_eager(resource_changed::<TileEntities>),
                        ),
                    )
                    .in_set(PublishTiles)
                    .in_set(GameSystemSet::Draw),
            );
    }
}

#[derive(EntityEvent)]
struct PublishPlanet {
    #[event_target]
    entity: Entity,
}

impl PlanetBridgePlugin {
    fn attach(on: On<Add<PlanetView>>, mut commands: Commands) {
        commands
            .entity(on.entity)
            .observe(Self::publish)
            .trigger(|entity| PublishPlanet { entity });
    }

    fn request(roots: Query<Entity, With<PlanetView>>, mut commands: Commands) {
        for root in &roots {
            commands.trigger(PublishPlanet { entity: root });
        }
    }

    fn publish(
        on: On<PublishPlanet>,
        planet: Res<Planet>,
        roots: Query<Option<&ViewArea>, With<PlanetView>>,
        range: Res<InScreenTileRange>,
        index: Res<TileEntities>,
        canonical_tiles: Query<&Tile>,
        mut commands: Commands,
    ) {
        let Ok(previous) = roots.get(on.entity) else {
            return;
        };
        // sea_level.set_if_neq(SeaLevel(planet.water.sea_level));
        let size = planet.sides();
        if previous.is_some_and(|previous| previous.size != size) {
            commands.entity(on.entity).despawn_children();
        }
        let previous = previous.filter(|previous| previous.size == size);
        let mut area = ViewArea {
            from: Coords(0, 0),
            to: Coords(size.0 as i32 - 1, size.1 as i32 - 1),
            size,
        };
        // Keep the entire map and any horizontal copies already created.
        // Camera motion never removes tiles; Bevy culls their offscreen sprites.
        if let Some(previous) = previous {
            area.from.0 = previous.from.0;
            area.to.0 = previous.to.0;
        }
        if range.from.0 <= range.to.0 && range.from.1 <= range.to.1 {
            area.from.0 = area.from.0.min(range.from.0);
            area.to.0 = area.to.0.max(range.to.0);
        }
        if previous == Some(&area) {
            return;
        }
        // Preserve unwrapped positions for placement; only map lookup wraps.
        let neighborhood = |pos: Coords| {
            let canonical = CyclicMode::X.convert_coords(area.size, pos)?;
            Some(TerrainNeighborhood(std::array::from_fn(|y| {
                std::array::from_fn(|x| {
                    CyclicMode::X
                        .convert_coords(area.size, canonical + (x as i32 - 2, y as i32 - 2))
                        .and_then(|neighbor| index.entity(neighbor))
                        .and_then(|entity| canonical_tiles.get(entity).ok().map(|tile| tile.biome))
                })
            })))
        };
        if previous != Some(&area) {
            let columns = previous.map_or([(area.from.0, area.to.0), (1, 0)], |previous| {
                [
                    (area.from.0, previous.from.0 - 1),
                    (previous.to.0 + 1, area.to.0),
                ]
            });
            commands.entity(on.entity).insert(area).with_children(|parent| {
                if size.0 == 0 || size.1 == 0 {
                    return;
                }
                for (from, to) in columns {
                    if from > to {
                        continue;
                    }
                    for pos in RectIter::new(Coords(from, 0), Coords(to, area.to.1)) {
                        if let Some(neighborhood) = neighborhood(pos) {
                            let canonical = CyclicMode::X.convert_coords(size, pos).unwrap();
                            parent.spawn((
                                TilePosition { pos, canonical },
                                pos.origin(),
                                neighborhood,
                            ));
                        }
                    }
                }
            });
        }
    }
}

/// Retained map bounds, expanded only to accommodate horizontal wrapping.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
struct ViewArea {
    from: Coords,
    to: Coords,
    size: (usize, usize),
}
