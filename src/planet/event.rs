use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::*;

#[derive(Clone, Debug, Default, Resource, Deref, DerefMut)]
pub struct Events(Vec<EventInstance>);

impl Events {
    pub fn start_event(
        &mut self,
        event: PlanetEvent,
        duration: impl Into<Option<u64>>,
    ) -> EventInstance {
        let event = EventInstance {
            event,
            duration: duration.into(),
            progress: 0,
        };
        self.0.push(event);
        event
    }

    pub fn filter_kind(&self, kind: PlanetEventKind) -> impl Iterator<Item = &EventInstance> {
        self.0.iter().filter(move |e| e.event.kind() == kind)
    }

    pub fn in_war(&self, a: AnimalId, b: AnimalId) -> Option<WarEvent> {
        self.iter().find_map(|e| match e.event {
            PlanetEvent::War(war_event)
                if !war_event.ceased && WarKind::interspecies(a, b) == war_event.kind =>
            {
                Some(war_event)
            }
            _ => None,
        })
    }

    pub fn find_exodus(&self) -> Option<AnimalId> {
        self.iter().find_map(|e| e.event.exodus().map(|e| e.id))
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct EventInstance {
    pub event: PlanetEvent,
    pub progress: u64,
    pub duration: Option<u64>,
}

/// Age and expire events after their domain systems have run.
pub fn finish_events(mut events: ResMut<Events>, sim: Res<Sim>) {
    for event in events.iter_mut() {
        event.progress += 1;
    }
    events.retain(|event| {
        if event
            .duration
            .is_some_and(|duration| event.progress >= duration)
        {
            return false;
        }
        !matches!(event.event, PlanetEvent::War(WarEvent { i, kind: WarKind::CivilWar, .. })
            if matches!(sim.war_counter.get(&i), Some(0) | None))
    });
}

impl Serialize for Events {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("Events", 1)?;
        state.serialize_field("in_progress", &self.0)?;
        state.end()
    }
}
impl<'de> Deserialize<'de> for Events {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct SavedEvents {
            in_progress: Vec<EventInstance>,
        }
        Ok(Self(SavedEvents::deserialize(deserializer)?.in_progress))
    }
}
