use super::*;
use bevy::prelude::{Asset, Assets, FromWorld, Resource, TypePath, World};
use geom::Array2d;
use noise::{
    Perlin, ScalePoint,
    utils::{NoiseMapBuilder, SphereMapBuilder},
};
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumString};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[derive(Serialize, Deserialize, EnumString, AsRefStr)]
#[strum(serialize_all = "kebab-case")]
pub enum PlanetHabitability {
    Ideal,
    Adequate,
    Poor,
    Hostile,
}

/// A preset from `assets/start_planets/*.start_planet.ron`.
///
/// Optional fields use `unwrap_or_skip`, so RON files contain the bare value
/// rather than `Some(...)`; omission means `None` and falls back to
/// the domain defaults in `default.start.ron`. A non-empty height map must
/// contain one value per tile in row-major order.
#[derive(Clone, Debug, Serialize, Deserialize, Asset, TypePath)]
pub struct PresetPlanet {
    pub id: String,
    pub habitability: PlanetHabitability,
    /// Planet radius [km]
    pub radius: (f32, f32),
    pub solar_constant: (f32, f32),
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub geothermal_power: Option<(f32, f32)>,
    pub elevation: (f32, f32),
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub water_volume: Option<(f32, f32)>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub nitrogen: Option<(f32, f32)>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub oxygen: Option<(f32, f32)>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub carbon_dioxide: Option<(f32, f32)>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub argon: Option<(f32, f32)>,
    pub initial_conditions: Vec<crate::sim::terrain::initial_conditions::InitialCondition>,
    #[serde(default)]
    pub height_table: crate::sim::params::HeightCurve,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub target_sea_level: Option<f32>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub target_sea_area: Option<f32>,
    #[serde(default)]
    pub height_map: Vec<f32>,
    #[serde(default, with = "serde_with::rust::unwrap_or_skip")]
    pub initial_buried_carbon: Option<crate::sim::terrain::initial_conditions::InitialBuriedCarbon>,
}

#[derive(Clone, Debug, Resource, derive_more::Deref, derive_more::DerefMut)]
pub(crate) struct StartPlanets(Vec<PresetPlanet>);

impl StartPlanets {
    pub(crate) fn by_id(&self, id: &str) -> &PresetPlanet {
        self.iter().find(|p| p.id == id).expect("selected preset")
    }
}

impl FromWorld for StartPlanets {
    fn from_world(world: &mut World) -> Self {
        let mut presets: Vec<_> = world
            .resource::<Assets<PresetPlanet>>()
            .iter()
            .map(|(_, preset)| preset.clone())
            .collect();
        presets.sort_by(|a, b| {
            a.habitability
                .cmp(&b.habitability)
                .then_with(|| a.id.cmp(&b.id))
        });
        Self(presets)
    }
}

pub fn generate(
    (w, h): (usize, usize),
    max_height: f32,
    height_table: crate::sim::params::HeightCurve,
) -> Array2d<f32> {
    let noise_fn = ScalePoint::new(Perlin::new(rand::random())).set_scale(2.0);
    let map_builder = SphereMapBuilder::new(noise_fn)
        .set_size(w as _, h as _)
        .set_bounds(-80.0, 80.0, -180.0, 180.0)
        .build();

    Array2d::from_fn(w, h, |(x, y)| {
        // `noise` works in f64; terrain storage is f32 by design.
        let h = (map_builder.get_value(x as _, y as _) as f32 + 1.0) * 0.5; // Convert to 0.0..1.0

        let h = height_table.sample(h);

        h * max_height
    })
}

pub(crate) fn from_height_map(w: usize, h: usize, height_map: &[f32]) -> Option<Array2d<f32>> {
    if height_map.is_empty() {
        return None;
    }
    if height_map.len() != (w * h) {
        log::warn!("invalid length height_map");
        return None;
    }

    Some(Array2d::from_fn(w, h, |(x, y)| {
        let i = x + w * y;
        height_map[i]
    }))
}

pub(crate) fn assets(app: &mut bevy::prelude::App) {
    use bevy::prelude::*;
    app.add_plugins(
        bevy_common_assets::ron::RonAssetPlugin::<PresetPlanet>::new(&["start_planet.ron"]),
    )
    .add_systems(
        OnExit(crate::GameState::AssetLoading),
        |mut commands: Commands| {
            commands.init_resource::<StartPlanets>();
        },
    );
}
