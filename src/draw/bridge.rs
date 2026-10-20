//! Temporary adapter for the legacy `Planet` resource.
//!
//! Keep all presentation reads of `Planet` here so this adapter can be removed
//! when simulation storage is migrated. Consumers only need tile components
//! and `SeaLevel`; inserting a tile drives its attached visual observers.

use super::{PlanetView, SeaLevel, TerrainNeighborhood, TilePosition, convert::TileWorld};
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
struct PublishPlanet(Entity);

impl PlanetBridgePlugin {
    fn attach(on: On<Add<PlanetView>>, mut commands: Commands) {
        commands
            .entity(on.entity)
            .observe(Self::publish)
            .trigger(PublishPlanet);
    }

    fn request(roots: Query<Entity, With<PlanetView>>, mut commands: Commands) {
        for root in &roots {
            commands.trigger(PublishPlanet(root));
        }
    }

    fn publish(
        on: On<PublishPlanet>,
        planet: Res<Planet>,
        roots: Query<(Option<&ViewArea>, Option<&Children>), With<PlanetView>>,
        range: Res<InScreenTileRange>,
        tiles: Query<&TilePosition>,
        mut sea_level: ResMut<SeaLevel>,
        mut commands: Commands,
    ) {
        let Ok((previous, children)) = roots.get(on.0) else {
            return;
        };
        sea_level.set_if_neq(SeaLevel(planet.water.sea_level));
        let area = ViewArea {
            from: range.from,
            to: range.to,
            size: planet.map.sides(),
        };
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
        if previous == Some(&area) {
            for child in children.into_iter().flatten() {
                let Ok(position) = tiles.get(*child) else {
                    continue;
                };
                if let Some(snapshot) = snapshot(position.pos) {
                    commands.entity(*child).insert(snapshot);
                }
            }
        } else {
            commands
                .entity(on.0)
                .despawn_children()
                .insert(area)
                .with_children(|parent| {
                    if area.from.0 > area.to.0 || area.from.1 > area.to.1 || area.size.1 == 0 {
                        return;
                    }
                    let from = Coords(area.from.0, area.from.1.max(0));
                    let to = Coords(area.to.0, area.to.1.min(area.size.1 as i32 - 1));
                    if from.1 > to.1 {
                        return;
                    }
                    for pos in RectIter::new(from, to) {
                        if let Some(snapshot) = snapshot(pos) {
                            parent.spawn((TilePosition { pos }, pos.origin(), snapshot));
                        }
                    }
                });
        }
    }
}

/// View-scoped bounds, including dimensions so planet replacement rebuilds coverage.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
struct ViewArea {
    from: Coords,
    to: Coords,
    size: (usize, usize),
}
