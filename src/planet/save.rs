//! Save boundary for the independent planet and economy resources.
//!
//! Keep the legacy field order so existing saves and benchmark fixtures remain readable.
use super::*;

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct SavedPlanet {
    cycles: u64,
    basics: Basics,
    state: State,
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

/// Encode both ECS resources in the original compact Planet format, without cloning the map.
pub fn to_vec(planet: &Planet, res: &Resources) -> Result<Vec<u8>, rmp_serde::encode::Error> {
    rmp_serde::to_vec(&(
        &planet.cycles,
        &planet.basics,
        &planet.state,
        res,
        &planet.map,
        &planet.atmo,
        &planet.water,
        &planet.space_buildings,
        &planet.events,
        &planet.civs,
        &planet.stat,
        &planet.reports,
    ))
}

/// Decode the legacy save record into its runtime resources.
pub fn from_slice(bytes: &[u8]) -> Result<(Planet, Resources), rmp_serde::decode::Error> {
    let saved: SavedPlanet = rmp_serde::from_slice(bytes)?;
    Ok((
        Planet {
            cycles: saved.cycles,
            basics: saved.basics,
            state: saved.state,
            map: saved.map,
            atmo: saved.atmo,
            water: saved.water,
            space_buildings: saved.space_buildings,
            events: saved.events,
            civs: saved.civs,
            stat: saved.stat,
            reports: saved.reports,
        },
        saved.res,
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
            let (planet, res) = from_slice(&bytes).unwrap();
            assert!(!planet.map.is_empty());
            let encoded = to_vec(&planet, &res).unwrap();
            let restored: SavedPlanet = rmp_serde::from_slice(&encoded).unwrap();
            assert_eq!(
                serde_json::to_value(legacy).unwrap(),
                serde_json::to_value(restored).unwrap()
            );
            count += 1;
        }
        assert!(count > 0);
    }
}
