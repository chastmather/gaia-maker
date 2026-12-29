use super::*;
use crate::buildings::structure::Structure;
use crate::civilization::civ::{Age, Civs, Settlement};
use crate::civilization::civ_energy::CivEnergyParams;
use crate::ecology::animal::AnimalAttrMap;
use crate::sim::TileDomain;
use crate::terrain::TileCoords;
use crate::terrain::biome::Biome;
use crate::world::{AttrMap, Planet, Tile};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use strum::EnumCount;

use bevy::prelude::*;
use bevy_egui::egui::{ColorImage, epaint};
use bevy_egui::{EguiContexts, egui};
use geom::{Coords, RectIter};
use strum::{AsRefStr, EnumIter, IntoEnumIterator};

use super::{OccupiedScreenSpace, UiTextures, WindowsOpenState};
use crate::draw::{ColorMaterials, MapLayer as OverlayLayer, TILE_SIZE, TileWorld};

use crate::screen::{Centering, visible_tile_bounds};

pub const H_LEGEND_IMG: usize = 8;
const MAP_SCALE: f32 = 3.0;

#[derive(Debug, Hash, Clone, Copy, PartialEq, Eq, Default, AsRefStr, EnumIter, Resource)]
#[strum(serialize_all = "kebab-case")]
pub enum MapLayer {
    #[default]
    Biome,
    Height,
    AirTemperature,
    Rainfall,
    Fertility,
    Biomass,
    BuriedCarbon,
    Cities,
    Civilizations,
    Structures,
}

impl MapLayer {
    fn icon(&self) -> &'static str {
        match self {
            Self::Biome => "ui/icon-map",
            Self::Height => "ui/icon-height",
            Self::AirTemperature => "ui/icon-air-temperature",
            Self::Rainfall => "ui/icon-rainfall",
            Self::Fertility => "ui/icon-fertility",
            Self::Biomass => "ui/icon-biomass",
            Self::BuriedCarbon => "ui/icon-carbon",
            Self::Cities => "ui/icon-city",
            Self::Civilizations => "ui/icon-civilization",
            Self::Structures => "ui/icon-build",
        }
    }
}

#[derive(Resource, Default, PartialEq)]
pub(super) struct MapImage(ColorImage);

pub(super) fn update_map_image(
    windows: Res<WindowsOpenState>,
    planet: Res<Planet>,
    layer: Res<MapLayer>,
    biomes: Res<AttrMap<Biome>>,
    animals: Res<AnimalAttrMap>,
    colors: Res<ColorMaterials>,
    energy: Res<CivEnergyParams>,
    tiles: Query<(
        &TileCoords,
        &Tile,
        &TileDomain,
        Option<&Settlement>,
        Option<&Structure>,
    )>,
    mut image: ResMut<MapImage>,
) {
    if !windows.map {
        return;
    }

    let (w, h) = planet.sides();
    let mut pixels = ColorImage::filled([w, h], egui::Color32::TRANSPARENT);
    for (coords, tile, domain, settlement, structure) in &tiles {
        let Coords(x, y) = coords.coords();
        let terrain = || {
            let biome = if tile.biome.is_land() {
                Biome::Rock
            } else {
                tile.biome
            };
            biomes[&biome].color
        };
        let overlay = |kind| colors.get_rgb(tile, kind, energy.buried_carbon_energy_threshold);
        let [r, g, b] = match *layer {
            MapLayer::Biome => biomes[&tile.biome].color,
            MapLayer::Cities => settlement
                .map(|s| CITY_COLORS[s.age as usize])
                .unwrap_or_else(terrain),
            MapLayer::Civilizations => {
                domain.0.map(|id| animals[&id].color).unwrap_or_else(terrain)
            }
            MapLayer::Structures => structure
                .and_then(|kind| STRUCTURE_COLORS.get(kind).copied())
                .unwrap_or_else(terrain),
            MapLayer::Height => overlay(OverlayLayer::Height),
            MapLayer::AirTemperature => overlay(OverlayLayer::AirTemperature),
            MapLayer::Rainfall => overlay(OverlayLayer::Rainfall),
            MapLayer::Fertility => overlay(OverlayLayer::Fertility),
            MapLayer::Biomass => overlay(OverlayLayer::Biomass),
            MapLayer::BuriedCarbon => overlay(OverlayLayer::BuriedCarbon),
        };
        // Planet coordinates start in the southwest. Images start in the northwest.
        pixels[(x as usize, h - 1 - y as usize)] = egui::Color32::from_rgb(r, g, b);
    }
    image.set_if_neq(MapImage(pixels));
}

