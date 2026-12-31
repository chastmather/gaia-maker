pub mod geological;
pub mod tile;

use super::*;
use crate::{
    assets::ron_resource, sim::climate::atmosphere::Offgassing, sim::resources::Cost, world::Tile,
};

use bevy::ecs::component::Mutable;
use tile::*;

/// Shared event tuning. Individual events own their specific parameters.
#[derive(Clone, Debug, Serialize, Deserialize, Resource, Asset, TypePath)]
pub struct EventParams {
    /// Animal civilize cost
    pub civilize_cost: f32,
}

pub(crate) trait TileEventState: TileEquivalent + Sized {
    /// The result of a successful [Self::apply] to which predicate [Self::is_exhausted] to determine if the state [Component] should be removed from the tile entity
    type Transition;
    /// The various seed values that should (generally) be deserialized and cached as the relevant const
    type Params;
    /// Any state that must be available per [Tile] after the local event effects have been applied to the tile, e.g., releasing gases into the global [Atmosphere]
    type Persist: Component<Mutability = Mutable> + Sized;
    /// The baked in value for [Self::Params]. A shorthand alternative to `type Params: Default` to maintain a uniform placeholder in case something needs to be migrated to a dynamic value.
    const PARAMS: Self::Params;

    const COST: Option<Cost> = None;

    fn tick(
        query: Query<(Entity, &mut Tile, &mut Self, &mut Self::Persist)>,
        mut cmd: Commands,
    ) -> Result {
        for (e, mut tile, mut c, mut p) in query {
            let next = &Self::apply(&mut c, &mut tile, &mut p)?;
            if Self::is_exhausted(next) {
                cmd.entity(e).remove::<Self>();
            }
        }
        Ok(())
    }
    /// [Self::Params] appear via the constant value used in [TileEventState::apply]
    fn apply(&mut self, tile: &mut Tile, planet: &mut Self::Persist) -> Result<Self::Transition>;

    fn is_exhausted(t: &Self::Transition) -> bool;
}

fn burn_biomass(
    tile: &mut Tile,
    ratio: f32,
    density_to_mass: f32,
    aerosol: f32,
    persist: &mut Offgassing,
) -> f32 {
    let burned = tile.biomass * ratio.clamp(0.0, 1.0);
    tile.biomass -= burned;
    *persist += Offgassing::from_burned(burned * density_to_mass);
    tile.aerosol += aerosol;
    burned
}

/// HACK obviously
#[derive(Component)]
pub(crate) struct Empty;

/// A [Component] that only appears on [Tile]s and therefore can impl [TileEventState], aside from [Tile]. E.g., [Settlement] — a tile may or may not have a settlement, but if it does, it only has one
pub(crate) trait TileEquivalent: Component<Mutability = Mutable> {}

// TODO: complete trait conversion for component-removal reactions.
pub(crate) fn observe_removed<T: Component>(_: On<Remove<T>>) {}

// TODO: replace with the per-event [TileEventState::tick] systems.
fn advance() {}

// pub fn advance(
//     mut planet: ResMut<Planet>,
//     mut sim: ResMut<Sim>,
//     params: Res<Params>,
//     mut tiles: Tiles,
//     fire: Query<&TileFire>,
//     black_dust: Query<&BlackDust>,
//     aerosol_injection: Query<&AerosolInjection>,
//     decadence: Query<&TileDecadence>,
//     war: Query<&TileWar>,
//     nuclear: Query<&TileNuclearExplosion>,
//     plague: Query<&TilePlague>,
//     exodus: Query<&TileExodus>,
//     solar_ray: Query<&TileSolarRay>,
//     mut commands: Commands,
// ) {
//     sim.war_counter.clear();
//     for p in tiles.iter_idx() {
//         let entity = tiles.entity(p);

// if solar_ray.get(entity).is_ok() {
//     sim.new_achievements.insert(Achievement::PlanetSculpting);
//     commands.trigger(TileSolarRayEvent { entity });
//     let mut tile = tiles.get_mut(p);
//     if matches!(tile.structure, Some(Structure::Settlement(_))) {
//         tile.structure = None;
//     }
//     tile.animal = [None; AnimalSize::LEN];

//     let burned_biomass = sim.biomass_density_to_mass() * tile.biomass;
//     tile.biomass = 0.0;
//     (o2, co2) = planet.atmo.to_o2_and_co2(burned_biomass);
//     aerosol += params.event.solar_ray_aerosol;

//     if tile.biome.is_land() {
//         let d: i32 = sim.rng.random_range(std::ops::Range {
//             start: params.event.solar_ray_digging.0,
//             end: params.event.solar_ray_digging.1,
//         });
//         tile.height = (tile.height - d).max(0);
//         planet.add_solar_ray_gases(&mut sim, &params);
//         let burned_buried_carbon =
//             params.event.solar_ray_buried_carbon_burn_ratio * tile.buried_carbon;
//         tile.buried_carbon -= burned_buried_carbon;
//         (o2, co2) = planet.atmo.to_o2_and_co2(burned_buried_carbon);
//         tile.biome = Biome::Rock;
//     } else {
//         planet.water.water_volume -= params.event.solar_ray_ocean_vaporization;
//         tile.biome = Biome::Ocean;
//     }
// }

