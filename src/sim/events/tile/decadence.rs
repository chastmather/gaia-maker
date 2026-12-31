use crate::sim::events::{Empty, TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = on_insert_decadence)]
pub struct Decadence {
    pub cured: bool,
}

pub(crate) struct DecadenceParams {
    probability: f64,
    pop_threshold: f32,
    cycles: (usize, usize),
    interval_cycles: (usize, usize),
    infectivity: f64,
}

const DECADENCE_PARAMS: DecadenceParams = DecadenceParams {
    probability: 1.0e-6,
    pop_threshold: 0.1,
    cycles: (2000, 4000),
    interval_cycles: (3000, 4000),
    infectivity: 0.2,
};

impl TileEquivalent for Decadence {}

impl TileEventState for Decadence {
    type Transition = Self;
    type Params = DecadenceParams;
    type Persist = Empty;

    const PARAMS: Self::Params = DECADENCE_PARAMS;

    fn apply(
        &mut self,
        _tile: &mut Tile,
        _persist: &mut Self::Persist,
    ) -> Result<Self::Transition> {
        // TODO: complete the TileEventState conversion against the Settlement component.
        todo!("structure is now a Settlement component");
    }

    fn is_exhausted(t: &Self::Transition) -> bool {
        t.cured
    }
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_decadence(_: DeferredWorld, _: HookContext) {}
