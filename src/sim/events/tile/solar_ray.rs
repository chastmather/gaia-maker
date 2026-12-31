use crate::sim::climate::atmosphere::{GasKind, Offgassing};
use crate::sim::events::{TileEquivalent, TileEventState};
use crate::sim::terrain::biome::Biome;
use crate::world::Tile;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::prelude::*;
use rand::RngExt;
use std::ops::Range;

#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = on_insert_solar_ray)]
pub struct SolarRay {
    pub remaining_cycles: usize,
}

pub(crate) struct SolarRayParams {
    default_cycles: usize,
    biomass_density_to_mass: f32,
    aerosol: f32,
    digging: std::ops::Range<i32>,
    gases: [(GasKind, f32); 4],
    gases_random_range: (f32, f32),
    buried_carbon_burn_ratio: f32,
    ocean_vaporization: f32,
}

impl TileEquivalent for SolarRay {}

impl TileEventState for SolarRay {
    type Transition = Self;
    type Params = SolarRayParams;
    type Persist = Offgassing;

    const PARAMS: Self::Params = SolarRayParams {
        default_cycles: 8,
        biomass_density_to_mass: 1.0,
        aerosol: 0.008,
        digging: Range { end: 30, start: 5 },
        gases: [
            (GasKind::Oxygen, 8000.0),
            (GasKind::Nitrogen, 100.0),
            (GasKind::CarbonDioxide, 200.0),
            (GasKind::Argon, 100.0),
        ],
        gases_random_range: (0.5, 1.5),
        buried_carbon_burn_ratio: 0.08,
        ocean_vaporization: 4.0e12,
    };

    fn apply(&mut self, tile: &mut Tile, persist: &mut Self::Persist) -> Result<Self::Transition> {
        self.remaining_cycles = self.remaining_cycles.saturating_sub(1);
        // TODO: complete the TileEventState conversion for Settlement component removal.

        *persist += Offgassing::from_burned(tile.biomass * Self::PARAMS.biomass_density_to_mass);
        tile.aerosol += Self::PARAMS.aerosol;

        tile.biomass = 0.0;

        if tile.biome.is_land() {
            let d: i32 = rand::rng().random_range(Self::PARAMS.digging).max(tile.height);
            debug_assert!(tile.height >= d);
            tile.height -= d;

            let burned_carbon = Self::PARAMS.buried_carbon_burn_ratio * tile.buried_carbon;

            tile.buried_carbon -= burned_carbon;
            *persist += Offgassing::from_burned(burned_carbon);
            //TODO: something more interesting
            tile.biome = Biome::Rock;
        } else {
            tile.biome = Biome::Ocean;
        }
        Ok(*self)
    }

    fn is_exhausted(t: &Self::Transition) -> bool {
        t.remaining_cycles == 0
    }
}

// TODO: complete the tile event conversion; the on-insert hook is stubbed.
fn on_insert_solar_ray(_: DeferredWorld, _: HookContext) {}

// pub fn observe_solar_ray(
//     on: On<TileSolarRayEvent>,
//     mut solar_rays: Query<&mut TileSolarRay>,
//     params: Res<Params>,
//     mut commands: Commands,
// ) {
//     if let Ok(mut event) = solar_rays.get_mut(on.entity) {
//         event.remaining_cycles = event.remaining_cycles.saturating_sub(1);
//         if event.remaining_cycles == 0 {
//             commands.entity(on.entity).remove::<TileSolarRay>();
//         }
//     } else {
//         commands.entity(on.entity).insert(TileSolarRay {
//             remaining_cycles: params.event.solar_ray_cycles,
//         });
//     }
// }

// impl Planet {
//     pub(crate) fn add_solar_ray_gases(&mut self, sim: &mut Sim, params: &Params) {
//         for (kind, mass) in &params.event.solar_ray_gases {
//             let random_range = params.event.solar_ray_gases_random_range;
//             let r = sim.rng.sample(random_range);
//             self.atmo.add(*kind, *mass * r);
//         }
//     }
// }
