use super::misc::ConstantDist;
use super::*;
use bevy::prelude::{Res, ResMut};
use rand::RngExt;

pub fn advance(mut planet: ResMut<Planet>, mut sim: ResMut<Sim>, params: Res<Params>) {
    sim.war_counter.clear();
    planet
        .map
        .iter_mut()
        .filter(|t| !t.tile_events.0.is_empty())
        .for_each(|tile| {
            if !matches!(tile.structure, Some(Structure::Settlement(_))) {
                tile.tile_events.retain(|te| !te.is_settlement_event());
            }

            let (mut o2, mut co2) = (0.0, 0.0);
            let mut aerosol = planet.atmo.aerosol;

            if let Some(TileEvent::BlackDust { remaining_cycles }) =
                tile.tile_events.find_mut(TileEventKind::BlackDust)
            {
                let rainfall = tile.rainfall;
                let remaining_cycles_decrease =
                    (rainfall / params.event.black_dust_decrease_by_rainfall) as usize + 1;
                if *remaining_cycles < remaining_cycles_decrease {
                    tile.tile_events.remove(TileEventKind::BlackDust);
                } else {
                    *remaining_cycles -= remaining_cycles_decrease;
                }
            }

            if let Some(TileEvent::AerosolInjection { remaining_cycles }) =
                tile.tile_events.find_mut(TileEventKind::AerosolInjection)
            {
                *remaining_cycles -= 1;
                if *remaining_cycles == 0 {
                    tile.tile_events.remove(TileEventKind::AerosolInjection);
                }
                aerosol += params.event.aerosol_injection_amount;
            }

            if let Some(TileEvent::SolarRay { remaining_cycles }) =
                tile.tile_events.find_mut(TileEventKind::SolarRay)
            {
                sim.new_achievements.insert(Achievement::PlanetSculpting);
                *remaining_cycles -= 1;
                if *remaining_cycles == 0 {
                    tile.tile_events.remove(TileEventKind::SolarRay);
                }
                if matches!(tile.structure, Some(Structure::Settlement(_))) {
                    tile.structure = None;
                }
                tile.animal = [None; AnimalSize::LEN];

                let burned_biomass = sim.biomass_density_to_mass() * tile.biomass;
                tile.biomass = 0.0;
                (o2, co2) = planet.atmo.to_o2_and_co2(burned_biomass);
                aerosol += params.event.solar_ray_aerosol;

                if tile.biome.is_land() {
                    let d: i32 = sim.rng.random_range(std::ops::Range {
                        start: params.event.solar_ray_digging.0,
                        end: params.event.solar_ray_digging.1,
                    });
                    tile.height = (tile.height - d).max(0);
                    planet.add_solar_ray_gases(&mut sim, &params);
                    let burned_buried_carbon =
                        params.event.solar_ray_buried_carbon_burn_ratio * tile.buried_carbon;
                    tile.buried_carbon -= burned_buried_carbon;
                    (o2, co2) = planet.atmo.to_o2_and_co2(burned_buried_carbon);
                    tile.biome = Biome::Rock;
                } else {
                    planet.water.water_volume -= params.event.solar_ray_ocean_vaporization;
                    tile.biome = Biome::Ocean;
                }
            }

            if let Some(TileEvent::War {
                i: id, offence_str, ..
            }) = tile.tile_events.find_mut(TileEventKind::War)
            {
                if let Some(Structure::Settlement(settlement)) = &mut tile.structure {
                    let (damage, finished) =
                        super::war::exec_combat(&mut settlement.str, offence_str, &params);
                    settlement.pop = (settlement.pop
                        - Population::from(
                            damage * params.event.coef_pop_decrease_by_combat_damage,
                        ))
                    .max(Population::default());
                    *sim.war_counter.entry(*id).or_default() += 1;
                    if finished {
                        settlement.change_state_after_bad_event(&mut sim, &params);
                        tile.tile_events.remove(TileEventKind::War);
                    }
                } else {
                    tile.tile_events.remove(TileEventKind::War);
                }
            }

            if let Some(TileEvent::NuclearExplosion { remaining_cycles }) =
                tile.tile_events.find_mut(TileEventKind::NuclearExplosion)
            {
                let biomass = tile.biomass;
                let burned_biomass = biomass * params.event.nuclear_explosion_biomass_burn_ratio;
                let biomass = biomass - burned_biomass;
                tile.biomass = biomass;
                let burned_biomass = sim.biomass_density_to_mass();
                (o2, co2) = planet.atmo.to_o2_and_co2(burned_biomass);
                aerosol += params.event.nuclear_explosion_aerosol;

                if matches!(tile.structure, Some(Structure::Settlement(_))) {
                    tile.structure = None;
                }
                tile.animal = [None; AnimalSize::LEN];
                *remaining_cycles -= 1;
                if *remaining_cycles == 0 {
                    tile.tile_events.remove(TileEventKind::NuclearExplosion);
                }
            }
            planet.atmo.add(GasKind::Oxygen, o2);
            planet.atmo.add(GasKind::CarbonDioxide, co2);
            planet.atmo.aerosol += aerosol;
        });
}

