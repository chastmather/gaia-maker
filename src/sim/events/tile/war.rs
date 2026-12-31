use crate::sim::ecology::animal::AnimalId;
use crate::sim::events::{Empty, TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = on_insert_war)]
pub struct TileWar {
    pub i: usize,
    pub offence_str: f32,
    pub offence: AnimalId,
}

pub(crate) struct WarParams {
    base_combat_speed: f32,
    coef_pop_decrease_by_combat_damage: f32,
}

impl TileEquivalent for TileWar {}

impl TileEventState for TileWar {
    type Transition = bool;
    type Params = WarParams;
    type Persist = Empty;

    const PARAMS: Self::Params = WarParams {
        base_combat_speed: 0.02,
        coef_pop_decrease_by_combat_damage: 0.3,
    };

    fn apply(
        &mut self,
        _tile: &mut Tile,
        _persist: &mut Self::Persist,
    ) -> Result<Self::Transition> {
        // TODO: complete the TileEventState conversion against the Settlement component.
        todo!("structure is now a Settlement component");
    }

    fn is_exhausted(finished: &Self::Transition) -> bool {
        *finished
    }
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_war(_: DeferredWorld, _: HookContext) {}
