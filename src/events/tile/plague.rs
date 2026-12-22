use crate::events::{TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;

#[derive(Component, Clone, Copy, Debug)]
pub struct TilePlague {
    pub target_pop: usize,
}

#[derive(Component, Clone, PartialEq, Debug
//    , Serialize, Deserialize
)]
#[component(on_insert = on_insert_plague)]
#[relationship_target(relationship = Plagued)]
pub struct Plague {
    #[relationship]
    tiles: EntityHashSet,
    /// Weight to choose
    pub w: f32,
    /// Weight to choose when manual
    pub w_manual: f32,
    /// Plague infectivity
    pub infectivity: f32,
    /// Plague distant lethality
    pub distant_infectivity: f32,
    /// Plague lethality
    pub lethality: f32,
    /// Infection limit by elapsed cycles
    pub infection_limit_cycles: u64,
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_plague(_: DeferredWorld, _: HookContext) {}

impl TileEquivalent for Plague {}

#[derive(Component)]
#[relationship(relationship_target = Plague)]
pub struct Plagued(pub Entity);

pub(crate) struct PlagueParams {
    spread_base_prob: f32,
    base_lethality_speed: f32,
}

impl TileEventState for Plague {
    type Transition = bool;

    type Params = PlagueParams;

    type Persist = TilePlague;

    const PARAMS: Self::Params = PlagueParams {
        spread_base_prob: 0.2,
        base_lethality_speed: 0.01,
    };

    fn apply(
        &mut self,
        _tile: &mut Tile,
        _persist: &mut Self::Persist,
    ) -> Result<Self::Transition> {
        // TODO: complete the TileEventState conversion against the Settlement component.
        todo!("structure is now a Settlement component");
    }

    fn is_exhausted(cured: &Self::Transition) -> bool {
        *cured
    }
}
