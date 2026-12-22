use crate::buildings::structure::SpaceBuilding;
use crate::civilization::civ::Civs;
use crate::climate::atmosphere::{AtmoParams, Atmosphere, GasKind};
use crate::climate::water::{Water, WaterParams};
use crate::reporting::stat::PlanetStats;
use crate::sim::params::HeightCurve;
use crate::sim::resources::Resources;
use crate::sim::sim::{CycleCache, Sim};
use crate::sim::simulation::PlanetSimulation;
use crate::support::misc::SymmetricalLinearDist;
use crate::terrain::initial_conditions::InitialCondition;
use crate::terrain::map_generator::PresetPlanet;
use crate::terrain::tiles::{TileCoords, spawn_tiles};
use crate::world::{Basics, Planet, PlanetMap, Tile};
use bevy::platform::collections::HashMap;
use bevy::prelude::App;
use bevy::prelude::*;
use geom::Array2d;
use geom::Coords;
use rand::RngExt;
use serde::{Deserialize, Serialize};

/// Initial conditions for a generated planet.
///
/// Defaults come from `assets/params/default.start.ron`;
/// presets from `assets/start_planets/*.start_planet.ron` override them when
/// sampled.
///
/// `atmo` matches the f64 atmosphere-mass calculation; the start-planet ranges
/// that override it are f32 (`StartPlanet`) and are widened when sampled.
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct StartParams {
    pub basics: Basics,
    pub size: (usize, usize),
    pub difference_in_elevation: f32,
    pub material: f32,
    /// Gas amounts [atm]. Presets provide f32 ranges; see the type-level note.
    pub atmo: HashMap<GasKind, f64>,
    pub water_volume: f32,
    pub space_buildings: HashMap<SpaceBuilding, usize>,
    pub cycles_before_start: usize,
    pub initial_conditions: Vec<InitialCondition>,
    pub height_table: HeightCurve,
    pub target_sea_level: Option<f32>,
    pub target_sea_area: Option<f32>,
    #[serde(default)]
    pub height_map: Vec<f32>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub initial_buried_carbon: Option<InitialBuriedCarbon>,
}

/// Buried carbon placement from `initial_buried_carbon` in
/// `assets/start_planets/*.start_planet.ron`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct InitialBuriedCarbon {
    pub n_spot: (usize, usize),
    pub mass: (f32, f32),
    pub radius: (usize, usize),
    pub scattering: f32,
}

impl Planet {
    /// Generate and warm up a planet in a fresh app from [simulation_app].
    pub fn new(start: StartParams, mut app: App) -> (Planet, PlanetMap<Tile>, Resources, Civs) {
        let world = app.world_mut();
        let default_radius = world.resource::<StartParams>().basics.radius;
        let resources = Resources::new(&start);
        let StartParams {
            basics,
            size,
            difference_in_elevation,
            atmo,
            water_volume,
            space_buildings,
            cycles_before_start,
            initial_conditions,
            height_table,
            target_sea_level,
            target_sea_area,
            initial_buried_carbon,
            ..
        } = start;
        let mut map: PlanetMap<Tile> = Array2d::new(size.0, size.1, Tile::default()).into();

        let height_map =
            crate::terrain::map_generator::generate(size, difference_in_elevation, height_table);

        for (p, &height) in height_map.iter_with_idx() {
            map[p].height = height as i32;
        }

        let mut planet = Planet {
            size,
            basics,
            atmo: Atmosphere::new(&atmo, world.resource::<AtmoParams>().mol_per_atm),
            water: Water::new(water_volume),
            cycles: 0,
            space_buildings: default(),
            reports: default(),
            plague_count: 0,
        };

        for (kind, n) in space_buildings {
            let building = planet.space_building_mut(kind);
            building.n = n;
        }

        // Locate initial buried carbon
        if let Some(initial_buried_carbon) = initial_buried_carbon {
            locate_initial_buried_carbon(&planet, &mut map, initial_buried_carbon);
        }

        let sim = Sim::new_from_map(&planet, &map, default_radius);

        // Adjust water volume
        if target_sea_level.is_some() || target_sea_area.is_some() {
            let fertility_factor = world
                .resource::<WaterParams>()
                .change_from_ocean_fertility_factor;
            let target_sea_level =
                target_sea_level.map(|target_sea_level| target_sea_level * difference_in_elevation);

            let target_diff = target_sea_level.is_some().then_some(50.0).unwrap_or(0.02);

            let max_water_volume = planet.water.water_volume;
            let water_volume = crate::support::misc::bisection(
                |water_volume| {
                    planet.water.water_volume = water_volume;
                    let sea_level = planet.update_sea_level_map(&mut map, &sim, fertility_factor);
                    if let Some(target_sea_level) = target_sea_level {
                        sea_level - target_sea_level
                    } else {
                        let n_sea_tile = map.iter().filter(|tile| tile.biome.is_sea()).count();
                        let size = planet.sides();
                        let ratio = n_sea_tile as f32 / (size.0 * size.1) as f32;
                        ratio - target_sea_area.unwrap()
                    }
                },
                0.0,
                max_water_volume * 10.0,
                20,
                target_diff,
            );
            planet.water.water_volume = water_volume;
        }

        // Simulate before start
        world.insert_resource(planet);
        world.insert_resource(sim);
        world.insert_resource(CycleCache::default());
        world.insert_resource(resources);
        world.run_system_cached_with(spawn_tiles, map).unwrap();
        world.run_schedule(PlanetSimulation);
        for initial_condition in &initial_conditions {
            world
                .run_system_cached_with(
                    crate::terrain::initial_conditions::apply_initial_condition,
                    initial_condition.clone(),
                )
                .unwrap();
        }
        world.run_schedule(PlanetSimulation);
        world
            .run_system_cached(crate::climate::heat_transfer::init_temp)
            .unwrap();
        world.run_schedule(PlanetSimulation);

        world.resource_mut::<Sim>().before_start = true;
        for _ in 0..cycles_before_start {
            if initial_conditions
                .iter()
                .any(|ic| matches!(ic, InitialCondition::Snowball { .. }))
            {
                world
                    .run_system_cached_with(crate::climate::heat_transfer::fill_albedo, 0.8)
                    .unwrap();
            }
            world.run_schedule(PlanetSimulation);
        }

        // Reset
        let mut planet = world.remove_resource::<Planet>().unwrap();
        planet.cycles = 0;
        world.resource_mut::<PlanetStats>().clear_history();
        let mut res = world.remove_resource::<Resources>().unwrap();
        res.material = 0.0;
        let (width, height) = planet.sides();
        let mut map = PlanetMap::from(Array2d::new(width, height, Tile::default()));
        for (coords, tile) in world.query::<(&TileCoords, &Tile)>().iter(world) {
            map[coords.coords()] = tile.clone();
        }

        (planet, map, res, world.remove_resource::<Civs>().unwrap())
    }
}

