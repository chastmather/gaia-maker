//! Terrain rendering: corner sprites and biome layer selection.
use super::*;
use crate::draw::TILE_SIZE;
use crate::sim::terrain::biome::{Biome, BiomeAttrs};
use crate::world::AttrMap;

use bevy::prelude::*;
use geom::{Coords, Direction};
use strum::IntoEnumIterator;

const PIECE_SIZE: f32 = TILE_SIZE / 2.0;

/// A two-tile halo: each adjacent corner sample depends on its own neighbors.
/// `None` marks a position beyond a pole, which connects when selecting corners.
#[derive(Component, Clone, PartialEq, Eq)]
struct TerrainNeighborhood(pub [[Option<Biome>; 5]; 5]);

impl TerrainNeighborhood {
    fn biome(&self, offset: Coords) -> Option<Biome> {
        self.0[(offset.1 + 2) as usize][(offset.0 + 2) as usize]
    }

    pub(crate) fn contains(&self, offset: Coords, biome: Biome, biomes: &AttrMap<Biome>) -> bool {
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
struct TerrainLayer(Biome);

impl TerrainLayer {
    fn batch() -> impl Iterator<Item = impl Scene> {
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
enum Corner {
    #[default]
    SouthWest,
    NorthWest,
    NorthEast,
    SouthEast,
}

impl Corner {
    fn offset(self) -> Coords {
        match self {
            Self::SouthWest => Coords(-1, -1),
            Self::NorthWest => Coords(-1, 1),
            Self::NorthEast => Coords(1, 1),
            Self::SouthEast => Coords(1, -1),
        }
    }

    fn atlas_index(self, connected: [bool; 3]) -> usize {
        let shape = match connected {
            [true, true, true] => 0,
            [true, false, _] => 1,
            [false, true, _] => 2,
            [false, false, _] => 3,
            [true, true, false] => 4,
        };
        let (x, y) = match self {
            Self::SouthWest => (0, 1),
            Self::NorthWest => (0, 0),
            Self::NorthEast => (1, 0),
            Self::SouthEast => (1, 1),
        };
        (shape % 3) * 2 + x + ((shape / 3) * 2 + y) * 6
    }
}

#[derive(Component, Clone, Copy, Default)]
#[require(Sprite, Transform, Visibility)]
struct TerrainPiece(Corner);

trait TerrainCorner {
    fn biome_corner(self, attrs: &BiomeAttrs) -> Transform;
}

impl TerrainCorner for Coords {
    fn biome_corner(self, attrs: &BiomeAttrs) -> Transform {
        let offset = Vec2::new(((self.0 + 1) / 2) as f32, ((self.1 + 1) / 2) as f32);
        Transform::from_translation(
            ((offset + Vec2::splat(0.5)) * PIECE_SIZE).extend(attrs.z / 10.0),
        )
    }
}
