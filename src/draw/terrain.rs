//! Terrain observers consume a small biome neighborhood, never simulation storage.
use crate::terrain::biome::Biome;
use crate::world::AttrMap;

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

    pub(super) fn contains(&self, offset: Coords, biome: Biome, biomes: &AttrMap<Biome>) -> bool {
        let Some(own) = self.biome(offset) else {
            return true;
        };
        own == biome
            || (biomes[&biome].z < biomes[&own].z
                && Direction::EIGHT_DIRS
                    .into_iter()
                    .any(|direction| self.biome(offset + direction.as_coords()) == Some(biome)))
    }
}

#[derive(Component, Clone, Default)]
#[require(Transform, Visibility = Visibility::Hidden)]
pub(super) struct TerrainLayer(crate::terrain::biome::Biome);

impl TerrainLayer {
    pub(super) fn batch() -> impl Iterator<Item = impl Scene> {
        Biome::iter().map(|biome| {
            let layer = TerrainLayer(biome);
            let corners = Corner::iter()
                .map(|corner| {
                    let piece = TerrainPiece(corner);
                    bsn! { piece }
                })
                .collect::<Vec<_>>();
            bsn! { layer Children [{corners}] }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, Default)]
pub(super) enum Corner {
    #[default]
    SouthWest,
    NorthWest,
    NorthEast,
    SouthEast,
}

#[derive(Component, Clone, Copy, Default)]
#[require(Sprite, Transform, Visibility)]
pub(super) struct TerrainPiece(Corner);
