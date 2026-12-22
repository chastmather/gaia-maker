use crate::civilization::civ::Settlement;
use crate::climate::atmosphere::{Atmosphere, GasKind};
use crate::ecology::animal::AnimalId;
use crate::world::Planet;
use bevy::ecs::world::FromWorld;
use bevy::prelude::*;
use std::collections::VecDeque;

use bevy::platform::collections::HashMap;
use serde::{Deserialize, Serialize};

/// Cycle history tuning from `assets/params/default.history.ron`.
#[derive(Clone, Debug, Serialize, Deserialize, FromWorld, Resource, Asset, TypePath)]
pub struct HistoryParams {
    pub max_record: usize,
    pub interval_cycles: u64,
}

/// Planet-wide statistics.
///
/// These values are stored as `f32`; the reduction loops that produce them
/// accumulate in `f64` and narrow once here.
#[derive(Clone, Debug, Serialize, Deserialize, Resource, Default)]
pub struct PlanetStats {
    pub average_air_temp: f32,
    pub average_sea_temp: f32,
    pub average_rainfall: f32,
    pub sum_biomass: f32,
    pub sum_buried_carbon: f32,
    history: VecDeque<Record>,
    #[serde(default)]
    pub animal_count: HashMap<AnimalId, usize>,
}

impl PlanetStats {
    pub fn new() -> Self {
        default()
    }

    pub fn history(&self) -> &VecDeque<Record> {
        &self.history
    }

    pub fn record(&self, cycles: u64, params: &HistoryParams) -> Option<&Record> {
        let n = cycles / params.interval_cycles;
        self.history.get(n as usize)
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    fn push_record(&mut self, record: Record, max_record: usize) {
        self.history.push_front(record);
        if self.history.len() > max_record {
            self.history.pop_back();
        }
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Record {
    pub average_air_temp: f32,
    pub average_sea_temp: f32,
    pub average_rainfall: f32,
    pub biomass: f32,
    pub buried_carbon: f32,
    pub p_o2: f32,
    pub p_n2: f32,
    pub p_co2: f32,
    pub pop: HashMap<AnimalId, f32>,
}

impl Record {
    fn log_record(
        atmo: &Atmosphere,
        average_air_temp: f32,
        average_sea_temp: f32,
        average_rainfall: f32,
        pop: HashMap<AnimalId, f32>,
        biomass: f32,
        buried_carbon: f32,
    ) -> Self {
        Self {
            average_air_temp,
            average_sea_temp,
            average_rainfall,
            biomass,
            buried_carbon,
            p_o2: atmo.partial_pressure(GasKind::Oxygen),
            p_n2: atmo.partial_pressure(GasKind::Nitrogen),
            p_co2: atmo.partial_pressure(GasKind::CarbonDioxide),
            pop,
        }
    }

    pub fn pop(&self, animal_id: Option<AnimalId>) -> f32 {
        if let Some(animal_id) = animal_id {
            self.pop.get(&animal_id).copied().unwrap_or_default()
        } else {
            self.pop.values().sum()
        }
    }
}

/// Append a history record on the configured interval.
pub(crate) fn record_stats(
    planet: Res<Planet>,
    params: Res<HistoryParams>,
    mut stats: ResMut<PlanetStats>,
    settlements: Query<&Settlement>,
) {
    if planet.cycles % params.interval_cycles != 0 {
        return;
    }

    let mut pop = HashMap::default();
    for settlement in &settlements {
        *pop.entry(settlement.id).or_default() += f64::from(settlement.pop) as f32;
    }

    let (average_air_temp, average_sea_temp, average_rainfall) = (
        stats.average_air_temp,
        stats.average_sea_temp,
        stats.average_rainfall,
    );
    let record = Record::log_record(
        &planet.atmo,
        average_air_temp,
        average_sea_temp,
        average_rainfall,
        pop,
        stats.sum_biomass,
        stats.sum_buried_carbon,
    );
    stats.push_record(record, params.max_record);
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<HistoryParams>(app, "params/default.history.ron");
}
