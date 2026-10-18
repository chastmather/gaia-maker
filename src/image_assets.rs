use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use crate::{GameState, assets::AssetsListSystemSet};

const MONOCHROME_IMAGE_DIRS: &[&str] = &["animals", "biomes", "structures", "tile_animations"];

#[derive(Clone, Copy, Debug)]
pub struct ImageAssetsPlugin;

impl Plugin for ImageAssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnExit(GameState::AssetLoading),
            prepare_images.before(AssetsListSystemSet),
        );
    }
}

// The loading state has collected every sprite before this runs. Prepare the
// grayscale rows before atlas construction reads the final image dimensions.
fn prepare_images(asset_server: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    for (id, image) in images.iter_mut() {
        let Some(path) = asset_server.get_path(id) else {
            continue;
        };
        if MONOCHROME_IMAGE_DIRS
            .iter()
            .any(|dir| path.path().starts_with(dir))
        {
            append_grayscale(image);
        }
    }
}

fn append_grayscale(image: &mut Image) {
    if image.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb {
        *image = image
            .convert(TextureFormat::Rgba8UnormSrgb)
            .expect("sprite must be convertible to RGBA8");
    }
    let data = image.data.as_mut().expect("sprite must have CPU image data");
    let original_len = data.len();
    data.reserve(original_len);
    for offset in (0..original_len).step_by(4) {
        let gray =
            ((data[offset] as usize + data[offset + 1] as usize + data[offset + 2] as usize) / 3) as u8;
        let alpha = data[offset + 3];
        data.extend_from_slice(&[gray, gray, gray, alpha]);
    }
    image.texture_descriptor.size.height *= 2;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension},
    };

    #[test]
    fn grayscale_rows_preserve_color_pixels_and_alpha() {
        let pixels = vec![30, 60, 90, 128, 255, 0, 0, 0];
        let mut image = Image::new(
            Extent3d {
                width: 2,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels.clone(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        append_grayscale(&mut image);
        assert_eq!((image.width(), image.height()), (2, 2));
        let data = image.data.unwrap();
        assert_eq!(&data[..8], pixels.as_slice());
        assert_eq!(&data[8..], &[60, 60, 60, 128, 85, 85, 85, 0]);
    }
}
