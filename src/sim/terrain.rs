use super::*;

pub mod biome;
pub mod initial_conditions;
pub mod map_generator;
pub mod par;
mod render;
mod tiles;

pub(crate) use tiles::{TileCoords, TileNeighbors, tile_scenes};

pub(crate) struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        biome::assets(app);
        map_generator::assets(app);
        app.init_resource::<biome::Forestation>();
    }
}
