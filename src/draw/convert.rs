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

pub(crate) trait TileWorld {
    fn from_world(world: Vec2) -> Self;
    fn origin(self) -> Transform;
    fn sort_depth(self) -> f32;
    fn center(self, depth: f32) -> Transform;
}
