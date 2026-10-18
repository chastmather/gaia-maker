//! Conversions shared by the draw sync systems.
//!
//! Keeping tile-to-world math here lets the systems talk in tile coordinates and
//! visual values instead of repeating `TILE_SIZE`/depth arithmetic. These are
//! local extension traits rather than `From` impls because both `Coords` and
//! `Transform`/`Sprite` are foreign types.
//!
//! REVIEW: new in the uncommitted ECS render-bridge migration. Check the depth
//! constants and icon placement against the previous draw.rs.

use crate::{assets::LoadedTexture, planet::*};
use bevy::prelude::*;
use geom::Coords;

pub(super) trait TileWorld {
    fn origin(self) -> Transform;
    fn center(self, depth: f32) -> Transform;
    fn biome_corner(self, attrs: &BiomeAttrs) -> Transform;
}

impl TileWorld for Coords {
    fn origin(self) -> Transform {
        Transform::from_translation(
            (Vec2::new(self.0 as f32, self.1 as f32) * TILE_SIZE).extend(0.0),
        )
    }

    fn center(self, depth: f32) -> Transform {
        let origin = self.origin().translation.truncate();
        Transform::from_translation((origin + Vec2::splat(TILE_SIZE / 2.0)).extend(depth))
    }

    fn biome_corner(self, attrs: &BiomeAttrs) -> Transform {
        let offset = Vec2::new(((self.0 + 1) / 2) as f32, ((self.1 + 1) / 2) as f32);
        Transform::from_translation(
            ((offset + Vec2::splat(0.5)) * PIECE_SIZE).extend(attrs.z / 10.0),
        )
    }
}

pub(super) trait StructureVisuals {
    fn placement(&self, row: i32) -> Transform;
    fn frame(&self, settlement: Option<&Settlement>, aquatic: bool, monochrome: bool) -> usize;
}

impl StructureVisuals for StructureAttrs {
    fn placement(&self, row: i32) -> Transform {
        Transform::from_translation(
            (Vec2::new(self.width as f32, self.height as f32) / 2.0)
                .extend(300.0 - row as f32 / 256.0),
        )
    }

    fn frame(&self, settlement: Option<&Settlement>, aquatic: bool, monochrome: bool) -> usize {
        let index = settlement.map_or(0, |s| s.age as usize + if aquatic { 6 } else { 0 });
        index + if monochrome { self.columns } else { 0 }
    }
}

pub(super) trait TextureVisuals {
    fn sprite(&self, index: usize) -> Sprite;
    fn icon_placement(&self, parent_depth: f32) -> Transform;
}

impl TextureVisuals for LoadedTexture {
    fn sprite(&self, index: usize) -> Sprite {
        Sprite::from_atlas_image(
            self.image.clone(),
            TextureAtlas {
                index,
                layout: self.layout.clone(),
            },
        )
    }

    fn icon_placement(&self, parent_depth: f32) -> Transform {
        Transform::from_translation(
            ((Vec2::new(self.width as f32, self.height as f32) - Vec2::splat(TILE_SIZE)) / 2.0)
                .extend(410.0 - parent_depth),
        )
    }
}