fn locate_initial_buried_carbon(
    planet: &Planet,
    map: &mut PlanetMap<Tile>,
    InitialBuriedCarbon {
        n_spot: (n0, n1),
        mass,
        radius,
        scattering,
    }: InitialBuriedCarbon,
) {
    let mut rng = crate::support::misc::get_rng();

    let size = planet.sides();

    let n_spot = rng.random_range(n0..n1);

    (0..n_spot).for_each(|_| {
        let mass = 10.0_f32.powf(rng.random_range(mass.0.log10()..mass.1.log10()));
        let radius = rng.random_range(radius.0..=radius.1);
        let center = Coords(
            rng.random_range(0..size.0) as i32,
            rng.random_range(0..size.1) as i32,
        );
        let shape = geom::Shape::Circle { center, radius };
        let tiles: Vec<_> = shape
            .iter()
            .into_iter()
            .filter_map(|p| geom::CyclicMode::X.convert_coords(size, p))
            .collect();
        let m = mass / tiles.len() as f32;
        for p in tiles {
            map[p].buried_carbon = m * rng.random_range((1.0 - scattering)..(1.0 + scattering));
        }
    });
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<StartParams>(app, "params/default.start.ron");
}

pub fn start_planet_to_start_params(
    id: &str,
    start_planets: &[PresetPlanet],
    default_start_params: &StartParams,
) -> StartParams {
    default_start_params.for_preset(id, start_planets)
}

impl StartParams {
    pub(crate) fn for_preset(&self, id: &str, start_planets: &[PresetPlanet]) -> Self {
        let mut rng = crate::support::misc::get_rng();

        let start_planet = start_planets
            .iter()
            .find(|start_planet| start_planet.id == id)
            .unwrap();

        let mut atmo = self.atmo.clone();

        if let Some(range) = start_planet.nitrogen {
            *atmo.get_mut(&GasKind::Nitrogen).unwrap() =
                rng.sample(SymmetricalLinearDist::from(range)).into();
        }
        if let Some(range) = start_planet.oxygen {
            *atmo.get_mut(&GasKind::Oxygen).unwrap() =
                rng.sample(SymmetricalLinearDist::from(range)).into();
        }
        if let Some(range) = start_planet.carbon_dioxide {
            *atmo.get_mut(&GasKind::CarbonDioxide).unwrap() =
                rng.sample(SymmetricalLinearDist::from(range)).into();
        }
        if let Some(range) = start_planet.argon {
            *atmo.get_mut(&GasKind::Argon).unwrap() =
                rng.sample(SymmetricalLinearDist::from(range)).into();
        }

        StartParams {
            basics: Basics {
                name: "".into(),
                origin: id.into(),
                radius: floor(
                    10.0,
                    rng.sample(SymmetricalLinearDist::from(start_planet.radius)),
                ) * 1000.0,
                solar_constant: floor(
                    10.0,
                    rng.sample(SymmetricalLinearDist::from(start_planet.solar_constant)),
                ),
                geothermal_power: start_planet
                    .geothermal_power
                    .map(|geothermal_power| {
                        rng.sample(SymmetricalLinearDist::from(geothermal_power))
                    })
                    .unwrap_or(self.basics.geothermal_power),
            },
            difference_in_elevation: rng
                .sample(SymmetricalLinearDist::from(start_planet.elevation)),
            water_volume: rng.sample(SymmetricalLinearDist::from(start_planet.water_volume)),
            atmo,
            initial_conditions: start_planet.initial_conditions.clone(),
            height_table: start_planet.height_table.clone(),
            target_sea_level: start_planet.target_sea_level,
            target_sea_area: start_planet.target_sea_area,
            height_map: start_planet.height_map.clone(),
            initial_buried_carbon: start_planet.initial_buried_carbon.clone(),
            ..self.clone()
        }
    }
}

fn floor(a: f32, f: f32) -> f32 {
    (f / a).floor() * a
}
