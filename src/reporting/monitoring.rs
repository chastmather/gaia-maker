use crate::climate::atmosphere::GasKind;
use crate::reporting::report::ReportContent;
use crate::reporting::stat::PlanetStats;
use crate::world::Planet;
use bevy::ecs::world::FromWorld;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Monitoring thresholds from `assets/params/default.monitoring.ron`.
#[derive(Clone, Debug, Serialize, Deserialize, FromWorld, Resource, Asset, TypePath)]
pub struct MonitoringParams {
    pub interval_cycles: u64,
    pub warn_high_temp_threshold: f32,
    pub warn_low_temp_threshold: f32,
    pub warn_low_oxygen_threshold: f32,
    pub warn_low_carbon_dioxide_threshold: f32,
}

impl Planet {
    pub fn monitor(&mut self, stats: &PlanetStats, params: &MonitoringParams, report_span: u64) {
        if self.cycles % params.interval_cycles != 1 {
            return;
        }

        self.reports.remove_outdated(self.cycles, report_span);

        // Temperature warnings
        if stats.average_air_temp > params.warn_high_temp_threshold {
            self.reports
                .append_persitent_warn(self.cycles, ReportContent::WarnHighTemp);
        } else {
            self.reports.remove_persitent_warn(&ReportContent::WarnHighTemp);
        }

        if stats.average_air_temp < params.warn_low_temp_threshold {
            self.reports
                .append_persitent_warn(self.cycles, ReportContent::WarnLowTemp);
        } else {
            self.reports.remove_persitent_warn(&ReportContent::WarnLowTemp);
        }

        // Atmosphere warnings
        if self.atmo.partial_pressure(GasKind::Oxygen) < params.warn_low_oxygen_threshold {
            self.reports
                .append_persitent_warn(self.cycles, ReportContent::WarnLowOxygen);
        } else {
            self.reports
                .remove_persitent_warn(&ReportContent::WarnLowOxygen);
        }

        if self.atmo.partial_pressure(GasKind::CarbonDioxide)
            < params.warn_low_carbon_dioxide_threshold
        {
            self.reports
                .append_persitent_warn(self.cycles, ReportContent::WarnLowCarbonDioxide);
        } else {
            self.reports
                .remove_persitent_warn(&ReportContent::WarnLowCarbonDioxide);
        }
    }
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<MonitoringParams>(app, "params/default.monitoring.ron");
}
