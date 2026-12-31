use super::*;
use crate::{
    sim::buildings::BuildingEffect,
    sim::civilization::civ::{CivHistory, Civs, Settlement},
    sim::climate::{atmosphere::Atmosphere, water::WaterParams},
    sim::ecology::animal::AnimalId,
    sim::params::{ByAge, ByEnergySource, PLCurve},
    sim::terrain::TileNeighbors,
    world::{Planet, Tile},
};

use geom::Coords;
use num_derive::FromPrimitive;
use std::ops::AddAssign;

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Debug,
    EnumCount,
    FromPrimitive,
    FromRepr
)]
#[derive(Serialize, Deserialize, AsRefStr, EnumIter)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
#[repr(u8)]
pub enum EnergySource {
    Biomass = 0,
    SolarWind,
    HydroGeothermal,
    FossilFuel,
    Nuclear,
    Gift,
}

/// Shared energy supply per tile, rebuilt each cycle.
#[derive(Resource, FromWorld)]
pub struct CycleCache {
    pub energy_wind_solar: f32,
}

#[derive(Component, Default)]
pub(crate) struct TileDomain(pub Option<AnimalId>);

#[derive(Component, Default)]
pub(crate) struct SettlementCongestion(pub f32);

#[derive(Component, Default)]
pub(crate) struct TileEnergy {
    pub hydro_geothermal: f32,
}

/// Rebuild tile ownership from the most populous adjacent settlement.
pub(crate) fn update_civ_domain(
    mut tiles: Query<(&TileNeighbors, Option<&Settlement>, &mut TileDomain)>,
    settlements: Query<&Settlement>,
) {
    for (neighbors, own, mut domain) in &mut tiles {
        let owner = own.or_else(|| {
            settlements
                .iter_many(neighbors.iter())
                .matched()
                .max_by_key(|s| s.pop)
        });
        domain.0 = owner.map(|settlement| settlement.id);
    }
}

/// Weight immediate neighbors twice and the surrounding ring once.
pub(crate) fn update_congestion(
    mut tiles: Query<(&TileNeighbors, &mut SettlementCongestion)>,
    adjacent: Query<&TileNeighbors>,
    settlements: Query<(), With<Settlement>>,
) {
    for (neighbors, mut congestion) in &mut tiles {
        let mut weight = 0;
        let mut occupied = 0;
        for (direction, entity) in neighbors.directions() {
            weight += 2;
            if settlements.contains(entity) {
                occupied += 2;
            }
            let Ok(next) = adjacent.get(entity) else {
                continue;
            };
            // A diagonal contributes its outer corner. A cardinal contributes
            // the three outer cells on that side, excluding both corners.
            for (outward, target) in next.directions() {
                if (!direction.hdir.is_none() && direction.hdir != outward.hdir)
                    || (!direction.vdir.is_none() && direction.vdir != outward.vdir)
                {
                    continue;
                }
                weight += 1;
                if settlements.contains(target) {
                    occupied += 1;
                }
            }
        }
        congestion.0 = occupied as f32 / weight.max(1) as f32;
    }
}

pub(crate) fn update_civ_energy(
    planet: Res<Planet>,
    water: Res<WaterParams>,
    mut cache: ResMut<CycleCache>,
    params: Res<CivEnergyParams>,
    mut history: ResMut<CivHistory>,
    civs: Res<Civs>,
    settlements: Query<&Settlement>,
    mut tiles: Query<(
        bevy::ecs::world::FilteredEntityRef,
        &Tile,
        &TileDomain,
        Option<&BuildingEffect>,
        &mut TileEnergy,
    )>,
) {
    history.reset(civs.iter().map(|c| c.id));
    history.add_assign(settlements);
    cache.energy_wind_solar = params
        .table_solar_constant_wind_solar
        .sample(planet.identity.solar_constant)
        * planet.tile_area();
    let geothermal =
        planet.identity.geothermal_power * params.available_geothermal_ratio * 86400.0 * 1.0e-9
            / planet.size() as f32;
    for (entity, tile, domain, effect, mut energy) in &mut tiles {
        energy.hydro_geothermal =
            params.table_rainfall_hydro.sample(tile.rainfall) * planet.tile_area();
        if water.height(tile) > params.max_depth_undersea_resource {
            energy.hydro_geothermal += geothermal;
        }
        let Some(id) = domain.0 else { continue };
        let values = history.get_mut(id);
        let available = tile.buried_carbon - params.buried_carbon_energy_threshold;
        if available > 0.0 {
            let sources = &mut values.fossil_fuel_src_tiles;
            sources.insert(ordered_float::NotNan::new(available).unwrap(), entity.id());
            if sources.len() > params.n_tiles_fossil_fuel_mine {
                sources.pop_first();
            }
        }
        if let Some(BuildingEffect::SupplyEnergy { value }) = effect {
            values.gift_supply += value;
        }
    }
    for (_, values) in history.iter_mut() {
        let mass = values
            .fossil_fuel_src_tiles
            .keys()
            .map(|m| m.into_inner())
            .sum::<f32>();
        values.fossil_fuel_supply =
            mass * params.fossil_fuel_combustion_energy * params.available_fossil_fuel_ratio;
    }
}