pub(super) fn map_window(
    mut cmd: Commands,
    mut egui_ctxs: EguiContexts,
    mut wos: ResMut<WindowsOpenState>,
    planet: Res<Planet>,
    biomes: Res<AttrMap<Biome>>,
    animals: Res<AnimalAttrMap>,
    color_materials: Res<ColorMaterials>,
    mut screen: ResMut<OccupiedScreenSpace>,
    camera: Query<(&Camera, &GlobalTransform)>,
    mut map_tex: Local<Option<egui::TextureHandle>>,
    mut map_layer: ResMut<MapLayer>,
    (textures, civs): (Res<UiTextures>, Res<Civs>),
    mut se_player: crate::audio::SoundEffectPlayer,
    mut legend: Local<Option<Legend>>,
    map_img: Res<MapImage>,
) {
    let Ok(ctx) = egui_ctxs.ctx_mut() else { return };
    if !wos.map {
        let rect = egui::Window::new("reports-map")
            .anchor(egui::Align2::RIGHT_BOTTOM, [0.0, 0.0])
            .frame(super::misc::small_window_frame(ctx))
            .resizable(false)
            .title_bar(false)
            .show(ctx, |ui| {
                if ui
                    .add(super::image_button(textures.get("ui/icon-map")))
                    .on_hover_text(t!("map"))
                    .clicked()
                {
                    wos.map = true;
                }
            })
            .unwrap()
            .response
            .rect;
        screen.push_egui_window_rect(rect);
        return;
    }

    if map_img.0.size.contains(&0) {
        return;
    }
    let texture = match map_tex.as_mut() {
        Some(texture) => {
            if map_img.is_changed() {
                texture.set(map_img.0.clone(), egui::TextureOptions::NEAREST);
            }
            texture
        }
        None => map_tex.insert(ctx.load_texture(
            "map",
            map_img.0.clone(),
            egui::TextureOptions::NEAREST,
        )),
    };
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    let Some((from, to)) = visible_tile_bounds(camera, camera_transform) else {
        return;
    };
    let legend = legend.get_or_insert_with(|| {
        let biome_colors = BIOME_ORDER.map(|biome| (biome, biomes[&biome].color));
        Legend::new(ctx, color_materials.color_list(), biome_colors)
    });

    let rect = egui::Window::new(t!("map"))
        .anchor(egui::Align2::RIGHT_BOTTOM, [0.0, 0.0])
        .title_bar(false)
        .vscroll(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_min_height(330.0);
            ui.horizontal(|ui| {
                if ui.button("▼").clicked() {
                    wos.map = false;
                }
                ui.heading(format!("{} - {}", t!("map"), t!(map_layer.as_ref())));
            });
            ui.separator();

            ui.vertical(|ui| {
                let layout = egui::Layout::left_to_right(egui::Align::Min);
                ui.with_layout(layout, |ui| {
                    for l in MapLayer::iter() {
                        let button =
                            egui::Button::image(textures.get(l.icon())).selected(l == *map_layer);
                        if ui.add(button).on_hover_text(t!(l)).clicked() {
                            *map_layer = l;
                            se_player.play("select-item");
                        }
                    }
                });
                ui.separator();
                let response = map_ui(ui, texture, (from, to), screen.occupied_left);
                if response.clicked() | response.dragged()
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    let pos = pos - response.rect.min;
                    let tile = Coords(
                        (pos.x / MAP_SCALE) as i32,
                        planet.sides().1 as i32 - (pos.y / MAP_SCALE) as i32 - 1,
                    );
                    cmd.trigger(Centering::new(tile.origin().translation.truncate()));
                }
                let civilizations = civs.iter().map(|c| (animals[&c.id].color, civs.name(c.id)));
                legend.ui(ui, *map_layer, civilizations);
            });
        })
        .unwrap()
        .response
        .rect;
    screen.push_egui_window_rect(rect);
}

