//! Terrain observers consume a small biome neighborhood, never simulation storage.

use super::*;
use geom::Direction;
use strum::IntoEnumIterator;

/// A two-tile halo: each adjacent corner sample depends on its own neighbors.
/// `None` marks a position beyond a pole, which connects when selecting corners.
#[derive(Component, Clone, PartialEq, Eq)]
pub(super) struct TerrainNeighborhood(pub [[Option<Biome>; 5]; 5]);

impl TerrainNeighborhood {
    fn biome(&self, offset: Coords) -> Option<Biome> {
        self.0[(offset.1 + 2) as usize][(offset.0 + 2) as usize]
    }

    fn contains(&self, offset: Coords, biome: Biome, params: &Params) -> bool {
        let Some(own) = self.biome(offset) else {
            return true;
        };
        own == biome
            || (params.biomes[&biome].z < params.biomes[&own].z
                && Direction::EIGHT_DIRS
                    .into_iter()
                    .any(|direction| self.biome(offset + direction.as_coords()) == Some(biome)))
    }
}

#[derive(Component)]
#[require(Transform, Visibility, VisualOwner)]
pub(super) struct TerrainLayer(pub Biome);

#[derive(Component)]
struct ActiveTerrain;

impl TerrainLayer {
    pub(super) fn spawn(parent: &mut ChildSpawnerCommands) {
        for biome in Biome::iter() {
            parent.spawn(Self(biome));
        }
    }

    pub(super) fn attach(on: On<Add<Self>>, mut commands: Commands) {
        commands
            .entity(on.entity)
            .observe(Self::sync)
            .observe(Self::activate)
            .observe(Self::deactivate)
            .trigger(RefreshVisual);
    }

    fn sync(
        on: On<RefreshVisual>,
        layers: Query<(&Self, &ChildOf, Has<ActiveTerrain>, Option<&Children>)>,
        neighborhoods: Query<&TerrainNeighborhood>,
        params: Res<Params>,
        mut commands: Commands,
    ) {
        let Ok((layer, parent, active, children)) = layers.get(on.0) else {
            return;
        };
        let Ok(neighborhood) = neighborhoods.get(parent.parent()) else {
            return;
        };
        if neighborhood.contains(Coords(0, 0), layer.0, &params) {
            if !active {
                commands.entity(on.0).insert(ActiveTerrain);
            } else if let Some(children) = children {
                for child in children {
                    commands.trigger(RefreshVisual(*child));
                }
            }
        } else if active {
            commands.entity(on.0).remove::<ActiveTerrain>();
        }
    }

    fn activate(on: On<Add<ActiveTerrain>>, mut commands: Commands) {
        commands.entity(on.entity).with_children(|parent| {
            for corner in Corner::iter() {
                parent.spawn(TerrainPiece(corner));
            }
        });
    }

    fn deactivate(on: On<Remove<ActiveTerrain>>, mut commands: Commands) {
        if on.trigger().new_archetype.is_some() {
            commands.entity(on.entity).despawn_children();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter)]
pub(super) enum Corner {
    SouthWest,
    NorthWest,
    NorthEast,
    SouthEast,
}

#[derive(Component)]
#[require(Sprite)]
pub(super) struct TerrainPiece(pub Corner);

impl TerrainPiece {
    pub(super) fn attach(on: On<Add<Self>>, mut commands: Commands) {
        commands
            .entity(on.entity)
            .observe(Self::sync)
            .trigger(RefreshVisual);
    }

    fn sync(
        on: On<RefreshVisual>,
        pieces: Query<(&Self, &ChildOf)>,
        layers: Query<(&TerrainLayer, &ChildOf)>,
        neighborhoods: Query<&TerrainNeighborhood>,
        params: Res<Params>,
        textures: Res<BiomeTextures>,
        layouts: Res<TextureHandles<Biome>>,
        desaturation: Res<DesaturationMaterialHandle>,
        mut commands: Commands,
    ) {
        let Ok((piece, parent)) = pieces.get(on.0) else {
            return;
        };
        let Ok((layer, parent)) = layers.get(parent.parent()) else {
            return;
        };
        let Ok(neighborhood) = neighborhoods.get(parent.parent()) else {
            return;
        };
        let corner = piece.0;
        let offset = corner.offset();
        let connected = [Coords(offset.0, 0), Coords(0, offset.1), offset]
            .map(|offset| neighborhood.contains(offset, layer.0, &params));
        SpriteVisual::refresh(
            Some(SpriteVisual {
                sprite: Sprite::from_atlas_image(
                    textures.get(layer.0),
                    TextureAtlas {
                        layout: layouts[&layer.0].clone(),
                        index: corner.atlas_index(connected),
                    },
                ),
                transform: corner.offset().biome_corner(&params.biomes[&layer.0]),
                animation: None,
                desaturation: Some(desaturation.0.clone()),
            }),
            commands.entity(on.0),
        );
    }
}
