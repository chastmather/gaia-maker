//! Structure rendering: atlas frame selection and placement.
use crate::sim::civilization::civ::Settlement;
use crate::sim::terrain::biome::Biome;

use super::*;
use bevy::prelude::*;

trait StructureVisuals {
    fn placement(&self) -> Transform;
    fn frame(&self, settlement: Option<&Settlement>, biome: Biome) -> usize;
}

impl StructureVisuals for StructureAttrs {
    fn placement(&self) -> Transform {
        Transform::from_translation(
            (Vec2::new(self.width as f32, self.height as f32) / 2.0).extend(300.0),
        )
    }

    fn frame(&self, settlement: Option<&Settlement>, biome: Biome) -> usize {
        settlement.map_or(0, |s| s.age as usize + if biome.is_sea() { 6 } else { 0 })
    }
}

fn structure_scene(
    structure: Structure,
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    attrs: StructureAttrs,
    settlement: Option<&Settlement>,
    biome: Biome,
) -> impl Scene {
    let atlas = bevy::image::TextureAtlasTemplate {
        index: attrs.frame(settlement, biome),
        layout: layout.into(),
    };
    let placement = attrs.placement();
    bsn! { structure Sprite { image: {image}, texture_atlas: {Some(atlas)} } placement }
}
