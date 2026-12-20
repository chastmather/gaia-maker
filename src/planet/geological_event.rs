use bevy::math::FloatPow;

use super::*;

pub fn advance_geological_event(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    mut tiles: Tiles,
    mut volcanic: Query<&mut TileVolcanicEruption>,
    mut commands: Commands,
) {
    let planet_relative_geo_power =
        planet.basics.geothermal_power / params.default_start_params.basics.geothermal_power;
    let prob = ((planet_relative_geo_power.log10() as f64 + 1.0)
        * params.event.volcanic_eruption_prob.get())
    .clamp(0.0, 1.0);
    if sim.rng.random_bool(prob) {
        let (w, h) = tiles.sides();
        let p = Coords::new(
            sim.rng.random_range(0..w) as i32,
            sim.rng.random_range(0..h) as i32,
        );
        let event = sim.volcanic_eruption_tile_event(&planet, &params, false);
        commands.trigger(TileEvent {
            entity: tiles.entity(p),
            event,
        });
    }

    for p in tiles.iter_idx() {
        let entity = tiles.entity(p);
        let Ok(mut event) = volcanic.get_mut(entity) else {
            continue;
        };
        event.remaining_cycles -= 1;

        if event.remaining_cycles == 0 {
            commands.entity(entity).remove::<TileVolcanicEruption>();
        } else {
            let power = Power(event.power);
            planet.process_each_volcanic_eruption_event(&mut sim, &params, &mut tiles, p, power);
        }
    }
}

impl Planet {
    fn process_each_volcanic_eruption_event(
        &mut self,
        sim: &mut Sim,
        params: &Params,
        tiles: &mut Tiles,
        p_center: Coords,
        power: Power,
    ) {
        let (mut o2, mut co2) = (0., 0.);
        for &d in [Coords(0, 0)].iter().chain(geom::CHEBYSHEV_DISTANCE_1_COORDS) {
            if let Some(p) = sim.convert_p_cyclic(p_center + d) {
                let height_above_sea_level = {
                    let tile = tiles.get(p);
                    tile.height - self.water.sea_level
                };
                let mut tile = tiles.get_mut(p);

                tile.structure = None;
                tile.animal = [None; AnimalSize::LEN];

                if tile.biome.is_land() && !tile.is_desert() {
                    tile.biome = Biome::Rock;
                }

                let biomass = tile.biomass;
                let burned_biomass = biomass * power.burn_ratio(params);
                let biomass = biomass - burned_biomass;
                tile.biomass = biomass;
                let burned_biomass = burned_biomass * sim.biomass_density_to_mass();

                (o2, co2) = self.atmo.to_o2_and_co2(
                    burned_biomass * params.event.volcanic_eruption_carbon_release_ratio,
                );
                tile.buried_carbon +=
                    burned_biomass * (1.0 - params.event.volcanic_eruption_carbon_release_ratio);

                let deposition = sim.rng.sample(params.event.volcanic_deposition) * power.0 as i32;
                //Double deposition at eruption site, 1x deposition at each neighbor
                let deposited = volcanic_spread(p_center, height_above_sea_level, deposition, p);
                tile.height += deposited;
            }
        }

        self.atmo.aerosol += power.to_aerosol(params);
        self.atmo.add(GasKind::Oxygen, o2);
        self.atmo
            .add(GasKind::CarbonDioxide, power.carbon_release(params) + co2);
    }
}

#[derive(From, Clone, Copy, Debug)]
struct Power(f32);

impl Power {
    fn carbon_release(self, params: &Params) -> f32 {
        params.event.volcanic_eruption_carbon_dioxide * self.0.squared()
    }

    ///Ratio of units of Biomass combusted per unit power => determines biomass consumed and released as atmospheric carbon
    fn burn_ratio(self, params: &Params) -> f32 {
        (params.event.volcanic_eruption_burn_ratio * self.0).clamp(0.0, 1.0)
    }

    fn to_aerosol(self, params: &Params) -> f32 {
        params.event.volcanic_eruption_aerosol * self.0
    }
}

fn volcanic_spread(
    p_center: Coords,
    height_above_sea_level: i32,
    deposition: i32,
    p: Coords,
) -> i32 {
    let deposition = if p == p_center {
        2 * deposition
    } else {
        deposition
    };
    // 100x falloff above 10K meters
    // TODO: better model of volcanic deposition?
    let deposited = if height_above_sea_level < 10_000 {
        deposition
    } else {
        deposition / 100
    };
    deposited
}

impl Sim {
    pub fn volcanic_eruption_tile_event(
        &mut self,
        planet: &Planet,
        params: &Params,
        artificial: bool,
    ) -> EventsEnum {
        let planet_relative_geo_power =
            planet.basics.geothermal_power / params.default_start_params.basics.geothermal_power;
        let power_range = if artificial {
            params.event.artificial_volcanic_eruption_power
        } else {
            params.event.volcanic_eruption_power
        };
        let power = self.rng.sample(power_range) * planet_relative_geo_power;
        let cycles_range = params.event.volcanic_eruption_cycles;
        let remaining_cycles = self.rng.sample(cycles_range);

        EventsEnum::VolcanicEruption {
            remaining_cycles,
            power,
        }
    }
}
