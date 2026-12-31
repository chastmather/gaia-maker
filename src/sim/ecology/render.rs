//! Animal rendering: visibility and sprite scene selection.
use super::*;
use crate::draw::{DisplayOpts, TileWorld};
use crate::sim::civilization::civ::Settlement;
use crate::sim::terrain::biome::Biome;
use crate::world::{Animals, Tile};

use bevy::prelude::*;
use geom::Coords;

const Z_ANIMAL: f32 = 400.0;

fn animal_visible(
    opts: &DisplayOpts,
    tile: &Tile,
    settlement: Option<&Settlement>,
    animals: Option<&Animals>,
    has_vehicle_or_troop: bool,
) -> bool {
    todo!("structure is now a Settlement component");
    // if !opts.animals {
    //     return false;
    // }
    // let structure_visible = if settlement.is_some() {
    //     opts.cities
    // } else {
    //     tile.structure.is_some() && opts.structures
    // };
    // !structure_visible
    //     && !has_vehicle_or_troop
    //     && animals.is_some_and(|animals| largest_animal(animals).is_some())
}

fn animal_scene(
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    frame: usize,
    biome: Biome,
) -> impl Scene {
    let atlas = bevy::image::TextureAtlasTemplate {
        layout: layout.into(),
        index: frame,
    };
    let color = Color::srgba(1.0, 1.0, 1.0, if biome == Biome::Ocean { 0.7 } else { 1.0 });
    let placement = Coords(0, 0).center(Z_ANIMAL);
    bsn! { Sprite { image: {image}, texture_atlas: {Some(atlas)}, color: {color} } placement }

    // let texture = &animal_textures[largest_animal(animals?)?];
    // let animation = AnimatedTexture {
    //     speed: AnimatedTextureSpeed::Slow,
    //     n_frame: 2,
    //     start: 0,
    // };
    // let mut sprite = texture.sprite(animation.index(counter.slow));
    // sprite.color = Color::srgba(
    //     1.0,
    //     1.0,
    //     1.0,
    //     if tile.biome == Biome::Ocean { 0.7 } else { 1.0 },
    // );
    // Some(SpriteVisual {
    //     sprite,
    //     transform: Coords(0, 0).center(Z_ANIMAL),
    //     animation: Some(animation),
    //     desaturation: Some(desaturation.0.clone()),
    // })
}