pub fn process_settlement_energy() {
    todo!("structure is now a Settlement component");
    //     let age = settlement.age;
    //     let animal_id = settlement.id;

    //     let mut limit_by_control = ByEnergySource::from([0.0; EnergySource::COUNT]);

    //     for src in EnergySource::iter() {
    //         let civ_ctrl = civs
    //             .iter()
    //             .find_map(|civ| (civ.id == animal_id).then_some(&civ.civ_control))
    //             .unwrap();
    //         limit_by_control[src] =
    //             civ_ctrl.energy_weight.get(&src).copied().unwrap_or_default() as f32 / 100.0;
    //     }

    //     let demand = f32::from(settlement.pop) * params.sim.energy.energy_demand_per_pop[age];
    //     let mut supply = ByEnergySource::from([0.0; EnergySource::COUNT]);
    //     let mut consume = ByEnergySource::from([0.0; EnergySource::COUNT]);

    //     // Calculate sparse energy supply
    //     let mut surrounding_wind_solar = 0.0;
    //     let mut surrounding_hydro_geothermal = 0.0;

    //     for p_adj in geom::CHEBYSHEV_DISTANCE_1_COORDS {
    //         if let Some(p_adj) = sim.convert_p_cyclic(p + *p_adj)
    //             && !matches!(tiles.get(p_adj).structure, Some(Structure::Settlement(_)))
    //         {
    //             surrounding_wind_solar += cache.energy_wind_solar;
    //             surrounding_hydro_geothermal += cache.energy_hydro_geothermal[p_adj];
    //         }
    //     }
    //     supply[EnergySource::SolarWind] = surrounding_wind_solar * (1.0 - cr) + cache.energy_wind_solar;
    //     supply[EnergySource::HydroGeothermal] =
    //         surrounding_hydro_geothermal * (1.0 - cr) + cache.energy_hydro_geothermal[p];

    //     // Calculate fossil fuel & gift energy supply
    //     let sum_values = sim.civ.history.get_mut(animal_id);
    //     let a = f32::from(settlement.pop) / sum_values.total_pop_prev.max(1) as f32;
    //     supply[EnergySource::FossilFuel] = sum_values.fossil_fuel_supply * a;
    //     supply[EnergySource::Gift] = sum_values.gift_supply * a;

    //     // Calculate nuclear energy supply
    //     let a = match settlement.age {
    //         Age::Atomic => (params.sim.energy.base_nuclear_ratio + settlement.tech_exp).clamp(0.0, 1.0),
    //         Age::EarlySpace => 1.0,
    //         _ => 0.0,
    //     };
    //     supply[EnergySource::Nuclear] = demand * a;

    //     // Calculate energy distribution
    //     let high_eff_biomass_supply = demand
    //         * params.sim.energy.high_efficiency_limit_by_demand[EnergySource::Biomass]
    //         * limit_by_control[EnergySource::Biomass];

    //     let src_without_biomass = [
    //         EnergySource::Gift,
    //         EnergySource::HydroGeothermal,
    //         EnergySource::Nuclear,
    //         EnergySource::FossilFuel,
    //         EnergySource::SolarWind,
    //     ];
    //     let mut v: ArrayVec<(EnergySource, f32, f32), { (EnergySource::COUNT - 1) * 2 }> =
    //         ArrayVec::new();
    //     let mut high_eff_wind_solar = 0.0;
    //     for src in src_without_biomass {
    //         debug_assert!(supply[src] >= 0.0, "{:?}", src);
    //         let eff = params.sim.energy.energy_efficiency[age][src];
    //         let high_eff = params.sim.energy.energy_high_efficiency[age][src];
    //         if high_eff > 0.0 {
    //             let demand_limit =
    //                 demand * params.sim.energy.high_efficiency_limit_by_demand[src] * limit_by_control[src];
    //             let high_eff_supply =
    //                 (supply[src] * params.sim.energy.high_efficiency_limit_by_supply[src]).min(demand_limit);
    //             let normal_supply = supply[src] - high_eff_supply;
    //             v.push((src, high_eff, high_eff_supply));
    //             v.push((src, eff, normal_supply));
    //             if src == EnergySource::SolarWind {
    //                 high_eff_wind_solar = high_eff_supply;
    //             }
    //         } else {
    //             v.push((src, eff, supply[src]));
    //         }
    //     }
    //     v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    //     let mut remaining = demand;
    //     let mut sum_eff = 0.0;

    //     remaining -= high_eff_biomass_supply;
    //     sum_eff +=
    //         high_eff_biomass_supply / params.sim.energy.energy_high_efficiency[age][EnergySource::Biomass];
    //     consume[EnergySource::Biomass] = high_eff_biomass_supply;

    //     for (src, eff, supply) in v {
    //         let demand_limit =
    //             demand * params.sim.energy.energy_source_limit_by_age[age][src] * limit_by_control[src];
    //         let a = (demand_limit - consume[src]).min(supply).min(remaining);
    //         debug_assert!(a >= 0.0);
    //         consume[src] += a;
    //         remaining -= a;
    //         if eff > 0.0 {
    //             sum_eff += a / eff;
    //         }
    //     }
    //     consume[EnergySource::Biomass] += remaining;
    //     let tile = tiles.get(p);
    //     let biomass_eff_factor = if tile.biome.is_land() {
    //         params
    //             .sim
    //             .biomass_energy_efficiency_density_factor_table
    //             .sample(tile.biomass)
    //     } else {
    //         params
    //             .sim
    //             .biomass_energy_efficiency_sea_fertility_factor_table
    //             .sample(tile.fertility)
    //     };
    //     sum_eff +=
    //         remaining / (params.sim.energy.energy_efficiency[age][EnergySource::Biomass] * biomass_eff_factor);
    //     settlement.efficiency = demand / sum_eff;

    //     // Add waste energy consume
    //     for src in EnergySource::iter() {
    //         let req = demand * params.sim.energy.energy_source_waste_by_age[age][src];
    //         let supply = supply[src] - consume[src];
    //         let supply = if src == EnergySource::Gift {
    //             supply * limit_by_control[src]
    //         } else {
    //             supply
    //         };
    //         if src == EnergySource::Biomass || supply > req {
    //             consume[src] += req;
    //         } else {
    //             consume[src] += supply.max(0.0);
    //         }
    //     }

    //     // Record
    //     let sum_values = sim.civ.history.get_mut(animal_id);
    //     for src in EnergySource::iter() {
    //         sum_values.total_energy_consumption[src as usize] += consume[src] as f64;
    //     }

    //     // Calculate biomass consumption
    //     let impact_on_biomass: f32 = EnergySource::iter()
    //         .map(|src| {
    //             let a = params.sim.energy.energy_source_biomass_impact[src];
    //             if src == EnergySource::Biomass {
    //                 a * (consume[src] - high_eff_biomass_supply).max(0.0)
    //             } else if src == EnergySource::SolarWind {
    //                 params.sim.energy.high_efficiency_wind_solar_biomass_impact
    //                     * high_eff_wind_solar.max(consume[src])
    //                     + a * (consume[src] - high_eff_wind_solar).max(0.0)
    //             } else {
    //                 a * consume[src]
    //             }
    //         })
    //         .sum();
    //     debug_assert!(impact_on_biomass >= 0.0);
    //     settlement.biomass_consumption = impact_on_biomass / params.sim.energy.biomass_energy_factor;
}

