//! Save boundary for the independent planet, economy, civilization and event resources.
//!
//! Keep the legacy field order so existing saves and benchmark fixtures remain readable.
use super::*;

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct SavedPlanet {
    cycles: u64,
    basics: Basics,
    state: PlanetState,
    res: Resources,
    map: PlanetMap<Tile>,
    atmo: Atmosphere,
    water: Water,
    space_buildings: FnvHashMap<SpaceBuilding, Building>,
    events: Events,
    civs: Civs,
    stat: Stat,
    reports: Reports,
}

/// Encode the ECS resources in the original compact Planet format, without cloning the map.
pub fn to_vec(
    planet: &Planet,
    res: &Resources,
    civs: &Civs,
    events: &Events,
    map: &PlanetMap<Tile>,
) -> Result<Vec<u8>, rmp_serde::encode::Error> {
    rmp_serde::to_vec(&(
        &planet.cycles,
        &planet.basics,
        &planet.state,
        res,
        map,
        &planet.atmo,
        &planet.water,
        &planet.space_buildings,
        events,
        civs,
        &planet.stat,
        &planet.reports,
    ))
}

/// Decode the legacy save record into its runtime resources and tile map.
pub fn from_slice(
    bytes: &[u8],
) -> Result<(Planet, PlanetMap<Tile>, Resources, Civs, Events), rmp_serde::decode::Error> {
    let saved: SavedPlanet = rmp_serde::from_slice(bytes)?;
    let size = saved.map.sides();
    Ok((
        Planet {
            cycles: saved.cycles,
            size,
            basics: saved.basics,
            state: saved.state,
            atmo: saved.atmo,
            water: saved.water,
            space_buildings: saved.space_buildings,
            stat: saved.stat,
            reports: saved.reports,
        },
        saved.map,
        saved.res,
        saved.civs,
        saved.events,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn committed_fixtures_roundtrip_through_the_legacy_layout() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("benches/fixtures");
        let mut count = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|extension| extension == "msgpack") {
                continue;
            }
            let bytes = std::fs::read(path).unwrap();
            let legacy: SavedPlanet = rmp_serde::from_slice(&bytes).unwrap();
            let (planet, map, res, civs, events) = from_slice(&bytes).unwrap();
            assert!(!map.is_empty());
            let encoded = to_vec(&planet, &res, &civs, &events, &map).unwrap();
            let restored: SavedPlanet = rmp_serde::from_slice(&encoded).unwrap();
            assert_eq!(
                serde_json::to_value(legacy).unwrap(),
                serde_json::to_value(restored).unwrap()
            );
            count += 1;
        }
        assert!(count > 0);
    }
    #[test]
    fn populated_legacy_records_restore_resource_identity_and_event_progress() {
        let params = test_params();
        let (planet, mut map, res, _, _) = Planet::new(&params.default_start_params, &params);
        let id = AnimalId::from("fox").unwrap();
        let p = Coords(2, 3);
        map[p].structure = Some(Structure::Settlement(Settlement {
            id,
            age: Age::Iron,
            pop: 123.0.into(),
            state: SettlementState::Declining,
            ..Default::default()
        }));
        // These tuples describe the old record independently of Civs/Events serde.
        // Civilization identity was a map key; Events had one field wrapping the list.
        let legacy_civs = FnvHashMap::from_iter([(
            id,
            (
                Some("Foxes".to_owned()),
                Age::Iron,
                123.0_f32,
                [0_usize, 0, 1, 0, 0, 0],
                [1.0_f32; 6],
                CivControl::default(),
            ),
        )]);
        let legacy_events = (vec![(
            PlanetEvent::Decadence(DecadenceEvent {
                id,
                start_pos: p,
                remaining_cycles: 17,
                age: Age::Iron,
            }),
            3_u64,
            Some(20_u64),
        )],);
        let bytes = rmp_serde::to_vec(&(
            planet.cycles,
            &planet.basics,
            &planet.state,
            &res,
            &map,
            &planet.atmo,
            &planet.water,
            &planet.space_buildings,
            &legacy_events,
            &legacy_civs,
            &planet.stat,
            &planet.reports,
        ))
        .unwrap();
        let (planet, map, res, civs, events) = from_slice(&bytes).unwrap();
        assert_eq!(civs.len(), 1);
        assert_eq!(civs[0].id, id);
        assert_eq!(civs[0].name.as_deref(), Some("Foxes"));
        assert_eq!(civs[0].total_pop, 123.0);
        assert_eq!(events[0].progress, 3);
        assert!(
            matches!(events[0].event, PlanetEvent::Decadence(DecadenceEvent { remaining_cycles: 17, start_pos, .. }) if start_pos == p)
        );
        assert!(matches!(
            map[p].structure,
            Some(Structure::Settlement(Settlement {
                state: SettlementState::Declining,
                ..
            }))
        ));
        assert_eq!(to_vec(&planet, &res, &civs, &events, &map).unwrap(), bytes);
    }
}
