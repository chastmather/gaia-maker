use super::*;
use crate::sim::civilization::civ::Age;
use crate::sim::ecology::animal::AnimalId;
use bevy::prelude::*;
use geom::Coords;
use serde::{Deserialize, Serialize};

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::mem::discriminant;

#[derive(Resource, Clone, Default, Debug, Serialize, Deserialize, derive_more::IntoIterator)]
pub struct Reporting {
    count: Reverse<u64>,
    #[into_iterator(owned, ref)]
    reports: BTreeMap<Reverse<u64>, Report>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub cycles: usize,
    pub content: ReportContent,
    kind: ReportKind,
}

impl Report {
    fn is_persistent(&self) -> bool {
        self.kind == ReportKind::Persistent
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum ReportKind {
    Transient,
    Persistent,
}

impl Reporting {
    pub fn append(&mut self, cycles: usize, content: ReportContent) {
        self.insert(ReportKind::Transient, cycles, content);
    }

    fn insert(&mut self, kind: ReportKind, cycles: usize, content: ReportContent) {
        self.count = Reverse(self.count.0.wrapping_add(1));
        self.reports.insert(
            self.count,
            Report {
                cycles,
                content,
                kind,
            },
        );
    }

    pub fn iter(&self) -> impl Iterator<Item = &Report> {
        self.reports.values()
    }

    // TODO: Replace the persistent-warning collection with a warning-states
    // enum: the check is whether the planet is in warning state X and needs
    // its warning drawn or refreshed.
    pub fn append_persitent_warn(&mut self, cycles: usize, content: ReportContent) {
        if let Some(report) = self
            .reports
            .values_mut()
            .find(|report| report.is_persistent() && report.content == content)
        {
            if cycles - report.cycles > 1000 {
                report.cycles = cycles;
            }
        } else {
            self.insert(ReportKind::Persistent, cycles, content);
        }
    }

    pub fn remove_persitent_warn(&mut self, target: &ReportContent) {
        self.reports.retain(|_, report| {
            !(report.kind == ReportKind::Persistent
                && discriminant(&report.content) == discriminant(target))
        });
    }

    pub fn remove_outdated(&mut self, cycles: usize, span: usize) {
        self.reports.retain(|_, report| match report.kind {
            ReportKind::Persistent => true,
            ReportKind::Transient => report.cycles + span > cycles,
        });
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum ReportContent {
    WarnHighTemp,
    WarnLowTemp,
    WarnLowOxygen,
    WarnLowCarbonDioxide,
    EventAnimalBorn {
        pos: Coords,
        animal: AnimalId,
    },
    // Historical name, kept so existing saves with this report still load.
    #[serde(rename = "EventAchiveCivilization")]
    EventAchieveCivilization {
        pos: Coords,
        animal: AnimalId,
    },
    EventCivilized {
        pos: Coords,
        animal: AnimalId,
    },
    EventCivAdvance {
        pos: Coords,
        id: AnimalId,
        name: String,
        age: Age,
    },
    EventCivExtinct {
        id: AnimalId,
        name: String,
    },
    EventCivDecadence {
        pos: Coords,
        id: AnimalId,
        name: String,
    },
    EventNuclearWar {},
    EventInterSpeciesWar {
        id_a: AnimalId,
        id_b: AnimalId,
        name_a: String,
        name_b: String,
    },
    EventInterSpeciesWarCeased {
        id_a: AnimalId,
        id_b: AnimalId,
        name_a: String,
        name_b: String,
    },
    EventExodus {
        id: AnimalId,
        name: String,
    },
    EventExodusCompleted {
        id: AnimalId,
        name: String,
    },
}

impl ReportContent {
    pub fn pos(&self) -> Option<Coords> {
        match self {
            Self::EventAnimalBorn { pos, .. }
            | Self::EventAchieveCivilization { pos, .. }
            | Self::EventCivilized { pos, .. }
            | Self::EventCivAdvance { pos, .. } => Some(*pos),
            _ => None,
        }
    }
}
