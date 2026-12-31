use super::*;
use crate::sim::PlanetSimulationSet;

pub mod civ;
pub mod civ_energy;
pub mod decadence;
pub mod exodus;
mod render;
pub mod vehicle;
pub mod war;

pub(super) struct CivilizationPlugin;

impl Plugin for CivilizationPlugin {
    fn build(&self, app: &mut App) {
        crate::assets::ron_resource::<civ::CivParams>(app, "params/default.civ.ron");
        crate::assets::ron_resource::<civ_energy::CivEnergyParams>(
            app,
            "params/default.energy.ron",
        );
        crate::assets::ron_resource::<war::WarSimParams>(app, "params/default.war.ron");
        app.add_observer(|_: On<crate::sim::RefreshPlanet>, mut commands: Commands| {
            commands.run_system_cached(civ_energy::update_civ_domain);
        })
        .add_observer(
            |_: On<crate::manage_planet::NewPlanetRequested>, mut commands: Commands| {
                commands.insert_resource(civ::Civs::default());
                commands.insert_resource(civ::CivHistory::default());
            },
        )
        .init_resource::<civ_energy::CycleCache>()
        .init_resource::<civ::Civs>()
        .init_resource::<civ::CivHistory>()
        .add_systems(
            FixedUpdate,
            (
                civ_energy::update_civ_energy,
                civ_energy::update_congestion,
                civ_energy::update_civ_domain,
                war::advance_troops,
            )
                .in_set(PlanetSimulationSet),
        )
        .add_plugins(buildings::BuildingsPlugin)
        .add_plugins(vehicle::VehiclePlugin);
    }
}
