use super::*;
use crate::{
    manage_planet::{InstallPlanet, NewPlanetRequested},
    sim::{
        climate::water::{Water, WaterParams},
        params::HeightCurve,
        terrain::{
            initial_conditions::{InitialBuriedCarbon, InitialCondition, apply_initial_condition},
            map_generator::{self, PresetPlanet, StartPlanets},
            tile_scenes,
        },
    },
    support::misc::SymmetricalLinearDist,
    world::{Planet, PlanetIdentity, PlanetMap, Tile},
};
use geom::{Array2d, Coords};

/// Each consumer caches its own projection of the start file.
pub(crate) fn read_start<T: serde::de::DeserializeOwned>() -> T {
    #[cfg(not(target_arch = "wasm32"))]
    let bytes = std::fs::read(
        bevy::asset::io::file::FileAssetReader::get_base_path()
            .join("assets/params/default.start.ron"),
    )
    .expect("read params/default.start.ron");
    #[cfg(target_arch = "wasm32")]
    let bytes = include_bytes!("../../assets/params/default.start.ron").as_slice();
    ron::de::from_bytes(&bytes).expect("deserialize params/default.start.ron")
}

#[derive(Clone, Debug, Deserialize)]
pub struct PlanetGeometrySeed {
    pub identity: PlanetIdentity,
    pub size: (usize, usize),
    pub difference_in_elevation: f32,
    pub height_table: HeightCurve,
    #[serde(default)]
    pub height_map: Vec<f32>,
}

impl FromWorld for PlanetGeometrySeed {
    fn from_world(_: &mut World) -> Self {
        read_start()
    }
}

#[derive(Clone, Debug, Deserialize, Component)]
pub struct PlanetWarmup {
    pub cycles_before_start: usize,
    pub initial_conditions: Vec<InitialCondition>,
}

impl FromWorld for PlanetWarmup {
    fn from_world(_: &mut World) -> Self {
        read_start()
    }
}

#[derive(Clone, Debug)]
pub enum GeneratePlanet {
    Preset(String),
    Custom {
        solar_constant: f32,
        difference_in_elevation: f32,
        nitrogen: f64,
        carbon_dioxide: f64,
        water_volume: f32,
    },
}

impl GeneratePlanet {
    fn preset<'a>(&self, presets: &'a [PresetPlanet]) -> Option<&'a PresetPlanet> {
        match self {
            Self::Preset(id) => {
                Some(presets.iter().find(|p| p.id == *id).expect("selected preset"))
            }
            Self::Custom { .. } => None,
        }
    }
}

pub(crate) struct PlanetGenerationPlugin;

impl Plugin for PlanetGenerationPlugin {
    fn build(&self, app: &mut App) {
        resources::assets(app);
        app.add_observer(begin_planet_generation)
            .add_systems(FixedPostUpdate, finish_planet_generation);
    }
}

fn begin_planet_generation(
    request: On<NewPlanetRequested>,
    presets: Res<StartPlanets>,
    geometry: Local<PlanetGeometrySeed>,
    warmup: Local<PlanetWarmup>,
    initial_water: Local<climate::water::InitialWater>,
    mut water: ResMut<WaterParams>,
    mut commands: Commands,
) {
    let mut sim = Sim::new();
    let rng = &mut sim.rng;
    let mut identity = geometry.identity.clone();
    identity.name = request.name.clone();
    let mut warmup = warmup.clone();
    let preset = request.start.preset(&presets);
    let (elevation, curve, heights, volume) = match &request.start {
        GeneratePlanet::Preset(id) => {
            let p = preset.expect("selected preset");
            identity.origin = id.clone();
            identity.radius =
                floor(10.0, rng.sample(SymmetricalLinearDist::from(p.radius))) * 1000.0;
            identity.solar_constant = floor(
                10.0,
                rng.sample(SymmetricalLinearDist::from(p.solar_constant)),
            );
            if let Some(range) = p.geothermal_power {
                identity.geothermal_power = rng.sample(SymmetricalLinearDist::from(range));
            }
            warmup.initial_conditions.clone_from(&p.initial_conditions);
            (
                rng.sample(SymmetricalLinearDist::from(p.elevation)),
                &p.height_table,
                &p.height_map,
                p.water_volume
                    .map(|range| rng.sample(SymmetricalLinearDist::from(range)))
                    .unwrap_or(initial_water.water_volume),
            )
        }
        GeneratePlanet::Custom {
            solar_constant,
            difference_in_elevation,
            water_volume,
            ..
        } => {
            identity.origin = "custom".into();
            identity.solar_constant = *solar_constant;
            (
                *difference_in_elevation,
                &geometry.height_table,
                &geometry.height_map,
                *water_volume,
            )
        }
    };
    let planet = Planet {
        size: geometry.size,
        identity,
        cycles: 0,
        space_buildings: default(),
        plague_count: 0,
    };
    let (w, h) = geometry.size;
    let heights = map_generator::from_height_map(w, h, heights)
        .unwrap_or_else(|| map_generator::generate(geometry.size, elevation, curve.clone()));
    let mut map: PlanetMap<Tile> = Array2d::from_fn(w, h, |(x, y)| Tile {
        height: heights[Coords(x as i32, y as i32)] as i32,
        ..default()
    })
    .into();
    if let Some(carbon) = preset.and_then(|p| p.initial_buried_carbon) {
        locate_initial_buried_carbon(&planet, &mut map, carbon);
    }
    water.bulk = Water::new(volume);
    if let Some(p) = preset
        && (p.target_sea_level.is_some() || p.target_sea_area.is_some())
    {
        water.adjust_water_volume(
            &mut map,
            planet.tile_area(),
            p.target_sea_level,
            p.target_sea_area,
            elevation,
        );
    }
    let tiles = tile_scenes(map, &planet);
    commands.despawn_all::<With<PlanetWarmup>>();
    commands.insert_resource(planet);
    commands.insert_resource(sim);
    commands.spawn_scene(bsn! {
        warmup
        on(on_planet_scene_ready)
        Children [{tiles}]
    });
}

