use super::*;

pub mod animal;
pub mod plague;
mod render;

pub(crate) struct EcologyPlugin;

impl Plugin for EcologyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(
            bevy_common_assets::ron::RonAssetPlugin::<animal::AnimalAttr>::new(&["animal.ron"]),
        );
        crate::assets::ron_resource::<animal::AnimalParams>(
            app,
            "params/default.animal_params.ron",
        );
        app.add_systems(OnExit(GameState::AssetLoading), animal::install_animals)
            .init_resource::<animal::AnimalEvolution>()
            .init_resource::<animal::CivProb>();
    }
}