fn map_ui(
    ui: &mut egui::Ui,
    map_tex_handle: &egui::TextureHandle,
    (from, to): (Coords, Coords),
    occupied_left: f32,
) -> egui::Response {
    let scale = MAP_SCALE;
    let [w, h] = map_tex_handle.size().map(|n| n as f32 * scale);
    let size = egui::vec2(w, h);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click() | egui::Sense::drag());

    if !ui.is_rect_visible(rect) {
        return response;
    }

    let painter = ui.painter_at(rect);
    painter.image(
        map_tex_handle.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    let stroke1 = egui::Stroke {
        width: 1.0,
        color: egui::Color32::BLACK,
    };
    let stroke2 = egui::Stroke {
        width: 1.0,
        color: egui::Color32::WHITE,
    };
    let hide_by_sidebar = (occupied_left / TILE_SIZE) as i32;
    let r1 = egui::Rect::from_two_pos(
        egui::pos2(to.0 as f32 * scale, h - from.1 as f32 * scale),
        egui::pos2(
            (from.0 + hide_by_sidebar) as f32 * scale,
            h - to.1 as f32 * scale,
        ),
    )
    .translate(rect.left_top().to_vec2());
    let r2 = egui::Rect::from_two_pos(r1.min + egui::vec2(1.0, 1.0), r1.max - egui::vec2(1.0, 1.0));
    let cr = egui::CornerRadius::ZERO;
    let sk = egui::StrokeKind::Middle;
    painter.rect_stroke(r1, cr, stroke1, sk);
    painter.rect_stroke(r2, cr, stroke2, sk);
    painter.rect_stroke(r1.translate(egui::vec2(w, 0.0)), cr, stroke1, sk);
    painter.rect_stroke(r2.translate(egui::vec2(w, 0.0)), cr, stroke2, sk);
    painter.rect_stroke(r1.translate(egui::vec2(-w, 0.0)), cr, stroke1, sk);
    painter.rect_stroke(r2.translate(egui::vec2(-w, 0.0)), cr, stroke2, sk);

    response
}

// Biome order in map legend
const BIOME_ORDER: [Biome; 10] = [
    Biome::Rock,
    Biome::Ocean,
    Biome::IceSheet,
    Biome::SeaIce,
    Biome::Desert,
    Biome::Tundra,
    Biome::Grassland,
    Biome::BorealForest,
    Biome::TemperateForest,
    Biome::TropicalRainforest,
];

pub(super) struct Legend {
    gradation_images: Vec<(egui::TextureHandle, egui::load::SizedTexture)>,
    layout: egui::Layout,
    biome_colors: [(Biome, [u8; 3]); 10],
}

impl Legend {
    fn new(
        ctx: &mut egui::Context,
        gradients: Vec<Vec<[u8; 3]>>,
        biome_colors: [(Biome, [u8; 3]); 10],
    ) -> Self {
        let h = H_LEGEND_IMG;

        let gradation_images = gradients
            .iter()
            .enumerate()
            .map(|(i, colors)| {
                let w = colors.len();
                let pixels = RectIter::new(Coords(0, 0), Coords((w - 1) as i32, (h - 1) as i32))
                    .map(|coords| {
                        let color = colors[coords.0 as usize];
                        egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], 255)
                    })
                    .collect();
                let image = egui::ColorImage {
                    size: [w, h],
                    source_size: egui::vec2(w as f32, h as f32),
                    pixels,
                };
                let texture_handle = ctx.load_texture(
                    format!("legend_gradation_image_{i}"),
                    image,
                    egui::TextureOptions::NEAREST,
                );
                let sized_texture = egui::load::SizedTexture::from_handle(&texture_handle);
                (texture_handle, sized_texture)
            })
            .collect();

        let layout = egui::Layout::from_main_dir_and_cross_align(
            egui::Direction::LeftToRight,
            egui::Align::Center,
        )
        .with_main_wrap(true);

        Self {
            gradation_images,
            layout,
            biome_colors,
        }
    }

    fn ui(
        &self,
        ui: &mut egui::Ui,
        map_layer: MapLayer,
        civilizations: impl Iterator<Item = ([u8; 3], String)>,
    ) {
        ui.add_space(3.0);
        match map_layer {
            MapLayer::AirTemperature
            | MapLayer::Rainfall
            | MapLayer::Fertility
            | MapLayer::Biomass
            | MapLayer::BuriedCarbon => {
                ui_high_low(ui, self.gradation_images[0].1);
            }
            MapLayer::Height => {
                ui_high_low(ui, self.gradation_images[1].1);
            }
            MapLayer::Biome => {
                let legend_items = self
                    .biome_colors
                    .iter()
                    .map(|&(biome, color)| (color, t!(biome)));
                self.ui_color_legend(ui, legend_items);
            }
            MapLayer::Cities => {
                let legend_items =
                    Age::iter().map(|age| (CITY_COLORS[age as usize], t!("age", age)));
                self.ui_color_legend(ui, legend_items);
            }
            MapLayer::Civilizations => {
                self.ui_color_legend(ui, civilizations);
            }
            MapLayer::Structures => {
                let legend_items = STRUCTURE_COLORS.iter().map(|(kind, color)| (*color, t!(kind)));
                self.ui_color_legend(ui, legend_items);
            }
        }
    }

    fn ui_color_legend(&self, ui: &mut egui::Ui, items: impl Iterator<Item = ([u8; 3], String)>) {
        ui.allocate_ui(egui::vec2(ui.available_size_before_wrap().x, 0.0), |ui| {
            ui.with_layout(self.layout, |ui| {
                for (color, s) in items {
                    ui.add(ColorLegend::new(color, s));
                }
            })
        });
    }
}

