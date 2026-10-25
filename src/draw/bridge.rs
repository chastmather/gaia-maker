//! Temporary adapter for the legacy `Planet` resource.
//!
//! Keep all presentation reads of `Planet` here so this adapter can be removed
//! when simulation storage is migrated. Consumers only need tile components
//! and `SeaLevel`; inserting a tile drives its attached visual observers.

use super::{PlanetView, TerrainNeighborhood, TilePosition, convert::TileWorld};
use crate::{GameState, GameSystemSet, planet::Planet, screen::InScreenTileRange};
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
                    .run_if(in_state(GameState::InGame).and_then(
                        resource_changed::<Planet>.or_eager(resource_changed::<InScreenTileRange>),
                    ))
                    .in_set(PublishTiles)
                    .in_set(GameSystemSet::Draw),
            );
    }
}

#[derive(EntityEvent)]
struct PublishPlanet {
    #[event_target]
    entity: Entity,
    refresh_tiles: bool,
}

impl PlanetBridgePlugin {
    fn attach(on: On<Add<PlanetView>>, mut commands: Commands) {
        commands
            .entity(on.entity)
            .observe(Self::publish)
            .trigger(|entity| PublishPlanet {
                entity,
                refresh_tiles: true,
            });
    }

    fn request(
        roots: Query<Entity, With<PlanetView>>,
        planet: Res<Planet>,
        mut commands: Commands,
    ) {
        for root in &roots {
            commands.trigger(PublishPlanet {
                entity: root,
                refresh_tiles: planet.is_changed(),
            });
        }
    }

    fn publish(
        on: On<PublishPlanet>,
        planet: Res<Planet>,
        roots: Query<(Option<&ViewArea>, Option<&Children>), With<PlanetView>>,
        range: Res<InScreenTileRange>,
        tiles: Query<&TilePosition>,
        mut commands: Commands,
    ) {
        let Ok((previous, children)) = roots.get(on.entity) else {
            return;
        };
        // sea_level.set_if_neq(SeaLevel(planet.water.sea_level));
        let size = planet.map.sides();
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
        if previous == Some(&area) && !on.refresh_tiles {
            return;
        }
        // Preserve unwrapped positions for placement; only map lookup wraps.
        let snapshot = |pos: Coords| {
            CyclicMode::X.convert_coords(area.size, pos).map(|canonical| {
                let neighborhood = TerrainNeighborhood(std::array::from_fn(|y| {
                    std::array::from_fn(|x| {
                        CyclicMode::X
                            .convert_coords(area.size, canonical + (x as i32 - 2, y as i32 - 2))
                            .map(|neighbor| planet.map[neighbor].biome)
                    })
                }));
                (planet.map[canonical].clone(), neighborhood)
            })
        };
        if previous.is_some() && on.refresh_tiles {
            for child in children.into_iter().flatten() {
                let Ok(position) = tiles.get(*child) else {
                    continue;
                };
                if let Some(snapshot) = snapshot(position.pos) {
                    commands.entity(*child).insert(snapshot);
                }
            }
        }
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
                        if let Some(snapshot) = snapshot(pos) {
                            let canonical = CyclicMode::X.convert_coords(size, pos).unwrap();
                            parent.spawn((TilePosition { pos, canonical }, pos.origin(), snapshot));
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
