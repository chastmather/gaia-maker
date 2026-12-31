use crate::sim::events::tile::fire::Fire;
use crate::sim::events::{Empty, TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = on_insert_nuclear_explosion)]
pub struct TileNuclearExplosion {
    pub remaining_cycles: usize,
}

pub(crate) struct NuclearExplosionParams {
    default_cycles: usize,
    biomass_burn_ratio: f32,
    aerosol: f32,
}

impl TileEquivalent for TileNuclearExplosion {}

impl TileEventState for TileNuclearExplosion {
    type Transition = Self;
    type Params = NuclearExplosionParams;
    type Persist = Empty;

    const PARAMS: Self::Params = NuclearExplosionParams {
        default_cycles: 10,
        biomass_burn_ratio: 0.04,
        aerosol: 0.0004,
    };

    fn apply(&mut self, tile: &mut Tile, _persist: &mut Self::Persist) -> Result<Self::Transition> {
        // TODO: complete the TileEventState conversion for Settlement component removal.
        tile.aerosol += Self::PARAMS.aerosol;
        self.remaining_cycles = self.remaining_cycles.saturating_sub(1);
        Ok(*self)
    }

    fn is_exhausted(t: &Self::Transition) -> bool {
        t.remaining_cycles == 0
    }
}

impl TileNuclearExplosion {
    pub(crate) fn default_cycles() -> usize {
        <Self as TileEventState>::PARAMS.default_cycles
    }
}

fn on_insert_nuclear_explosion(mut world: DeferredWorld, context: HookContext) {
    world.commands().entity(context.entity).insert(Fire::new(1));
}
