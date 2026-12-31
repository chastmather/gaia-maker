use super::*;
use std::time::Duration;

use bevy::app::PluginGroupBuilder;

use crate::{manage_planet::ManageConfig, ui::WindowsOpenState, world::Planet};

pub mod buildings;
pub mod civilization;
pub mod climate;
pub mod ecology;
pub mod events;
pub mod new;
pub mod params;
pub mod resources;
pub mod terrain;

/// Holds data for simulation
#[derive(Resource)]
pub struct Sim {
    /// Base seed for deterministic per-tile RNG streams
    pub seed: u64,
    /// Fast rng for simulation
    pub rng: SmallRng,
}

impl Sim {
    pub fn new() -> Self {
        let mut rng = crate::support::misc::get_rng();
        let seed: u64 = rng.random();

        Sim { rng, seed }
    }
}

/// Systems that advance or observe the planet simulation each fixed tick.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlanetSimulationSet;

/// Request to rebuild derived state without advancing time or awarding income.
#[derive(Event)]
pub struct RefreshPlanet;

/// Business-logic plugins that make up the planet simulation.
pub(crate) struct SimulationPlugins;

impl PluginGroup for SimulationPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(SimulationGate)
            .add(new::PlanetGenerationPlugin)
            .add_group(crate::sim::climate::ClimatePlugins)
            .add(crate::sim::ecology::EcologyPlugin)
            .add(crate::sim::terrain::TerrainPlugin)
            .add(crate::sim::civilization::CivilizationPlugin)
            .add(crate::reporting::ReportingPlugin)
            .add(crate::sim::events::EventsPlugin)
    }
}

struct SimulationGate;

impl Plugin for SimulationGate {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            FixedUpdate,
            PlanetSimulationSet
                .run_if(new::warming_up.or_else(in_state(GameState::InGame).and_then(sim_gate))),
        )
        .add_systems(FixedUpdate, advance_cycle.in_set(PlanetSimulationSet));
    }
}

fn sim_gate(
    speed: Res<GameSpeed>,
    time: Res<Time<Real>>,
    wos: Res<WindowsOpenState>,
    conf: Res<ManageConfig>,
    (mut last_advance_planet, mut last_frame, mut delay_counter): (
        Local<Duration>,
        Local<Duration>,
        Local<u8>,
    ),
) -> bool {
    if wos.save || wos.load {
        return false;
    }

    let now = time.elapsed();

    let advance_planet = match *speed {
        GameSpeed::Paused => false,
        GameSpeed::Slow => {
            now - *last_advance_planet > Duration::from_millis(conf.slow_speed_sim_duration_ms)
        }
        GameSpeed::Medium => {
            now - *last_advance_planet > Duration::from_millis(conf.medium_speed_sim_duration_ms)
        }
        GameSpeed::Fast => {
            let diff = now - *last_frame;
            if diff > Duration::from_millis(1000 / 50) {
                let n = diff.subsec_millis() / (1000 / 60);
                *delay_counter = delay_counter.saturating_add(n as u8);
            } else {
                *delay_counter = delay_counter.saturating_sub(1);
            }
            if *delay_counter < 100 {
                true
            } else {
                now - *last_advance_planet
                    > Duration::from_millis(conf.medium_speed_sim_duration_ms / 2)
            }
        }
    };
    let advance_planet = if advance_planet {
        now - *last_frame < Duration::from_millis(1000 / 30)
    } else {
        advance_planet
    };

    if advance_planet {
        // debug::clear_logs(hover_tile.as_deref().and_then(HoverTile::coords));
        *last_advance_planet = now;
    }
    *last_frame = now;
    advance_planet
}

pub(crate) fn advance_cycle(mut planet: ResMut<Planet>) {
    planet.cycles += 1;
}
