use super::{atmo::CO2_CARBON_WEIGHT_RATIO, *};
use bevy::prelude::{Res, ResMut};

impl Planet {
    pub fn space_building(&self, kind: SpaceBuilding) -> &Building {
        self.space_buildings.get(&kind).unwrap()
    }

    pub fn space_building_mut(&mut self, kind: SpaceBuilding) -> &mut Building {
        self.space_buildings.get_mut(&kind).unwrap()
    }

    pub fn working_building_effect<'a>(
        &self,
        tiles: &Tiles,
        position: Coords,
        params: &'a Params,
    ) -> Option<&'a BuildingEffect> {
        if let Some(structure) = &tiles.get(position).structure {
            params
                .structures
                .get(&structure.kind())
                .and_then(|s| s.building.effect.as_ref())
        } else {
            None
        }
    }
}

pub(super) fn update_solar_power(
    mut planet: ResMut<Planet>,
    cache: Res<CycleCache>,
    params: Res<Params>,
) {
    planet.reset_solar_multiplier();
    for (&kind, &n) in &cache.working_buildings {
        if n > 0
            && matches!(
                params.building_attrs(kind).effect,
                Some(BuildingEffect::AdjustSolarPower)
            )
            && let BuildingKind::Space(kind) = kind
            && let BuildingControlValue::IncreaseRate(rate) = planet.space_building(kind).control
        {
            planet.state.multiplier_add_assign(rate as f32 / 100.0);
        }
    }
    planet.apply_solar_multiplier();
}

pub fn advance(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    cache: Res<CycleCache>,
    params: Res<Params>,
    mut tiles: Tiles,
) {
    let planet = &mut *planet;
    let sim = &mut *sim;
    let cache = &*cache;
    let params = &*params;
    for (&kind, &n) in &cache.working_buildings {
        if n == 0 {
            continue;
        }
        let Some(effect) = &params.building_attrs(kind).effect.as_ref() else {
            continue;
        };
        match effect {
            BuildingEffect::RemoveAtmo {
                mass,
                efficiency_table,
            } => {
                let efficiency = efficiency_table.sample(planet.atmo.atm());
                planet
                    .atmo
                    .remove_atmo(*mass as f64 * n as f64 * efficiency as f64);
            }
            BuildingEffect::SprayToAtmo {
                kind,
                mass,
                limit_atm,
            } => {
                if planet.atmo.partial_pressure(*kind) < *limit_atm {
                    planet.atmo.add(*kind, mass * n as f32);
                }
            }
            BuildingEffect::AddWater { value } => {
                planet.water.water_volume += value;
            }
            _ => (),
        }
    }

    for p in tiles.iter_idx() {
        process_building_on_tile(planet, &mut tiles, p, sim, params);
    }
}

fn process_building_on_tile(
    planet: &mut Planet,
    tiles: &mut Tiles,
    p: Coords,
    sim: &mut Sim,
    params: &Params,
) {
    let Some(effect) = tiles
        .get(p)
        .structure
        .as_ref()
        .map(|structure| structure.kind())
        .and_then(|kind| params.building_attrs(kind).effect.as_ref())
    else {
        return;
    };

    if let BuildingEffect::CaptureCarbonDioxide { mass, limit_atm } = effect {
        // Remove co2 from atmosphere, and add buried carbon to one near tile.
        let co2_mass_to_remove =
            (planet.atmo.mass(GasKind::CarbonDioxide) / planet.atmo.total_mass()) * mass;
        let carbon_mass = co2_mass_to_remove / CO2_CARBON_WEIGHT_RATIO;
        planet.atmo.remove_carbon(carbon_mass);

        if planet.atmo.partial_pressure(GasKind::Oxygen) < *limit_atm {
            planet
                .atmo
                .add(GasKind::Oxygen, co2_mass_to_remove - carbon_mass);
        }

        loop {
            let p_target = p + (sim.rng.random_range(-3..=3), sim.rng.random_range(-3..=3));
            if tiles.in_range(p_target) {
                tiles.get_mut(p_target).buried_carbon += carbon_mass;
                break;
            }
        }
    }
}

pub(super) fn update_working_buildings(
    planet: Res<Planet>,
    mut cache: ResMut<CycleCache>,
    tiles: Tiles,
) {
    let working_buildings = &mut cache.working_buildings;
    working_buildings.clear();

    for kind in SpaceBuilding::iter() {
        let n = planet.space_building(kind).n;
        working_buildings.insert(BuildingKind::Space(kind), n);
    }

    for p in tiles.iter_idx() {
        if let Some(structure) = &tiles.get(p).structure {
            let kind = structure.kind();
            if kind != StructureKind::Settlement {
                *working_buildings
                    .entry(BuildingKind::Structure(kind))
                    .or_insert(0) += 1;
            }
        }
    }
}
