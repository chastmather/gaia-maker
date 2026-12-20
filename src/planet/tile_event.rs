use super::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Commands, Query};
use rand::RngExt;

/// Read-only view of the persistent event components on canonical tile entities.
#[derive(SystemParam)]
pub struct TileEventsView<'w, 's> {
    pub fire: Query<'w, 's, &'static TileFire>,
    pub black_dust: Query<'w, 's, &'static TileBlackDust>,
    pub aerosol_injection: Query<'w, 's, &'static TileAerosolInjection>,
    pub plague: Query<'w, 's, &'static TilePlague>,
    pub vehicle: Query<'w, 's, &'static TileVehicle>,
    pub decadence: Query<'w, 's, &'static TileDecadence>,
    pub war: Query<'w, 's, &'static TileWar>,
    pub nuclear_explosion: Query<'w, 's, &'static TileNuclearExplosion>,
    pub troop: Query<'w, 's, &'static TileTroop>,
    pub exodus: Query<'w, 's, &'static TileExodus>,
    pub volcanic_eruption: Query<'w, 's, &'static TileVolcanicEruption>,
    pub solar_ray: Query<'w, 's, &'static TileSolarRay>,
}

impl TileEventsView<'_, '_> {
    pub fn has(&self, entity: Entity, kind: TileEventKind) -> bool {
        match kind {
            TileEventKind::Fire => self.fire.get(entity).is_ok(),
            TileEventKind::BlackDust => self.black_dust.get(entity).is_ok(),
            TileEventKind::AerosolInjection => self.aerosol_injection.get(entity).is_ok(),
            TileEventKind::Plague => self.plague.get(entity).is_ok(),
            TileEventKind::Vehicle => self.vehicle.get(entity).is_ok(),
            TileEventKind::Decadence => self.decadence.get(entity).is_ok(),
            TileEventKind::War => self.war.get(entity).is_ok(),
            TileEventKind::NuclearExplosion => self.nuclear_explosion.get(entity).is_ok(),
            TileEventKind::Troop => self.troop.get(entity).is_ok(),
            TileEventKind::Exodus => self.exodus.get(entity).is_ok(),
            TileEventKind::VolcanicEruption => self.volcanic_eruption.get(entity).is_ok(),
            TileEventKind::SolarRay => self.solar_ray.get(entity).is_ok(),
        }
    }

    pub fn has_blocker(&self, entity: Entity) -> bool {
        self.fire.get(entity).is_ok()
            || self.black_dust.get(entity).is_ok()
            || self.war.get(entity).is_ok()
            || self.nuclear_explosion.get(entity).is_ok()
            || self.volcanic_eruption.get(entity).is_ok()
            || self.solar_ray.get(entity).is_ok()
            || self.plague.get(entity).is_ok_and(|plague| !plague.cured)
    }

    pub fn has_settlement_event(&self, entity: Entity) -> bool {
        self.war.get(entity).is_ok()
            || self.decadence.get(entity).is_ok()
            || self.plague.get(entity).is_ok()
            || self.exodus.get(entity).is_ok()
    }

    pub fn has_vehicle_or_troop(&self, entity: Entity) -> bool {
        self.vehicle.get(entity).is_ok() || self.troop.get(entity).is_ok()
    }

    pub fn has_exodus(&self, entity: Entity) -> bool {
        self.exodus.get(entity).is_ok()
    }

    pub fn has_fire_or_nuclear(&self, entity: Entity) -> bool {
        self.fire.get(entity).is_ok() || self.nuclear_explosion.get(entity).is_ok()
    }

    pub fn plague_count(&self) -> usize {
        self.plague.iter().count()
    }

