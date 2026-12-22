//! Tile picking and cursor presentation share the retained view's coordinates.
use crate::buildings::structure::StructureAttrMap;
use crate::ecology::animal::AnimalAttrMap;
use crate::events::EventParams;
use crate::sim::resources::{Cost, Resources};

use super::TilePosition;
use crate::{GameState, screen::CursorMode};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, PrimaryEguiContext, egui};

pub(crate) struct TilePickingPlugin;

/// Input consumers run after the completed, UI-filtered hover sample.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TilePickingSystems;

impl Plugin for TilePickingPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(tile_observers);
    }
}

fn tile_observers(on: On<Add<TilePosition>>, mut cmd: Commands) {
    let observer = |on: On<PointerOver>,
                    cursor: Single<(&TileCursor, &mut Transform, &mut Visibility)>,
                    trans: Query<&Transform, Without<TileCursor>>|
     -> Result {
        let &tile = trans.get(on.entity)?;
        let (_, mut trans, mut vis) = cursor.into_inner();
        *vis = Visibility::Inherited;
        *trans = tile;
        Ok(())
    };
    cmd.entity(on.entity).observe(observer);
}

#[derive(SceneComponent, Default, Clone)]
#[require(Transform, Visibility::Hidden, DespawnOnExit::<GameState>(GameState::InGame))]
pub struct TileCursor;

impl TileCursor {
    fn scene() -> impl Scene {
        bsn! {
        Sprite { image:"ui/tile-cursor.png" }
            Children [
            @CursorTooltip
            --
            CursorTint
            Sprite { image: "ui/tile-colored.png" }
            Transform::from_xyz(0.0, 0.0, TINT_OFFSET_Z)
            Visibility::Hidden
        ]}
    }
}

#[derive(Component, Clone, Copy, Default)]
struct CursorTint;

#[derive(Clone, Copy, PartialEq, Eq)]
enum CursorLook {
    Normal,
    Tool,
}

impl From<&CursorMode> for CursorLook {
    fn from(mode: &CursorMode) -> Self {
        match mode {
            CursorMode::Normal => Self::Normal,
            _ => Self::Tool,
        }
    }
}

const CURSOR_DEPTH: f32 = 950.0;
const TINT_OFFSET_Z: f32 = -30.0; // 920 in world

trait Cursor {
    fn spawn_cursor(self, primary: Query<Entity, With<PrimaryEguiContext>>);

    fn follow(
        on: On<PointerOver>,
        tiles: Query<&Transform, With<TilePosition>>,
        cursor: Single<(&mut Transform, &mut Visibility), With<TileCursor>>,
    ) -> Result;

    fn leave(on: On<PointerOut>, cursor: Single<&mut Visibility, With<TileCursor>>);
}

impl Cursor for Commands<'_, '_> {
    fn spawn_cursor(mut self, primary: Query<Entity, With<PrimaryEguiContext>>) {
        if let Ok(context) = primary.single() {
            self.spawn_scene(bsn! {
                @TileCursor
            });
        }
    }

    fn follow(
        on: On<PointerOver>,
        tiles: Query<&Transform, With<TilePosition>>,
        cursor: Single<(&mut Transform, &mut Visibility), With<TileCursor>>,
    ) -> Result {
        let tile = tiles.get(on.entity)?;

        let (mut transform, mut visibility) = cursor.into_inner();

        transform.translation = tile.translation.truncate().extend(CURSOR_DEPTH);

        *visibility = Visibility::Inherited;

        Ok(())
    }

    fn leave(_: On<PointerOut>, cursor: Single<&mut Visibility, With<TileCursor>>) {
        let mut vis = cursor.into_inner();
        *vis = Visibility::Hidden
    }
}

#[derive(SceneComponent, Clone, Copy, FromTemplate)]
pub struct CursorTooltip(Entity);

impl CursorTooltip {
    fn scene() -> impl Scene {}
}

impl ContainsEntity for CursorTooltip {
    fn entity(&self) -> Entity {
        self.0
    }
}

