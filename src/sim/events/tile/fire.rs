use crate::sim::climate::atmosphere::Offgassing;
use crate::sim::events::{TileEquivalent, TileEventState};
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;
use rand::RngExt;

#[derive(Component)]
#[component(on_insert = on_insert_fire)]
pub(crate) struct Fire {
    remaining_cycles: usize,
}

impl Fire {
    pub(crate) fn new(remaining_cycles: usize) -> Self {
        Self { remaining_cycles }
    }
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_fire(_: DeferredWorld, _: HookContext) {}

pub(crate) struct FireParams {
    fire_burn_ratio: f32,
    biomass_density_to_mass: f32,
    biomass_at_fire_extinction_range: (f32, f32),
    fire_aerosol: f32,
}

impl TileEquivalent for Fire {}

impl TileEventState for Fire {
    type Params = FireParams;
    const PARAMS: Self::Params = FireParams {
        fire_burn_ratio: 0.2,
        biomass_density_to_mass: 1.0,
        fire_aerosol: 0.002,
        biomass_at_fire_extinction_range: (0.25, 0.1),
    };
    type Persist = Offgassing;

    fn apply(&mut self, tile: &mut Tile, persist: &mut Offgassing) -> Result<(f32, f32)> {
        let Tile { biomass, .. } = tile;
        *biomass -= *biomass * Self::PARAMS.fire_burn_ratio;
        let mass = Self::PARAMS.biomass_density_to_mass * (*biomass * Self::PARAMS.fire_burn_ratio);

        *persist += Offgassing::from_burned(mass);

        let extinction_biomass = rand::rng().sample(crate::support::misc::ConstantDist::from(
            Self::PARAMS.biomass_at_fire_extinction_range,
        ));
        // TODO: complete the TileEventState conversion for fire's component and aerosol effects.
        let _ = Self::PARAMS.fire_aerosol;
        Ok((*biomass, extinction_biomass))
    }

    type Transition = (f32, f32);

    fn is_exhausted((b, eb): &Self::Transition) -> bool {
        b <= eb
    }
}