fn ui_high_low(ui: &mut egui::Ui, texture: egui::load::SizedTexture) {
    ui.vertical_centered(|ui| {
        ui.horizontal(|ui| {
            ui.label(t!("low"));
            ui.image(texture);
            ui.label(t!("high"));
        });
    });
}

const CITY_COLORS: [[u8; 3]; Age::COUNT] = [
    [255, 0, 0],
    [255, 92, 0],
    [255, 240, 0],
    [0, 145, 0],
    [0, 204, 255],
    [190, 0, 255],
];

static STRUCTURE_COLORS: LazyLock<BTreeMap<Structure, [u8; 3]>> = LazyLock::new(|| {
    let mut map = BTreeMap::new();
    map.insert(Structure::OxygenGenerator, [0, 128, 255]);
    map.insert(Structure::Rainmaker, [0, 255, 255]);
    map.insert(Structure::FertilizationPlant, [255, 160, 0]);
    map.insert(Structure::Heater, [255, 0, 0]);
    map.insert(Structure::CarbonCapturer, [192, 192, 192]);
    map.insert(Structure::GiftTower, [190, 0, 255]);
    map
});

struct ColorLegend {
    color: egui::Color32,
    text: egui::WidgetText,
}

impl ColorLegend {
    fn new(color: [u8; 3], text: impl Into<egui::WidgetText>) -> Self {
        Self {
            color: egui::Color32::from_rgb(color[0], color[1], color[2]),
            text: text.into(),
        }
    }
}

impl egui::Widget for ColorLegend {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let space = 3.0;
        let left_space = 2.0;
        let layout_job =
            self.text
                .into_layout_job(ui.style(), egui::FontSelection::Default, egui::Align::Min);
        let galley = ui.fonts_mut(|fonts| fonts.layout_job((*layout_job).clone()));

        let icon_size = egui::Vec2::new(H_LEGEND_IMG as f32, H_LEGEND_IMG as f32);
        let galley_size = galley.rect.size();
        let desired_size = egui::Vec2::new(
            icon_size.x + galley_size.x + space,
            icon_size.y.max(galley_size.y) + left_space,
        );

