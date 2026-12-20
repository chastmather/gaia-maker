use bevy::{ecs::schedule::ScheduleLabel, prelude::*};

use super::*;

/// One complete planet cycle, shared by gameplay and pre-game warm-up.
#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
pub struct PlanetSimulation;

/// Rebuild derived state without advancing time or awarding income.
#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
pub struct PlanetRefresh;

impl PlanetRefresh {
    fn run(world: &mut World) {
        world.run_schedule(Self);
    }
}

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Civs>()
            .init_resource::<Events>()
            .init_resource::<TileEntities>()
            .add_observer(TileEvent::observe_fire)
            .add_observer(TileEvent::observe_state)
            .init_schedule(PlanetRefresh)
            .add_systems(
                PlanetRefresh,
                (
                    civ_energy::update_civ_domain,
                    (
                        buildings::update_working_buildings,
                        (
                            Resources::update_building_income,
                            buildings::update_solar_power,
                        ),
                    )
                        .chain(),
                    Resources::update_gene_income,
                ),
            )
            .add_schedule(schedule())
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

fn schedule() -> Schedule {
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
        (PlanetRefresh::run, begin_cycle)
            .chain()
            .in_set(PlanetStage::BeginCycle),
        atmo::sim_atmosphere.in_set(PlanetStage::Atmosphere),
        civ_energy::update_civ_energy.in_set(PlanetStage::CivEnergy),
        (
            super::geological_event::advance_geological_event,
            tile_event::advance,
            tile_event::advance_vehicle,
            war::advance_troops,
        )
            .in_set(PlanetStage::TileEvent),
        buildings::advance.in_set(PlanetStage::Buildings),
        Planet::sim_water.in_set(PlanetStage::Water),
        biome::sim_biome.in_set(PlanetStage::Biome),
        animal::sim_animal.in_set(PlanetStage::Animal),
        (
            civ::advance_settlements,
            civ_energy::consume_buried_carbon,
            civ::update_civilizations,
            war::sim_settlement_str.run_if(civ::no_exodus),
            civ::spawn_vehicles.run_if(civ::random_event_turn::<1>),
            decadence::cause_decadence_random.run_if(civ::random_event_turn::<3>),
            war::cause_war_random.run_if(civ::random_event_turn::<4>),
            war::spawn_troops.run_if(civ::no_exodus),
        )
            .chain()
            .in_set(PlanetStage::Civ),
        (
            plague::sim_plague,
            decadence::sim_decadence,
            war::sim_war,
            exodus::sim_exodus,
            event::finish_events,
            exodus::cause_exodus,
        )
            .chain()
            .in_set(PlanetStage::Event),
        record_stats.in_set(PlanetStage::Stats),
    ));
    schedule
}

fn begin_cycle(mut planet: ResMut<Planet>, mut res: ResMut<Resources>) {
    planet.cycles += 1;
    res.apply_diff();
}