pub fn consume_buried_carbon(
    history: Res<CivHistory>,
    params: Res<CivEnergyParams>,
    mut tiles: Query<&mut Tile>,
    mut atmo: ResMut<Atmosphere>,
) {
    for (_, sum_values) in history.iter() {
        let mass = sum_values.total_energy_consumption[EnergySource::FossilFuel]
            / params.fossil_fuel_combustion_energy;
        let available_fossil_fuel_mass = sum_values
            .fossil_fuel_src_tiles
            .keys()
            .map(|mass| mass.into_inner())
            .sum::<f32>();

        let sources = &sum_values.fossil_fuel_src_tiles;
        let mut mines = tiles.iter_many_mut(sources.values());
        for available in sources.keys() {
            let mut tile = mines.fetch_next().unwrap().expect("missing fossil fuel source");
            let consume_mass = mass * (available.into_inner() / available_fossil_fuel_mass);
            tile.buried_carbon = (tile.buried_carbon - consume_mass).max(0.0);
        }
        atmo.burn_carbon(mass);
    }
}

use serde::{Deserialize, Serialize};

use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct CivEnergyParams {
    /// Energy demand per pop [GJ]
    pub energy_demand_per_pop: ByAge<f32>,
    /// Consumed biomass to energy factor [GJ/Mt]
    pub biomass_energy_factor: f32,
    /// Resource availability factor
    pub resource_availability_factor: f32,
    /// Rainfall to hydro energy source table [mm] - [GJ/m^2]
    pub table_rainfall_hydro: PLCurve,
    /// Available geothermal ratio by civilization
    pub available_geothermal_ratio: f32,
    /// Solar constant to wind & solar energy source table [W/m^2] - [GJ/m^2]
    pub table_solar_constant_wind_solar: PLCurve,
    /// Threshold of buried carbon to be available as fossil fuel [Mt]
    pub buried_carbon_energy_threshold: f32,
    /// The number of tiles to mine fossil fuel
    pub n_tiles_fossil_fuel_mine: usize,
    /// Max sea depth to use geothermal or fossil fuel [m]
    pub max_depth_undersea_resource: i32,
    /// Fossil fuel combustion energy [GJ/Mt]
    pub fossil_fuel_combustion_energy: f32,
    /// The ratio of available fossil fuel per cycle.
    pub available_fossil_fuel_ratio: f32,
    /// Basic nuclear supply ratio
    pub base_nuclear_ratio: f32,
    /// Energy source limit by settlement age
    pub energy_source_limit_by_age: ByAge<ByEnergySource<f32>>,
    /// Energy source waste by settlement age
    pub energy_source_waste_by_age: ByAge<ByEnergySource<f32>>,
    /// Base energy efficiency
    pub energy_efficiency: ByAge<ByEnergySource<f32>>,
    /// Energy efficiency with high qualicty
    pub energy_high_efficiency: ByAge<ByEnergySource<f32>>,
    /// Biomass energy efficiency factor by density [kg/m^2] table
    pub biomass_energy_efficiency_density_factor_table: PLCurve,
    /// Biomass energy efficiency factor by fertility [kg/m^2] table
    pub biomass_energy_efficiency_sea_fertility_factor_table: PLCurve,
    /// High efficiency energy limit by ratio to supply
    pub high_efficiency_limit_by_supply: ByEnergySource<f32>,
    /// High efficiency energy limit by ratio to demand
    pub high_efficiency_limit_by_demand: ByEnergySource<f32>,
    /// Factor to calculate impact on biomass by energy source
    pub energy_source_biomass_impact: ByEnergySource<f32>,
    /// Biomass impact of high efficiency wind solar energy source
    pub high_efficiency_wind_solar_biomass_impact: f32,
    /// Required energy efficiency to sustain settlement
    pub energy_efficiency_required: ByAge<f32>,
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<CivEnergyParams>(app, "params/default.energy.ron");
}