fn on_planet_scene_ready(
    ready: On<bevy::scene::Ready>,
    warmups: Query<&PlanetWarmup>,
    mut commands: Commands,
) {
    let Ok(warmup) = warmups.get(ready.entity) else {
        return;
    };
    for condition in &warmup.initial_conditions {
        commands.run_system_cached_with(apply_initial_condition, condition.clone());
    }
    if warmup.cycles_before_start == 0 {
        commands.trigger(InstallPlanet);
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

fn floor(a: f32, f: f32) -> f32 {
    (f / a).floor() * a
}

pub(super) fn warming_up(warmups: Query<&PlanetWarmup>) -> bool {
    warmups
        .single()
        .is_ok_and(|warmup| warmup.cycles_before_start > 0)
}

fn finish_planet_generation(
    mut warmup: Single<&mut PlanetWarmup>,
    mut planet: ResMut<Planet>,
    mut history: ResMut<crate::reporting::stat::PlanetHistory>,
    mut commands: Commands,
) {
    if warmup.cycles_before_start == 0 {
        return;
    }
    warmup.cycles_before_start -= 1;
    if warmup.cycles_before_start == 0 {
        planet.cycles = 0;
        history.clear_history();
        commands.trigger(InstallPlanet);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::sim::{
        buildings::SpaceBuilding, climate::atmosphere::Atmosphere, resources::Resources,
    };

    #[test]
    fn custom_then_preset_replaces_the_planet_and_its_initial_conditions() {
        let mut app = crate::assets::load_planet_assets();
        let world = app.world_mut();
        world.trigger(NewPlanetRequested {
            name: "Custom".into(),
            start: GeneratePlanet::Custom {
                solar_constant: 1234.0,
                difference_in_elevation: 500.0,
                water_volume: 123.0,
                nitrogen: 0.4,
                carbon_dioxide: 0.2,
            },
        });
        world.flush();
        assert_eq!(world.resource::<Planet>().identity.solar_constant, 1234.0);
        assert_eq!(world.resource::<WaterParams>().bulk.water_volume, 123.0);
        assert!((world.resource::<Atmosphere>().pp_n2() - 0.4).abs() < 1e-5);
        assert!((world.resource::<Atmosphere>().pp_co2() - 0.2).abs() < 1e-5);
        assert_eq!(world.query::<&Tile>().iter(world).count(), 128 * 64);
        world.resource_mut::<Resources>().material = 0.0;
        world.trigger(NewPlanetRequested {
            name: "Second".into(),
            start: GeneratePlanet::Preset("tutorial".into()),
        });
        world.flush();
        assert_eq!(world.query::<&Tile>().iter(world).count(), 128 * 64);
        let planet = world.resource::<Planet>();
        assert_eq!(planet.identity.name, "Second");
        assert_eq!(planet.identity.solar_constant, 1300.0);
        assert_eq!(planet.space_building(SpaceBuilding::FusionReactor).n, 1);
        assert_eq!(world.resource::<Resources>().material, 1000.0);
        assert!((world.resource::<Atmosphere>().pp_n2() - 0.75).abs() < 1e-5);
        world.run_schedule(FixedUpdate);
        world.run_schedule(FixedPostUpdate);
        assert_eq!(world.resource::<Planet>().cycles, 1);
    }
}