fn record_stats(mut planet: ResMut<Planet>, params: Res<Params>, tiles: Tiles) {
    stat::record_stats(&mut planet, &tiles, &params);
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

    fn test_app() -> App {
        let params = test_params();
        let (planet, map, res, civs, events) = Planet::new(&params.default_start_params, &params);
        let sim = Sim::new_from_map(&planet, &map, &params);
        let cache = CycleCache::new(&planet);
        let mut app = App::new();
        app.add_plugins(SimulationPlugin);
        let tiles = TileEntities::spawn_in_world(app.world_mut(), &map);
        app.insert_resource(tiles)
            .insert_resource(planet)
            .insert_resource(res)
            .insert_resource(civs)
            .insert_resource(events)
            .insert_resource(sim)
            .insert_resource(cache)
            .insert_resource(params);
        app
    }

    fn tile_entity(world: &World, p: Coords) -> Entity {
        world.resource::<TileEntities>().entity(p).unwrap()
    }

    fn tile_mut(world: &mut World, p: Coords) -> Mut<'_, Tile> {
        let entity = tile_entity(world, p);
        world.get_mut::<Tile>(entity).unwrap()
    }

    #[test]
    fn refresh_rebuilds_derived_state_without_advancing_or_accumulating_population() {
        let mut app = test_app();
        let world = app.world_mut();
        let id = AnimalId::from("fox").unwrap();
        let p = Coords(0, 0);
        tile_mut(world, p).structure = Some(Structure::Settlement(Settlement {
            id,
            pop: 100.0.into(),
            ..Default::default()
        }));
        world.resource_mut::<Planet>().stat.sum_biomass = 1000.0;
        world.resource_mut::<Sim>().civ_sum.get_mut(id).total_pop_prev = 17.0;
        world.resource_mut::<Resources>().material = 1234.0;
        world.resource_mut::<Resources>().gene_point = 56.0;
        let history = world.resource::<Planet>().stat.history().len();
        let cycles = world.resource::<Planet>().cycles;
        world.run_schedule(PlanetRefresh);
        let refreshed = serde_json::to_value(world.resource::<Resources>()).unwrap();
        assert!(world.resource::<Resources>().diff_gene_point > 0.0);
        for _ in 0..3 {
            world.run_schedule(PlanetRefresh);
            assert_eq!(
                serde_json::to_value(world.resource::<Resources>()).unwrap(),
                refreshed
            );
            assert_eq!(world.resource::<Resources>().material, 1234.0);
            assert_eq!(world.resource::<Resources>().gene_point, 56.0);
            assert_eq!(world.resource::<Planet>().cycles, cycles);
            assert_eq!(world.resource::<Planet>().stat.history().len(), history);
            assert_eq!(world.resource::<CycleCache>().domain[p].unwrap().0, id);
            assert_eq!(
                world.resource_mut::<Sim>().civ_sum.get_mut(id).total_pop_prev,
                17.0
            );
        }
        // Cycle-only bookkeeping resets and counts the settlement exactly once.
        world.run_system_cached(civ_energy::update_civ_energy).unwrap();
        assert_eq!(
            world.resource_mut::<Sim>().civ_sum.get_mut(id).total_pop_prev,
            100.0
        );
        world.run_schedule(PlanetRefresh);
        assert_eq!(
            world.resource_mut::<Sim>().civ_sum.get_mut(id).total_pop_prev,
            100.0
        );
    }

    #[test]
    fn queued_purchases_refresh_between_attempts_and_respect_all_limits() {
        // Material, power, building limit, and a successful +5 batch.
        for (material, power, limit, built) in [
            (250.0, -1.0, 20, 2),
            (1000.0, -10.0, 20, 2),
            (1000.0, -1.0, 3, 2),
            (1000.0, -1.0, 20, 5),
        ] {
            let mut app = test_app();
            let world = app.world_mut();
            let kind = SpaceBuilding::AsteroidMiningStation;
            let mut params = world.resource_mut::<Params>();
            let attrs = params.space_buildings.get_mut(&kind).unwrap();
            attrs.cost = 100.0;
            attrs.power = power;
            attrs.build_max = Some(limit);
            world.resource_mut::<Resources>().material = material;
            world.run_schedule(PlanetRefresh);
            let before = world.resource::<Resources>().clone();
            let count = world.resource::<Planet>().space_building(kind).n;
            let income = match world.resource::<Params>().building_attrs(kind).effect {
                Some(BuildingEffect::ProduceMaterial { mass }) => mass,
                _ => panic!("mining station must produce material"),
            };
            for _ in 0..5 {
                world
                    .commands()
                    .run_system_cached_with(SpaceBuilding::build, kind);
                world.commands().run_schedule(PlanetRefresh);
            }
            world.flush();
            assert_eq!(
                world.resource::<Planet>().space_building(kind).n,
                count + built
            );
            let res = world.resource::<Resources>();
            assert_eq!(res.material, material - built as f32 * 100.0);
            assert_eq!(res.used_power, before.used_power - built as f32 * power);
            assert_eq!(
                res.diff_material,
                before.diff_material + built as f32 * income
            );
            assert_eq!(res.gene_point, before.gene_point);
            assert_eq!(world.resource::<Planet>().cycles, 0);
            assert_eq!(
                world.resource::<CycleCache>().working_buildings[&BuildingKind::Space(kind)],
                count + built
            );

            world
                .commands()
                .run_system_cached_with(SpaceBuilding::demolish, (kind, built));
            world.commands().run_schedule(PlanetRefresh);
            world.flush();
            assert_eq!(world.resource::<Planet>().space_building(kind).n, count);
            assert_eq!(world.resource::<Resources>().used_power, before.used_power);
            assert_eq!(
                world.resource::<Resources>().diff_material,
                before.diff_material
            );
            assert_eq!(
                world.resource::<Resources>().material,
                material - built as f32 * 100.0
            );
            assert_eq!(world.resource::<Planet>().cycles, 0);
        }
    }

    #[test]
    fn warmup_and_headless_cycles_run_the_same_simulation() {
        let params = test_params();
        let (planet, map, res, civs, events) = Planet::new(&params.default_start_params, &params);
        assert_eq!(res.material, 0.0);
        assert!(res.power > 0.0);
        assert!(res.diff_material > 0.0);
        // These values are written by the plugin-registered heat-transfer systems.
        // Installing only schedule() during generation left the average at zero.
        assert!(planet.stat.average_air_temp.is_finite());
        assert!(planet.stat.average_air_temp > 0.0);
        assert!(map.iter().any(|tile| tile.sea_temp.is_finite()));
        assert_eq!(planet.cycles, 0);
        assert_eq!(planet.stat.history().len(), 1);
        let sim = Sim::new_from_map(&planet, &map, &params);
        let cache = CycleCache::new(&planet);
        let mut app = App::new();
        app.add_plugins(SimulationPlugin);
        let tiles = TileEntities::spawn_in_world(app.world_mut(), &map);
        app.insert_resource(tiles)
            .insert_resource(res)
            .insert_resource(civs)
            .insert_resource(events)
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
            assert!(sim.atmo_heat_cap.iter().all(|value| *value > 0.0));
            assert!(sim.sea_heat_cap.iter().any(|value| *value > 0.0));
            let world = app.world_mut();
            let mut query = world.query::<&Tile>();
            assert!(query.iter(world).all(|tile| tile.temp.is_finite()));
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
        let world = app.world_mut();
        let index = world.resource::<TileEntities>().clone();
        let saved_map = index.extract_map_world(world);
        let bytes = save::to_vec(
            world.resource::<Planet>(),
            world.resource::<Resources>(),
            world.resource::<Civs>(),
            world.resource::<Events>(),
            &saved_map,
        )
        .unwrap();
        let (restored, restored_map, restored_res, _, _) = save::from_slice(&bytes).unwrap();
        assert_eq!(
            serde_json::to_value(restored_res).unwrap(),
            serde_json::to_value(world.resource::<Resources>()).unwrap(),
        );
        assert_eq!(restored.cycles, 3);
        assert_eq!(restored_map.sides(), (16, 8));
    }
    #[test]
    fn event_systems_advance_and_retire_independent_events() {
        let mut app = test_app();
        let world = app.world_mut();
        let id = AnimalId::from("fox").unwrap();
        world.resource_mut::<Civs>().get_or_insert(id).name = Some("Foxes".into());
        let mut events = world.resource_mut::<Events>();
        events.start_event(
            PlanetEvent::Plague(PlagueEvent {
                i: 0,
                start_pos: Coords(0, 0),
            }),
            None,
        );
        events.start_event(
            PlanetEvent::Decadence(DecadenceEvent {
                id,
                start_pos: Coords(0, 0),
                remaining_cycles: 3,
                age: Age::Iron,
            }),
            2,
        );
        events.start_event(PlanetEvent::Exodus(ExodusEvent { id }), None);
        world.run_schedule(PlanetSimulation);
        assert!(world.resource::<Civs>().is_empty());
        let events = world.resource::<Events>();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].progress, 1);
        assert!(matches!(
            events[0].event,
            PlanetEvent::Decadence(DecadenceEvent {
                remaining_cycles: 2,
                ..
            })
        ));
        world.run_schedule(PlanetSimulation);
        assert!(world.resource::<Events>().is_empty());
    }

    #[test]
    fn settlement_cycles_read_controls_and_update_independent_civilizations() {
        let mut app = test_app();
        let world = app.world_mut();
        let id = AnimalId::from("fox").unwrap();
        world.resource_mut::<Params>().animals.insert(
            id,
            ron::from_str(include_str!("../../assets/animals/fox.animal.ron")).unwrap(),
        );
        // A habitable settlement below capacity isolates the growth-control behavior.
        let oxygen_mass = 0.21 * world.resource::<Params>().sim.mol_per_atm * 32.0;
        world
            .resource_mut::<Planet>()
            .atmo
            .set_mass(GasKind::Oxygen, oxygen_mass);
        world.run_system_cached(atmo::sim_atmosphere).unwrap();
        world.resource_mut::<Planet>().cycles = 1;
        let mut tile = tile_mut(world, Coords(0, 0));
        tile.biome = Biome::Grassland;
        tile.temp = 293.15;
        tile.biomass = 4.0;
        tile.fertility = 100.0;
        tile.structure = Some(Structure::Settlement(Settlement {
            id,
            pop: 1.0.into(),
            ..Default::default()
        }));
        drop(tile);
        world
            .resource_mut::<Civs>()
            .get_or_insert(id)
            .civ_control
            .pop_growth = 0;
        world.run_schedule(PlanetRefresh);
        world.run_system_cached(civ_energy::update_civ_energy).unwrap();
        world.run_system_cached(civ::advance_settlements).unwrap();
        world.run_system_cached(civ::update_civilizations).unwrap();
        let civs = world.resource::<Civs>();
        assert_eq!(civs.len(), 1);
        assert_eq!(civs[0].total_pop, 1.0);
        assert_eq!(civs[0].total_settlement[0], 1);
        assert!(civs[0].total_energy_consumption.iter().sum::<f32>() > 0.0);
        for _ in 0..3 {
            world.run_schedule(PlanetSimulation);
        }
    }

    #[test]
    fn troops_only_attack_settlements_in_an_active_war() {
        let params = test_params();
        let a = AnimalId::from("fox").unwrap();
        let b = AnimalId::from("rat").unwrap();
        for at_war in [false, true] {
            let (planet, map, res, civs, mut events) =
                Planet::new(&params.default_start_params, &params);
            let sim = Sim::new_from_map(&planet, &map, &params);
            let cache = CycleCache::new(&planet);
            let target = Coords(1, 0);
            if at_war {
                events.start_event(
                    PlanetEvent::War(WarEvent {
                        i: 7,
                        kind: WarKind::interspecies(b, a),
                        start_pos: None,
                        ceased: false,
                    }),
                    10,
                );
            }
            let mut app = App::new();
            app.add_plugins(SimulationPlugin);
            let tiles = TileEntities::spawn_in_world(app.world_mut(), &map);
            app.insert_resource(tiles)
                .insert_resource(planet)
                .insert_resource(res)
                .insert_resource(civs)
                .insert_resource(events)
                .insert_resource(sim)
                .insert_resource(cache)
                .insert_resource(params.clone());
            let world = app.world_mut();
            tile_mut(world, target).structure = Some(Structure::Settlement(Settlement {
                id: b,
                ..Default::default()
            }));
            let source = tile_entity(world, Coords(0, 0));
            world.entity_mut(source).insert(TileTroop {
                id: a,
                age: Age::Iron,
                dest: target,
                str: 1.0,
            });
            world.run_system_cached(war::advance_troops).unwrap();
            world.flush();
            let target_entity = tile_entity(world, target);
            let battle = world.get::<TileWar>(target_entity).copied();
            assert_eq!(battle.is_some(), at_war);
            if at_war {
                assert!(matches!(battle, Some(TileWar { i: 7, .. })));
            }
        }
    }

    #[test]
    fn war_ceases_when_either_civilization_is_extinct() {
        let mut app = test_app();
        let world = app.world_mut();
        let a = AnimalId::from("fox").unwrap();
        let b = AnimalId::from("rat").unwrap();
        world.resource_mut::<Civs>().get_or_insert(a);
        world.resource_mut::<Events>().start_event(
            PlanetEvent::War(WarEvent {
                i: 0,
                kind: WarKind::interspecies(a, b),
                start_pos: None,
                ceased: false,
            }),
            10,
        );
        world.run_system_cached(war::sim_war).unwrap();
        assert!(world.resource::<Events>().in_war(a, b).is_none());
    }
}
