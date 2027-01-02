// Follows square_root_blend.gdshaderinc, sps.gdshaderinc, particle_billboard.gdshaderinc, unity_space.gdshaderinc and liltoon.gdshaderinc in each shader toon.gd makes (RenderState.shader_material).
uniform vec4 base_color = vec4(1.0);
uniform sampler2D base_texture : source_color, hint_default_white, FILTER_base_texture, repeat_enable;
// Unity's tiling (xy) and offset (zw) of the base texture.
uniform vec4 uv_transform = vec4(1.0, 1.0, 0.0, 0.0);
uniform float alpha_offset = 0.0;
uniform float alpha_cutoff = 0.5;
uniform float dither_gradient = 0.1;
uniform float dither_bias = 0.0;
uniform vec3 emission = vec3(0.0);
uniform sampler2D emission_texture : source_color, hint_default_white, FILTER_emission_texture, repeat_enable;
// Unity tiling and offset for lilToon, Godot scale and offset for the glTF fallback.
uniform vec4 emission_uv = vec4(1.0, 1.0, 0.0, 0.0);
// The light colour each light gives, clamped to [floor, cap], greyed by monochrome and raised toward white by unlit.
uniform float light_floor = 0.0;
uniform float light_cap = 1.0;
uniform float monochrome = 0.0;
uniform vec3 monochrome_weights = vec3(0.333333);
uniform float unlit = 0.0;
#ifdef LIGHT_COLOR_MODE
// Poiyomi's light colour mode: 0 its own, 1 Standard, 2 UTS at its unlit intensity, 3 OpenLit.
uniform int light_color_mode = 0;
uniform float light_color_unlit = 1.0;
#endif
#if defined(LIGHT_COLOR_MODE) || defined(RAMP) || defined(LILTOON) || defined(SKIN) || defined(POST)
// The scene's ambient light in linear light (RenderState.set_ambient).
global uniform vec3 avatar_ambient;
#endif
#ifdef RAMP
// Poiyomi 6 and 7's ramp lighting. Its ramp is read across at the light map plus the offset.
uniform sampler2D toon_ramp : SRGB_toon_ramp hint_default_white, FILTER_toon_ramp, repeat_disable;
// 0 ramps from the indirect light, 1 from the ramp times the direct light, 3 by a gradient.
uniform int ramp_type = 1;
uniform float ramp_offset = 0.0;
uniform float ramp_shadow = 1.0;
uniform float ramp_indirect_share = 0.2;
uniform float ramp_attenuation = 0.0;
// Below the threshold, the indirect light is the direct light times the multiplier.
uniform vec2 ramp_no_indirect = vec2(0.01, 0.5);
uniform vec2 ramp_gradient = vec2(0.0, 0.5);
uniform vec3 ramp_start_color = vec3(1.0);
uniform vec3 ramp_end_color = vec3(1.0);
uniform float ramp_floor = 0.0;
uniform sampler2D ramp_occlusion : SRGB_ramp_occlusion hint_default_white, FILTER_ramp_occlusion, repeat_enable;
uniform vec4 ramp_occlusion_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float ramp_occlusion_strength = 1.0;
uniform sampler2D ramp_shadow_mask : SRGB_ramp_shadow_mask hint_default_white, FILTER_ramp_shadow_mask, repeat_enable;
uniform vec4 ramp_shadow_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform sampler2D ramp_detail : SRGB_ramp_detail hint_default_white, FILTER_ramp_detail, repeat_enable;
uniform vec4 ramp_detail_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float ramp_detail_strength = 1.0;
// The occlusion, the detail shadow and the ramp's strength at the pixel.
varying vec3 ramp_masks;
#endif
uniform vec3 shadow_color = vec3(1.0);
uniform sampler2D shadow_texture : source_color, hint_default_transparent, FILTER_shadow_texture, repeat_enable;
uniform vec4 shadow_st = vec4(1.0, 1.0, 0.0, 0.0);
// 0: the shadow colour texture replaces the base colour by its alpha, as lilToon's does; 1: it tints it, as Poiyomi's.
uniform float shadow_texture_tints = 0.0;
uniform float shadow_main = 0.0;
uniform float shadow_border = 0.5;
uniform float shadow_blur = 0.1;
uniform float shadow_strength = 1.0;
// How far Poiyomi lights its shadow by the direct light, or its skin's by white, over the ambient light.
uniform float shadow_unambient = 1.0;
// How much the light's shadow map darkens the toon band.
uniform float shadow_receive = 0.0;
uniform float shadow2_receive = 0.0;
uniform vec4 shadow2_color = vec4(0.0);
uniform float shadow2_border = 0.5;
uniform float shadow2_blur = 0.1;
uniform vec3 shadow_edge_color = vec3(0.0);
uniform float shadow_edge_range = 0.0;
uniform float hue_shift = 0.0;
uniform float hue_shift_speed = 0.0;
// 0: OKLab, 1: HSV, between: a mix of the two.
uniform float hue_space = 0.0;
uniform float hue_select_or_shift = 1.0;
uniform float gamma = 1.0;
uniform float saturation = 0.0;
uniform float brightness = 0.0;
uniform sampler2D adjust_mask : SRGB_adjust_mask hint_default_white, FILTER_adjust_mask, repeat_enable;
uniform vec4 adjust_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform int rim_invert[2];
uniform float rim_power[2];
uniform float rim_width[2];
uniform float rim_sharpness[2];
// 0 add, 1 replace, 2 multiply, 3 mixed, 4 screen.
uniform int rim_mode[2];
// Under RIM_LEGACY, Poiyomi 6 and 7's colour bias and brighten share.
uniform float rim_blend[2];
uniform float rim_base_mix[2];
uniform float rim_brightness[2];
uniform float rim_emission[2];
uniform vec4 rim_color[2];
uniform vec4 rim_texture_st[2];
uniform vec4 rim_mask_st[2];
uniform vec4 rim_mask_channel[2];
uniform int rim_mask_invert[2];
// How far the mask's alpha scales the view term.
uniform float rim_bias[2];
// How far each rim light turns from the mesh's normal to the normal map's.
uniform float rim_normal[2];
uniform sampler2D rim0_texture : source_color, hint_default_white, FILTER_rim0_texture, repeat_enable;
uniform sampler2D rim1_texture : source_color, hint_default_white, FILTER_rim1_texture, repeat_enable;
uniform sampler2D rim0_mask : SRGB_rim0_mask hint_default_white, FILTER_rim0_mask, repeat_enable;
uniform sampler2D rim1_mask : SRGB_rim1_mask hint_default_white, FILTER_rim1_mask, repeat_enable;
uniform sampler2D matcap0_texture : source_color, hint_default_white, FILTER_matcap0_texture, repeat_enable;
uniform sampler2D matcap1_texture : source_color, hint_default_white, FILTER_matcap1_texture, repeat_enable;
uniform sampler2D matcap2_texture : source_color, hint_default_white, FILTER_matcap2_texture, repeat_enable;
uniform sampler2D matcap3_texture : source_color, hint_default_white, FILTER_matcap3_texture, repeat_enable;
uniform sampler2D matcap0_mask : SRGB_matcap0_mask hint_default_white, FILTER_matcap0_mask, repeat_enable;
uniform sampler2D matcap1_mask : SRGB_matcap1_mask hint_default_white, FILTER_matcap1_mask, repeat_enable;
uniform sampler2D matcap2_mask : SRGB_matcap2_mask hint_default_white, FILTER_matcap2_mask, repeat_enable;
uniform sampler2D matcap3_mask : SRGB_matcap3_mask hint_default_white, FILTER_matcap3_mask, repeat_enable;
// 0 normal, 1 top pinch, 2 reflection.
uniform int matcap_uv_mode[4];
// How far each matcap turns from the mesh's normal to the normal map's.
uniform float matcap_normal[4];
// The normal map, which Poiyomi's matcaps and rim lights and lilToon's shading and layers read here.
uniform sampler2D normal_map : hint_normal, FILTER_normal_map, repeat_enable;
uniform vec4 normal_map_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float normal_scale = 1.0;
uniform vec4 matcap_st[4];
uniform vec4 matcap_color[4];
uniform float matcap_hue_speed[4];
uniform float matcap_border[4];
uniform float matcap_rotation[4];
uniform float matcap_smoothness[4];
uniform float matcap_base_mix[4];
// Poiyomi's replace, multiply, add and mixed shares.
uniform vec4 matcap_blend[4];
uniform float matcap_screen[4];
uniform float matcap_emission[4];
uniform float matcap_alpha_override[4];
uniform vec4 matcap_mask_channel[4];
uniform vec4 matcap_mask_st[4];
uniform int matcap_mask_invert[4];
// Enabled, radius and blur of the circle mask over the matcap's UVs.
uniform vec3 matcap_circle[4];
// A global mask's index plus one, 0 for none, and how it blends into the mask.
uniform int matcap_global[4];
uniform int matcap_global_blend[4];
uniform float matcap_intensity[4];
// Its hue shift, speed, colour space and whether it shifts or selects, where any matcap shifts.
uniform vec4 matcap_hue[4];
uniform int matcap_hued[4];
#ifdef LIGHT_MASKED
// How far each matcap hides where the light does not reach.
uniform float matcap_light_mask[4];
#ifdef RIM_SHADOWED
// How far each rim light hides where the light does not reach, whether it hides in the light instead, how far it
// shrinks in shadow, and whether it reads its own falloff, between the edges `rim_shadow_edges`, over the light map.
uniform vec4 rim_shadow[2];
uniform vec2 rim_shadow_edges[2];
#endif
// Poiyomi's light map of the record's lighting mode: 0 lit throughout, 1 Flat's forced ramp, 2 the lambert term,
// 3 the first shadow band's edge.
uniform int light_map_kind;
// The layers' result in shadow, by which `light` corrects the albedo, and how much more they emit there.
varying vec3 layer_dark;
varying vec3 layer_glow;
// How much of the layers' result the steps after them leave in the lit colour.
varying vec3 layer_share;
#if defined(EMISSION_REPLACE) && defined(POIYOMI_9_3)
// What those steps add to it.
#define LAYER_OVER
varying vec3 layer_over;
#endif
#ifdef RIM_SHADOWED
// Each rim's colour under its mask; what the rims mix over where it is lit and the first one's bias, what they emit there
// and the second one's.
varying uvec4 layer_rim_tints;
varying uvec4 layer_rims;
#endif
#endif
#ifdef SKIN
uniform sampler2D skin_lut : SRGB_skin_lut hint_default_white, filter_linear, repeat_disable;
uniform sampler2D skin_thickness : SRGB_skin_thickness hint_default_black, FILTER_skin_thickness, repeat_enable;
uniform vec4 skin_thickness_st = vec4(1.0, 1.0, 0.0, 0.0);
// Whether the thickness map is inverted, and its exponent.
uniform vec2 skin_thickness_shape = vec2(0.0, 1.0);
uniform float skin_scatter = 1.0;
varying float skin_depth;
#endif
#ifdef GLITTER
uniform sampler2D glitter_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_disable;
uniform vec4 glitter_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform sampler2D glitter_colors : source_color, hint_default_white, FILTER_glitter_colors, repeat_enable;
uniform vec4 glitter_colors_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform sampler2D glitter_mask : SRGB_glitter_mask hint_default_white, FILTER_glitter_mask, repeat_enable;
uniform vec4 glitter_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 glitter_mask_channel = vec4(1.0, 0.0, 0.0, 0.0);
// Whether the mask is inverted, and the global mask it blends with and how.
uniform ivec3 glitter_masking = ivec3(0, 0, 2);
uniform vec4 glitter_color = vec4(1.0);
uniform float glitter_hue_speed = 0.0;
uniform int glitter_layers = 2;
// Cells across the UV square, how far a grain strays in its cell, and the UVs' panning.
uniform vec4 glitter_cells;
// A grain's size, or, where the first is negative, the range each draws its own from.
uniform vec3 glitter_size;
// Least and greatest brightness, wobbling speed and the range of angles a grain leans by.
uniform vec4 glitter_shine;
// How far a grain faces the view regardless and its glint's exponent.
uniform vec2 glitter_glint;
// How far it takes the normal map, the surface's colour, and shadow's hiding.
uniform vec3 glitter_shares;
// The range each grain draws its own saturation and value from, or a negative first for none.
uniform vec4 glitter_hues = vec4(-1.0, 0.0, 0.0, 0.0);
#endif
// An unbound decal texture samples white, so its slot draws its colour alone.
uniform sampler2D decal0_texture : source_color, hint_default_white, FILTER_decal0_texture, repeat_enable;
uniform sampler2D decal1_texture : source_color, hint_default_white, FILTER_decal1_texture, repeat_enable;
uniform sampler2D decal2_texture : source_color, hint_default_white, FILTER_decal2_texture, repeat_enable;
uniform sampler2D decal3_texture : source_color, hint_default_white, FILTER_decal3_texture, repeat_enable;
uniform sampler2D decal_mask : SRGB_decal_mask hint_default_white, FILTER_decal_mask, repeat_enable;
uniform vec4 decal_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 decal_color[4];
uniform vec4 decal_st[4];
// Position (xy) and scale (zw) in UV space.
uniform vec4 decal_place[4];
uniform vec4 decal_side[4];
// Rotation in degrees and its speed.
uniform vec2 decal_spin[4];
// 0 normal, 1 darken, 2 multiply, 5 lighten, 6 screen, 7 subtract, 8 linear dodge, 9 overlay, 20 mixed.
uniform float decal_blend[4];
uniform float decal_alpha[4];
uniform float decal_intensity[4];
uniform float decal_emission[4];
uniform vec4 decal_mask_channel[4];
uniform int decal_tiled[4];
// 1 front faces only, 2 back faces only.
uniform int decal_faces[4];
uniform int decal_symmetry[4];
uniform int decal_uv[4];
// Poiyomi's alpha override: its mode (1 replace, 2 multiply, 3 add, 4 subtract, 5 min, 6 max) and where it applies
// (1 within the decal's bounds, 2 by its mask, 3 both).
uniform int decal_override[4];
uniform int decal_override_bounds[4];
uniform int decal_global[4];
uniform int decal_global_blend[4];
// Each decal's hue shift where decal_hue_on: its shift, speed, colour space and select-or-shift, as hue_shifted takes them.
uniform int decal_hue_on[4];
uniform vec4 decal_hue[4];
uniform float decal_hue_angle[4];
uniform sampler2D global_mask0 : SRGB_global_mask0 hint_default_white, FILTER_global_mask0, repeat_enable;
uniform sampler2D global_mask1 : SRGB_global_mask1 hint_default_white, FILTER_global_mask1, repeat_enable;
uniform sampler2D global_mask2 : SRGB_global_mask2 hint_default_white, FILTER_global_mask2, repeat_enable;
uniform sampler2D global_mask3 : SRGB_global_mask3 hint_default_white, FILTER_global_mask3, repeat_enable;
uniform vec4 global_mask_st[4];
// What Unity returns, decoded, for a cube texture the material leaves unassigned (camera.json's `unassigned_cube`).
const vec3 UNASSIGNED_CUBE = vec3(0.21763764082);
#ifdef CUBEMAP_TEXTURE
uniform samplerCube cubemap_texture : filter_linear_mipmap;
#endif
uniform sampler2D cubemap_mask : SRGB_cubemap_mask hint_default_white, FILTER_cubemap_mask, repeat_enable;
uniform vec4 cubemap_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 cubemap_mask_channel = vec4(1.0, 0.0, 0.0, 0.0);
// The cube's colour times its brightness.
uniform vec3 cubemap_color = vec3(1.0);
uniform float cubemap_hue_speed = 0.0;
// Its blend alpha, emission strength, mip level, and the pixel normal's share in the world normal direction.
uniform vec4 cubemap_strengths = vec4(1.0, 0.0, 0.0, 1.0);
// Its direction (0 skybox, 1 reflection, 2 world normal, 3 local normal), blend (0 replace, 1 multiply, 2 add), the
// mask's UV set and whether it is inverted.
uniform ivec4 cubemap_modes = ivec4(1, 0, 0, 0);
uniform ivec2 cubemap_global = ivec2(0, 2);
#ifdef CLEARCOAT_TEXTURE
uniform samplerCube clearcoat_fallback : filter_linear_mipmap;
#endif
uniform sampler2D clearcoat_maps : SRGB_clearcoat_maps hint_default_white, FILTER_clearcoat_maps, repeat_enable;
uniform vec4 clearcoat_maps_st = vec4(1.0, 1.0, 0.0, 0.0);
// The coat's strength, smoothness, reflection and specular strengths, each scaled by its channel of the maps.
uniform vec4 clearcoat_strengths = vec4(1.0);
// Each strength's channel of the maps, 4 for none.
uniform ivec4 clearcoat_channels = ivec4(0, 1, 2, 3);
uniform ivec4 clearcoat_invert = ivec4(0);
uniform ivec4 clearcoat_global = ivec4(0);
uniform ivec4 clearcoat_global_blend = ivec4(2);
uniform vec3 clearcoat_specular_tint = vec3(1.0);
uniform vec3 clearcoat_reflection_tint = vec3(1.0);
uniform float clearcoat_fresnel = 0.5;
uniform float clearcoat_exposure_occlusion = 0.0;
// GSAA's variance and threshold, variance negative when it is off.
uniform vec2 clearcoat_gsaa = vec2(0.15, 0.1);
// 1 where the fallback reflection is lit by the light, 0 where it shows as it is.
uniform float clearcoat_lit_fallback = 1.0;
#ifdef SURFACE
#ifdef SURFACE_TEXTURE
uniform samplerCube surface_fallback : filter_linear_mipmap;
#endif
uniform sampler2D surface_maps : SRGB_surface_maps hint_default_white, FILTER_surface_maps, repeat_enable;
uniform vec4 surface_maps_st = vec4(1.0, 1.0, 0.0, 0.0);
// Its metallic, smoothness, reflection and specular strengths, each scaled by its channel of the maps, 4 for none.
uniform vec4 surface_strengths = vec4(0.0, 1.0, 1.0, 1.0);
uniform ivec4 surface_channels = ivec4(0, 1, 2, 3);
uniform ivec4 surface_invert = ivec4(0);
// A second highlight's smoothness and strength.
uniform vec2 surface_second = vec2(1.0, 0.0);
uniform vec3 surface_specular_tint = vec3(1.0);
uniform vec3 surface_reflection_tint = vec3(1.0);
#ifdef SURFACE_FRESNEL_9_0
// The fresnel's share on front and back faces, as Poiyomi takes it up to 9.1.
uniform vec2 surface_fresnel_sides = vec2(1.0);
#else
uniform float surface_fresnel = 0.5;
#endif
uniform vec2 surface_gsaa = vec2(0.15, 0.1);
uniform float surface_lit_fallback = 1.0;
// How far it turns from the mesh's normal to the normal map's.
uniform float surface_normal_share = 1.0;
uniform bool surface_unshadowed = false;
#endif
// Poiyomi's ambient occlusion maps: the least of each channel weighed by its strength, which darkens the coat's
// reflection and highlight.
uniform sampler2D occlusion_map : SRGB_occlusion_map hint_default_white, FILTER_occlusion_map, repeat_enable;
uniform vec4 occlusion_map_st = vec4(1.0, 1.0, 0.0, 0.0);
// The UV set the maps read, 0 or 1.
uniform int occlusion_uv = 0;
uniform vec4 occlusion_strengths = vec4(1.0, 0.0, 0.0, 0.0);
uniform int occlusion_global = 0;
uniform int occlusion_global_blend = 2;
#if defined(EMISSION0) || defined(EMISSION1) || defined(EMISSION2) || defined(EMISSION3)
#define EMITS
uniform sampler2D emission0_map : source_color, hint_default_white, FILTER_emission0_map, repeat_enable;
uniform sampler2D emission1_map : source_color, hint_default_white, FILTER_emission1_map, repeat_enable;
uniform sampler2D emission2_map : source_color, hint_default_white, FILTER_emission2_map, repeat_enable;
uniform sampler2D emission3_map : source_color, hint_default_white, FILTER_emission3_map, repeat_enable;
uniform sampler2D emission0_mask : SRGB_emission0_mask hint_default_white, FILTER_emission0_mask, repeat_enable;
uniform sampler2D emission1_mask : SRGB_emission1_mask hint_default_white, FILTER_emission1_mask, repeat_enable;
uniform sampler2D emission2_mask : SRGB_emission2_mask hint_default_white, FILTER_emission2_mask, repeat_enable;
uniform sampler2D emission3_mask : SRGB_emission3_mask hint_default_white, FILTER_emission3_mask, repeat_enable;
uniform vec3 emission_color[4];
uniform float emission_hue_speed[4];
uniform vec4 emission_map_st[4];
uniform vec4 emission_mask_st[4];
// Unity's pan of the map (xy) and the mask (zw), in UV per twenty seconds.
uniform vec4 emission_pan[4];
uniform vec4 emission_mask_channel[4];
// The blink's least and greatest strength, its speed and its time offset.
uniform vec4 emission_blink[4];
uniform float emission_strength[4];
uniform float emission_base_mix[4];
uniform float emission_replace[4];
uniform float emission_center_out_speed[4];
uniform int emission_center_out[4];
uniform int emission_map_uv[4];
uniform int emission_mask_uv[4];
uniform int emission_mask_invert[4];
uniform int emission_global[4];
uniform int emission_global_blend[4];
#endif
// Poiyomi's post-processing multiplier of all it emits.
uniform float emission_post = 1.0;
#ifdef POST
// Poiyomi's multiplier (x) and addition (y) on the light and the ambient probe, then its scale and lift of the lit colour.
uniform vec2 post_light = vec2(1.0, 0.0);
uniform vec3 post_scale = vec3(1.0);
uniform float post_lift = 0.0;

