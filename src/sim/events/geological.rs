use crate::{
    sim::Sim,
    sim::civilization::civ::Settlement,
    sim::climate::{
        atmosphere::{GasKind, Offgassing},
        water::WaterParams,
    },
    sim::events::{TileEquivalent, TileEventState},
    sim::terrain::{TileNeighbors, biome::Biome},
    world::{Animals, Planet, Tile},
};
use bevy::{ecs::world::FilteredEntityRef, math::FloatPow, prelude::*};
use derive_more::From;
use rand::RngExt;
use rand::seq::IteratorRandom;

#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct VolcanicEffect {
    pub entity: Entity,
    power: Power,
    pub is_center: bool,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Eruption {
    remaining_cycles: usize,
    power: Power,
    sea_level: i32,
}

pub fn apply_eruption_effects(
    eruptions: Query<(Entity, &Eruption, &TileNeighbors)>,
    mut commands: Commands,
) {
    for (entity, eruption, neighbors) in &eruptions {
        if Eruption::is_exhausted(eruption) {
            continue;
        }
        commands.trigger(VolcanicEffect {
            entity,
            power: eruption.power,
            is_center: true,
        });
        for neighbor in neighbors.iter() {
            commands.trigger(VolcanicEffect {
                entity: neighbor,
                power: eruption.power,
                is_center: false,
            });
        }
    }
}

pub(crate) fn observe_eruption_effect(
    on: On<VolcanicEffect>,
    water: Res<WaterParams>,
    mut sim: ResMut<Sim>,
    mut tiles: Query<(&mut Tile, &mut Offgassing, &mut Animals)>,
    mut commands: Commands,
) -> Result {
    let (mut tile, mut offgassing, mut animals) = tiles.get_mut(on.entity)?;
    commands.entity(on.entity).remove::<Settlement>();
    animals.0.clear();
    if on.is_center {
        return Ok(());
    }

    let height_above_sea_level = water.height(&tile);

    let sampled_deposition = on.power.sample_deposition(&mut sim.rng, &ERUPTION_PARAMS);
    on.power.apply_to_tile(
        &mut tile,
        &mut offgassing,
        false,
        height_above_sea_level,
        sampled_deposition,
    );
    Ok(())
}

pub fn insert_random_eruption(
    planet: Res<Planet>,
    water: Res<WaterParams>,
    mut sim: ResMut<Sim>,
    mut reference_power: Local<Option<f32>>,
    tiles: Query<FilteredEntityRef, With<Tile>>,
    mut commands: Commands,
) {
    let default_geothermal_power = *reference_power.get_or_insert_with(|| {
        #[derive(serde::Deserialize)]
        struct Reference {
            identity: crate::world::PlanetIdentity,
        }
        crate::sim::new::read_start::<Reference>()
            .identity
            .geothermal_power
    });
    if sim
        .rng
        .random_bool(planet.eruption_probability(default_geothermal_power))
        && let Some(tile) = tiles.iter().choose(&mut sim.rng)
    {
        let state =
            sim.volcanic_eruption_tile_event(&planet, &water, default_geothermal_power, false);
        commands.entity(tile.id()).insert(state);
    }
}

#[derive(From, Clone, Copy, Debug)]
struct Power(f32);

impl Power {
    fn burn_mass(self, tile: &mut Tile, params: &EruptionParams) -> f32 {
        tile.burn_biomass(self.burn_ratio(params)) * params.biomass_density_to_mass
    }

    fn apply_to_tile(
        self,
        tile: &mut Tile,
        offgassing: &mut Offgassing,
        is_center: bool,
        height_above_sea_level: i32,
        sampled_deposition: i32,
    ) {
        let params = &ERUPTION_PARAMS;
        let release_ratio = params.carbon_release_ratio;
        let burned_mass = self.burn_mass(tile, params);

        tile.scorch_to_rock();
        tile.release_burned_carbon(burned_mass, release_ratio, offgassing);
        tile.bury_carbon(burned_mass, release_ratio);
        tile.add_uplift(self.deposition(sampled_deposition, is_center, height_above_sea_level));
        if is_center {
            tile.add_aerosol(self.to_aerosol(params));
            offgassing.add_gas(GasKind::CarbonDioxide, self.carbon_release(params));
        }
    }

    fn carbon_release(self, params: &EruptionParams) -> f32 {
        params.carbon_dioxide * self.0.squared()
    }

    ///Ratio of units of Biomass combusted per unit power => determines biomass consumed and released as atmospheric carbon
    fn burn_ratio(self, params: &EruptionParams) -> f32 {
        (params.burn_ratio * self.0).clamp(0.0, 1.0)
    }

    fn to_aerosol(self, params: &EruptionParams) -> f32 {
        params.aerosol * self.0
    }

