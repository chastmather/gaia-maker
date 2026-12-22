use crate::sim::sim::Sim;
use crate::support::misc::SymmetricalLinearDist;
use crate::terrain::biome::Biome;
use crate::world::Tile;
use bevy::prelude::{In, Query, ResMut};
use rand::RngExt as _;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum InitialCondition {
    Snowball { thickness: (f32, f32) },
}

pub fn apply_initial_condition(
    In(initial_condition): In<InitialCondition>,
    mut sim: ResMut<Sim>,
    mut tiles: Query<&mut Tile>,
) {
    match initial_condition {
        InitialCondition::Snowball { thickness } => {
            for mut tile in &mut tiles {
                let t = 250.0;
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
