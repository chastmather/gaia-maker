use super::*;

mod render;
pub mod requirement;
mod structure;
pub(crate) use structure::*;

pub(crate) struct BuildingsPlugin;

impl Plugin for BuildingsPlugin {
    fn build(&self, app: &mut App) {
        structure::assets(app);
        #[derive(Deserialize)]
        struct InitialBuildings {
            space_buildings: HashMap<SpaceBuilding, usize>,
        }
        let initial: InitialBuildings = crate::sim::new::read_start();
        app.add_observer(move |_: On<Insert<Planet>>, mut planet: ResMut<Planet>| {
            for (&kind, &count) in &initial.space_buildings {
                planet.space_building_mut(kind).n = count;
            }
        });
    }
}