// if let Ok(event) = war.get(entity) {
//     let mut offence_str = event.offence_str;
//     let mut finished = false;
//     let mut war_id = None;
//     {
//         let mut tile = tiles.get_mut(p);
//         if let Some(Structure::Settlement(settlement)) = &mut tile.structure {
//             let (damage, done) =
//                 crate::civilization::crate::civilization::war::exec_combat(&mut settlement.str, &mut offence_str, &params);
//             settlement.pop = (settlement.pop
//                 - Population::from(
//                     damage * params.event.coef_pop_decrease_by_combat_damage,
//                 ))
//             .max(Population::default());
//             war_id = Some(event.i);
//             if done {
//                 settlement.change_state_after_bad_event(&mut sim, &params);
//                 finished = true;
//             }
//         } else {
//             finished = true;
//         }
//     }
//     if let Some(id) = war_id {
//         *sim.war_counter.entry(id).or_default() += 1;
//     }
//     if finished {
//         commands.trigger(TileEventRemoved::<TileWar> { entity });
//     } else {
//         commands.trigger(TileWarEvent {
//             entity,
//             i: event.i,
//             offence_str,
//             offence: event.offence,
//         });
//     }
// }

// if nuclear.get(entity).is_ok() {
//     let mut tile = tiles.get_mut(p);
//     let biomass = tile.biomass;
//     let burned_biomass = biomass * params.event.nuclear_explosion_biomass_burn_ratio;
//     let biomass = biomass - burned_biomass;
//     tile.biomass = biomass;
//     let burned_biomass = sim.biomass_density_to_mass();
//     (o2, co2) = planet.atmo.to_o2_and_co2(burned_biomass);
//     aerosol += params.event.nuclear_explosion_aerosol;

//     if matches!(tile.structure, Some(Structure::Settlement(_))) {
//         tile.structure = None;
//     }
//     tile.animal = [None; AnimalSize::LEN];
//     commands.trigger(TileNuclearExplosionEvent { entity });
// }
// planet.atmo.add(GasKind::Oxygen, o2);
// planet.atmo.add(GasKind::CarbonDioxide, co2);
// planet.atmo.aerosol += aerosol;
//     }
// }

// pub fn cause_tile_event(
//     tiles: &Tiles,
//     p: Coords,
//     sim: &mut Sim,
//     params: &Params,
//     commands: &mut Commands,
// ) -> bool {
//     let entity = tiles.entity(p);
//     match kind {
//         TileEventKind::Fire => {
//             if let Some(Structure::Settlement(settlement)) = &tiles.get(p).structure
//                 && settlement.pop > Population::from(1000.0)
//             {
//                 sim.new_achievements.insert(Achievement::HeavenlyFire);
//             }
//             commands.trigger(TileFireEvent { entity });
//         }
//         TileEventKind::BlackDust => {
//             commands.trigger(TileBlackDustEvent { entity });
//         }
//         TileEventKind::AerosolInjection => {
//             commands.trigger(TileAerosolInjectionEvent { entity });
//         }
//         TileEventKind::Plague => {
//             if let Some(Structure::Settlement(_)) = &tiles.get(p).structure {
//                 crate::ecology::crate::ecology::plague::cause_plague(tiles, params, p, events, commands);
//             }
//             return false;
//         }
//         TileEventKind::VolcanicEruption => {
//             commands.trigger(TileVolcanicEruptionEvent {
//                 entity,
//                 artificial: true,
//             });
//         }
//         TileEventKind::SolarRay => {
//             commands.trigger(TileSolarRayEvent { entity });
//         }
//         _ => unreachable!(),
//     }
//     true
// }

pub(super) struct EventsPlugin;

impl Plugin for EventsPlugin {
    fn build(&self, app: &mut App) {
        ron_resource::<EventParams>(app, "params/default.event.ron");
        app.add_observer(geological::observe_eruption_effect)
            .add_observer(observe_removed::<crate::sim::events::tile::troop::TileTroop>)
            .add_observer(observe_removed::<crate::sim::events::tile::war::TileWar>)
            .add_systems(
                FixedUpdate,
                (
                    geological::apply_eruption_effects,
                    <geological::Eruption as TileEventState>::tick
                        .after(geological::apply_eruption_effects),
                    geological::insert_random_eruption
                        .after(<geological::Eruption as TileEventState>::tick),
                    advance,
                )
                    .in_set(crate::sim::PlanetSimulationSet),
            );
    }
}