vec3 posted_light(vec3 light) {
	return max(max(light * post_light.x, vec3(0.0)) + post_light.y, vec3(0.0));
}
#endif
#ifdef LIGHT_COLOR_MODE
// The light Poiyomi's shadows are lit by where they do not ignore the ambient probe.
vec3 indirect_light() {
	vec3 indirect = light_color_mode == 2 ? clamp(max(avatar_ambient, vec3(0.05)) * light_color_unlit, 0.0, 1.0) : avatar_ambient;
	// OpenLit raises the direct light alone to the floor.
	indirect = max(indirect, vec3(light_color_mode == 3 ? 0.0 : light_floor));
	return min(mix(indirect, vec3(dot(indirect, monochrome_weights)), monochrome), vec3(light_cap));
}

// Poiyomi takes the ambient probe into the directional light before the cap: its own light colour weighs each by its
// luminance (the weights its monochrome takes), Standard leaves it out, UTS takes the greater and OpenLit the sum.
vec3 with_ambient(vec3 light) {
	if (light_color_mode == 0) {
		vec3 normal_light = light + avatar_ambient;
		float a = dot(avatar_ambient, monochrome_weights);
		float l = dot(normal_light, monochrome_weights);
		light = (avatar_ambient + normal_light) * (a * a + l * l) / max((a + l) * (a + l), 1e-8);
	} else if (light_color_mode == 2) {
		light = max(light, indirect_light());
	} else if (light_color_mode == 3) {
		light += avatar_ambient;
	}
	return light;
}
#endif

#ifndef LILTOON
vec3 capped(vec3 light) {
	light = clamp(light, vec3(light_floor), vec3(light_cap));
	return mix(light, vec3(dot(light, monochrome_weights)), monochrome);
}
#endif

#ifdef MATCAP_LIT
// How far each matcap's colour takes the sun's, as the surface is lit by it.
uniform float matcap_light_mix[4];
#endif
#ifdef EMISSION_FLUORESCENT
// How far the sun fades each emission, as Poiyomi's fluorescence does.
uniform float emission_fluorescence[4];
#endif
#if defined(MATCAP_LIT) || defined(EMISSION_FLUORESCENT)
// The scene's sun in linear light (RenderState.set_sun).
global uniform vec3 avatar_sun;

vec3 sun_light() {
	vec3 light = avatar_sun;
#ifdef LIGHT_COLOR_MODE
	light = with_ambient(light);
#endif
	light = capped(light);
#ifdef POST
	light = posted_light(light);
#endif
	return light;
}
#endif

#ifdef EMISSION_SCROLL
uniform vec3 emission_scroll_direction[4];
uniform float emission_scroll_velocity[4];
uniform float emission_scroll_interval[4];
uniform float emission_scroll_width[4];
uniform float emission_scroll_offset[4];
uniform int emission_scroll[4];
uniform int emission_scroll_vertex_color[4];
// Rows that place a vertex in the space Unity gives the mesh: its own, or a skinned mesh's root bone's.
instance uniform vec4 root_space_x = vec4(1.0, 0.0, 0.0, 0.0);
instance uniform vec4 root_space_y = vec4(0.0, 1.0, 0.0, 0.0);
instance uniform vec4 root_space_z = vec4(0.0, 0.0, 1.0, 0.0);
// The mesh's position there, whose X is glTF's negated.
varying vec3 emission_local;
#endif
uniform float outline_width = 0.0;
uniform float outline_fixed_share = 0.0;
uniform float outline_max_distance = 1.0;
uniform sampler2D outline_mask : SRGB_outline_mask hint_default_white, FILTER_outline_mask, repeat_enable;
uniform vec4 outline_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 outline_mask_channel = vec4(1.0, 0.0, 0.0, 0.0);
uniform vec3 outline_color = vec3(1.0);
uniform float outline_tint_mix = 0.0;

// Too dark to see.
const float DARKEST = 1e-4;
// Godot counts whatever `fragment` hands `light` against the varyings a device passes between stages, a float as much as
// a vec4, and leaves the shader 16 where that is 31: what need not be exact goes as halves, eight to one.
uvec4 halves(vec4 a, vec4 b) {
	return uvec4(packHalf2x16(a.xy), packHalf2x16(a.zw), packHalf2x16(b.xy), packHalf2x16(b.zw));
}

vec4 first_four(uvec4 packed) {
	return vec4(unpackHalf2x16(packed.x), unpackHalf2x16(packed.y));
}

vec4 last_four(uvec4 packed) {
	return vec4(unpackHalf2x16(packed.z), unpackHalf2x16(packed.w));
}

#ifdef SHADOW
varying vec3 shade;
varying vec3 shade2;
#endif
#if defined(LILTOON) || defined(LIGHT_MASKED)
// The share of the lit colour the square-root blend keeps.
#define BLEND_FIT
varying vec3 blend_fit;
#endif
#if defined(LIGHT_MASKED) || defined(SURFACE)
// `light` keeps each light as the surface's shading leaves it, read from the lit colour, which stays above DARKEST.
#define LIT_BY
#endif
#ifdef TERM
// The lit colour, which a term pass replaces with its own.
varying vec3 term_albedo;
#define LIT_ALBEDO term_albedo
#else
#define LIT_ALBEDO ALBEDO
#endif
#ifdef CLEARCOAT
// The coat's mask, specular mask, BRDF roughness and how far the surface faces the view, then its reflection.
varying uvec4 coat_halves;
#endif
#if defined(SURFACE) || defined(LIGHT_MASKED)
varying vec3 mapped_normal;
#endif
#ifdef SURFACE
// Its reflectance at normal incidence and BRDF roughness, then its highlight's colour and its second one's roughness.
varying uvec4 surface_halves;
varying vec3 surface_reflection;
#endif

#ifdef TILE_DISCARD
// The UV tiles of Unity's 4x4 the surface draws nothing of, a row of v each, where above 0.001.
uniform vec4 tile_discard[4];

bool tile_discarded(vec2 uv) {
	vec2 tile = floor(vec2(uv.x, 1.0 - uv.y));
	return all(greaterThanEqual(tile, vec2(0.0))) && all(lessThan(tile, vec2(4.0))) && tile_discard[int(tile.y)][int(tile.x)] > 0.001;
}
#ifdef TILE_DISCARD_VARYING
varying vec2 tile_uv;
#endif
#endif

