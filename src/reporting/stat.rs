use std::collections::VecDeque;

use super::*;
use crate::{
    sim::civilization::civ::{Population, Settlement},
    sim::climate::atmosphere::Atmosphere,
    sim::ecology::animal::AnimalId,
    world::Planet,
};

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
    #[serde(default)]
    pub animal_count: HashMap<AnimalId, usize>,
}

#[derive(Resource, derive_more::IntoIterator, Default, Clone, Asset, TypePath, Deserialize)]
pub struct PlanetHistory {
    #[into_iterator(owned, ref)]
    #[serde(skip)]
    history: VecDeque<Record>,
    max_record: usize,
    interval_cycles: usize,
}

impl PlanetHistory {
    /// Return the record taken at `cycles`, if it is still in the retained window.
    pub fn record(&self, cycle: usize) -> Option<&Record> {
        self.history.iter().find(|r| r.cycle == cycle)
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    fn push_record(&mut self, record: Record) {
        self.history.push_front(record);
        if self.history.len() > self.max_record {
            self.history.pop_back();
        }
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Record> {
        (&self).into_iter()
    }
    pub fn graph_max(&self) -> f64 {
        (self.max_record - 1) as f64 * self.interval_cycles as f64
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub stats: PlanetStats,
    pub atmo: Atmosphere,
    pub pop: HashMap<AnimalId, Population>,
    cycle: usize,
}

impl Record {
    pub fn pop_of(&self, animal_id: AnimalId) -> Population {
        self.pop.get(&animal_id).copied().unwrap_or_default()
    }

    pub fn pop_total(&self) -> Population {
        self.pop.values().copied().sum()
    }
    #[deprecated = "to get compiling, delete ASAP"]
    pub fn total_raw(&self) -> usize {
        self.pop_total().0
    }

    pub fn cycle(&self) -> usize {
        self.cycle
    }
}

/// Append a history record on the configured interval.
pub(crate) fn record_stats(
    planet: Res<Planet>,
    atmo: Res<Atmosphere>,
    stats: Res<PlanetStats>,
    settlements: Query<&Settlement>,
    mut history: ResMut<PlanetHistory>,
) {
    let cycles = planet.cycles;
    let interval_cycles = history.interval_cycles;

    if cycles % interval_cycles == 0 {
        let pop = settlements.into_iter().map(|s| (s.id, s.pop)).collect();

        history.push_record(Record {
            stats: stats.clone(),
            atmo: atmo.clone(),
            pop,
            cycle: cycles,
        });
    }
}