impl Planet {
    fn add_solar_ray_gases(&mut self, sim: &mut ResMut<'_, Sim>, params: &Res<'_, Params>) {
        for (kind, mass) in &params.event.solar_ray_gases {
            let random_range = params.event.solar_ray_gases_random_range;
            let r = sim.rng.sample(random_range);
            self.atmo.add(*kind, *mass * r);
        }
    }
}

pub fn cause_tile_event(
    planet: &mut Planet,
    p: Coords,
    kind: TileEventKind,
    sim: &mut Sim,
    params: &Params,
    events: &mut Events,
) -> bool {
    let event = match kind {
        TileEventKind::Fire => {
            if let Some(Structure::Settlement(settlement)) = &mut planet.map[p].structure
                && settlement.pop > Population::from(1000.0)
            {
                sim.new_achievements.insert(Achievement::HeavenlyFire);
            }
            TileEvent::Fire
        }
        TileEventKind::BlackDust => TileEvent::BlackDust {
            remaining_cycles: params.event.black_dust_cycles,
        },
        TileEventKind::AerosolInjection => TileEvent::AerosolInjection {
            remaining_cycles: params.event.aerosol_injection_cycles,
        },
        TileEventKind::Plague => {
            if let Some(Structure::Settlement(_)) = &mut planet.map[p].structure {
                super::plague::cause_plague(planet, params, p, events);
            }
            return false;
        }
        TileEventKind::VolcanicEruption => sim.volcanic_eruption_tile_event(planet, params, true),
        TileEventKind::SolarRay => TileEvent::SolarRay {
            remaining_cycles: params.event.solar_ray_cycles,
        },
        _ => unreachable!(),
    };

    planet.map[p].tile_events.insert(event);
    true
}

pub(super) fn advance_vehicle(
    planet: ResMut<Planet>,
    sim: ResMut<Sim>,
    cache: Res<CycleCache>,
    params: Res<Params>,
    civs: Res<Civs>,
) {
    let mut moved_vehicles = Vec::new();
    let moved_counter_max = planet.map.sides().0 as u16;

    for p_prev in planet.map.iter_idx() {
        let Some(TileEvent::Vehicle {
            kind,
            id,
            age,
            direction,
            moved_counter,
        }) = planet.map[p_prev]
            .tile_events
            .find(TileEventKind::Vehicle)
            .copied()
        else {
            continue;
        };

        planet.map[p_prev].tile_events.remove(TileEventKind::Vehicle);

        let moved_counter = moved_counter + 1;
        if moved_counter > moved_counter_max {
            continue;
        }
        let dy = if sim.rng.sample(params.event.vehicle_ns_move_prob) {
            direction.1
        } else {
            0
        };
        let Some(p) = sim.convert_p_cyclic(p_prev + (direction.0 as i32, dy as i32)) else {
            continue;
        };
        if planet.map[p].structure.is_some() {
            continue;
        }

        let animal_attr = &params.animals[&id];
        let civ_sum_values = sim.civ_sum.get_mut(id);

        if !animal_attr.habitat.match_biome(planet.map[p].biome) {
            if kind == VehicleKind::Ship && planet.map[p].biome != Biome::Ocean {
                continue;
            }

            moved_vehicles.push((
                p,
                TileEvent::Vehicle {
                    kind,
                    id,
                    age,
                    direction,
                    moved_counter,
                },
            ));
            civ_sum_values.total_pop_prev += 1.0;
            civ_sum_values.n_moving += 1;
        } else {
            // Build settlement if habitable

            // Check by pop growth control
            let pop_growth_control = civs
                .iter()
                .find_map(|civ| (civ.id == id).then_some(civ.civ_control.pop_growth))
                .unwrap_or_default() as f64
                / 100.0;

            if rand::rng().random_bool((1.0 - pop_growth_control).clamp(0.0, 1.0)) {
                continue;
            }

            let cap_animal = super::animal::calc_cap_by_atmo_temp(
                planet,
                p,
                animal_attr,
                params,
                params.sim.civ_temp_bonus[age],
            );
            if cache.settlement_cr[p]
                < params.sim.base_settlement_spreading_threshold
                    * (planet.map[p].fertility / 100.0)
                    * cap_animal
                    * params.event.vehicle_settlement_penalty
            {
                planet.map[p].structure = Some(Structure::Settlement(Settlement {
                    id,
                    pop: params.sim.settlement_init_pop[age],
                    age,
                    ..Default::default()
                }));
            } else if kind == VehicleKind::AirPlane {
                moved_vehicles.push((
                    p,
                    TileEvent::Vehicle {
                        kind,
                        id,
                        age,
                        direction,
                        moved_counter,
                    },
                ));
                civ_sum_values.total_pop_prev += 1.0;
                civ_sum_values.n_moving += 1;
            }
        }
    }

    for (p, vehicle) in moved_vehicles {
        planet.map[p].tile_events.insert(vehicle);
    }
}

impl TileEvent {
    pub fn is_settlement_event(&self) -> bool {
        matches!(
            self,
            Self::War { .. } | Self::Decadence { .. } | Self::Plague { .. } | Self::Exodus { .. }
        )
    }
}
