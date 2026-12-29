use super::*;
use crate::civilization::civ::{Age, CivHistory, CivParams, Civs, Population, Settlement};
use crate::climate::atmosphere::GasKind;
use crate::ecology::animal::{Animal, AnimalAttrMap, AnimalId, AnimalParams};
use crate::sim::{SettlementCongestion, Sim};
use crate::terrain::TileNeighbors;
use crate::terrain::biome::Biome;
use crate::world::{Planet, Tile};
use bevy::prelude::ChildOf;
use bevy::prelude::*;
use derive_more::IsVariant;
use geom::{Direction, VDirection};
use rand::RngExt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, IsVariant)]
pub enum VehicleKind {
    Ship,
    AirPlane,
}

struct VehicleParams {
    spawn_prob: f32,
    ns_move_prob: f32,
    settlement_penalty: f32,
}

const VEHICLE_PARAMS: VehicleParams = VehicleParams {
    spawn_prob: 0.01,
    ns_move_prob: 0.25,
    settlement_penalty: 0.8,
};

#[derive(Component, Clone, Copy, Debug)]
pub struct Vehicle {
    kind: VehicleKind,
    id: Animal,
    age: Age,
    direction: Direction,
    destination: Option<Entity>,
    movement: usize,
    pop: Population, // Population if settled
    ns_move_prob: f32,
}

/// Triggered on the destination tile when a vehicle founds a settlement.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct TrySettle {
    entity: Entity,
    id: AnimalId,
    age: Age,
    pop: Population,
}

pub fn observe_vehicle(
    on: On<TrySettle>,
    tiles: Query<(), (With<Tile>, Without<Settlement>)>,
    mut commands: Commands,
) {
    if tiles.contains(on.entity) {
        commands
            .entity(on.entity)
            .insert(Settlement::new(on.id, on.age, on.pop));
    }
}

pub(crate) fn choose_destination(
    mut sim: ResMut<Sim>,
    tiles: Query<(&TileNeighbors, &Children)>,
    mut vehicles: Query<&mut Vehicle>,
) {
    for (neighbors, children) in &tiles {
        let mut children = vehicles.iter_many_mut(children).matched();
        while let Some(mut vehicle) = children.fetch_next() {
            let direction =
                vehicle.choose_direction(sim.rng.random_bool(vehicle.ns_move_prob.into()));
            vehicle.destination = neighbors.get(direction);
        }
    }
}

impl Vehicle {
    fn dec_counter(&mut self) {
        self.movement = self.movement.saturating_sub(1)
    }
    fn choose_direction(&self, move_ns: bool) -> Direction {
        if move_ns {
            self.direction
        } else {
            Direction::new(self.direction.hdir, VDirection::None)
        }
    }

    fn is_ship(&self) -> bool {
        self.kind.is_ship()
    }
}

trait VehicleCommands {
    fn move_vehicle(&mut self, e: Entity, v: &mut Vehicle);
    fn cleanup_vehicles(&mut self);
}

impl VehicleCommands for Commands<'_, '_> {
    fn move_vehicle(&mut self, e: Entity, v: &mut Vehicle) {
        v.dec_counter();
        if let Some(entity) = v.destination.take() {
            self.entity(entity).add_child(e);
        }
    }

    fn cleanup_vehicles(&mut self) {
        self.despawn_all_where::<&Vehicle, ()>(|v| v.movement == 0);
    }
}

impl Vehicle {
    fn is_compatible(&self, biome: &Biome) -> bool {
        todo!()
    }
}

pub(crate) fn arrive_vehicles(
    mut history: ResMut<CivHistory>,
    tiles: Query<(&Tile, &Children)>,
    vehicles: Query<&Vehicle>,
) {
    for (Tile { biome, .. }, children) in &tiles {
        for vehicle in vehicles.iter_many(children).matched() {
            if !vehicle.is_compatible(biome) {
                if vehicle.is_ship() && !biome.is_ocean() {
                    continue;
                }
                let civ_sum_values = history.get_mut(vehicle.id);
                civ_sum_values.total_pop_prev += 1;
                civ_sum_values.n_moving += 1;
            }
        }
    }
}

pub(crate) fn settle_vehicles(
    planet: Res<Planet>,
    animal_attrs: Res<AnimalAttrMap>,
    civ_params: Res<CivParams>,
    animal_params: Res<AnimalParams>,
    mut history: ResMut<CivHistory>,
    civs: Res<Civs>,
    tiles: Query<(&Tile, &SettlementCongestion), Without<Settlement>>,
    vehicles: Query<(Entity, &Vehicle, &ChildOf)>,
    mut commands: Commands,
) {
    for (vehicle_entity, vehicle, child_of) in &vehicles {
        let tile_entity = child_of.parent();
        let Ok((tile, congestion)) = tiles.get(tile_entity) else {
            commands.entity(vehicle_entity).despawn();
            continue;
        };

        let Vehicle {
            kind, id, age, pop, ..
        } = *vehicle;
        let animal_attr = &animal_attrs[&id];
        if !animal_attr.habitat.match_biome(tile.biome) {
            continue;
        }

        let pop_growth_control = civs
            .iter()
            .find_map(|civ| (civ.id == id).then_some(civ.civ_control.pop_growth))
            .unwrap_or_default() as f64
            / 100.0;

        if rand::rng().random_bool((1.0 - pop_growth_control).clamp(0.0, 1.0)) {
            commands.entity(vehicle_entity).despawn();
            continue;
        }

        let temp_bonus = civ_params.civ_temp_bonus[age];
        let cap_temp = crate::support::misc::range_to_livability_trapezoid(
            (
                animal_attr.temp.0 - temp_bonus,
                animal_attr.temp.1 + temp_bonus,
            ),
            5.0,
            tile.temp,
        );
        let cap_oxygen = crate::support::misc::range_to_livability_trapezoid(
            animal_params.livable_oxygen_range[animal_attr.size],
            5.0,
            planet.atmo.partial_pressure(GasKind::Oxygen),
        );
        let cap_animal = cap_temp * cap_oxygen;
        let fertility = tile.fertility;

        if congestion.0
            < civ_params.base_settlement_spreading_threshold
                * (fertility / 100.0)
                * cap_animal
                * VEHICLE_PARAMS.settlement_penalty
        {
            commands.entity(vehicle_entity).despawn();
            commands.trigger(TrySettle {
                entity: tile_entity,
                id,
                age,
                pop,
            });
        } else if kind == VehicleKind::AirPlane {
            let civ_sum_values = history.get_mut(id);
            civ_sum_values.total_pop_prev += 1;
            civ_sum_values.n_moving += 1;
        } else {
            commands.entity(vehicle_entity).despawn();
        }
    }
}
