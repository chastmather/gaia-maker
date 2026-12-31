use crate::sim::events::{Empty, TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = on_insert_aerosol_injection)]
pub(crate) struct AerosolInjection {
    pub remaining_cycles: usize,
}

pub(crate) struct AerosolParams {
    default_cycles: usize,
    per_cycle: f32,
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_aerosol_injection(_: DeferredWorld, _: HookContext) {}

impl TileEquivalent for AerosolInjection {}

impl TileEventState for AerosolInjection {
    type Transition = Self;

    type Params = AerosolParams; //default number of cycles

    type Persist = Empty; // TODO: Does anything other than a tile produce aerosol? If so promote to Component

    const PARAMS: Self::Params = Self::Params {
        default_cycles: 40,
        per_cycle: 0.002,
    };

    fn apply(&mut self, tile: &mut Tile, _: &mut Self::Persist) -> Result<Self::Transition> {
        let AerosolParams { per_cycle, .. } = Self::PARAMS;
        tile.aerosol += per_cycle;
        self.remaining_cycles -= 1;
        Ok(*self)
    }

    fn is_exhausted(t: &Self::Transition) -> bool {
        t.remaining_cycles == 0
    }
}
