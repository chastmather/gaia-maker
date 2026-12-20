use bevy::prelude::{In, Res, ResMut};
use rand::RngExt as _;

use super::{Biome, InitialCondition, Params, Sim, Tiles, misc::SymmetricalLinearDist};

pub fn apply_initial_condition(
    In(initial_condition): In<InitialCondition>,
    mut sim: ResMut<Sim>,
    _params: Res<Params>,
    mut tiles: Tiles,
) {
    match initial_condition {
        InitialCondition::Snowball { thickness } => {
            for p in tiles.iter_idx() {
                let t = 250.0;
                let mut tile = tiles.get_mut(p);
                if tile.biome.is_land() {
                    tile.biome = Biome::IceSheet;
                } else {
                    tile.biome = Biome::SeaIce;
                    tile.sea_temp = t;
                }
                tile.ice = sim.rng.sample(SymmetricalLinearDist::from(thickness));
                tile.temp = t;
                tile.vapor = 0.0;
            }
        }
    }
}
