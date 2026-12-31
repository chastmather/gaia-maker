use super::*;
use crate::{
    sim::{Sim, terrain::biome::Biome},
    support::misc::SymmetricalLinearDist,
    world::{AirTemperature, SeaTemperature, Tile},
};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[non_exhaustive]
pub enum InitialCondition {
    Snowball { thickness: (f32, f32) },
}

/// Buried carbon placement from `initial_buried_carbon` in
/// `assets/start_planets/*.start_planet.ron`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct InitialBuriedCarbon {
    pub n_spot: (usize, usize),
    pub mass: (f32, f32),
    pub radius: (usize, usize),
    pub scattering: f32,
}

pub fn apply_initial_condition(
    In(initial_condition): In<InitialCondition>,
    mut sim: ResMut<Sim>,
    mut tiles: Query<(&mut Tile, &mut AirTemperature, &mut SeaTemperature)>,
) {
    match initial_condition {
        InitialCondition::Snowball { thickness } => {
            for (mut tile, mut air, mut sea) in &mut tiles {
                if tile.biome.is_land() {
                    tile.biome = Biome::IceSheet;
                } else {
                    tile.biome = Biome::SeaIce;
                    sea.set_from_kelvin(250);
                }
                tile.ice = sim.rng.sample(SymmetricalLinearDist::from(thickness));
                air.set_from_kelvin(250);
            }
        }
    }
}
