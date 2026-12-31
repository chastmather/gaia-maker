use crate::sim::events::{Empty, TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = on_insert_exodus)]
pub struct TileExodus {
    pub remaining_cycles: usize,
}

impl TileEquivalent for TileExodus {}

impl TileEventState for TileExodus {
    type Transition = Self;
    type Params = ();
    type Persist = Empty;

    const PARAMS: Self::Params = ();

    fn apply(
        &mut self,
        _tile: &mut Tile,
        _persist: &mut Self::Persist,
    ) -> Result<Self::Transition> {
        self.remaining_cycles = self.remaining_cycles.saturating_sub(1);
        Ok(*self)
    }

    fn is_exhausted(t: &Self::Transition) -> bool {
        t.remaining_cycles == 0
    }
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_exodus(_: DeferredWorld, _: HookContext) {}