        let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click());

        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), galley.text())
        });

        let (icon_pos_y, galley_pos_y) = if icon_size.y > galley_size.y {
            (0.0, (icon_size.y - galley_size.y) / 2.0)
        } else {
            ((galley_size.y - icon_size.y) / 2.0, 0.0)
        };

        let icon_rect = egui::Rect::from_min_size(egui::Pos2::new(0.0, icon_pos_y), icon_size)
            .translate(rect.left_top().to_vec2());
        let galley_pos = rect.left_top() + egui::Vec2::new(icon_size.x + space, galley_pos_y);

        if ui.is_rect_visible(response.rect) {
            let painter = ui.painter();
            painter.add(epaint::RectShape::filled(
                icon_rect,
                egui::CornerRadius::ZERO,
                self.color,
            ));
            painter.add(epaint::TextShape::new(
                galley_pos,
                galley,
                ui.style().visuals.text_color(),
            ));
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::load_planet_assets;
    use crate::terrain::tile_scenes;
    use crate::world::PlanetMap;
    use bevy::{asset::AssetPlugin, scene::ScenePlugin, state::app::StatesPlugin};

    struct MapTest;

    impl Plugin for MapTest {
        fn build(&self, app: &mut App) {
            app.add_plugins((
                MinimalPlugins,
                AssetPlugin::default(),
                StatesPlugin,
                ScenePlugin,
            ))
            .init_asset::<ColorMaterial>()
            .init_asset::<TextureAtlasLayout>()
            .add_plugins(crate::draw::DrawPlugin)
            .init_resource::<MapImage>()
            .init_resource::<MapLayer>()
            .init_resource::<WindowsOpenState>()
            .init_resource::<Planet>()
            .add_systems(Startup, setup)
            .add_systems(Update, update_map_image)
            .add_systems(PostUpdate, check_layer);
            let mut assets = load_planet_assets();
            app.insert_resource(assets.world_mut().remove_resource::<AttrMap<Biome>>().unwrap())
                .insert_resource(assets.world_mut().remove_resource::<AnimalAttrMap>().unwrap())
                .insert_resource(assets.world_mut().remove_resource::<CivEnergyParams>().unwrap());
        }
    }

    fn setup(world: &mut World) {
        world.resource_mut::<Planet>().size = (2, 2);
        let mut map = PlanetMap::from(geom::Array2d::new(2, 2, Tile::default()));
        map[Coords(0, 1)].biome = Biome::Grassland;
        let scenes = tile_scenes(map, world.resource::<Planet>());
        world.spawn_scene_list(scenes).unwrap();

        let entities: BTreeMap<Coords, Entity> = {
            let mut tiles = world.query::<(Entity, &TileCoords)>();
            tiles
                .iter(world)
                .map(|(entity, tile)| (tile.coords(), entity))
                .collect()
        };

        let id = "ant".parse().unwrap();
        world
            .entity_mut(entities[&Coords(1, 0)])
            .insert(Structure::Heater);
        world.entity_mut(entities[&Coords(0, 1)]).insert((
            Settlement::new(id, Age::Stone, 1.0.into()),
            TileDomain(Some(id)),
        ));
    }

    fn check_layer(
        mut windows: ResMut<WindowsOpenState>,
        mut layer: ResMut<MapLayer>,
        image: Res<MapImage>,
        biomes: Res<AttrMap<Biome>>,
        animals: Res<AnimalAttrMap>,
        mut city: Single<&mut Settlement>,
    ) {
        if !windows.map {
            assert!(image.0.pixels.is_empty());
            windows.map = true;
            return;
        }
        assert_eq!(image.0.size, [2, 2]);
        let northwest = image.0[(0, 0)].to_array();
        match *layer {
            MapLayer::Biome => {
                assert_eq!(northwest[..3], biomes[&Biome::Grassland].color);
                *layer = MapLayer::Cities;
            }
            MapLayer::Cities if city.age == Age::Stone => {
                assert_eq!(northwest[..3], CITY_COLORS[Age::Stone as usize]);
                city.age = Age::Iron;
            }
            MapLayer::Cities => {
                assert_eq!(northwest[..3], CITY_COLORS[Age::Iron as usize]);
                *layer = MapLayer::Civilizations;
            }
            MapLayer::Civilizations => {
                assert_eq!(northwest[..3], animals[&city.id].color);
                *layer = MapLayer::Structures;
            }
            MapLayer::Structures => {
                assert_eq!(northwest[..3], biomes[&Biome::Rock].color);
                assert_eq!(
                    image.0[(1, 1)].to_array()[..3],
                    STRUCTURE_COLORS[&Structure::Heater]
                );
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn map_shows_current_components_at_their_geographic_positions() {
        let mut app = App::new();
        app.add_plugins(MapTest);
        for _ in 0..6 {
            app.update();
        }
    }
}