    pub fn events(&self, entity: Entity) -> Vec<EventsEnum> {
        let mut events = Vec::new();
        if self.fire.get(entity).is_ok() {
            events.push(EventsEnum::Fire);
        }
        if let Ok(event) = self.black_dust.get(entity) {
            events.push(EventsEnum::BlackDust {
                remaining_cycles: event.remaining_cycles,
            });
        }
        if let Ok(event) = self.aerosol_injection.get(entity) {
            events.push(EventsEnum::AerosolInjection {
                remaining_cycles: event.remaining_cycles,
            });
        }
        if let Ok(event) = self.plague.get(entity) {
            events.push(EventsEnum::Plague {
                i: event.i,
                cured: event.cured,
                target_pop: event.target_pop,
            });
        }
        if let Ok(event) = self.vehicle.get(entity) {
            events.push(EventsEnum::Vehicle {
                kind: event.kind,
                id: event.id,
                age: event.age,
                direction: event.direction,
                moved_counter: event.moved_counter,
            });
        }
        if let Ok(event) = self.decadence.get(entity) {
            events.push(EventsEnum::Decadence { cured: event.cured });
        }
        if let Ok(event) = self.war.get(entity) {
            events.push(EventsEnum::War {
                i: event.i,
                offence_str: event.offence_str,
                offence: event.offence,
            });
        }
        if let Ok(event) = self.nuclear_explosion.get(entity) {
            events.push(EventsEnum::NuclearExplosion {
                remaining_cycles: event.remaining_cycles,
            });
        }
        if let Ok(event) = self.troop.get(entity) {
            events.push(EventsEnum::Troop {
                id: event.id,
                age: event.age,
                dest: event.dest,
                str: event.str,
            });
        }
        if let Ok(event) = self.exodus.get(entity) {
            events.push(EventsEnum::Exodus {
                remaining_cycles: event.remaining_cycles,
            });
        }
        if let Ok(event) = self.volcanic_eruption.get(entity) {
            events.push(EventsEnum::VolcanicEruption {
                remaining_cycles: event.remaining_cycles,
                power: event.power,
            });
        }
        if let Ok(event) = self.solar_ray.get(entity) {
            events.push(EventsEnum::SolarRay {
                remaining_cycles: event.remaining_cycles,
            });
        }
        events
    }
}

