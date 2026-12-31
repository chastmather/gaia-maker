use super::*;

pub mod achievement;
pub mod monitoring;
pub mod report;
pub mod stat;

pub(crate) struct ReportingPlugin;

impl Plugin for ReportingPlugin {
    fn build(&self, app: &mut App) {
        monitoring::assets(app);
        crate::assets::ron_resource::<stat::PlanetHistory>(app, "params/default.history.ron");
        app.add_observer(
            |_: On<crate::manage_planet::NewPlanetRequested>,
             mut commands: Commands,
             mut history: ResMut<stat::PlanetHistory>| {
                history.clear_history();
                commands.insert_resource(stat::PlanetStats::default());
                commands.insert_resource(report::Reporting::default());
            },
        )
        .init_resource::<stat::PlanetStats>()
        .init_resource::<report::Reporting>()
        .add_systems(
            FixedUpdate,
            (stat::record_stats, monitoring::maintain_records)
                .in_set(crate::sim::PlanetSimulationSet)
                .after(crate::sim::advance_cycle)
                .run_if(in_state(GameState::InGame)),
        );
    }
}
