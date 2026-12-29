//! Conversions shared by the draw sync systems.
//!
//! Keeping tile-to-world math here lets the systems talk in tile coordinates and
//! visual values instead of repeating `TILE_SIZE`/depth arithmetic. These are
//! local extension traits rather than `From` impls because both `Coords` and
//! `Transform`/`Sprite` are foreign types.
//!
//! REVIEW: new in the uncommitted ECS render-bridge migration. Check the depth
//! constants and icon placement against the previous draw.rs.
use super::*;
use crate::buildings::structure::StructureAttrs;
use crate::civilization::civ::Settlement;
use crate::terrain::biome::{Biome, BiomeAttrs};

use super::terrain::Corner;

use bevy::prelude::*;
use geom::Coords;

impl Corner {
    pub(super) fn offset(self) -> Coords {
        match self {
            Self::SouthWest => Coords(-1, -1),
            Self::NorthWest => Coords(-1, 1),
            Self::NorthEast => Coords(1, 1),
            Self::SouthEast => Coords(1, -1),
        }
    }

    pub(super) fn atlas_index(self, connected: [bool; 3]) -> usize {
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

pub(crate) trait TileWorld {
    fn from_world(world: Vec2) -> Self;
    fn origin(self) -> Transform;
    fn sort_depth(self) -> f32;
    fn center(self, depth: f32) -> Transform;
    fn biome_corner(self, attrs: &BiomeAttrs) -> Transform;
}

pub(super) trait StructureVisuals {
    fn placement(&self) -> Transform;
    fn frame(&self, settlement: Option<&Settlement>, biome: Biome) -> usize;
}

impl StructureVisuals for StructureAttrs {
    fn placement(&self) -> Transform {
        Transform::from_translation(
            (Vec2::new(self.width as f32, self.height as f32) / 2.0).extend(300.0),
        )
    }

    fn frame(&self, settlement: Option<&Settlement>, biome: Biome) -> usize {
        settlement.map_or(0, |s| s.age as usize + if biome.is_sea() { 6 } else { 0 })
    }
}