#[derive(FromWorld)]
struct UiView<T: Default> {
    data: T,
    textures: crate::ui::UiTextures,
}

impl egui::Widget for UiView<crate::ui::CostList> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let Self {
            ref data,
            ref textures,
        } = self;

        ui.label(egui::RichText::new(t!("not-enough")).color(egui::Color32::RED));

        data.into_iter().for_each(|entry| {
            if !entry.affordable {
                let image = match entry.cost {
                    Cost::Power { .. } => "ui/icon-power",
                    Cost::Material { .. } => "ui/icon-material",
                    Cost::GenePoint { .. } => "ui/icon-gene",
                };
                ui.image(textures.get(image));
            }
        });
        ui.response()
    }
}

pub fn cost_tooltip(
    mut contexts: EguiContexts,
    res: Res<Resources>,
    structures: Res<StructureAttrMap>,
    animals: Res<AnimalAttrMap>,
    event_params: Res<EventParams>,
    mode: Res<State<CursorMode>>,
    cursor: Single<(&Visibility, &CursorTooltip), With<TileCursor>>,
    view: Local<UiView<crate::ui::CostList>>,
) {
    let (visibility, target) = cursor.into_inner();
    if *visibility == Visibility::Hidden {
        return;
    }

    let costs = crate::ui::CostList::for_mode(&res, &structures, &animals, &event_params, &mode);

    if !costs.any_unmet() {
        return;
    }

    let Ok(ctx) = contexts.ctx_for_entity_mut(target.0) else {
        return;
    };

    egui::Tooltip::always_open(
        ctx.clone(),
        egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("hover_tile_tooltip_layer"),
        ),
        egui::Id::new("hover_tile_tooltip"),
        egui::PopupAnchor::Pointer,
    );
    //  .show(|ui| costs.ui(ui));
    // draw with ctx
}

// use std::collections::{BTreeMap, HashMap};

// #[derive(Clone, Copy, Debug, Default)]
// pub struct BuildingCost {
//     /// Positive power required while the building is active.
//     pub power: f32,
//     /// Material paid at placement.
//     pub material: f32,
// }

// /// Cost-relevant configuration extracted from `Params` during asset setup.
// /// This is the runtime replacement for reading `Params` in cost UI.
// #[derive(Clone, Debug, Default, Resource)]
// pub struct CostCatalog {
//     structures: HashMap<StructureKind, BuildingCost>,
//     animals: HashMap<AnimalId, f32>,
//     tile_events: BTreeMap<TileEventKind, Cost>,
//     civilize: f32,
// }

// impl CostCatalog {
//     pub fn structure(&self, kind: &StructureKind) -> Option<BuildingCost> {
//         self.structures.get(kind).copied()
//     }

//     pub fn animal(&self, id: &AnimalId) -> Option<f32> {
//         self.animals.get(id).copied()
//     }

//     pub fn tile_event(&self, kind: &TileEventKind) -> Option<Cost> {
//         self.tile_events.get(kind).copied()
//     }

//     pub fn civilize(&self) -> f32 {
//         self.civilize
//     }
// }

// impl From<&Params> for CostCatalog {
//     fn from(params: &Params) -> Self {
//         Self {
//             structures: params
//                 .structures
//                 .iter()
//                 .map(|(kind, attrs)| {
//                     (
//                         kind.clone(),
//                         BuildingCost {
//                             power: (-attrs.building.power).max(0.0),
//                             material: attrs.building.cost.max(0.0),
//                         },
//                     )
//                 })
//                 .collect(),

//             animals: params
//                 .animals
//                 .iter()
//                 .map(|(id, attr)| (id.clone(), attr.cost))
//                 .collect(),
//             tile_events: params.event.tile_event_costs.clone(),
//             civilize: params.event.civilize_cost,
//         }
//     }
// }

// /// Runs once after asset loading; after this, runtime cost code never sees `Params`.
// pub(super) fn init_cost_catalog(mut commands: Commands, params: Res<Params>) {
//     commands.insert_resource(CostCatalog::from(&params));
// }
