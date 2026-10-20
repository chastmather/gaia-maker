import bevy_sprite_render::{
    mesh2d::vertex_output::VertexOutput,
    sprite_mesh::functions as sprite_fn,
};
import bevy_render::color_operations::{linear_to_srgb, srgb_to_linear};

struct DesaturationMaterial {
    amount: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(20) var<uniform> material: DesaturationMaterial;

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let color = sprite_fn::sample_final_color(input.uv, input.instance_index);

    // Match the old baked grayscale rows, which averaged the sRGB bytes.
    let srgb = linear_to_srgb(color.rgb);
    let gray = vec3((srgb.r + srgb.g + srgb.b) / 3.0);
    let desaturated = vec4(srgb_to_linear(gray), color.a);

    return mix(color, desaturated, material.amount.x);
}