void vertex() {
#ifdef TILE_DISCARD_VARYING
	tile_uv = TILE_DISCARD_VARYING;
#endif
#if defined(PARTICLE_BILLBOARD) || defined(PARTICLE_BILLBOARD_Y)
	particle_billboard(MODEL_MATRIX, VIEW_MATRIX, INV_VIEW_MATRIX, INSTANCE_CUSTOM.x, MODELVIEW_MATRIX, MODELVIEW_NORMAL_MATRIX);
#endif
#ifdef SPS
	sps_bend(VERTEX_ID, MODEL_MATRIX, VERTEX, NORMAL, TANGENT);
#endif
#ifdef EMISSION_SCROLL
	emission_local = vec3(-dot(root_space_x, vec4(VERTEX, 1.0)), dot(root_space_y, vec4(VERTEX, 1.0)), dot(root_space_z, vec4(VERTEX, 1.0)));
#endif
#ifdef OUTLINE
	float width = outline_width * dot(textureLod(outline_mask, unity_space(UV, outline_mask_st), 0.0), outline_mask_channel);
	width *= mix(1.0, clamp(distance((MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz, CAMERA_POSITION_WORLD), 0.0, outline_max_distance), outline_fixed_share);
#ifdef OUTLINE_WORLD
	VERTEX += NORMAL * width / length(mat3(MODEL_MATRIX) * NORMAL);
#else
	VERTEX += NORMAL * width;
#endif
#endif
#ifdef TILE_DISCARD_VERTEX
	if (tile_discarded(TILE_DISCARD_VERTEX)) {
		// A triangle with a corner that is no number is not drawn.
		VERTEX = vec3(uintBitsToFloat(0x7fc00000u));
	}
#endif
}

#ifdef DITHER
const float BAYER[64] = float[](
	0.015625, 0.765625, 0.203125, 0.953125, 0.0625, 0.8125, 0.25, 1.0,
	0.515625, 0.265625, 0.703125, 0.453125, 0.5625, 0.3125, 0.75, 0.5,
	0.140625, 0.890625, 0.078125, 0.828125, 0.1875, 0.9375, 0.125, 0.875,
	0.640625, 0.390625, 0.578125, 0.328125, 0.6875, 0.4375, 0.625, 0.375,
	0.046875, 0.796875, 0.234375, 0.984375, 0.03125, 0.78125, 0.21875, 0.96875,
	0.546875, 0.296875, 0.734375, 0.484375, 0.53125, 0.28125, 0.71875, 0.46875,
	0.171875, 0.921875, 0.109375, 0.859375, 0.15625, 0.90625, 0.09375, 0.84375,
	0.671875, 0.421875, 0.609375, 0.359375, 0.65625, 0.40625, 0.59375, 0.34375);
#endif

#if defined(HUE_SHIFT) || defined(DECAL_HUE) || defined(MATCAP_HUE) || defined(THEME_HUE)
// `c` with its HSV hue turned by `shift` where `select` is 1, set to `shift` where 0.
vec3 hsv_shifted(vec3 c, float shift, float select) {
	vec4 K = vec4(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0);
	vec4 p = mix(vec4(c.bg, K.wz), vec4(c.gb, K.xy), step(c.b, c.g));
	vec4 q = mix(vec4(p.xyw, c.r), vec4(c.r, p.yzx), step(p.x, c.r));
	float d = q.x - min(q.w, q.y);
	vec3 hsv = vec3(abs(q.z + (q.w - q.y) / (6.0 * d + 1e-10)) * select + shift, d / (q.x + 1e-10), q.x);
	return hsv.z * mix(vec3(1.0), clamp(abs(fract(hsv.xxx + vec3(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, 0.0, 1.0), hsv.y);
}
#endif

#if defined(HUE_SHIFT) || defined(DECAL_HUE) || defined(MATCAP_HUE)
// Poiyomi's hueShift: `space` mixes OKLab (0) and HSV (1); `select` 1 turns the hue by `shift`, 0 sets it to `shift`.
vec3 hue_shifted(vec3 c, float shift, float space, float select) {
	vec3 lms = pow(max(mat3(vec3(0.4122214708, 0.2119034982, 0.0883024619), vec3(0.5363325363, 0.6806995451, 0.2817188376), vec3(0.0514459929, 0.1073969566, 0.6299787005)) * c, vec3(0.0)), vec3(1.0 / 3.0));
	vec3 lab = mat3(vec3(0.2104542553, 1.9779984951, 0.0259040371), vec3(0.7936177850, -2.4285922050, 0.7827717662), vec3(-0.0040720468, 0.4505937099, -0.8086757660)) * lms;
	if (select < 0.5) {
		lab.yz = vec2(length(lab.yz), 0.0);
	}
	float s = sin(shift * TAU);
	float co = cos(shift * TAU);
	lab.yz = vec2(co * lab.y - s * lab.z, s * lab.y + co * lab.z);
	lms = mat3(vec3(1.0), vec3(0.3963377774, -0.1055613458, -0.0894841775), vec3(0.2158037573, -0.0638541728, -1.2914855480)) * lab;
	vec3 from_oklab = mat3(vec3(4.0767416621, -1.2684380046, -0.0041960863), vec3(-3.3077115913, 2.6097574011, -0.7034186147), vec3(0.2309699292, -0.3413193965, 1.7076147010)) * (lms * lms * lms);
	return mix(from_oklab, hsv_shifted(c, shift, select), clamp(space, 0.0, 1.0));
}
#endif

// `c`, its hue turning `speed` times per twenty seconds.
vec3 themed(vec3 c, float speed, float time) {
#ifdef THEME_HUE
	return hsv_shifted(c, speed * time / 20.0, 1.0);
#else
	return c;
#endif
}

// A mask texture's `pick` channel, inverted where `invert` is set.
float channel(vec4 mask, vec4 pick, int invert) {
	float m = dot(mask, pick);
	return invert != 0 ? 1.0 - m : m;
}

#if defined(DECAL0) || defined(DECAL1) || defined(DECAL2) || defined(DECAL3) || defined(MATCAPS) || defined(CLEARCOAT) || defined(SURFACE) || defined(EMITS) || defined(CUBEMAP) || defined(GLITTER)
// Poiyomi's global mask `index` (from 1; 0 is none) at `uv`, one channel of four textures, white where none is bound.
float global_mask(int index, vec2 uv) {
	int i = clamp(index - 1, 0, 15);
	vec4 m = vec4(1.0);
	if (i < 4) {
		m = aw_sample(global_mask0, SAMPLING_global_mask0, unity_space(uv, global_mask_st[0]));
	} else if (i < 8) {
		m = aw_sample(global_mask1, SAMPLING_global_mask1, unity_space(uv, global_mask_st[1]));
	} else if (i < 12) {
		m = aw_sample(global_mask2, SAMPLING_global_mask2, unity_space(uv, global_mask_st[2]));
	} else {
		m = aw_sample(global_mask3, SAMPLING_global_mask3, unity_space(uv, global_mask_st[3]));
	}
	return m[i % 4];
}

// Poiyomi's maskBlend: 0 replace, 1 subtract, 2 multiply, 3 divide, 4 min, 5 max, 6 average, 7 add.
float mask_blend(float base, float blend, int mode) {
	float r = blend;
	switch (mode) {
		case 1: r = base - blend; break;
		case 2: r = base * blend; break;
		case 3: r = base / max(blend, 0.0001); break;
		case 4: r = min(base, blend); break;
		case 5: r = max(base, blend); break;
		case 6: r = (base + blend) * 0.5; break;
		case 7: r = base + blend; break;
	}
	return clamp(r, 0.0, 1.0);
}

float masked(float mask, int index, int mode, vec2 uv) {
	return index > 0 ? mask_blend(mask, global_mask(index, uv), mode) : mask;
}
#endif

#if defined(DECAL0) || defined(DECAL1) || defined(DECAL2) || defined(DECAL3)
// Poiyomi's customBlend of `blend` over `base`, a fractional mode weighing its two neighbours.
vec3 custom_blend(vec3 base, vec3 blend, float mode) {
	vec3 overlay = mix(2.0 * base * blend, 1.0 - 2.0 * (1.0 - base) * (1.0 - blend), step(0.5, base));
	return blend * clamp(1.0 - abs(mode), 0.0, 1.0)
		+ min(base, blend) * clamp(1.0 - abs(mode - 1.0), 0.0, 1.0)
		+ base * blend * clamp(1.0 - abs(mode - 2.0), 0.0, 1.0)
		+ max(base, blend) * clamp(1.0 - abs(mode - 5.0), 0.0, 1.0)
		+ (1.0 - (1.0 - base) * (1.0 - blend)) * clamp(1.0 - abs(mode - 6.0), 0.0, 1.0)
		+ max(base - blend, 0.0) * clamp(1.0 - abs(mode - 7.0), 0.0, 1.0)
		+ (base + blend) * clamp(1.0 - abs(mode - 8.0), 0.0, 1.0)
		+ overlay * clamp(1.0 - abs(mode - 9.0), 0.0, 1.0)
		+ (base + base * blend) * clamp(1.0 - abs(mode - 20.0), 0.0, 1.0);
}

// Decal `i`'s UVs, in Unity's texture space, from the mesh's `uv` in Unity's.
vec2 decal_space(int i, vec2 uv, float time) {
	vec4 side = decal_side[i] * vec4(-1.0, 1.0, -1.0, 1.0);
	vec2 position = decal_place[i].xy;
	vec2 scale = decal_place[i].zw;
	if (decal_symmetry[i] == 1) {
		uv.x = abs(uv.x - 0.5) + 0.5;
	} else if (decal_symmetry[i] == 2 && uv.x < 0.5) {
		uv.x += 0.5;
	}
	vec2 centre = position + vec2(side.x + side.y, side.z + side.w) * 0.5;
	// Unity's _Time.z is seconds times two.
	float theta = radians(decal_spin[i].x + time * 2.0 * decal_spin[i].y);
	vec2 d = uv - centre;
	uv = vec2(d.x * cos(theta) - d.y * sin(theta), d.x * sin(theta) + d.y * cos(theta)) + centre;
	vec2 low = position - scale * 0.5 + side.xz;
	vec2 high = position + scale * 0.5 + side.yw;
	return (uv - low) / (high - low);
}

// Mixes decal `i`, its texture sample `colour` at `uv`, into the base colour and emission by Poiyomi's Apply.
void decal(int i, vec4 colour, vec2 uv, vec4 masks, vec2 mesh_uv, bool front, float facing, float time, inout vec4 base, inout vec3 glow) {
	vec4 c = colour * decal_color[i];
#ifdef DECAL_HUE
	if (decal_hue_on[i] != 0) {
		c.rgb = hue_shifted(c.rgb, decal_hue[i].x + facing * decal_hue_angle[i] + time / 20.0 * decal_hue[i].y, decal_hue[i].z, decal_hue[i].w);
	}
#endif
	float m = dot(masks, decal_mask_channel[i]);
	bool outside = uv.x > 1.0 || uv.y > 1.0 || uv.x < 0.0 || uv.y < 0.0;
	c.a *= m * (decal_tiled[i] == 0 && outside ? 0.0 : 1.0);
	c.a = masked(c.a, decal_global[i], decal_global_blend[i], mesh_uv);
	bool hidden = decal_faces[i] == 1 && !front || decal_faces[i] == 2 && front;
	if (hidden) {
		c.a = 0.0;
	}
	float a = c.a * clamp(decal_alpha[i], 0.0, 1.0);
	if (decal_override[i] > 0 && !hidden) {
		int bounds = decal_override_bounds[i];
		float weight = bounds == 2 || bounds == 3 ? masked(m, decal_global[i], decal_global_blend[i], mesh_uv) : 1.0;
		bool inside = !((bounds == 1 || bounds == 3) && decal_tiled[i] == 0) || uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0;
		float over = base.a;
		switch (decal_override[i]) {
			case 1: over = a; break;
			case 2: over = clamp(base.a * a, 0.0, 1.0); break;
			case 3: over = clamp(base.a + a, 0.0, 1.0); break;
			case 4: over = clamp(base.a - a, 0.0, 1.0); break;
			case 5: over = min(base.a, a); break;
			case 6: over = max(base.a, a); break;
		}
		base.a = inside ? mix(base.a, over, weight) : base.a;
	}
	a = clamp(decal_intensity[i] * a, 0.0, 1.0);
	base.rgb = mix(base.rgb, custom_blend(base.rgb, c.rgb, decal_blend[i]), a);
	glow += c.rgb * c.a * max(decal_emission[i], 0.0);
}

// One decal slot, its texture sampled with its UVs' gradients, a tiny one across a UV seam, as Poiyomi's is.
#define DECAL(I, TEX, TEX_SAMPLING) { \
	vec2 duv = decal_space(I, decal_uvs[clamp(decal_uv[I], 0, 1)], CLOCK); \
	vec2 tuv = duv * decal_st[I].xy + decal_st[I].zw; \
	tuv.y = 1.0 - tuv.y; \
	bool seam = any(greaterThan(fwidth(duv), vec2(0.5))); \
	vec2 across = seam ? vec2(0.001) : dFdx(tuv); \
	vec2 down = seam ? vec2(0.001) : dFdy(tuv); \
	decal(I, aw_sample_grad(TEX, TEX_SAMPLING, tuv, across, down), duv, decal_masks, UV, FRONT_FACING, decal_facing, CLOCK, base, EMISSION); \
}
#endif

#ifdef AUDIO_LINK
// AudioLink's texture of what the host plays, 128 by 32 texels in AudioLink's layout; a smaller one is a world without
// AudioLink.
global uniform sampler2D audio_link;
uniform float audio_link_on = 0.0;
// The four bands a material reads in a world without AudioLink, where it overrides them.
uniform bool audio_link_overridden = false;
uniform vec4 audio_link_override = vec4(0.0);
// The texel, row * 128 + column, each band and the VU is read at through its smoothing.
uniform int audio_link_texel[5];
// Each term's band, -1 where it is absent, and its value at a silent and a full band: each emission's add,
// multiply and centre-out, then each matcap's intensity, emission and alpha adds.
uniform int audio_link_band[24];
uniform vec2 audio_link_range[24];
// Each emission's centre-out size and duration.
uniform vec2 audio_link_center_out[4];

bool audio_link_present() {
	return textureSize(audio_link, 0).x > 16;
}

float audio_link_at(int texel) {
	return audio_link_present() ? texelFetch(audio_link, ivec2(texel % 128, texel / 128), 0).r : 0.0;
}

// avatar_core's Term::value of term `k`, at silence while the anim toggle holds AudioLink off; its lerp spelled out
// since `mix` rounds otherwise.
float audio_link_term(int k) {
	vec2 r = audio_link_range[k];
	int band = audio_link_band[k];
	float level = 0.0;
	if (audio_link_on != 0.0) {
		level = audio_link_present() ? audio_link_at(audio_link_texel[band]) : audio_link_overridden && band < 4 ? audio_link_override[band] : 0.0;
	}
	return r.x + (r.y - r.x) * level;
}

// avatar_core's Terms::emission_strength of emission `i` over `strength` where the surface faces the view by `n_dot_v`.
float audio_link_strength(int i, float strength, float n_dot_v) {
	if (audio_link_on == 0.0 || !audio_link_present() && !audio_link_overridden) {
		return strength;
	}
	int k = i * 3;
	if (audio_link_band[k] >= 0) {
		strength += audio_link_term(k);
	}
	if (audio_link_band[k + 1] >= 0) {
		strength *= audio_link_term(k + 1);
	}
	if (audio_link_band[k + 2] >= 0) {
		float d = audio_link_center_out[i].y;
		float time = clamp(d >= 0.0 ? (1.0 - n_dot_v) * d : n_dot_v * n_dot_v * -d / (1.0 - d), 0.0, 1.0);
		float history = audio_link_at(audio_link_band[k + 2] * 128 + min(int(time * 128.0), 127));
		float threshold = min(audio_link_center_out[i].x, 0.9999);
		vec2 r = audio_link_range[k + 2];
		strength += r.x + (r.y - r.x) * clamp((history - threshold) / (1.0 - threshold), 0.0, 1.0);
	}
	return strength;
}
#endif

#ifdef MATCAPS
// Matcap `i`'s UVs in Unity's texture space, before its tiling and offset.
vec2 matcap_uv(int i, vec3 normal, vec3 view, vec3 world_normal, vec3 world_view, mat3 to_view) {
	vec2 st;
	if (matcap_uv_mode[i] == 1) {
		vec3 up = normalize(to_view * vec3(0.0, 1.0, 0.0));
		up = normalize(up - view * dot(view, up));
		st = vec2(dot(normalize(cross(up, view)), normal), dot(up, normal));
	} else if (matcap_uv_mode[i] == 2) {
		// Unity's world X is glTF's negated.
		vec3 r = reflect(-world_view, world_normal);
		st = vec2(-r.x, r.y);
	} else {
		// Poiyomi's view-space normal without the skew off-centre views give it.
		vec3 detail = normal * vec3(-1.0, -1.0, 1.0);
		vec3 across = view * vec3(-1.0, -1.0, 1.0) + vec3(0.0, 0.0, 1.0);
		st = (across * dot(across, detail) / across.z - detail).xy;
	}
	st = st * matcap_border[i] + 0.5;
	float turn = matcap_rotation[i] * PI;
	st = mat2(vec2(cos(turn), -sin(turn)), vec2(sin(turn), cos(turn))) * (st - 0.5) + 0.5;
	return st * matcap_st[i].xy + matcap_st[i].zw;
}

// Mixes matcap `i`'s colour into the base colour and emission by its share, by Poiyomi's blendMatcap.
void mix_matcap(int i, vec3 c, float share, float lit, float time, inout vec3 base, inout vec3 glow) {
	c = mix(c, c * base, matcap_base_mix[i]);
#ifdef MATCAP_LIT
	c *= mix(vec3(1.0), sun_light(), matcap_light_mix[i]);
#endif
#ifdef MATCAP_HUE
	// Unity's _Time.x is seconds over 20.
	if (matcap_hued[i] != 0) {
		c = hue_shifted(c, matcap_hue[i].x + time / 20.0 * matcap_hue[i].y, matcap_hue[i].z, matcap_hue[i].w);
	}
#endif
	base = mix(base, c, matcap_blend[i].x * share * 0.999999);
	base *= mix(vec3(1.0), c, matcap_blend[i].y * share);
	base += c * matcap_blend[i].z * share;
	base = mix(base, 1.0 - (1.0 - base) * (1.0 - c), matcap_screen[i] * share);
	base = mix(base, base + base * c, matcap_blend[i].w * share);
	glow += c * lit * share;
}

// Matcap `i`'s colour from its texture sample `colour` at `st`, with its share of the surface in alpha, and its
// emission `lit`; the base alpha takes its override.
vec4 matcap(int i, vec4 colour, vec4 masks, vec2 st, vec2 mesh_uv, float time, inout float alpha, out float lit) {
	vec4 c = colour * vec4(themed(matcap_color[i].rgb, matcap_hue_speed[i], time), matcap_color[i].a);
	float intensity = matcap_intensity[i];
	lit = matcap_emission[i];
#ifdef AUDIO_LINK
	int k = 12 + i * 3;
	if (audio_link_band[k] >= 0) {
		intensity = max(0.0, intensity + audio_link_term(k));
	}
	if (audio_link_band[k + 1] >= 0) {
		lit += audio_link_term(k + 1);
	}
	if (audio_link_band[k + 2] >= 0) {
		c.a = clamp(c.a + audio_link_term(k + 2), 0.0, 1.0);
	}
#endif
	c.rgb *= intensity;
	float m = channel(masks, matcap_mask_channel[i], matcap_mask_invert[i]);
	if (matcap_circle[i].x != 0.0) {
		float d = distance(vec2(0.5), st);
		float w = fwidth(d);
		m *= 1.0 - clamp(smoothstep(clamp(matcap_circle[i].y - matcap_circle[i].z * 0.5, 0.0, 1.0) - w, clamp(matcap_circle[i].y + matcap_circle[i].z * 0.5, 0.0, 1.0) + w, d), 0.0, 1.0);
	}
	alpha *= mix(1.0, c.a, m * matcap_alpha_override[i]);
	m = masked(m, matcap_global[i], matcap_global_blend[i], mesh_uv);
	return vec4(c.rgb, m * c.a);
}

#ifdef LIGHT_MASKED
#define MIX_MATCAP(I, C, LIT) mix_matcap(I, C.rgb, C.a, LIT, CLOCK, base.rgb, EMISSION); mix_matcap(I, C.rgb, C.a * (1.0 - matcap_light_mask[I]), LIT, CLOCK, dark, dark_glow);
#else
#define MIX_MATCAP(I, C, LIT) mix_matcap(I, C.rgb, C.a, LIT, CLOCK, base.rgb, EMISSION);
#endif
// One matcap slot, its texture sampled at the mip level its smoothness picks among the texture's.
#define MATCAP(I, TEX, TEX_SAMPLING, MASK, MASK_SAMPLING) { \
	vec3 n = normalize(mix(NORMAL, mapped, matcap_normal[I])); \
	vec2 st = matcap_uv(I, n, VIEW, normalize((INV_VIEW_MATRIX * vec4(n, 0.0)).xyz), world_view, mat3(VIEW_MATRIX)); \
	ivec2 size = textureSize(TEX, 0); \
	float lod = (1.0 - matcap_smoothness[I]) * floor(log2(float(max(size.x, size.y)))); \
	lod = (TEX_SAMPLING).x > 0.0 ? floor(lod + 0.5) : lod; \
	float lit; \
	vec4 c = matcap(I, textureLod(TEX, vec2(st.x, 1.0 - st.y), lod), aw_sample(MASK, MASK_SAMPLING, unity_space(UV, matcap_mask_st[I])), st, UV, CLOCK, base.a, lit); \
	MIX_MATCAP(I, c, lit) \
}
#endif

#ifdef GLITTER
#ifdef POIYOMI_9_3
// How each version makes two seeds of one number.
#define GLITTER_SPREAD vec2(1.0, 1.3)
vec3 glitter_mixed(vec2 seed) {
	vec3 p = fract(seed.xyx * 0.1031);
	return p + dot(p, p.yzx + 33.33);
}

vec2 glitter_grain(vec2 seed) {
	vec3 p = glitter_mixed(seed);
	return fract((p.xx + p.yz) * p.zy);
}

float glitter_random(vec2 seed) {
	vec3 p = glitter_mixed(seed);
	return fract((p.x + p.y) * p.z);
}

vec3 glitter_lean(vec2 seed) {
	vec3 p = glitter_mixed(seed);
	return fract((p.xxy + p.yzz) * p.zyx) * 2.0 - 1.0;
}
#else
#define GLITTER_SPREAD vec2(1.0)
vec2 glitter_grain(vec2 seed) {
	return fract(sin(vec2(dot(seed, vec2(127.1, 311.7)), dot(seed, vec2(269.5, 183.3)))) * 43758.5453);
}

float glitter_random(vec2 seed) {
	return fract(sin(dot(seed, vec2(12.9898, 78.2383))) * 43758.5453123);
}
#endif

vec3 glitter_wobble(vec2 seed) {
	return fract(sin(vec3(dot(seed, vec2(12.9898, 78.233)), dot(seed.yx, vec2(12.9898, 78.233)), dot(vec2(seed.x * seed.y, seed.y + seed.x), vec2(12.9898, 78.233)))) * 43758.5453) * 2.0 - 1.0;
}

// What Poiyomi's glitter emits at Unity's `uv`, whose derivatives are `dx` and `dy`, under Unity's world `normal` and `view`.
vec3 glitter(vec2 uv, vec2 dx, vec2 dy, vec3 normal, vec3 view, vec3 base, vec3 tint, float time) {
	vec3 sum = vec3(0.0);
	vec2 at = (uv + glitter_cells.zw * time / 20.0) * glitter_cells.x;
	for (int layer = 0; layer < glitter_layers; layer++) {
		float d = 10.0;
		vec2 off = vec2(0.0);
		vec2 seed = vec2(0.0);
		for (int j = -1; j <= 1; j++) {
			for (int i = -1; i <= 1; i++) {
				vec2 cell = vec2(float(i), float(j));
				vec2 grain = glitter_grain(floor(at) + cell + float(layer) * 0.5141);
				vec2 to = cell + grain * glitter_cells.y - fract(at);
				if (length(to) < d) {
					off = to;
					d = length(to);
					seed = grain;
				}
			}
		}
		float size = glitter_size.x < 0.0 ? mix(glitter_size.y, glitter_size.z, glitter_random(seed)) : glitter_size.x;
		float cover = clamp((size - d) / clamp(fwidth(d), 0.0001, 1.0), 0.0, 1.0);
		vec3 lean = glitter_shine.z > 0.0 ? sin((time / 20.0 + glitter_wobble(seed) * PI) * (1.0 + glitter_shine.z))
#ifdef POIYOMI_9_3
			: glitter_lean(seed);
#else
			: glitter_wobble(seed);
#endif
		lean = radians(lean * glitter_shine.w);
		vec3 c = cos(lean);
		vec3 s = sin(lean);
		vec3 facing = vec3(c.z * normal.x - s.z * normal.y, s.z * normal.x + c.z * normal.y, normal.z);
		facing = vec3(c.y * facing.x + s.y * facing.z, facing.y, c.y * facing.z - s.y * facing.x);
		facing = vec3(facing.x, c.x * facing.y - s.x * facing.z, s.x * facing.y + c.x * facing.z);
		float glint = pow(clamp(dot(mix(normalize(facing), view, glitter_glint.x), view), 0.0, 1.0), glitter_glint.y);
		glint = (mix(0.0, glitter_shine.x * cover, cover) + glint) * cover;
		vec2 on = clamp((off + size) / (2.0 * size), 0.0, 1.0) * glitter_texture_st.xy + glitter_texture_st.zw;
		vec4 grain = textureGrad(glitter_texture, vec2(on.x, 1.0 - on.y), dx, dy);
		vec3 color = tint * grain.rgb * grain.a;
		if (glitter_hues.x >= 0.0) {
			vec2 own = glitter_grain((seed.x + seed.y) * GLITTER_SPREAD);
			float hue = glitter_grain((own.x + own.y) * GLITTER_SPREAD).x;
			color *= mix(glitter_hues.z, glitter_hues.w, own.y) * mix(vec3(1.0), clamp(abs(fract(vec3(hue) + vec3(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, 0.0, 1.0), mix(glitter_hues.x, glitter_hues.y, own.x));
		}
		sum += glint * color;
	}
	return sum * mix(vec3(1.0), base, glitter_shares.y) * glitter_shine.y;
}
#endif

#if defined(CLEARCOAT) || defined(SURFACE)
// Geometric specular anti-aliasing of the perceptual roughness `rough` by how `normal` bends across the pixel; `gsaa`
// holds its variance, negative when it is off, and its threshold.
float gsaa_rough(vec3 du, vec3 dv, float rough, vec2 gsaa) {
	if (gsaa.x < 0.0) {
		return rough;
	}
	float kernel = min(2.0 * gsaa.x * (dot(du, du) + dot(dv, dv)), gsaa.y);
	return sqrt(sqrt(clamp(rough * rough * rough * rough + kernel, 0.0, 1.0)));
}
#endif

#ifdef CLEARCOAT
// Unity's dielectric reflectance at normal incidence as Poiyomi's clear coat folds it.
const float CLEARCOAT_F0 = 0.220916301;

// Poiyomi's SFVisibility: how much a surface lit by `light` lets its reflection through, 1 without exposure occlusion.
float coat_visibility(float brdf, vec3 light, float facing) {
	if (clearcoat_exposure_occlusion <= 0.0) {
		return 1.0;
	}
	float v = clamp(length(light + 1e-5) / clearcoat_exposure_occlusion, 0.0, 1.0);
	return clamp(pow(facing + v, exp2(-16.0 * brdf - 1.0)) - 1.0 + v, 0.0, 1.0);
}
#endif

#ifdef EMITS
// Emission `i` by Poiyomi's applyEmission: its map sample `map` and mask `m` over the base colour `base`, the share
// that replaces the lit colour added to `replaced` and the whole to `glow`.
void emit(int i, vec4 map, float m, vec3 base, vec3 at, float time, float facing, inout vec3 replaced, inout vec3 glow) {
	vec3 c = map.rgb * mix(vec3(1.0), base, emission_base_mix[i]) * themed(emission_color[i], emission_hue_speed[i], time);
#ifdef EMISSION_FLUORESCENT
	vec3 sun = sun_light();
	c *= mix(vec3(1.0), clamp((1.0 - sun) * sqrt(sun), 0.0, 1.0), emission_fluorescence[i]);
#endif
	float strength = emission_strength[i];
#ifdef AUDIO_LINK
	strength = audio_link_strength(i, strength, facing);
#endif
	strength *= map.a;
#ifdef EMISSION_SCROLL
	if (emission_scroll[i] != 0) {
		float phase = dot(at, emission_scroll_direction[i]) - (time + emission_scroll_offset[i]) * emission_scroll_velocity[i];
		phase = clamp(fract(phase / emission_scroll_interval[i]), 0.0, 1.0);
		float width = max(emission_scroll_width[i], 0.0);
		strength *= (pow(phase, width) + pow(1.0 - phase, width * 4.0)) * 0.5;
	}
#endif
	vec4 b = emission_blink[i];
	strength *= sin((time + b.w) * b.z) * (b.y - b.x) * 0.5 + (b.x + b.y) * 0.5;
	vec3 e = max(strength * m * c, vec3(0.0));
	replaced += e * emission_replace[i];
	glow += e;
}

// Emission slot `i`'s map in Unity's texture space: at the mesh's `uv`, panned, or in centre-out mode by how far the
// surface `facing` faces the view.
vec2 emission_map_space(int i, vec2 uv, float facing, float time) {
	vec4 st = emission_map_st[i];
	if (emission_center_out[i] != 0) {
		vec2 s = (0.5 + facing * 0.5) * st.xy + time / 20.0 * emission_center_out_speed[i];
		return vec2(s.x, 1.0 - s.y);
	}
	return unity_space(uv, vec4(st.xy, st.zw + time / 20.0 * emission_pan[i].xy));
}

#define EMISSION_MAP(I, TEX, TEX_SAMPLING) aw_sample(TEX, TEX_SAMPLING, emission_map_space(I, emission_map_uv[I] == 1 ? UV2 : UV, abs(dot(NORMAL, VIEW)), CLOCK))
#define EMISSION_MASK(I, TEX, TEX_SAMPLING) masked(channel(aw_sample(TEX, TEX_SAMPLING, unity_space(emission_mask_uv[I] == 1 ? UV2 : UV, vec4(emission_mask_st[I].xy, emission_mask_st[I].zw + CLOCK / 20.0 * emission_pan[I].zw))), emission_mask_channel[I], emission_mask_invert[I]), emission_global[I], emission_global_blend[I], UV)
#ifdef EMISSION_SCROLL
#define EMISSION_AT(I) (emission_scroll_vertex_color[I] != 0 ? COLOR.rgb : emission_local)
#else
#define EMISSION_AT(I) vec3(0.0)
#endif
#define EMISSION_UNMASKED(I) masked(emission_mask_invert[I] != 0 ? 0.0 : 1.0, emission_global[I], emission_global_blend[I], UV)
#endif

#if defined(RIM0) || defined(RIM1)
// Rim light `i` over the surface: `tex` is its colour under its mask, and `reads` holds its bias and how far the surface
// faces the view. The light map reads `light_map` there, and the normal and the light give the half lambert `lambert`.
void rim(int i, vec4 tex, vec2 reads, float light_map, float lambert, inout vec3 base, inout vec3 glow) {
	float v = pow(rim_invert[i] != 0 ? max(1.0 - reads.y, 0.0) : reads.y, rim_power[i]);
#ifdef RIM_SHADOWED
	v += (1.0 - lambert) * 3.0 * rim_shadow[i].z;
#endif
	v *= mix(1.0, reads.x, rim_bias[i]);
#ifdef RIM_LEGACY
	// Poiyomi 6 and 7 take the width as the edge itself, where later Poiyomi maps a slider onto it.
	float width = rim_width[i];
#else
	float width = mix(-0.05, 1.0, rim_width[i]);
#endif
	vec4 color = tex * rim_color[i];
	// Poiyomi weighs the rim by its colour's alpha twice, once through the tinted texture.
	float r = (1.0 - smoothstep(min(rim_sharpness[i], width), width, v)) * rim_color[i].a * color.a;
#ifdef RIM_SHADOWED
	vec2 edges = rim_shadow_edges[i];
	float reached = rim_shadow[i].w != 0.0 ? lambert : light_map;
	reached = rim_shadow[i].y != 0.0 ? 1.0 - reached : reached;
	reached = rim_shadow[i].w != 0.0 ? smoothstep(edges.x, max(edges.y, edges.x + 1e-5), reached) : reached;
	r *= mix(1.0, reached, rim_shadow[i].x);
#endif
#ifdef RIM_LEGACY
	// They lean the colour toward the rim's by its bias and brighten it, then emit the result leaned again.
	base = mix(base, mix(base, color.rgb, rim_blend[i]) * (1.0 + rim_brightness[i]), r);
	glow += mix(base, color.rgb, rim_blend[i]) * r * rim_emission[i];
#else
	vec3 c = color.rgb * mix(vec3(1.0), base, rim_base_mix[i]) * rim_brightness[i];
	float a = r * rim_blend[i];
	switch (rim_mode[i]) {
		case 0:
			base += c * a;
			break;
		case 1:
			base = mix(base, c, a);
			break;
		case 2:
			base = mix(base, base * c, a);
			break;
		case 3:
			base = mix(base, base + base * c, a);
			break;
		case 4:
			base = mix(base, 1.0 - (1.0 - base) * (1.0 - c), a);
			break;
	}
	glow += c * r * rim_emission[i];
#endif
}
#define RIM_READS(I, TEX, MASK, FACING) vec4 tint = TEX; vec4 mask = MASK; tint.a *= channel(mask, rim_mask_channel[I], rim_mask_invert[I]); vec2 reads = vec2(mask.a, FACING)
#if defined(RIM_SHADOWED)
#define RIM(I, TEX, MASK, FACING) { RIM_READS(I, TEX, MASK, FACING); rim(I, tint, reads, 1.0, 1.0, base.rgb, EMISSION); rim_tints[I] = tint; rim_biases[I] = reads.x; }
#define LIT_RIM(I, TINT, BIAS) { vec4 tint = TINT; vec2 reads = vec2(BIAS, abs(dot(VIEW, mix(NORMAL, mapped_normal, rim_normal[I])))); rim(I, tint, reads, light_map, lambert, layered, glow); }
#elif defined(LIGHT_MASKED)
#define RIM(I, TEX, MASK, FACING) { RIM_READS(I, TEX, MASK, FACING); rim(I, tint, reads, 1.0, 1.0, base.rgb, EMISSION); rim(I, tint, reads, 0.0, 0.0, dark, dark_glow); }
#else
#define RIM(I, TEX, MASK, FACING) { RIM_READS(I, TEX, MASK, FACING); rim(I, tint, reads, 1.0, 1.0, base.rgb, EMISSION); }
#endif
#endif

#if defined(ALPHA_MASK) || defined(LIL_LAYER)
// `alpha` with `by` replacing it (1), multiplied into it (2), added (3) or subtracted (4).
float alpha_combined(float alpha, float by, int mode) {
	return mode == 1 ? by : mode == 2 ? alpha * by : clamp(mode == 3 ? alpha + by : alpha - by, 0.0, 1.0);
}
#endif

#ifdef ALPHA_MASK
uniform sampler2D alpha_mask : SRGB_alpha_mask hint_default_white, FILTER_alpha_mask, repeat_enable;
uniform vec4 alpha_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
// As `alpha_combined` takes it.
uniform int alpha_mask_mode = 0;
// Scale and offset.
uniform vec2 alpha_mask_range = vec2(1.0, 0.0);
uniform bool alpha_mask_invert = false;

float alpha_masked(float alpha, float mask) {
	mask = clamp(mask * alpha_mask_range.x + alpha_mask_range.y, 0.0, 1.0);
	mask = alpha_mask_invert ? 1.0 - mask : mask;
	return alpha_combined(alpha, mask, alpha_mask_mode);
}
#endif

// Scales the lit colour, and with it what the light leaves of the layers that hide in shadow.
#if defined(LAYER_OVER)
#define DIM(BY) { base.rgb *= BY; layer_share *= BY; layer_over *= BY; }
#elif defined(LIGHT_MASKED)
#define DIM(BY) { base.rgb *= BY; layer_share *= BY; }
#else
#define DIM(BY) { base.rgb *= BY; }
#endif

void fragment() {
#ifdef TILE_DISCARD_PIXEL
	if (tile_discarded(TILE_DISCARD_PIXEL)) {
		discard;
	}
#endif
	// Godot interpolates a mesh's normals and leaves their length; Poiyomi and lilToon restore it.
	NORMAL = normalize(NORMAL);
#ifdef POST
	// The base pass's ambient light, scaled as its directional light is; a Realistic record's takes the light's own terms.
#ifdef LAMBERT
	vec3 ambient_light = posted_light(avatar_ambient) * post_scale;
#else
	vec3 ambient_light = avatar_ambient * post_scale;
#endif
	IRRADIANCE = vec4(ambient_light, avatar_ambient == vec3(0.0) && ambient_light == vec3(0.0) ? 0.0 : 1.0);
#elif defined(AMBIENT_UNDER_CAP) || defined(RAMP) || defined(LILTOON)
	// Godot's ambient light, which may turn with the normal, gives way to the flat one the light below takes off again.
	IRRADIANCE = vec4(avatar_ambient, avatar_ambient == vec3(0.0) ? 0.0 : 1.0);
#endif
#ifdef SKIN
	float thickness = aw_sample(skin_thickness, SAMPLING_skin_thickness, unity_space(UV, skin_thickness_st)).r;
	skin_depth = clamp(pow(skin_thickness_shape.x != 0.0 ? thickness : 1.0 - thickness, skin_thickness_shape.y) * skin_scatter * 2.0, 0.0, 1.0);
#endif
	vec4 base = base_color * aw_sample(base_texture, SAMPLING_base_texture, unity_space(UV, uv_transform));
#ifdef COLOR_ADJUST
	vec4 adjust = aw_sample(adjust_mask, SAMPLING_adjust_mask, unity_space(UV, adjust_mask_st));
#ifdef HUE_SHIFT
	// Unity's _Time.x is seconds over 20.
	float turn = hue_shift + hue_shift_speed * CLOCK / 20.0;
#ifdef HUE_OFFSET
	base.rgb = hue_shifted(base.rgb, fract(turn - (1.0 - adjust.r)), hue_space, hue_select_or_shift);
#else
	base.rgb = mix(base.rgb, hue_shifted(base.rgb, turn, hue_space, hue_select_or_shift), adjust.r);
#endif
#endif
	base.rgb = mix(base.rgb, pow(abs(base.rgb), vec3(gamma)), adjust.a);
	base.rgb = mix(base.rgb, vec3(dot(base.rgb, vec3(0.3, 0.59, 0.11))), -saturation * adjust.b);
	base.rgb = clamp(mix(base.rgb, base.rgb * (brightness + 1.0), adjust.g), 0.0, 1.0);
#endif
#if defined(ALPHA_MASK) && !defined(LILTOON)
	base.a = alpha_masked(base.a, aw_sample(alpha_mask, SAMPLING_alpha_mask, unity_space(UV, alpha_mask_st)).r);
#endif
	base.a = clamp(base.a + alpha_offset, 0.0, 1.0);
#ifdef OUTLINE
	base.rgb = mix(vec3(1.0), base.rgb, outline_tint_mix) * outline_color;
	// Godot turns a back face's normal toward the view; Unity lights the outline's back faces by their own normals.
	NORMAL = FRONT_FACING ? NORMAL : -NORMAL;
#endif
#if defined(SHADOW) && !defined(LILTOON)
	// Poiyomi shades before its layers go on.
	vec3 shaded = base.rgb;
#endif
#ifdef DITHER
	// Unity counts screen pixels up from the bottom. Godot's projection turns its rows upside down when they run down
	// from the top, as Unity's _ProjectionParams.x says.
	float up = PROJECTION_MATRIX[1][1] < 0.0 ? VIEWPORT_SIZE.y - FRAGCOORD.y : FRAGCOORD.y;
	ivec2 cell = ivec2(int(FRAGCOORD.x), int(up)) % 8;
	base.a = clamp(base.a - (BAYER[cell.y * 8 + cell.x] - dither_bias) * (1.0 - base.a) * dither_gradient, 0.0, 1.0);
#endif
#ifdef LIL_EMISSION
	vec4 emitted = aw_sample(emission_texture, SAMPLING_emission_texture, unity_space(UV, emission_uv));
	EMISSION = emission * emitted.rgb * emitted.a;
#elif defined(FALLBACK_EMISSION)
	EMISSION = emission * aw_sample(emission_texture, SAMPLING_emission_texture, UV * emission_uv.xy + emission_uv.zw).rgb;
#endif
#if defined(LILTOON) && !defined(OUTLINE)
	// Godot turns a back face's normal toward the view; lilToon does so only where the record asks.
	NORMAL = FRONT_FACING || lil_flip_normal ? NORMAL : -NORMAL;
#endif
#if defined(MATCAPS) || defined(SURFACE) || defined(RIM0) || defined(RIM1) || defined(DECAL_HUE) || defined(CUBEMAP) || defined(GLITTER) || defined(LILTOON)
	vec3 mapped = NORMAL;
#ifdef NORMAL_MAPPED
	// Unity's UnpackScaleNormal: x and y scaled, z rebuilt.
	vec2 bump = (aw_sample(normal_map, SAMPLING_normal_map, unity_space(UV, normal_map_st)).xy * 2.0 - 1.0) * normal_scale;
	// A back face turned over turns its tangents too, which Godot leaves. Godot takes a mirrored mesh's front faces for
	// back ones.
	bool back = FRONT_FACING == (determinant(mat3(MODEL_MATRIX)) < 0.0);
#ifdef LILTOON
	bump = back && lil_flip_normal ? -bump : bump;
#else
	bump = back ? -bump : bump;
#endif
	// Unity's bitangent, shorter than one where the tangent leans on the normal; Godot's gives its side.
	vec3 bitangent = cross(NORMAL, TANGENT);
	bitangent = dot(bitangent, BINORMAL) < 0.0 ? -bitangent : bitangent;
	vec3 bent = TANGENT * bump.x + bitangent * bump.y + NORMAL * sqrt(clamp(1.0 - dot(bump, bump), 0.0, 1.0));
	mapped = dot(TANGENT, TANGENT) > 0.0 ? normalize(bent) : NORMAL;
#endif
#endif
#ifdef LILTOON
	lil_mesh_normal = NORMAL;
	lil_normal = mapped;
	lil_front = FRONT_FACING ? 1.0 : 0.0;
#ifdef LIL_LAYER
	vec2 layer_mesh_uv = lil_layer_modes.x == 1 ? UV2 : UV;
	vec2 layer_uv = lil_layer_space(vec2(layer_mesh_uv.x, 1.0 - layer_mesh_uv.y), CLOCK);
	lil_layer = lil_layer_color * aw_sample(lil_layer_texture, SAMPLING_lil_layer_texture, vec2(layer_uv.x, 1.0 - layer_uv.y));
	lil_layer.a *= aw_sample(lil_layer_mask, SAMPLING_lil_layer_mask, unity_space(UV, uv_transform)).r;
	if (lil_layer_decal) {
		vec2 within = 0.5 - abs(layer_uv - 0.5);
		vec2 inside = clamp(within / clamp(fwidth(within), vec2(0.0001), vec2(max(clamp(dot(mapped, VIEW), 0.0, 1.0) - 0.05, 0.0001))), 0.0, 1.0);
		lil_layer.a *= inside.x * inside.y;
	}
	lil_layer.a *= lil_layer_modes.w == 1 && FRONT_FACING || lil_layer_modes.w == 2 && !FRONT_FACING ? 0.0 : 1.0;
#if defined(BLEND) || defined(CUTOUT)
	if (lil_layer_modes.z != 0) {
		base.a = alpha_combined(base.a, lil_layer.a, lil_layer_modes.z);
		lil_layer.a = 1.0;
	}
#endif
	base.rgb = lil_blend(base.rgb, lil_layer.rgb, vec3(lil_layer.a * lil_layer_lighting), lil_layer_modes.y);
#endif
#if defined(ALPHA_MASK) && defined(LILTOON)
	base.a = alpha_masked(base.a, aw_sample(alpha_mask, SAMPLING_alpha_mask, unity_space(UV, alpha_mask_st)).r);
#endif
#ifdef LIL_RIM_SHADE
	lil_rim_shaded = pow(clamp(1.0 - abs(dot(mix(NORMAL, mapped, lil_rim_shade_edge.x), VIEW)), 0.0, 1.0), lil_rim_shade_edge.w);
	lil_rim_shaded = lil_edge(lil_rim_shaded, lil_rim_shade_edge.y, lil_rim_shade_edge.z, 0.0) * lil_rim_shade_color.a * aw_sample(lil_rim_shade_mask, SAMPLING_lil_rim_shade_mask, unity_space(UV, uv_transform)).r;
#endif
#ifdef LIL_REFLECTION
	lil_reflected = lil_reflection_color * aw_sample(lil_reflection_texture, SAMPLING_lil_reflection_texture, unity_space(UV, lil_reflection_texture_st));
	lil_polish.x = lil_surface.x * aw_sample(lil_smoothness_texture, SAMPLING_lil_smoothness_texture, unity_space(UV, lil_smoothness_texture_st)).r;
	vec3 dn_x = dFdx(mapped);
	vec3 dn_y = dFdy(mapped);
	float bend = max(dot(dn_x, dn_x), dot(dn_y, dn_y));
	lil_polish.x = min(lil_polish.x, clamp(1.0 - bend / (bend * 5.0 + 0.002) * lil_surface.w, 0.0, 1.0));
	lil_polish.y = lil_surface.y * aw_sample(lil_metallic_texture, SAMPLING_lil_metallic_texture, unity_space(UV, lil_metallic_texture_st)).r;
#endif
#if defined(LIL_MATCAP0) || defined(LIL_MATCAP1)
	vec3 world_up = mat3(VIEW_MATRIX) * vec3(0.0, 1.0, 0.0);
	vec2 ball;
#endif
#ifdef LIL_MATCAP0
	ball = lil_matcap_uv(0, VIEW, world_up);
	lil_matcap0 = lil_matcap_color[0] * textureLod(lil_matcap0_texture, vec2(ball.x, 1.0 - ball.y), lil_matcap_lod[0]);
	lil_matcap0_share = aw_sample(lil_matcap0_mask, SAMPLING_lil_matcap0_mask, unity_space(UV, lil_matcap_mask_st[0])).rgb;
#endif
#ifdef LIL_MATCAP1
	ball = lil_matcap_uv(1, VIEW, world_up);
	lil_matcap1 = lil_matcap_color[1] * textureLod(lil_matcap1_texture, vec2(ball.x, 1.0 - ball.y), lil_matcap_lod[1]);
	lil_matcap1_share = aw_sample(lil_matcap1_mask, SAMPLING_lil_matcap1_mask, unity_space(UV, lil_matcap_mask_st[1])).rgb;
#endif
#ifdef LIL_RIM
	lil_rim_tint = aw_sample(lil_rim_texture, SAMPLING_lil_rim_texture, unity_space(UV, lil_rim_texture_st));
#endif
#ifdef BLEND
	if (base.a < alpha_cutoff) {
		discard;
	}
	lil_alpha = base.a;
#else
	lil_alpha = 1.0;
#endif
#endif
#if defined(DECAL0) || defined(DECAL1) || defined(DECAL2) || defined(DECAL3)
	vec4 decal_masks = aw_sample(decal_mask, SAMPLING_decal_mask, unity_space(UV, decal_mask_st));
	vec2 decal_uvs[2] = vec2[](vec2(UV.x, 1.0 - UV.y), vec2(UV2.x, 1.0 - UV2.y));
#ifdef DECAL_HUE
	float decal_facing = abs(dot(mapped, VIEW));
#else
	float decal_facing = 0.0;
#endif
#endif
#ifdef DECAL0
	DECAL(0, decal0_texture, SAMPLING_decal0_texture)
#endif
#ifdef DECAL1
	DECAL(1, decal1_texture, SAMPLING_decal1_texture)
#endif
#ifdef DECAL2
	DECAL(2, decal2_texture, SAMPLING_decal2_texture)
#endif
#ifdef DECAL3
	DECAL(3, decal3_texture, SAMPLING_decal3_texture)
#endif
#ifdef CUBEMAP
	{
		// Unity's world X is glTF's negated.
		vec3 view_world = (INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz;
		vec3 along = reflect(-view_world, (INV_VIEW_MATRIX * vec4(mapped, 0.0)).xyz);
		if (cubemap_modes.x == 0) {
			along = -view_world;
		} else if (cubemap_modes.x == 2) {
			along = (INV_VIEW_MATRIX * vec4(mix(NORMAL, mapped, cubemap_strengths.w), 0.0)).xyz;
		} else if (cubemap_modes.x == 3) {
			along = inverse(mat3(MODEL_MATRIX)) * (INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz;
		}
#ifdef CUBEMAP_TEXTURE
		vec4 cube = textureLod(cubemap_texture, vec3(-along.x, along.yz), cubemap_strengths.z);
#else
		vec4 cube = vec4(UNASSIGNED_CUBE, 0.5);
#endif
		cube.rgb *= themed(cubemap_color, cubemap_hue_speed, CLOCK);
		float cube_mask = masked(channel(aw_sample(cubemap_mask, SAMPLING_cubemap_mask, unity_space(cubemap_modes.z == 1 ? UV2 : UV, cubemap_mask_st)), cubemap_mask_channel, 0), cubemap_global.x, cubemap_global.y, UV);
		cube_mask = cubemap_modes.w != 0 ? 1.0 - cube_mask : cube_mask;
		float cube_alpha = cube_mask * cube.a * cubemap_strengths.x;
		if (cubemap_modes.y == 0) {
			base.rgb = mix(base.rgb, cube.rgb, cube_alpha);
		} else if (cubemap_modes.y == 1) {
			base.rgb *= mix(vec3(1.0), cube.rgb, cube_alpha);
		} else if (cubemap_modes.y == 2) {
			base.rgb += cube.rgb * cube_alpha;
		}
		EMISSION += cube.rgb * cubemap_strengths.y * cube_mask * cube.a;
	}
#endif
#ifdef LIGHT_MASKED
	mapped_normal = mapped;
	vec3 dark = base.rgb;
	vec3 dark_glow = EMISSION;
#endif
#ifdef MATCAPS
	vec3 world_view = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
#endif
#ifdef MATCAP0
	MATCAP(0, matcap0_texture, SAMPLING_matcap0_texture, matcap0_mask, SAMPLING_matcap0_mask)
#endif
#ifdef MATCAP1
	MATCAP(1, matcap1_texture, SAMPLING_matcap1_texture, matcap1_mask, SAMPLING_matcap1_mask)
#endif
#ifdef MATCAP2
	MATCAP(2, matcap2_texture, SAMPLING_matcap2_texture, matcap2_mask, SAMPLING_matcap2_mask)
#endif
#ifdef MATCAP3
	MATCAP(3, matcap3_texture, SAMPLING_matcap3_texture, matcap3_mask, SAMPLING_matcap3_mask)
#endif
#ifdef RIM_SHADOWED
	layer_dark = dark;
	layer_glow = dark_glow - EMISSION;
	vec3 under_rims = base.rgb;
	vec3 rim_glow = EMISSION;
	vec4 rim_tints[2] = {vec4(0.0), vec4(0.0)};
	vec2 rim_biases = vec2(0.0);
#endif
#ifdef RIM0
	RIM(0, aw_sample(rim0_texture, SAMPLING_rim0_texture, unity_space(UV, rim_texture_st[0])), aw_sample(rim0_mask, SAMPLING_rim0_mask, unity_space(UV, rim_mask_st[0])), abs(dot(VIEW, mix(NORMAL, mapped, rim_normal[0]))))
#endif
#ifdef RIM1
	RIM(1, aw_sample(rim1_texture, SAMPLING_rim1_texture, unity_space(UV, rim_texture_st[1])), aw_sample(rim1_mask, SAMPLING_rim1_mask, unity_space(UV, rim_mask_st[1])), abs(dot(VIEW, mix(NORMAL, mapped, rim_normal[1]))))
#endif
#ifdef LIGHT_MASKED
#ifdef RIM_SHADOWED
	layer_rim_tints = halves(rim_tints[0], rim_tints[1]);
	layer_rims = halves(vec4(under_rims, rim_biases.x), vec4(EMISSION - rim_glow, rim_biases.y));
	// The glow as `light` takes it off again, so none is left in shadow.
	EMISSION = rim_glow + last_four(layer_rims).rgb;
#else
	layer_dark = dark;
	layer_glow = dark_glow - EMISSION;
#endif
	layer_share = vec3(1.0);
#endif
#ifdef GLITTER
	{
		vec3 facing = normalize((INV_VIEW_MATRIX * vec4(mix(NORMAL, mapped, glitter_shares.x), 0.0)).xyz) * vec3(-1.0, 1.0, 1.0);
		vec3 viewed = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz) * vec3(-1.0, 1.0, 1.0);
		vec3 tint = themed(glitter_color.rgb, glitter_hue_speed, CLOCK) * aw_sample(glitter_colors, SAMPLING_glitter_colors, unity_space(UV, glitter_colors_st)).rgb;
		float mask = channel(aw_sample(glitter_mask, SAMPLING_glitter_mask, unity_space(UV, glitter_mask_st)), glitter_mask_channel, glitter_masking.x);
		vec3 glints = glitter(vec2(UV.x, 1.0 - UV.y), dFdx(UV), dFdy(UV), facing, viewed, base.rgb, tint, CLOCK) * masked(mask * glitter_color.a, glitter_masking.y, glitter_masking.z, UV);
		EMISSION += glints;
#ifdef LIGHT_MASKED
		layer_glow -= glints * glitter_shares.z;
#endif
	}
#endif
#ifdef LAYER_OVER
	layer_over = vec3(0.0);
#endif
#if defined(PREMULTIPLIED) && !defined(POIYOMI_9_3)
	DIM(base.a)
#endif
#ifdef EMITS
	vec3 replaced = vec3(0.0);
	vec3 glow = vec3(0.0);
#ifdef EMISSION0
#ifdef EMISSION0_MAP
	vec4 map0 = EMISSION_MAP(0, emission0_map, SAMPLING_emission0_map);
#else
	vec4 map0 = vec4(1.0);
#endif
#ifdef EMISSION0_MASK
	float mask0 = EMISSION_MASK(0, emission0_mask, SAMPLING_emission0_mask);
#else
	float mask0 = EMISSION_UNMASKED(0);
#endif
	emit(0, map0, mask0, base.rgb, EMISSION_AT(0), CLOCK, abs(dot(NORMAL, VIEW)), replaced, glow);
#endif
#ifdef EMISSION1
#ifdef EMISSION1_MAP
	vec4 map1 = EMISSION_MAP(1, emission1_map, SAMPLING_emission1_map);
#else
	vec4 map1 = vec4(1.0);
#endif
#ifdef EMISSION1_MASK
	float mask1 = EMISSION_MASK(1, emission1_mask, SAMPLING_emission1_mask);
#else
	float mask1 = EMISSION_UNMASKED(1);
#endif
	emit(1, map1, mask1, base.rgb, EMISSION_AT(1), CLOCK, abs(dot(NORMAL, VIEW)), replaced, glow);
#endif
#ifdef EMISSION2
#ifdef EMISSION2_MAP
	vec4 map2 = EMISSION_MAP(2, emission2_map, SAMPLING_emission2_map);
#else
	vec4 map2 = vec4(1.0);
#endif
#ifdef EMISSION2_MASK
	float mask2 = EMISSION_MASK(2, emission2_mask, SAMPLING_emission2_mask);
#else
	float mask2 = EMISSION_UNMASKED(2);
#endif
	emit(2, map2, mask2, base.rgb, EMISSION_AT(2), CLOCK, abs(dot(NORMAL, VIEW)), replaced, glow);
#endif
#ifdef EMISSION3
#ifdef EMISSION3_MAP
	vec4 map3 = EMISSION_MAP(3, emission3_map, SAMPLING_emission3_map);
#else
	vec4 map3 = vec4(1.0);
#endif
#ifdef EMISSION3_MASK
	float mask3 = EMISSION_MASK(3, emission3_mask, SAMPLING_emission3_mask);
#else
	float mask3 = EMISSION_UNMASKED(3);
#endif
	emit(3, map3, mask3, base.rgb, EMISSION_AT(3), CLOCK, abs(dot(NORMAL, VIEW)), replaced, glow);
#endif
	EMISSION += glow;
#endif
	EMISSION = max(EMISSION * emission_post, vec3(0.0));
#ifdef POST
	vec3 emitted_alone = EMISSION;
#endif
#ifdef EMISSION_REPLACE
	// Poiyomi's lerp overshoots past a greatest channel of one and clamps the lit colour at zero; a lit share below
	// zero would darken the emission added past it instead.
	float lerp_by = max(replaced.r, max(replaced.g, replaced.b));
	float keep = max(1.0 - lerp_by, DARKEST);
	replaced = clamp(replaced, 0.0, 1.0) * lerp_by;
#ifdef POIYOMI_9_3
	// 9.3 replaces the colour before it is lit.
	DIM(keep)
	base.rgb += replaced;
#ifdef LAYER_OVER
	layer_over += replaced;
#endif
#else
	EMISSION += replaced;
#endif
#endif
#if defined(PREMULTIPLIED) && defined(POIYOMI_9_3)
	DIM(base.a)
#endif
#if defined(CLEARCOAT) || defined(SURFACE)
	float occlusion = 1.0;
#ifdef OCCLUSION
	vec4 ao = mix(vec4(1.0), aw_sample(occlusion_map, SAMPLING_occlusion_map, unity_space(occlusion_uv == 1 ? UV2 : UV, occlusion_map_st)), occlusion_strengths);
	occlusion = min(min(ao.r, ao.g), min(ao.b, ao.a));
	occlusion = occlusion_global > 0 ? mask_blend(occlusion, global_mask(occlusion_global, UV), occlusion_global_blend) : occlusion;
#endif
#endif
#ifdef SURFACE
	vec4 surface_f0;
	vec4 surface_shine;
	{
		vec4 maps = aw_sample(surface_maps, SAMPLING_surface_maps, unity_space(UV, surface_maps_st));
		vec4 strength = surface_strengths;
		float smooth2 = surface_second.x;
		for (int k = 0; k < 4; k++) {
			float map = surface_channels[k] < 4 ? maps[clamp(surface_channels[k], 0, 3)] : 1.0;
			strength[k] = surface_invert[k] != 0 ? 1.0 - strength[k] * map : strength[k] * map;
			smooth2 = k != 1 ? smooth2 : surface_invert[k] != 0 ? 1.0 - smooth2 * map : smooth2 * map;
		}
		mapped_normal = mapped;
		vec3 surface_normal = mix(NORMAL, mapped, surface_normal_share);
		vec3 du = dFdx(surface_normal);
		vec3 dv = dFdy(surface_normal);
		float rough = gsaa_rough(du, dv, 1.0 - strength.y, surface_gsaa);
		float rough2 = gsaa_rough(du, dv, 1.0 - smooth2, surface_gsaa);
		surface_f0 = vec4(mix(vec3(0.04), base.rgb, strength.x), max(rough * rough, 0.002));
		surface_shine = vec4(surface_specular_tint * strength.w * occlusion, max(rough2 * rough2, 0.002));
#ifdef SURFACE_TEXTURE
		// Unity's world X is glTF's negated; Unity's lowest of seven reflection mips is the roughest.
		vec3 mirrored = (INV_VIEW_MATRIX * vec4(mix(reflect(-VIEW, NORMAL), reflect(-VIEW, mapped), surface_normal_share), 0.0)).xyz;
		vec3 environment = textureLod(surface_fallback, vec3(-mirrored.x, mirrored.yz), rough * 6.0).rgb;
#else
		vec3 environment = UNASSIGNED_CUBE;
#endif
		vec3 f0 = surface_f0.rgb;
		float grazing = pow(1.0 - min(abs(dot(surface_normal, VIEW)), 1.0), 5.0);
#ifdef SURFACE_FRESNEL_9_0
		vec3 f90 = vec3(clamp(strength.y + mix(0.04, 1.0, strength.x), 0.0, 1.0));
		vec3 reflectance = mix(vec3(1.0), mix(f0, f90, grazing), FRONT_FACING ? surface_fresnel_sides.x : surface_fresnel_sides.y);
#else
		vec3 f90 = f0 + mix(f0, vec3(1.0), surface_fresnel) * surface_fresnel;
		vec3 reflectance = mix(f0, f90, grazing);
#endif
		surface_reflection = environment * reflectance / (surface_f0.a * surface_f0.a + 1.0) * surface_reflection_tint * strength.z * occlusion;
		EMISSION += surface_reflection * (1.0 - surface_lit_fallback);
		// Poiyomi dims the lit colour by what the surface reflects.
		float matte = mix(1.0, 0.96 * (1.0 - strength.x), strength.z);
		DIM(matte)
	}
#endif
#ifdef LIT_BY
	base.rgb = max(base.rgb, vec3(DARKEST));
#endif
	ALBEDO = base.rgb;
#ifdef CLEARCOAT
	vec4 maps = aw_sample(clearcoat_maps, SAMPLING_clearcoat_maps, unity_space(UV, clearcoat_maps_st));
	vec4 strength = clearcoat_strengths;
	for (int k = 0; k < 4; k++) {
		strength[k] *= clearcoat_channels[k] < 4 ? maps[clamp(clearcoat_channels[k], 0, 3)] : 1.0;
		strength[k] = clearcoat_global[k] > 0 ? mask_blend(strength[k], global_mask(clearcoat_global[k], UV), clearcoat_global_blend[k]) : strength[k];
		strength[k] = clearcoat_invert[k] != 0 ? 1.0 - strength[k] : strength[k];
	}
	float rough = 1.0 - strength.y;
	vec3 coat_normal = (INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz;
	rough = gsaa_rough(dFdx(coat_normal), dFdy(coat_normal), rough, clearcoat_gsaa);
	float brdf = max(rough * rough, 0.002);
	float facing = abs(dot(NORMAL, VIEW));
#ifdef CLEARCOAT_TEXTURE
	// Unity's world X is glTF's negated; Unity's lowest of seven reflection mips is the roughest.
	vec3 mirrored = reflect(-(INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz, normalize(coat_normal));
	vec3 environment = textureLod(clearcoat_fallback, vec3(-mirrored.x, mirrored.yz), rough * 6.0).rgb;
#else
	vec3 environment = UNASSIGNED_CUBE;
#endif
	float f90 = CLEARCOAT_F0 + mix(CLEARCOAT_F0, 1.0, clearcoat_fresnel) * clearcoat_fresnel;
	float grazing = pow(1.0 - facing, 5.0);
	vec3 coat_reflection = environment * mix(CLEARCOAT_F0, f90, grazing) / (brdf * brdf + 1.0) * clearcoat_reflection_tint * strength.z * occlusion;
	coat_halves = halves(vec4(strength.x, strength.w * occlusion, brdf, facing), vec4(coat_reflection, 0.0));
	EMISSION += clamp(coat_reflection * coat_visibility(brdf, vec3(1.0), facing) * strength.x, 0.0, 1.0) * (1.0 - clearcoat_lit_fallback);
#endif
#ifdef RAMP
	ramp_masks = vec3(mix(1.0, aw_sample(ramp_occlusion, SAMPLING_ramp_occlusion, unity_space(UV, ramp_occlusion_st)).r, ramp_occlusion_strength),
		mix(1.0, aw_sample(ramp_detail, SAMPLING_ramp_detail, unity_space(UV, ramp_detail_st)).r, ramp_detail_strength),
		aw_sample(ramp_shadow_mask, SAMPLING_ramp_shadow_mask, unity_space(UV, ramp_shadow_mask_st)).r * ramp_shadow);
#endif
#ifdef SHADOW
#ifdef LILTOON
	vec3 shaded = base.rgb;
#endif
#ifdef SHADOW_OWN_ST
	vec4 tex = aw_sample(shadow_texture, SAMPLING_shadow_texture, unity_space(UV, shadow_st));
#else
	vec4 tex = aw_sample(shadow_texture, SAMPLING_shadow_texture, unity_space(UV, uv_transform));
#endif
	shade = mix(mix(base.rgb, tex.rgb, tex.a), base.rgb * mix(vec3(1.0), tex.rgb, tex.a), shadow_texture_tints) * shadow_color;
	shade = mix(shade, shade * shaded, shadow_main);
	shade2 = base.rgb * shadow2_color.rgb;
	shade2 = mix(shade2, shade2 * shaded, shadow_main);
#endif
#if defined(EMISSION_REPLACE) && !defined(POIYOMI_9_3)
	ALBEDO *= keep;
#ifdef LIGHT_MASKED
	layer_share *= keep;
#endif
#ifdef SHADOW
	shade *= keep;
	shade2 *= keep;
#endif
#endif
#ifdef BLEND_FIT
	blend_fit = vec3(1.0);
#endif
	ROUGHNESS = 1.0;
	METALLIC = 0.0;
	SPECULAR = 0.0;
#ifdef POST
	EMISSION = emitted_alone + (EMISSION - emitted_alone) * post_scale + post_lift;
#endif
#if defined(SQUARE_ROOT_BLEND) || (defined(BLEND_OVER) && defined(POST))
#ifdef POST
	vec3 shown = ALBEDO * post_scale + EMISSION;
#else
	vec3 shown = ALBEDO + EMISSION;
#endif
#if defined(LILTOON) && defined(OUTLINE)
	shown *= lil_outline_color;
#endif
#ifdef SURFACE
#ifdef POST
	shown += surface_reflection * surface_lit_fallback * post_scale;
#else
	shown += surface_reflection * surface_lit_fallback;
#endif
#endif
#endif
#if defined(SQUARE_ROOT_BLEND) || (defined(BLEND_OVER) && defined(POST))
#ifdef SQUARE_ROOT_BLEND
	vec4 fit = square_root_blend(shown, base.a);
#else
	vec4 fit = linear_blend(shown, base.a);
#endif
	ALBEDO *= fit.rgb;
#ifdef LIGHT_MASKED
	layer_share *= fit.rgb;
#ifdef LAYER_OVER
	layer_over *= fit.rgb;
#endif
#endif
	EMISSION *= fit.rgb;
#ifdef SHADOW
	shade *= fit.rgb;
	shade2 *= fit.rgb;
#endif
#ifdef BLEND_FIT
	blend_fit = fit.rgb;
#endif
#ifdef SURFACE
	surface_shine.rgb *= fit.rgb;
	surface_reflection *= fit.rgb;
#endif
	ALPHA = fit.a;
#elif defined(BLEND)
	ALPHA = base.a;
#elif defined(CUTOUT)
	ALPHA = base.a;
	ALPHA_SCISSOR_THRESHOLD = alpha_cutoff;
#endif
#ifdef SURFACE
	surface_halves = halves(surface_f0, surface_shine);
#endif
#if defined(POST) && defined(OUTLINE_UNLIT)
	// Godot draws an unshaded surface's albedo alone.
	ALBEDO = max(ALBEDO * post_scale + EMISSION, vec3(0.0));
#endif
#ifdef TERM
	// 1: the lit colour over the base colour, ambient light included; 2: the base colour; 3: the toon band, half
	// Lambert and the shadow map's attenuation; 4: the light's colour as capped; 5: the emission. 1, 3 and 4 pass
	// through light() with an albedo of one.
	term_albedo = ALBEDO;
	if (TERM > 0) {
		EMISSION = TERM == 2 ? base.rgb : TERM == 5 ? EMISSION : vec3(0.0);
		ALBEDO = vec3(TERM == 1 || TERM == 3 || TERM == 4 ? 1.0 : 0.0);
		AO = TERM == 1 ? 1.0 : 0.0;
#if defined(SQUARE_ROOT_BLEND) || defined(BLEND)
		ALPHA = 1.0;
#endif
	}
#endif
}

#ifdef LILTOON
// lilToon's lit colour of the light `light` along `to_light`, over `albedo`: the directional light's own pass, or, `added`,
// another light's.
vec3 lil_lit(vec3 light, vec3 to_light, vec3 view, float cast, bool added, vec3 albedo) {
#ifdef OUTLINE
	float along = dot(normalize(lil_mesh_normal.xy), normalize(to_light.xy)) * 0.5 + 0.5;
	float lifted = clamp(along * lil_outline_lit.x + lil_outline_lit.y, 0.0, 1.0) * lil_outline_lit_color.a * mix(1.0, cast, lil_outline_lit.z);
	vec3 line = mix(albedo * lil_outline_color, lil_outline_lit_color.rgb * mix(blend_fit, albedo, lil_outline_lit.w), lifted);
	line *= added ? light * lil_outline_lighting : mix(vec3(1.0), light, lil_outline_lighting);
	// A line that multiplies by its alpha in the shader and again in its blend.
	return lil_outline_squared ? line * lil_alpha : line;
#else
	vec3 direct = albedo * light;
	vec3 lit = direct;
	float band = 1.0;
#ifdef SHADOW
	float first = clamp(dot(to_light, mix(lil_mesh_normal, lil_normal, lil_shadow_normal.x)) * 0.5 + 0.5, 0.0, 1.0) * mix(1.0, cast, shadow_receive);
	float second = clamp(dot(to_light, mix(lil_mesh_normal, lil_normal, lil_shadow_normal.y)) * 0.5 + 0.5, 0.0, 1.0) * mix(1.0, cast, shadow2_receive);
	band = lil_edge(first, shadow_border, shadow_blur, 0.0);
	vec3 dark = mix(shade, shade2, shadow2_color.a * (1.0 - lil_edge(second, shadow2_border, shadow2_blur, 0.0)));
	dark = mix(min(dark, albedo), albedo, lil_edge(first, shadow_border, shadow_blur, shadow_edge_range) * shadow_edge_color) * light;
	lit = mix(dark, direct, mix(1.0, band, shadow_strength));
#endif
#ifdef LIL_LAYER
	lit = added ? lit * (1.0 - lil_layer.a * (1.0 - lil_layer_lighting)) : lil_blend(lit, lil_layer.rgb * blend_fit, vec3(lil_layer.a * (1.0 - lil_layer_lighting)), lil_layer_modes.y);
#endif
#ifdef LIL_RIM_SHADE
	lit = mix(lit, lit * lil_rim_shade_color.rgb, lil_rim_shaded);
#endif
	// lilToon premultiplies here, so a layer that does not fade by the alpha shows past it.
	lit *= lil_alpha;
#ifdef LIL_REFLECTION
	lit -= lil_polish.y * lit;
	if (added ? lil_specular_modes.x * lil_specular_modes.y != 0 : lil_specular_modes.x != 0) {
		vec3 shine = lil_specular(view, to_light, mix(vec3(lil_surface.z), albedo, lil_polish.y), added ? band * cast : band);
		lit = lil_blend(lit, lil_reflected.rgb * light * blend_fit, shine * lil_reflected.a * (lil_reflection_fades ? lil_alpha : 1.0), lil_specular_modes.w);
	}
#endif
#ifdef LIL_MATCAP0
	vec3 share0 = lil_matcap0_share;
	lit = lil_matcap(0, vec4(lil_matcap0.rgb * blend_fit, lil_matcap0.a), share0, albedo, light, band, added, lit);
#endif
#ifdef LIL_MATCAP1
	vec3 share1 = lil_matcap1_share;
	lit = lil_matcap(1, vec4(lil_matcap1.rgb * blend_fit, lil_matcap1.a), share1, albedo, light, band, added, lit);
#endif
#ifdef LIL_RIM
	{
		vec4 tint = lil_rim_color * lil_rim_tint;
		vec4 indirect = lil_rim_indirect_color * lil_rim_tint;
		tint.rgb = mix(tint.rgb, tint.rgb * albedo, lil_rim_shares.x);
		vec3 n = mix(lil_mesh_normal, lil_normal, lil_rim_edge.x);
		float facing = dot(to_light, n) * 0.5 + 0.5;
		float edge_on = pow(clamp(1.0 - abs(dot(n, view)), 0.0, 1.0), lil_rim_edge.w) * (lil_rim_back_hidden ? lil_front : 1.0);
		float toward = clamp((facing + lil_rim_direction.x) / (1.0 + lil_rim_direction.x), 0.0, 1.0);
		float past = clamp((1.0 - facing + lil_rim_direction.y) / (1.0 + lil_rim_direction.y), 0.0, 1.0);
		toward = lil_edge(mix(edge_on, edge_on * toward, lil_rim_shares.w), lil_rim_edge.y, lil_rim_edge.z, 0.0);
		past = lil_edge(edge_on * past * lil_rim_shares.w, lil_rim_direction.z, lil_rim_direction.w, 0.0);
		float shown = mix(1.0, band, lil_rim_shares.z) * (lil_rim_fades ? lil_alpha : 1.0);
		vec3 by = added ? (lil_rim_blend < 3 ? light * lil_rim_shares.y : vec3(1.0)) : mix(vec3(1.0), light, lil_rim_shares.y);
		lit = lil_blend(lit, tint.rgb * by * blend_fit, vec3(toward * shown * tint.a), lil_rim_blend);
		lit = lil_blend(lit, indirect.rgb * by * blend_fit, vec3(past * shown * indirect.a), lil_rim_blend);
	}
#endif
	return lit / max(lil_alpha, 1e-3);
#endif
}
#endif

#ifdef AMBIENT_UNDER_CAP
vec3 indirect_shade() {
#ifdef POST
	return posted_light(indirect_light());
#else
	return indirect_light();
#endif
}
#endif

void light() {
#if defined(TERM) || defined(POST)
	vec3 diffuse_before = DIFFUSE_LIGHT;
	vec3 specular_before = SPECULAR_LIGHT;
#endif
#ifdef TERM
	float band = 1.0;
#endif
	vec3 light = LIGHT_COLOR / PI * (LIGHT_IS_DIRECTIONAL ? 1.0 : ATTENUATION);
#ifdef AMBIENT_UNDER_CAP
	// Godot adds its ambient past the cap; it comes off the diffuse light below.
	light = LIGHT_IS_DIRECTIONAL ? with_ambient(light) : light;
#endif
#ifdef LILTOON
	// lilToon clamps the directional light together with the ambient light, which Godot adds past the cap and which comes off
	// again below; the others take the cap alone, and an unlit record leaves them out.
	light = clamp(light + (LIGHT_IS_DIRECTIONAL ? avatar_ambient : vec3(0.0)), vec3(LIGHT_IS_DIRECTIONAL ? light_floor : 0.0), vec3(light_cap));
	light = mix(light, vec3(dot(light, monochrome_weights)), monochrome);
	light = mix(light, vec3(LIGHT_IS_DIRECTIONAL ? 1.0 : 0.0), unlit);
#else
	light = capped(light);
#ifdef POST
#ifdef LAMBERT
	// Realistic shadows its light before the multiplier and the addition.
	vec3 lambert_light = LIGHT_IS_DIRECTIONAL ? posted_light(light * ATTENUATION) : light;
#endif
	light = LIGHT_IS_DIRECTIONAL ? posted_light(light) : light;
#endif
#endif
#ifdef CLEARCOAT
	{
		vec4 coat = first_four(coat_halves);
		vec3 coat_reflection = last_four(coat_halves).rgb;
		vec3 half_way = normalize(LIGHT + VIEW);
		float ndl = dot(NORMAL, LIGHT);
		float ndh = max(0.00001, dot(NORMAL, half_way));
		float r = coat.z;
		float ggx = 0.0;
		if (ndl > 0.0) {
			float visible = 0.5 / (ndl * (coat.w * (1.0 - r) + r) + coat.w * (ndl * (1.0 - r) + r) + 1e-5);
			float k = r / (1.0 - ndh * ndh + ndh * r * ndh * r + 1e-5);
			ggx = visible * k * k / PI;
		}
		float fresnel = CLEARCOAT_F0 + (1.0 - CLEARCOAT_F0) * pow(1.0 - max(0.00001, dot(LIGHT, half_way)), 5.0);
		float shadowed = min(clamp(ndl, 0.0, 1.0), LIGHT_IS_DIRECTIONAL ? ATTENUATION : 1.0);
		vec3 specular = light * max(0.0, ggx * max(0.00001, ndl)) * fresnel * coat.y * clearcoat_specular_tint * shadowed;
		vec3 reflected = coat_reflection * coat_visibility(r, light, coat.w) * light * clearcoat_lit_fallback;
		SPECULAR_LIGHT += clamp((specular + reflected) * coat.x, 0.0, 1.0);
	}
#endif
#ifdef SURFACE
	{
		vec4 surface_f0 = first_four(surface_halves);
		vec4 surface_shine = last_four(surface_halves);
		vec3 half_way = normalize(LIGHT + VIEW);
		vec3 surface_normal = mix(NORMAL, mapped_normal, surface_normal_share);
		float ndl = dot(surface_normal, LIGHT);
		float ndv = abs(dot(surface_normal, VIEW));
		float ndh = dot(surface_normal, half_way);
		float shine = max(ggx_highlight(ndl, ndv, ndh, surface_f0.a), surface_second.y * ggx_highlight(ndl, ndv, ndh, surface_shine.a));
		vec3 fresnel = surface_f0.rgb + (1.0 - surface_f0.rgb) * pow(1.0 - max(0.00001, dot(LIGHT, half_way)), 5.0);
		float reached = LIGHT_IS_DIRECTIONAL ? min(clamp(dot(mapped_normal, LIGHT), 0.0, 1.0), surface_unshadowed ? 1.0 : ATTENUATION) : 1.0;
		SPECULAR_LIGHT += light * shine * reached * fresnel * surface_shine.rgb;
	}
#endif
#ifdef LIT_BY
	vec3 lit_by = light;
#endif
#ifdef LIGHT_MASKED
	float light_map = light_map_kind == 1 ? smoothstep(0.4, 0.6, 0.5 * dot(mapped_normal, LIGHT) + 0.5) : light_map_kind == 2 ? clamp(dot(mapped_normal, LIGHT), 0.0, 1.0) : 1.0;
#endif
#if defined(LILTOON)
	SPECULAR_LIGHT += lil_lit(light, LIGHT, VIEW, LIGHT_IS_DIRECTIONAL ? ATTENUATION : 1.0, !LIGHT_IS_DIRECTIONAL, LIT_ALBEDO) - (LIGHT_IS_DIRECTIONAL ? LIT_ALBEDO * avatar_ambient : vec3(0.0));
#elif defined(LAMBERT)
#ifdef POST
	vec3 lambert_lit = lambert_light * max(dot(NORMAL, LIGHT), 0.0);
#else
	vec3 lambert_lit = light * max(dot(NORMAL, LIGHT), 0.0) * (LIGHT_IS_DIRECTIONAL ? ATTENUATION : 1.0);
#endif
	DIFFUSE_LIGHT += lambert_lit;
#ifdef LIT_BY
	lit_by = lambert_lit;
#endif
#elif defined(SHADOW)
	float lambert = clamp(0.5 * dot(NORMAL, LIGHT) + 0.5, 0.0, 1.0);
	float cast = LIGHT_IS_DIRECTIONAL ? ATTENUATION : 1.0;
	float received = lambert * mix(1.0, cast, shadow_receive);
	float lit = mix(1.0, edge(received, shadow_border, shadow_blur, 0.0, 0.0), shadow_strength);
	float edged = edge(received, shadow_border, shadow_blur, shadow_edge_range, 0.0);
	vec3 dark = mix(shade, shade2, shadow2_color.a * (1.0 - edge(lambert * mix(1.0, cast, shadow2_receive), shadow2_border, shadow2_blur, 0.0, 0.0)));
	// Godot multiplies DIFFUSE_LIGHT by ALBEDO, the lit colour; the shadow colour's share goes past it.
	dark = mix(min(dark, LIT_ALBEDO), LIT_ALBEDO, edged * shadow_edge_color);
	DIFFUSE_LIGHT += light * lit;
#ifdef AMBIENT_UNDER_CAP
	dark *= LIGHT_IS_DIRECTIONAL ? mix(indirect_shade() / max(light, vec3(1e-4)), vec3(1.0), shadow_unambient) : vec3(1.0);
#endif
	SPECULAR_LIGHT += light * (1.0 - lit) * dark;
#ifdef LIT_BY
	lit_by *= lit + (1.0 - lit) * dark / max(LIT_ALBEDO, vec3(1e-12));
#endif
#ifdef LIGHT_MASKED
	light_map = light_map_kind == 3 ? edge(received, shadow_border, shadow_blur, 0.0, 0.0) : light_map;
#endif
#ifdef TERM
	band = lit;
#endif
#elif defined(SKIN)
	{
		vec3 scattered = texture(skin_lut, vec2(0.5 * dot(NORMAL, LIGHT) + 0.5, 1.0 - skin_depth * dot(light, vec3(0.2126, 0.7152, 0.0722)))).rgb;
		vec3 under = LIGHT_IS_DIRECTIONAL ? mix(indirect_shade(), vec3(1.0), shadow_unambient) * shadow_color : vec3(0.0);
		vec3 lit = mix(light, min(under + scattered * (0.5 * dot(NORMAL, LIGHT) + 0.5) * light, light), shadow_strength);
		DIFFUSE_LIGHT += lit;
#ifdef LIT_BY
		lit_by = lit;
#endif
	}
#elif defined(RAMP)
	if (LIGHT_IS_DIRECTIONAL) {
		// The ambient probe is flat (the replay refuses another), so its length, its value below and its value along
		// the normal are all the ambient light, and the light map spans the light's grey alone.
		vec3 lit_color = clamp(avatar_ambient * ramp_masks.x + clamp(LIGHT_COLOR / PI, 0.0, 1.0), 0.0, 1.0);
		vec3 direct = clamp(mix(avatar_ambient, lit_color, 1.0 - ramp_indirect_share), 0.0, 1.0);
		vec3 indirect = clamp(avatar_ambient, 0.0, 1.0);
		direct = mix(direct, vec3(dot(direct, monochrome_weights)), monochrome);
		indirect = mix(indirect, vec3(dot(indirect, monochrome_weights)), monochrome);
		if (max(indirect.r, max(indirect.g, indirect.b)) <= ramp_no_indirect.x) {
			indirect = direct * ramp_no_indirect.y;
		}
		float grey = dot(lit_color, vec3(1.0 / 3.0));
		float map = smoothstep(0.0, grey, (0.5 * dot(NORMAL, LIGHT) + 0.5) * grey * mix(1.0, ATTENUATION, ramp_attenuation)) * ramp_masks.y;
		vec3 ramped = mix(vec3(1.0), texture(toon_ramp, vec2(map + ramp_offset)).rgb, ramp_masks.z);
		vec3 ramp_lit = ramp_type == 0 ? mix(indirect * ramp_masks.x, direct, ramped)
			: ramp_type == 3 ? mix(clamp(direct * ramp_start_color, 0.0, 1.0), clamp(indirect * ramp_end_color * ramp_masks.x, 0.0, 1.0), smoothstep(ramp_gradient.x, ramp_gradient.y, 1.0 - map))
			: mix(ramped * direct * ramp_masks.x, direct, ramped);
		ramp_lit = max(ramp_lit, vec3(ramp_floor));
		DIFFUSE_LIGHT += ramp_lit - avatar_ambient;
#ifdef LIT_BY
		lit_by = ramp_lit;
#endif
#ifdef TERM
		band = ramped.r;
#endif
	} else {
		DIFFUSE_LIGHT += light * max(dot(NORMAL, LIGHT), 0.0);
#ifdef LIT_BY
		lit_by *= max(dot(NORMAL, LIGHT), 0.0);
#endif
	}
#else
	DIFFUSE_LIGHT += light;
#endif
#ifdef AMBIENT_UNDER_CAP
	DIFFUSE_LIGHT -= LIGHT_IS_DIRECTIONAL ? avatar_ambient : vec3(0.0);
#endif
#ifdef SURFACE
	SPECULAR_LIGHT += surface_reflection * surface_lit_fallback * lit_by;
#endif
#ifdef LIGHT_MASKED
	vec3 glowing = vec3(0.0);
	if (LIGHT_IS_DIRECTIONAL) {
		vec3 glow = layer_glow * (1.0 - light_map);
#ifdef RIM_SHADOWED
		vec4 under_rims = first_four(layer_rims);
		vec4 rim_glow = last_four(layer_rims);
		vec3 layered = mix(layer_dark, under_rims.rgb, light_map);
		glow -= rim_glow.rgb;
		float lambert = 0.5 * dot(mapped_normal, LIGHT) + 0.5;
#ifdef RIM0
		LIT_RIM(0, first_four(layer_rim_tints), under_rims.a)
#endif
#ifdef RIM1
		LIT_RIM(1, last_four(layer_rim_tints), rim_glow.a)
#endif
#else
		vec3 layered = layer_dark;
#endif
		vec3 turned = layered * layer_share - LIT_ALBEDO;
#ifdef LAYER_OVER
		turned += layer_over;
#endif
#ifndef RIM_SHADOWED
		turned *= 1.0 - light_map;
#endif
		SPECULAR_LIGHT += turned * lit_by;
		glowing = glow * emission_post * blend_fit;
	}
#endif
#ifdef POST
	if (LIGHT_IS_DIRECTIONAL) {
		DIFFUSE_LIGHT = diffuse_before + (DIFFUSE_LIGHT - diffuse_before) * post_scale;
		SPECULAR_LIGHT = specular_before + (SPECULAR_LIGHT - specular_before) * post_scale;
	}
#endif
#ifdef LIGHT_MASKED
	SPECULAR_LIGHT += glowing;
#endif
#ifdef TERM
	if (TERM > 0) {
		vec3 term = TERM == 1 ? DIFFUSE_LIGHT - diffuse_before + (SPECULAR_LIGHT - specular_before) / max(term_albedo, vec3(1e-4))
			: TERM == 3 ? vec3(band, 0.5 * dot(NORMAL, LIGHT) + 0.5, ATTENUATION) : TERM == 4 ? light : vec3(0.0);
		DIFFUSE_LIGHT = diffuse_before + (LIGHT_IS_DIRECTIONAL || TERM == 1 ? term : vec3(0.0));
		SPECULAR_LIGHT = specular_before;
	}
#endif
}
