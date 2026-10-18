use bevy::{ecs::schedule::ScheduleLabel, prelude::*};

use super::*;
use crate::draw::attach_tile_children;
use crate::screen::InScreenTileRange;

/// One complete planet cycle, shared by gameplay and pre-game warm-up.
#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
pub struct PlanetSimulation;

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.add_schedule(schedule());
    }
}

pub(super) fn schedule() -> Schedule {
    let mut schedule = Schedule::new(PlanetSimulation);
    // These stages share planet state and depend on the preceding stage's output.
    schedule.add_systems(
        (
            begin_cycle,
            atmo::sim_atmosphere,
            civ_energy::update_civ_energy,
            tile_event::advance,
            buildings::advance,
            heat_transfer::advance,
            water::sim_water,
            biome::sim_biome,
            animal::sim_animal,
            civ::sim_civs,
            event::advance,
            record_stats,
            attach_tile_children.run_if(resource_exists::<InScreenTileRange>),
        )
            .chain(),
    );
    schedule
}

fn begin_cycle(
    mut planet: ResMut<Planet>,
    mut sim: ResMut<Sim>,
    mut cache: ResMut<CycleCache>,
    params: Res<Params>,
) {
    planet.update(&mut sim, &mut cache, &params);
    planet.cycles += 1;
    planet.res.apply_diff();
}

fn record_stats(mut planet: ResMut<Planet>, params: Res<Params>) {
    stat::record_stats(&mut planet, &params);
}

#[cfg(test)]
pub(crate) fn test_params() -> Params {
    let mut params: Params = ron::from_str(include_str!("../../assets/planet.params.ron")).unwrap();
    let biomes: fnv::FnvHashMap<String, BiomeAttrs> =
        ron::from_str(include_str!("../../assets/biomes/list.biomes.ron")).unwrap();
    params.biomes = biomes
        .into_iter()
        .map(|(name, attrs)| (name.parse().unwrap(), attrs))
        .collect();
    params.structures =
        ron::from_str(include_str!("../../assets/structures/list.structures.ron")).unwrap();
    params.default_start_params.size = (16, 8);
    params.default_start_params.cycles_before_start = 2;
    params.history.interval_cycles = 1;
    params
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warmup_and_headless_cycles_run_the_same_simulation() {
        let params = test_params();
        let planet = Planet::new(&params.default_start_params, &params);
        assert_eq!(planet.cycles, 0);
        assert_eq!(planet.stat.history().len(), 1);
        let sim = Sim::new(&planet, &params);
        let cache = CycleCache::new(&planet);
        let mut app = App::new();
        app.add_plugins(SimulationPlugin)
            .insert_resource(planet)
            .insert_resource(sim)
            .insert_resource(cache)
            .insert_resource(params);

        for cycle in 1..=3 {
            app.world_mut().run_schedule(PlanetSimulation);
            let planet = app.world().resource::<Planet>();
            let sim = app.world().resource::<Sim>();
            assert_eq!(planet.cycles, cycle);
            assert_eq!(planet.stat.history().len(), cycle as usize + 1);
            assert!(planet.map.iter().all(|tile| tile.temp.is_finite()));
            assert!(sim.atmo_heat_cap.iter().all(|value| *value > 0.0));
            assert!(sim.sea_heat_cap.iter().any(|value| *value > 0.0));
        }

        // The ECS migration preserves the serializable planet boundary.
        let bytes = rmp_serde::to_vec(app.world().resource::<Planet>()).unwrap();
        let restored: Planet = rmp_serde::from_slice(&bytes).unwrap();
        assert_eq!(restored.cycles, 3);
        assert_eq!(restored.map.size(), (16, 8));
    }
}
