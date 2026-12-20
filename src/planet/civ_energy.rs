use super::*;
use arrayvec::ArrayVec;
use bevy::prelude::{Res, ResMut};
use strum::EnumCount;

/// Update some prerequired calculation results in Sim for civilization simulation
pub fn update_civ_energy(
    planet: Res<Planet>,
    mut sim: ResMut<Sim>,
    mut cache: ResMut<CycleCache>,
    params: Res<Params>,
    civs: Res<Civs>,
    tiles: Tiles,
) {
    let planet = &*planet;
    let sim = &mut *sim;
    let cache = &mut *cache;
    let params = &*params;
    sim.civ_sum.reset(civs.iter().map(|c| c.id));
    // Cycle bookkeeping is separate from repeatable domain refreshes.
    for tile in tiles.iter() {
        if let Some(Structure::Settlement(settlement)) = &tile.structure {
            sim.civ_sum.get_mut(settlement.id).total_pop_prev += f64::from(settlement.pop);
        }
    }

    // Update settlement congestion rate
    let size = tiles.sides();
    let par_iter = cache.settlement_cr.iter_mut().enumerate();
    par_iter.for_each(|(i, settlement_cr)| {
        let p = Coords::from_index_size(i, size);
        *settlement_cr = super::misc::calc_congestion_rate(p, size, |p| {
            if matches!(tiles.get(p).structure, Some(Structure::Settlement { .. })) {
                1.0
            } else {
                0.0
            }
        });
    });

    // Update sparse energy source
    cache.energy_wind_solar = params
        .sim
        .table_solar_constant_wind_solar
        .sample(planet.basics.solar_constant)
        * sim.tile_area;

    let geothermal_per_tile = planet.basics.geothermal_power
        * params.sim.available_geothermal_ratio
        * (3600.0 * 24.0)
        * 1.0e-9
        / sim.n_tiles as f32;

    for p in tiles.iter_idx() {
        let tile = tiles.get(p);
        let geothermal =
            if planet.height_above_sea_level(tile) > params.sim.max_depth_undersea_resource {
                geothermal_per_tile
            } else {
                0.0
            };
        cache.energy_hydro_geothermal[p] =
            params.sim.table_rainfall_hydro.sample(tile.rainfall) * sim.tile_area + geothermal;
    }

    // Fossil fuel & gift energy
    for p in tiles.iter_idx() {
        let Some((id, _)) = cache.domain[p] else {
            continue;
        };
        let sum_values = sim.civ_sum.get_mut(id);
        let tile = tiles.get(p);

        let available = tile.buried_carbon - params.sim.buried_carbon_energy_threshold;
        if available > 0.0 {
            let src_tiles = &mut sum_values.fossil_fuel_src_tiles;
            src_tiles.insert(
                ordered_float::NotNan::new(available).expect("invalid buried carbon value"),
                p,
            );
            if src_tiles.len() > params.sim.n_tiles_fossil_fuel_mine {
                src_tiles.pop_first();
            }
        }

        if matches!(tile.structure, Some(Structure::GiftTower)) {
            let attrs = params.building_attrs(StructureKind::GiftTower);
            if let Some(BuildingEffect::SupplyEnergy { value }) = attrs.effect {
                sum_values.gift_supply += value;
            }
        }
    }

    for (_, sum_values) in sim.civ_sum.iter_mut() {
        let available_fossil_fuel_mass = sum_values
            .fossil_fuel_src_tiles
            .keys()
            .map(|mass| mass.into_inner())
            .sum::<f32>();
        sum_values.fossil_fuel_supply = available_fossil_fuel_mass
            * params.sim.fossil_fuel_combustion_energy
            * params.sim.available_fossil_fuel_ratio;
    }
}

pub(super) fn update_civ_domain(sim: Res<Sim>, mut cache: ResMut<CycleCache>, tiles: Tiles) {
    cache.domain.fill(None);

    for p in tiles.iter_idx() {
        let Some(Structure::Settlement(settlement)) = &tiles.get(p).structure else {
            continue;
        };
        cache.domain[p] = Some((settlement.id, f32::INFINITY));

        for d in geom::CHEBYSHEV_DISTANCE_1_COORDS {
            if let Some(p_adj) = sim.convert_p_cyclic(p + *d) {
                if let Some((_, weight)) = cache.domain[p_adj] {
                    if f32::from(settlement.pop) > weight {
                        cache.domain[p_adj] = Some((settlement.id, settlement.pop.into()));
                    }
                } else {
                    cache.domain[p_adj] = Some((settlement.id, settlement.pop.into()));
                }
            }
        }
    }
}

