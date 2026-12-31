use crate::sim::civilization::civ::Settlement;
use crate::sim::ecology::animal::AnimalId;
use bevy::prelude::*;
use bevy::prelude::{Commands, Query};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExodusEvent {
    pub id: AnimalId,
}

struct ExodusParams {
    base_prob: f32,
    tech_level_threshold: f32,
    pop_threshold: f32,
    settlement_prob: f32,
    settlement_cycles: usize,
}

const EXODUS_PARAMS: ExodusParams = ExodusParams {
    base_prob: 0.4,
    tech_level_threshold: 2750.0,
    pop_threshold: 2_000_000.0,
    settlement_prob: 0.02,
    settlement_cycles: 300,
};

pub fn delete_civ(
    In(civ_id): In<AnimalId>,
    settlements: Query<(bevy::ecs::world::FilteredEntityRef, &Settlement)>,
    mut commands: Commands,
) {
    for (tile, settlement) in &settlements {
        if settlement.id == civ_id {
            commands.entity(tile.id()).remove::<Settlement>();
        }
    }
}
