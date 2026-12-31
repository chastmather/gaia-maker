use bevy::ecs::world::FromWorld;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Monitoring thresholds from `assets/params/default.monitoring.ron`.
#[derive(Clone, Debug, Serialize, Deserialize, FromWorld, Resource, Asset, TypePath)]
pub struct MonitoringParams {
    #[serde(rename = "interval_cycles")]
    pub sample_period: usize,
    pub warn_high_temp_threshold: f32,
    pub warn_low_temp_threshold: f32,
    pub warn_low_oxygen_threshold: f32,
    pub warn_low_carbon_dioxide_threshold: f32,
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<MonitoringParams>(app, "params/default.monitoring.ron");
}

pub(super) fn maintain_records(
    planet: Res<crate::world::Planet>,
    stats: Res<super::stat::PlanetStats>,
    monitoring: Res<MonitoringParams>,
    config: Res<crate::manage_planet::ManageConfig>,
    mut reports: ResMut<super::report::Reporting>,
    atmo: Res<crate::sim::climate::atmosphere::Atmosphere>,
) {
    use super::report::ReportContent;
    let cycles = planet.cycles;
    if cycles % monitoring.sample_period != 1 {
        return;
    }
    reports.remove_outdated(cycles, config.report_lifespan);
    for (active, warning) in [
        (
            stats.average_air_temp > monitoring.warn_high_temp_threshold,
            ReportContent::WarnHighTemp,
        ),
        (
            stats.average_air_temp < monitoring.warn_low_temp_threshold,
            ReportContent::WarnLowTemp,
        ),
        (
            atmo.pp_o2() < monitoring.warn_low_oxygen_threshold,
            ReportContent::WarnLowOxygen,
        ),
        (
            atmo.pp_co2() < monitoring.warn_low_carbon_dioxide_threshold,
            ReportContent::WarnLowCarbonDioxide,
        ),
    ] {
        if active {
            reports.append_persitent_warn(cycles, warning);
        } else {
            reports.remove_persitent_warn(&warning);
        }
    }
}
