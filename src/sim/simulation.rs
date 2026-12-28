use crate::civilization::civ::{CivHistory, CivParams, Civs};
use crate::civilization::civ_energy::CivEnergyParams;
use crate::civilization::war::WarSimParams;
use crate::climate::atmosphere::AtmoParams;
use crate::climate::heat_transfer::HeatTransferParams;
use crate::climate::water::WaterParams;
use crate::ecology::animal::{AnimalAttrMap, AnimalEvolution, AnimalParams, CivProb};
use crate::events::TileEventState;
use crate::events::tile::troop::TileTroop;
use crate::events::tile::vehicle::Vehicle;
use crate::events::tile::war::TileWar;
use crate::reporting::stat::{HistoryParams, PlanetStats};
use crate::sim::new::StartDefaults;
use crate::sim::resources::{ResourceParams, Resources};
use crate::terrain::biome::{Biome, Forestation};
use crate::world::{AttrMap, Planet};
use bevy::asset::AssetPlugin;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::scene::ScenePlugin;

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
            .init_resource::<CivHistory>()
            .init_resource::<PlanetStats>()
            .init_resource::<Forestation>()
            .init_resource::<AnimalEvolution>()
            .init_resource::<CivProb>()
            .add_observer(crate::events::observe_vehicle)
            .add_observer(crate::events::geological::observe_eruption_effect)
            .add_observer(crate::events::observe_removed::<Vehicle>)
            .add_observer(crate::events::observe_removed::<TileTroop>)
            .add_observer(crate::events::observe_removed::<TileWar>)
            .init_schedule(PlanetRefresh)
            .add_systems(
                PlanetRefresh,
                (
                    crate::civilization::civ_energy::update_civ_domain,
                    Resources::update_gene_income,
                ),
            )
            .add_schedule(schedule())
            // Modules that own their systems contribute them to their stage.
            .add_plugins(crate::climate::heat_transfer::HeatTransfer {});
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
    schedule.configure_sets((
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
    ));
    schedule.add_systems((
        (PlanetRefresh::run, begin_cycle).in_set(PlanetStage::BeginCycle),
        crate::climate::atmosphere::sim_atmosphere.in_set(PlanetStage::Atmosphere),
        (
            crate::civilization::civ_energy::update_civ_energy,
            crate::civilization::civ_energy::update_congestion,
        )
            .in_set(PlanetStage::CivEnergy),
        (
            crate::events::geological::apply_eruption_effects,
            <crate::events::geological::Eruption as TileEventState>::tick
                .after(crate::events::geological::apply_eruption_effects),
            crate::events::geological::insert_random_eruption
                .after(<crate::events::geological::Eruption as TileEventState>::tick),
            crate::events::advance,
            crate::events::choose_destination,
            crate::events::arrive_vehicles.after(crate::events::choose_destination),
            crate::events::settle_vehicles.after(crate::events::arrive_vehicles),
            crate::civilization::war::advance_troops,
        )
            .in_set(PlanetStage::TileEvent),
        (
            crate::climate::water::sim_update_sea_level,
            crate::climate::water::sim_advance_rainfall_calc,
            crate::climate::water::sim_snow_calc,
        )
            .in_set(PlanetStage::Water),
        // crate::terrain::biome::sim_biome.in_set(PlanetStage::Biome),
        // crate::ecology::animal::sim_animal.in_set(PlanetStage::Animal),
        // (
        //     crate::civilization::civ::advance_settlements,
        //     crate::civilization::civ_energy::consume_buried_carbon,
        //     crate::civilization::civ::update_civilizations,
        //     crate::civilization::war::sim_settlement_str.run_if(crate::civilization::civ::no_exodus),
        //     crate::civilization::civ::spawn_vehicles.run_if(crate::civilization::civ::random_event_turn::<1>),
        //     crate::civilization::decadence::cause_decadence_random.run_if(crate::civilization::civ::random_event_turn::<3>),
        //     crate::civilization::war::cause_war_random.run_if(crate::civilization::civ::random_event_turn::<4>),
        //     crate::civilization::war::spawn_troops.run_if(crate::civilization::civ::no_exodus),
        // )
        //     .chain()
        //     .in_set(PlanetStage::Civ),
        // (
        //     crate::ecology::plague::sim_plague,
        //     crate::civilization::decadence::sim_decadence,
        //     crate::civilization::war::sim_war,
        //     crate::civilization::exodus::sim_exodus,
        //     event::finish_events,
        //     crate::civilization::exodus::cause_exodus,
        // )
        //     .chain()
        //     .in_set(PlanetStage::Event),
        crate::reporting::stat::record_stats.in_set(PlanetStage::Stats),
    ));
    schedule
}

fn begin_cycle(mut planet: ResMut<Planet>, mut res: ResMut<Resources>) {
    planet.cycles += 1;
    res.apply_diff();
}

// fn record_stats(mut planet: ResMut<Planet>, params: Res<Params>, tiles: Tiles) {
//     crate::reporting::stat::record_stats(&mut planet, &tiles, &params);
// }

/// Create an isolated simulation with the calling world's loaded tuning.
pub fn simulation_app(
    start: Res<StartDefaults>,
    atmo: Res<AtmoParams>,
    heat: Res<HeatTransferParams>,
    water: Res<WaterParams>,
    biomes: Res<AttrMap<Biome>>,
    animals: Res<AnimalAttrMap>,
    animal: Res<AnimalParams>,
    civ: Res<CivParams>,
    energy: Res<CivEnergyParams>,
    resources: Res<ResourceParams>,
    war: Res<WarSimParams>,
    history: Res<HistoryParams>,
) -> App {
    let mut app = App::new();
    app.add_plugins((SimulationPlugin, AssetPlugin::default(), ScenePlugin))
        .insert_resource(start.clone())
        .insert_resource(atmo.clone())
        .insert_resource(heat.clone())
        .insert_resource(water.clone())
        .insert_resource(biomes.clone())
        .insert_resource(animals.clone())
        .insert_resource(animal.clone())
        .insert_resource(civ.clone())
        .insert_resource(energy.clone())
        .insert_resource(resources.clone())
        .insert_resource(war.clone())
        .insert_resource(history.clone());
    app
}