pub fn process_settlement_energy(
    tiles: &Tiles,
    sim: &mut Sim,
    cache: &mut CycleCache,
    p: Coords,
    settlement: &mut Settlement,
    params: &Params,
    cr: f32,
    civs: &Civs,
) {
    let age = settlement.age;
    let animal_id = settlement.id;

    let mut limit_by_control = ByEnergySource::from([0.0; EnergySource::COUNT]);

    for src in EnergySource::iter() {
        let civ_ctrl = civs
            .iter()
            .find_map(|civ| (civ.id == animal_id).then_some(&civ.civ_control))
            .unwrap();
        limit_by_control[src] =
            civ_ctrl.energy_weight.get(&src).copied().unwrap_or_default() as f32 / 100.0;
    }

    let demand = f32::from(settlement.pop) * params.sim.energy_demand_per_pop[age];
    let mut supply = ByEnergySource::from([0.0; EnergySource::COUNT]);
    let mut consume = ByEnergySource::from([0.0; EnergySource::COUNT]);

    // Calculate sparse energy supply
    let mut surrounding_wind_solar = 0.0;
    let mut surrounding_hydro_geothermal = 0.0;

    for p_adj in geom::CHEBYSHEV_DISTANCE_1_COORDS {
        if let Some(p_adj) = sim.convert_p_cyclic(p + *p_adj)
            && !matches!(tiles.get(p_adj).structure, Some(Structure::Settlement(_)))
        {
            surrounding_wind_solar += cache.energy_wind_solar;
            surrounding_hydro_geothermal += cache.energy_hydro_geothermal[p_adj];
        }
    }
    supply[EnergySource::SolarWind] = surrounding_wind_solar * (1.0 - cr) + cache.energy_wind_solar;
    supply[EnergySource::HydroGeothermal] =
        surrounding_hydro_geothermal * (1.0 - cr) + cache.energy_hydro_geothermal[p];

    // Calculate fossil fuel & gift energy supply
    let sum_values = sim.civ_sum.get_mut(animal_id);
    let a = f32::from(settlement.pop) / sum_values.total_pop_prev.max(1.0) as f32;
    supply[EnergySource::FossilFuel] = sum_values.fossil_fuel_supply * a;
    supply[EnergySource::Gift] = sum_values.gift_supply * a;

    // Calculate nuclear energy supply
    let a = match settlement.age {
        Age::Atomic => (params.sim.base_nuclear_ratio + settlement.tech_exp).clamp(0.0, 1.0),
        Age::EarlySpace => 1.0,
        _ => 0.0,
    };
    supply[EnergySource::Nuclear] = demand * a;

    // Calculate energy distribution
    let high_eff_biomass_supply = demand
        * params.sim.high_efficiency_limit_by_demand[EnergySource::Biomass]
        * limit_by_control[EnergySource::Biomass];

    let src_without_biomass = [
        EnergySource::Gift,
        EnergySource::HydroGeothermal,
        EnergySource::Nuclear,
        EnergySource::FossilFuel,
        EnergySource::SolarWind,
    ];
    let mut v: ArrayVec<(EnergySource, f32, f32), { (EnergySource::COUNT - 1) * 2 }> =
        ArrayVec::new();
    let mut high_eff_wind_solar = 0.0;
    for src in src_without_biomass {
        debug_assert!(supply[src] >= 0.0, "{:?}", src);
        let eff = params.sim.energy_efficiency[age][src];
        let high_eff = params.sim.energy_high_efficiency[age][src];
        if high_eff > 0.0 {
            let demand_limit =
                demand * params.sim.high_efficiency_limit_by_demand[src] * limit_by_control[src];
            let high_eff_supply =
                (supply[src] * params.sim.high_efficiency_limit_by_supply[src]).min(demand_limit);
            let normal_supply = supply[src] - high_eff_supply;
            v.push((src, high_eff, high_eff_supply));
            v.push((src, eff, normal_supply));
            if src == EnergySource::SolarWind {
                high_eff_wind_solar = high_eff_supply;
            }
        } else {
            v.push((src, eff, supply[src]));
        }
    }
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    let mut remaining = demand;
    let mut sum_eff = 0.0;

    remaining -= high_eff_biomass_supply;
    sum_eff +=
        high_eff_biomass_supply / params.sim.energy_high_efficiency[age][EnergySource::Biomass];
    consume[EnergySource::Biomass] = high_eff_biomass_supply;

    for (src, eff, supply) in v {
        let demand_limit =
            demand * params.sim.energy_source_limit_by_age[age][src] * limit_by_control[src];
        let a = (demand_limit - consume[src]).min(supply).min(remaining);
        debug_assert!(a >= 0.0);
        consume[src] += a;
        remaining -= a;
        if eff > 0.0 {
            sum_eff += a / eff;
        }
    }
    consume[EnergySource::Biomass] += remaining;
    let tile = tiles.get(p);
    let biomass_eff_factor = if tile.biome.is_land() {
        params
            .sim
            .biomass_energy_efficiency_density_factor_table
            .sample(tile.biomass)
    } else {
        params
            .sim
            .biomass_energy_efficiency_sea_fertility_factor_table
            .sample(tile.fertility)
    };
    sum_eff +=
        remaining / (params.sim.energy_efficiency[age][EnergySource::Biomass] * biomass_eff_factor);
    cache.energy_eff[p] = demand / sum_eff;

    // Add waste energy consume
    for src in EnergySource::iter() {
        let req = demand * params.sim.energy_source_waste_by_age[age][src];
        let supply = supply[src] - consume[src];
        let supply = if src == EnergySource::Gift {
            supply * limit_by_control[src]
        } else {
            supply
        };
        if src == EnergySource::Biomass || supply > req {
            consume[src] += req;
        } else {
            consume[src] += supply.max(0.0);
        }
    }

    // Record
    let sum_values = sim.civ_sum.get_mut(animal_id);
    for src in EnergySource::iter() {
        sum_values.total_energy_consumption[src as usize] += consume[src] as f64;
    }

    // Calculate biomass consumption
    let impact_on_biomass: f32 = EnergySource::iter()
        .map(|src| {
            let a = params.sim.energy_source_biomass_impact[src];
            if src == EnergySource::Biomass {
                a * (consume[src] - high_eff_biomass_supply).max(0.0)
            } else if src == EnergySource::SolarWind {
                params.sim.high_efficiency_wind_solar_biomass_impact
                    * high_eff_wind_solar.max(consume[src])
                    + a * (consume[src] - high_eff_wind_solar).max(0.0)
            } else {
                a * consume[src]
            }
        })
        .sum();
    debug_assert!(impact_on_biomass >= 0.0);
    settlement.biomass_consumption = impact_on_biomass / params.sim.biomass_energy_factor;
}

pub fn consume_buried_carbon(
    mut planet: ResMut<Planet>,
    sim: Res<Sim>,
    params: Res<Params>,
    mut tiles: Tiles,
) {
    let planet = &mut *planet;
    let sim = &*sim;
    let params = &*params;
    for (_, sum_values) in sim.civ_sum.iter() {
        let mass = sum_values.total_energy_consumption[EnergySource::FossilFuel as usize] as f32
            / params.sim.fossil_fuel_combustion_energy;
        let available_fossil_fuel_mass = sum_values
            .fossil_fuel_src_tiles
            .keys()
            .map(|mass| mass.into_inner())
            .sum::<f32>();

        for (m, p) in &sum_values.fossil_fuel_src_tiles {
            let consume_mass = mass * (m.into_inner() / available_fossil_fuel_mass);
            let buried_carbon = tiles.get(*p).buried_carbon;
            tiles.get_mut(*p).buried_carbon = (buried_carbon - consume_mass).max(0.0);
        }

        let (o2, co2) = planet.atmo.to_o2_and_co2(mass);
        planet.atmo.add(GasKind::Oxygen, o2);
        planet.atmo.add(GasKind::CarbonDioxide, co2);
    }
}