pub fn advance(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    params: Res<Params>,
    mut tiles: Tiles,
    fire: Query<&TileFire>,
    mut black_dust: Query<&mut TileBlackDust>,
    mut aerosol_injection: Query<&mut TileAerosolInjection>,
    mut war: Query<&mut TileWar>,
    mut nuclear: Query<&mut TileNuclearExplosion>,
    mut solar_ray: Query<&mut TileSolarRay>,
    mut commands: Commands,
) {
    sim.war_counter.clear();
    for p in tiles.iter_idx() {
        let entity = tiles.entity(p);
        let has_settlement = matches!(tiles.get(p).structure, Some(Structure::Settlement(_)));
        if !has_settlement {
            commands
                .entity(entity)
                .remove::<TileWar>()
                .remove::<TileDecadence>()
                .remove::<TilePlague>()
                .remove::<TileExodus>();
        }

        let (mut o2, mut co2) = (0.0, 0.0);
        let mut aerosol = 0.0;

        if fire.get(entity).is_ok() {
            commands.trigger(TileEvent {
                entity,
                event: EventsEnum::Fire,
            });
        }

        if let Ok(mut event) = black_dust.get_mut(entity) {
            let rainfall = tiles.get(p).rainfall;
            let remaining_cycles_decrease =
                (rainfall / params.event.black_dust_decrease_by_rainfall) as usize + 1;
            if event.remaining_cycles < remaining_cycles_decrease {
                commands.entity(entity).remove::<TileBlackDust>();
            } else {
                event.remaining_cycles -= remaining_cycles_decrease;
            }
        }

        if let Ok(mut event) = aerosol_injection.get_mut(entity) {
            event.remaining_cycles -= 1;
            if event.remaining_cycles == 0 {
                commands.entity(entity).remove::<TileAerosolInjection>();
            }
            aerosol += params.event.aerosol_injection_amount;
        }

        if let Ok(mut event) = solar_ray.get_mut(entity) {
            sim.new_achievements.insert(Achievement::PlanetSculpting);
            event.remaining_cycles -= 1;
            if event.remaining_cycles == 0 {
                commands.entity(entity).remove::<TileSolarRay>();
            }
            let mut tile = tiles.get_mut(p);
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

        if let Ok(mut event) = war.get_mut(entity) {
            let mut finished = false;
            let mut war_id = None;
            {
                let mut tile = tiles.get_mut(p);
                if let Some(Structure::Settlement(settlement)) = &mut tile.structure {
                    let (damage, done) = super::war::exec_combat(
                        &mut settlement.str,
                        &mut event.offence_str,
                        &params,
                    );
                    settlement.pop = (settlement.pop
                        - Population::from(
                            damage * params.event.coef_pop_decrease_by_combat_damage,
                        ))
                    .max(Population::default());
                    war_id = Some(event.i);
                    if done {
                        settlement.change_state_after_bad_event(&mut sim, &params);
                        finished = true;
                    }
                } else {
                    finished = true;
                }
            }
            if let Some(id) = war_id {
                *sim.war_counter.entry(id).or_default() += 1;
            }
            if finished {
                commands.entity(entity).remove::<TileWar>();
            }
        }

        if let Ok(mut event) = nuclear.get_mut(entity) {
            let mut tile = tiles.get_mut(p);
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
            event.remaining_cycles -= 1;
            if event.remaining_cycles == 0 {
                commands.entity(entity).remove::<TileNuclearExplosion>();
            }
        }
        planet.atmo.add(GasKind::Oxygen, o2);
        planet.atmo.add(GasKind::CarbonDioxide, co2);
        planet.atmo.aerosol += aerosol;
    }
}

impl Planet {
    fn add_solar_ray_gases(&mut self, sim: &mut Sim, params: &Params) {
        for (kind, mass) in &params.event.solar_ray_gases {
            let random_range = params.event.solar_ray_gases_random_range;
            let r = sim.rng.sample(random_range);
            self.atmo.add(*kind, *mass * r);
        }
    }
}

pub fn cause_tile_event(
    planet: &mut Planet,
    tiles: &Tiles,
    p: Coords,
    kind: TileEventKind,
    sim: &mut Sim,
    params: &Params,
    events: &mut Events,
    commands: &mut Commands,
) -> bool {
    let event = match kind {
        TileEventKind::Fire => {
            if let Some(Structure::Settlement(settlement)) = &tiles.get(p).structure
                && settlement.pop > Population::from(1000.0)
            {
                sim.new_achievements.insert(Achievement::HeavenlyFire);
            }
            EventsEnum::Fire
        }
        TileEventKind::BlackDust => EventsEnum::BlackDust {
            remaining_cycles: params.event.black_dust_cycles,
        },
        TileEventKind::AerosolInjection => EventsEnum::AerosolInjection {
            remaining_cycles: params.event.aerosol_injection_cycles,
        },
        TileEventKind::Plague => {
            if let Some(Structure::Settlement(_)) = &tiles.get(p).structure {
                super::plague::cause_plague(tiles, params, p, events, commands);
            }
            return false;
        }
        TileEventKind::VolcanicEruption => sim.volcanic_eruption_tile_event(planet, params, true),
        TileEventKind::SolarRay => EventsEnum::SolarRay {
            remaining_cycles: params.event.solar_ray_cycles,
        },
        _ => unreachable!(),
    };

    commands.trigger(TileEvent {
        entity: tiles.entity(p),
        event,
    });
    true
}

pub(super) fn advance_vehicle(
    planet: Res<Planet>,
    mut sim: ResMut<Sim>,
    cache: Res<CycleCache>,
    params: Res<Params>,
    civs: Res<Civs>,
    mut tiles: Tiles,
    vehicles: Query<&TileVehicle>,
    mut commands: Commands,
) {
    let mut moved_vehicles = Vec::new();
    let moved_counter_max = tiles.sides().0 as u16;

    for p_prev in tiles.iter_idx() {
        let entity = tiles.entity(p_prev);
        let Ok(vehicle) = vehicles.get(entity) else {
            continue;
        };
        let TileVehicle {
            kind,
            id,
            age,
            direction,
            moved_counter,
        } = *vehicle;

        commands.entity(entity).remove::<TileVehicle>();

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
        if tiles.get(p).structure.is_some() {
            continue;
        }

        let animal_attr = &params.animals[&id];
        let civ_sum_values = sim.civ_sum.get_mut(id);
        let biome = tiles.get(p).biome;

        if !animal_attr.habitat.match_biome(biome) {
            if kind == VehicleKind::Ship && biome != Biome::Ocean {
                continue;
            }

            moved_vehicles.push((
                p,
                EventsEnum::Vehicle {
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
                &planet,
                &tiles,
                p,
                animal_attr,
                &params,
                params.sim.civ_temp_bonus[age],
            );
            let fertility = tiles.get(p).fertility;
            if cache.settlement_cr[p]
                < params.sim.base_settlement_spreading_threshold
                    * (fertility / 100.0)
                    * cap_animal
                    * params.event.vehicle_settlement_penalty
            {
                tiles.get_mut(p).structure = Some(Structure::Settlement(Settlement {
                    id,
                    pop: params.sim.settlement_init_pop[age],
                    age,
                    ..Default::default()
                }));
            } else if kind == VehicleKind::AirPlane {
                moved_vehicles.push((
                    p,
                    EventsEnum::Vehicle {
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

    for (p, event) in moved_vehicles {
        commands.trigger(TileEvent {
            entity: tiles.entity(p),
            event,
        });
    }
}

impl EventsEnum {
    pub fn is_settlement_event(&self) -> bool {
        matches!(
            self,
            Self::War { .. } | Self::Decadence { .. } | Self::Plague { .. } | Self::Exodus { .. }
        )
    }
}
