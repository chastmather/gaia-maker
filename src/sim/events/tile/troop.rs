use super::*;
use crate::sim::civilization::civ::Age;
use crate::sim::ecology::animal::AnimalId;
use crate::sim::events::{Empty, TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;
use geom::Coords;

#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = on_insert_troop)]
pub struct TileTroop {
    pub id: AnimalId,
    pub age: Age,
    pub dest: Coords,
    pub str: f32,
}

pub(crate) struct TroopParams {
    moved_troop_str_remaing_rate: f32,
}

impl TileEquivalent for TileTroop {}

impl TileEventState for TileTroop {
    type Transition = Self;
    type Params = TroopParams;
    type Persist = Empty;

    const PARAMS: Self::Params = TroopParams {
        moved_troop_str_remaing_rate: 1.0,
    };

    fn apply(
        &mut self,
        _tile: &mut Tile,
        _persist: &mut Self::Persist,
    ) -> Result<Self::Transition> {
        self.str *= Self::PARAMS.moved_troop_str_remaing_rate;
        Ok(*self)
    }

    fn is_exhausted(t: &Self::Transition) -> bool {
        t.str < 0.01
    }
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_troop(_: DeferredWorld, _: HookContext) {}
