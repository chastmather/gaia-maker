use crate::sim::events::{Empty, TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = on_insert_black_dust)]
pub(crate) struct BlackDust {
    pub remaining_cycles: usize,
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_black_dust(_: DeferredWorld, _: HookContext) {}

pub(crate) struct BlackDustParams {
    albedo: f32,
    cycles: usize,
    decrease_by_rainfall: f32,
}

const BLACK_DUST_PARAMS: BlackDustParams = BlackDustParams {
    albedo: 0.05,
    cycles: 1000,
    decrease_by_rainfall: 200.0,
};

impl TileEquivalent for BlackDust {}

impl TileEventState for BlackDust {
    type Transition = Self;
    type Params = BlackDustParams;
    type Persist = Empty;

    const PARAMS: Self::Params = BLACK_DUST_PARAMS;

    fn apply(&mut self, tile: &mut Tile, _: &mut Empty) -> Result<Self::Transition> {
        let decrease = tile.rainfall as usize / Self::PARAMS.decrease_by_rainfall as usize + 1;
        self.remaining_cycles = self.remaining_cycles.saturating_sub(decrease);
        Ok(*self)
    }

    fn is_exhausted(t: &Self::Transition) -> bool {
        t.remaining_cycles == 0
    }
}