    fn sample_deposition<R: rand::Rng + ?Sized>(self, rng: &mut R, params: &EruptionParams) -> i32 {
        use rand::RngExt;
        let (start, end) = params.deposition;
        rng.random_range(start..end)
    }

    fn deposition(self, sampled: i32, is_center: bool, height_above_sea_level: i32) -> i32 {
        let deposition = sampled * self.0 as i32;
        let deposition = if is_center {
            deposition * 2
        } else {
            deposition
        };
        // 100x falloff above 10K meters
        // TODO: better model of volcanic deposition?
        if height_above_sea_level < 10_000 {
            deposition
        } else {
            deposition / 100
        }
    }
}

pub(crate) struct EruptionParams {
    biomass_density_to_mass: f32,
    burn_ratio: f32,
    carbon_release_ratio: f32,
    aerosol: f32,
    carbon_dioxide: f32,
    deposition: (i32, i32),
    probability: f64,
    cycles: (usize, usize),
    power: (f32, f32),
    artificial_power: (f32, f32),
}

const ERUPTION_PARAMS: EruptionParams = EruptionParams {
    biomass_density_to_mass: 1.0,
    burn_ratio: 0.01,
    carbon_release_ratio: 0.9,
    aerosol: 0.0005,
    carbon_dioxide: 0.5,
    deposition: (1, 3),
    probability: 0.004,
    cycles: (10, 40),
    power: (0.2, 1.0),
    artificial_power: (20.0, 40.0),
};

impl Eruption {
    fn height_above_sea_level(&self, tile: &Tile) -> i32 {
        tile.height - self.sea_level
    }
}

impl TileEquivalent for Eruption {}

impl TileEventState for Eruption {
    type Transition = Self;
    type Params = EruptionParams;
    type Persist = Offgassing;

    const PARAMS: Self::Params = ERUPTION_PARAMS;

    fn apply(&mut self, tile: &mut Tile, persist: &mut Self::Persist) -> Result<Self::Transition> {
        self.remaining_cycles = self.remaining_cycles.saturating_sub(1);
        let sampled_deposition = self.power.sample_deposition(&mut rand::rng(), &Self::PARAMS);
        let height_above_sea_level = self.height_above_sea_level(tile);
        self.power.apply_to_tile(
            tile,
            persist,
            true,
            height_above_sea_level,
            sampled_deposition,
        );
        Ok(*self)
    }

    fn is_exhausted(t: &Self::Transition) -> bool {
        t.remaining_cycles == 0
    }
}

impl Tile {
    fn scorch_to_rock(&mut self) {
        if self.biome.is_land() && !self.is_desert() {
            self.biome = Biome::Rock;
        }
    }

    fn burn_biomass(&mut self, ratio: f32) -> f32 {
        let burned = self.biomass * ratio;
        self.biomass -= burned;
        burned
    }

    fn release_burned_carbon(
        &mut self,
        burned_mass: f32,
        release_ratio: f32,
        offgassing: &mut Offgassing,
    ) {
        *offgassing += Offgassing::from_burned(burned_mass * release_ratio);
    }

    fn bury_carbon(&mut self, burned_mass: f32, release_ratio: f32) {
        self.buried_carbon += burned_mass * (1.0 - release_ratio);
    }

    fn add_uplift(&mut self, uplift: i32) {
        self.height += uplift;
    }

    fn add_aerosol(&mut self, aerosol: f32) {
        self.aerosol += aerosol;
    }
}

impl Sim {
    pub fn volcanic_eruption_tile_event(
        &mut self,
        planet: &Planet,
        water: &WaterParams,
        default_geothermal_power: f32,
        artificial: bool,
    ) -> Eruption {
        let power_range = if artificial {
            ERUPTION_PARAMS.artificial_power
        } else {
            ERUPTION_PARAMS.power
        };
        let sampled_power = self.rng.random_range(power_range.0..power_range.1);
        let power = Power(planet.scaled_geothermal_power(sampled_power, default_geothermal_power));
        let (cycle_start, cycle_end) = ERUPTION_PARAMS.cycles;
        let remaining_cycles = self.rng.random_range(cycle_start..cycle_end);

        Eruption {
            remaining_cycles,
            power,
            sea_level: water.bulk.sea_level,
        }
    }
}

impl Planet {
    fn relative_geothermal_power(&self, default_geothermal_power: f32) -> f32 {
        self.identity.geothermal_power / default_geothermal_power
    }

    fn scaled_geothermal_power(&self, sampled_power: f32, default_geothermal_power: f32) -> f32 {
        sampled_power * self.relative_geothermal_power(default_geothermal_power)
    }

    fn eruption_probability(&self, default_geothermal_power: f32) -> f64 {
        let relative_power = self.relative_geothermal_power(default_geothermal_power);
        ((relative_power.log10() as f64 + 1.0) * ERUPTION_PARAMS.probability).clamp(0.0, 1.0)
    }
}
