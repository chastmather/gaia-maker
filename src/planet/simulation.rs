use bevy::{ecs::schedule::ScheduleLabel, prelude::*};

use super::*;

/// One complete planet cycle, shared by gameplay and pre-game warm-up.
#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
pub struct PlanetSimulation;

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.add_schedule(schedule())
            // Modules that own their systems contribute them to their stage.
            .add_plugins(heat_transfer::HeatTransfer {});
    }
}

/// Ordered stages of one planet cycle.
///
/// Stages share planet state and depend on the preceding stage's output.
/// Module plugins add their systems to a stage instead of editing the chain.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanetStage {
    BeginCycle,
    Atmosphere,
    CivEnergy,
    TileEvent,
    Buildings,
    HeatTransfer,
    Water,
    Biome,
    Animal,
    Civ,
    Event,
    Stats,
}

pub(super) fn schedule() -> Schedule {
    let mut schedule = Schedule::new(PlanetSimulation);
    schedule.configure_sets(
        (
            PlanetStage::BeginCycle,
            PlanetStage::Atmosphere,
            PlanetStage::CivEnergy,
            PlanetStage::TileEvent,
            PlanetStage::Buildings,
            PlanetStage::HeatTransfer,
            PlanetStage::Water,
            PlanetStage::Biome,
            PlanetStage::Animal,
            PlanetStage::Civ,
            PlanetStage::Event,
            PlanetStage::Stats,
        )
            .chain(),
    );
    schedule.add_systems((
        begin_cycle.in_set(PlanetStage::BeginCycle),
        atmo::sim_atmosphere.in_set(PlanetStage::Atmosphere),
        civ_energy::update_civ_energy.in_set(PlanetStage::CivEnergy),
        tile_event::advance.in_set(PlanetStage::TileEvent),
        buildings::advance.in_set(PlanetStage::Buildings),
        water::sim_water.in_set(PlanetStage::Water),
        biome::sim_biome.in_set(PlanetStage::Biome),
        animal::sim_animal.in_set(PlanetStage::Animal),
        civ::sim_civs.in_set(PlanetStage::Civ),
        event::advance.in_set(PlanetStage::Event),
        record_stats.in_set(PlanetStage::Stats),
    ));
    schedule
}

fn begin_cycle(
    mut planet: ResMut<Planet>,
    mut res: ResMut<Resources>,
    mut sim: ResMut<Sim>,
    mut cache: ResMut<CycleCache>,
    params: Res<Params>,
) {
    planet.update(&mut res, &mut sim, &mut cache, &params);
    planet.cycles += 1;
    res.apply_diff();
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
        let (planet, res) = Planet::new(&params.default_start_params, &params);
        assert_eq!(res.material, 0.0);
        assert!(res.power > 0.0);
        assert!(res.diff_material > 0.0);
        assert_eq!(planet.cycles, 0);
        assert_eq!(planet.stat.history().len(), 1);
        let sim = Sim::new(&planet, &params);
        let cache = CycleCache::new(&planet);
        let mut app = App::new();
        app.add_plugins(SimulationPlugin)
            .insert_resource(res)
            .insert_resource(planet)
            .insert_resource(sim)
            .insert_resource(cache)
            .insert_resource(params);

        for cycle in 1..=3 {
            let previous = app.world().resource::<Resources>().clone();
            app.world_mut().run_schedule(PlanetSimulation);
            let planet = app.world().resource::<Planet>();
            let sim = app.world().resource::<Sim>();
            let res = app.world().resource::<Resources>();
            assert_eq!(res.material, previous.material + res.diff_material);
            assert_eq!(res.gene_point, previous.gene_point + res.diff_gene_point);
            assert_eq!(planet.cycles, cycle);
            assert_eq!(planet.stat.history().len(), cycle as usize + 1);
            assert!(planet.map.iter().all(|tile| tile.temp.is_finite()));
            assert!(sim.atmo_heat_cap.iter().all(|value| *value > 0.0));
            assert!(sim.sea_heat_cap.iter().any(|value| *value > 0.0));
        }

        // Persistence captures the current independent resource, not a stale planet copy.
        *app.world_mut().resource_mut::<Resources>() = Resources {
            power: 1234.0,
            used_power: 12.0,
            material: 54321.0,
            diff_material: 42.0,
            gene_point: 345.0,
            diff_gene_point: 0.25,
        };
        let bytes = save::to_vec(
            app.world().resource::<Planet>(),
            app.world().resource::<Resources>(),
        )
        .unwrap();
        let (restored, restored_res) = save::from_slice(&bytes).unwrap();
        assert_eq!(
            serde_json::to_value(restored_res).unwrap(),
            serde_json::to_value(app.world().resource::<Resources>()).unwrap(),
        );
        assert_eq!(restored.cycles, 3);
        assert_eq!(restored.map.sides(), (16, 8));
    }
}
