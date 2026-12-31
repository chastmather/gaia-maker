//! Settlement icon rendering.
use bevy::prelude::*;

fn icon_scene(
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    placement: Transform,
) -> impl Scene {
    let atlas = bevy::image::TextureAtlasTemplate {
        layout: layout.into(),
        index: 2,
    };
    bsn! { Sprite { image: {image}, texture_atlas: {Some(atlas)} } placement }

    // let (_, settlement, attrs) = structure_context(params, tile, settlement, opts, has_exodus)?;
    // let settlement = settlement.filter(|_| opts.city_icons)?;
    // let sprite = &animal_textures[&settlement.id].sprite(2);
    // let placement = attrs.placement();
    // let offset = texture.icon_placement();
    // bsn! {
    //     sprite
    //  Transform::from_translation(
    //         (placement.translation.xy() + offset.translation.xy()).extend(offset.translation.z),
    //     )
    //     ActiveAnimation
    //     Saturation
    // }
}
