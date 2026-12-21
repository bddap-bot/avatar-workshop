// Follows square_root_blend.gdshaderinc, sps.gdshaderinc, particle_billboard.gdshaderinc and unity_space.gdshaderinc in each shader toon.gd makes (RenderState.shader_material).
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
#if defined(AMBIENT_UNDER_CAP) || defined(RAMP)
// The scene's ambient light in linear light (RenderState.set_ambient).
global uniform vec3 avatar_ambient;
#endif
#ifdef RAMP
// Poiyomi 6 and 7's ramp lighting. Its ramp is read across at the light map plus the offset, decoded as its image
// was imported.
#ifdef RAMP_SRGB
uniform sampler2D toon_ramp : source_color, hint_default_white, FILTER_toon_ramp, repeat_disable;
#else
uniform sampler2D toon_ramp : hint_default_white, FILTER_toon_ramp, repeat_disable;
#endif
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
uniform sampler2D ramp_occlusion : hint_default_white, FILTER_ramp_occlusion, repeat_enable;
uniform vec4 ramp_occlusion_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float ramp_occlusion_strength = 1.0;
uniform sampler2D ramp_shadow_mask : hint_default_white, FILTER_ramp_shadow_mask, repeat_enable;
uniform vec4 ramp_shadow_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform sampler2D ramp_detail : hint_default_white, FILTER_ramp_detail, repeat_enable;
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
uniform sampler2D adjust_mask : hint_default_white, FILTER_adjust_mask, repeat_enable;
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
uniform sampler2D rim0_mask : hint_default_white, FILTER_rim0_mask, repeat_enable;
uniform sampler2D rim1_mask : hint_default_white, FILTER_rim1_mask, repeat_enable;
uniform sampler2D matcap0_texture : source_color, hint_default_white, FILTER_matcap0_texture, repeat_enable;
uniform sampler2D matcap1_texture : source_color, hint_default_white, FILTER_matcap1_texture, repeat_enable;
uniform sampler2D matcap0_mask : hint_default_white, FILTER_matcap0_mask, repeat_enable;
uniform sampler2D matcap1_mask : hint_default_white, FILTER_matcap1_mask, repeat_enable;
// 0 normal, 1 top pinch, 2 reflection.
uniform int matcap_uv_mode[2];
// How far each matcap turns from the mesh's normal to the normal map's.
uniform float matcap_normal[2];
// Poiyomi's normal map, which only its matcaps and rim lights read here.
uniform sampler2D normal_map : hint_normal, FILTER_normal_map, repeat_enable;
uniform vec4 normal_map_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float normal_scale = 1.0;
uniform vec4 matcap_st[2];
uniform vec4 matcap_color[2];
uniform float matcap_border[2];
uniform float matcap_rotation[2];
uniform float matcap_smoothness[2];
uniform float matcap_base_mix[2];
// Poiyomi's replace, multiply, add and mixed shares.
uniform vec4 matcap_blend[2];
uniform float matcap_screen[2];
uniform float matcap_emission[2];
uniform float matcap_alpha_override[2];
uniform vec4 matcap_mask_channel[2];
uniform vec4 matcap_mask_st[2];
uniform int matcap_mask_invert[2];
// Enabled, radius and blur of the circle mask over the matcap's UVs.
uniform vec3 matcap_circle[2];
// A global mask's index plus one, 0 for none, and how it blends into the mask.
uniform int matcap_global[2];
uniform int matcap_global_blend[2];
uniform float matcap_intensity[2];
// An unbound decal texture samples white, so its slot draws its colour alone.
uniform sampler2D decal0_texture : source_color, hint_default_white, FILTER_decal0_texture, repeat_enable;
uniform sampler2D decal1_texture : source_color, hint_default_white, FILTER_decal1_texture, repeat_enable;
uniform sampler2D decal2_texture : source_color, hint_default_white, FILTER_decal2_texture, repeat_enable;
uniform sampler2D decal3_texture : source_color, hint_default_white, FILTER_decal3_texture, repeat_enable;
uniform sampler2D decal_mask : hint_default_white, FILTER_decal_mask, repeat_enable;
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
uniform sampler2D global_mask0 : hint_default_white, FILTER_global_mask0, repeat_enable;
uniform sampler2D global_mask1 : hint_default_white, FILTER_global_mask1, repeat_enable;
uniform sampler2D global_mask2 : hint_default_white, FILTER_global_mask2, repeat_enable;
uniform sampler2D global_mask3 : hint_default_white, FILTER_global_mask3, repeat_enable;
uniform vec4 global_mask_st[4];
uniform samplerCube cubemap_texture : hint_default_black, filter_linear_mipmap;
uniform sampler2D cubemap_mask : hint_default_white, FILTER_cubemap_mask, repeat_enable;
uniform vec4 cubemap_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 cubemap_mask_channel = vec4(1.0, 0.0, 0.0, 0.0);
// The cube's colour times its brightness.
uniform vec3 cubemap_color = vec3(1.0);
// Its blend alpha, emission strength, mip level, and the pixel normal's share in the world normal direction.
uniform vec4 cubemap_strengths = vec4(1.0, 0.0, 0.0, 1.0);
// Its direction (0 skybox, 1 reflection, 2 world normal, 3 local normal), blend (0 replace, 1 multiply, 2 add), the
// mask's UV set and whether it is inverted.
uniform ivec4 cubemap_modes = ivec4(1, 0, 0, 0);
uniform ivec2 cubemap_global = ivec2(0, 2);
uniform samplerCube clearcoat_fallback : hint_default_black, filter_linear_mipmap;
uniform sampler2D clearcoat_maps : hint_default_white, FILTER_clearcoat_maps, repeat_enable;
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
// Poiyomi's ambient occlusion maps: the least of each channel weighed by its strength, which darkens the coat's
// reflection and highlight.
uniform sampler2D occlusion_map : hint_default_white, FILTER_occlusion_map, repeat_enable;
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
uniform sampler2D emission0_mask : hint_default_white, FILTER_emission0_mask, repeat_enable;
uniform sampler2D emission1_mask : hint_default_white, FILTER_emission1_mask, repeat_enable;
uniform sampler2D emission2_mask : hint_default_white, FILTER_emission2_mask, repeat_enable;
uniform sampler2D emission3_mask : hint_default_white, FILTER_emission3_mask, repeat_enable;
uniform vec3 emission_color[4];
uniform vec4 emission_map_st[4];
uniform vec4 emission_mask_st[4];
// Unity's pan of the map (xy) and the mask (zw), in UV a twentieth of a second.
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
#ifdef EMISSION_SCROLL
uniform vec3 emission_scroll_direction[4];
uniform float emission_scroll_velocity[4];
uniform float emission_scroll_interval[4];
uniform float emission_scroll_width[4];
uniform float emission_scroll_offset[4];
uniform int emission_scroll[4];
uniform int emission_scroll_vertex_color[4];
// The mesh's position in Unity's local space, whose X is glTF's negated.
varying vec3 emission_local;
#endif
uniform float outline_width = 0.0;
uniform float outline_fixed_share = 0.0;
uniform float outline_max_distance = 1.0;
uniform sampler2D outline_mask : hint_default_white, FILTER_outline_mask, repeat_enable;
uniform vec4 outline_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 outline_mask_channel = vec4(1.0, 0.0, 0.0, 0.0);
uniform vec3 outline_color = vec3(1.0);
uniform float outline_tint_mix = 0.0;

varying vec3 shade;
varying vec3 shade2;
#ifdef TERM
// The lit colour, which a term pass replaces with its own.
varying vec3 term_albedo;
#define LIT_ALBEDO term_albedo
#else
#define LIT_ALBEDO ALBEDO
#endif
#ifdef CLEARCOAT
// The coat's mask, specular mask, BRDF roughness and how far the surface faces the view.
varying vec4 coat;
varying vec3 coat_reflection;
#endif

void vertex() {
#if defined(PARTICLE_BILLBOARD) || defined(PARTICLE_BILLBOARD_Y)
	particle_billboard(MODEL_MATRIX, VIEW_MATRIX, INV_VIEW_MATRIX, INSTANCE_CUSTOM.x, MODELVIEW_MATRIX, MODELVIEW_NORMAL_MATRIX);
#endif
#ifdef SPS
	sps_bend(VERTEX_ID, MODEL_MATRIX, VERTEX, NORMAL, TANGENT);
#endif
#ifdef EMISSION_SCROLL
	emission_local = VERTEX * vec3(-1.0, 1.0, 1.0);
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

#if defined(HUE_SHIFT) || defined(DECAL_HUE)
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
	vec4 K = vec4(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0);
	vec4 p = mix(vec4(c.bg, K.wz), vec4(c.gb, K.xy), step(c.b, c.g));
	vec4 q = mix(vec4(p.xyw, c.r), vec4(c.r, p.yzx), step(p.x, c.r));
	float d = q.x - min(q.w, q.y);
	vec3 hsv = vec3(abs(q.z + (q.w - q.y) / (6.0 * d + 1e-10)) * select + shift, d / (q.x + 1e-10), q.x);
	vec3 rgb = hsv.z * mix(vec3(1.0), clamp(abs(fract(hsv.xxx + vec3(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, 0.0, 1.0), hsv.y);
	return mix(from_oklab, rgb, clamp(space, 0.0, 1.0));
}
#endif

// A mask texture's `pick` channel, inverted where `invert` is set.
float channel(vec4 mask, vec4 pick, int invert) {
	float m = dot(mask, pick);
	return invert != 0 ? 1.0 - m : m;
}

#if defined(DECAL0) || defined(DECAL1) || defined(DECAL2) || defined(DECAL3) || defined(MATCAP0) || defined(MATCAP1) || defined(CLEARCOAT) || defined(EMITS) || defined(CUBEMAP)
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

// One decal slot, its texture sampled with its UVs' gradients, a tiny one across a UV seam as Poiyomi's does.
#define DECAL(I, TEX, TEX_SAMPLING) { \
	vec2 duv = decal_space(I, decal_uvs[clamp(decal_uv[I], 0, 1)], CLOCK); \
	vec2 tuv = duv * decal_st[I].xy + decal_st[I].zw; \
	tuv.y = 1.0 - tuv.y; \
	bool seam = any(greaterThan(fwidth(duv), vec2(0.5))); \
	decal(I, aw_sample_grad(TEX, TEX_SAMPLING, tuv, seam ? vec2(0.001) : dFdx(tuv), seam ? vec2(0.001) : dFdy(tuv)), duv, decal_masks, UV, FRONT_FACING, decal_facing, CLOCK, base, EMISSION); \
}
#endif

#ifdef AUDIO_LINK
// AudioLink's texture of what the host plays, 128 by 32 texels in AudioLink's layout.
global uniform sampler2D audio_link;
uniform float audio_link_on = 0.0;
// The texel, row * 128 + column, each band and the VU is read at through its smoothing.
uniform int audio_link_texel[5];
// Each term's band, -1 where it is absent, and its value at a silent and a full band: the first emission's add,
// multiply and centre-out, then each matcap's intensity, emission and alpha adds.
uniform int audio_link_band[9];
uniform vec2 audio_link_range[9];
uniform vec2 audio_link_center_out = vec2(0.0, 1.0);

float audio_link_at(int texel) {
	return texelFetch(audio_link, ivec2(texel % 128, texel / 128), 0).r;
}

// avatar_core's Term::value of term `k`, at silence while the anim toggle holds AudioLink off; its lerp spelled out
// since `mix` rounds otherwise.
float audio_link_term(int k) {
	vec2 r = audio_link_range[k];
	float level = audio_link_on != 0.0 ? audio_link_at(audio_link_texel[audio_link_band[k]]) : 0.0;
	return r.x + (r.y - r.x) * level;
}

// avatar_core's Terms::emission_strength over `strength` where the surface faces the view by `n_dot_v`.
float audio_link_strength(float strength, float n_dot_v) {
	if (audio_link_on == 0.0) {
		return strength;
	}
	if (audio_link_band[0] >= 0) {
		strength += audio_link_term(0);
	}
	if (audio_link_band[1] >= 0) {
		strength *= audio_link_term(1);
	}
	if (audio_link_band[2] >= 0) {
		float d = audio_link_center_out.y;
		float time = clamp(d >= 0.0 ? (1.0 - n_dot_v) * d : n_dot_v * n_dot_v * -d / (1.0 - d), 0.0, 1.0);
		float history = audio_link_at(audio_link_band[2] * 128 + min(int(time * 128.0), 127));
		float threshold = min(audio_link_center_out.x, 0.9999);
		vec2 r = audio_link_range[2];
		strength += r.x + (r.y - r.x) * clamp((history - threshold) / (1.0 - threshold), 0.0, 1.0);
	}
	return strength;
}
#endif

#if defined(MATCAP0) || defined(MATCAP1)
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

// Mixes matcap `i`, its texture sample `colour` at `st`, into the base colour, alpha and emission by Poiyomi's
// blendMatcap.
void matcap(int i, vec4 colour, vec4 masks, vec2 st, vec2 mesh_uv, inout vec4 base, inout vec3 glow) {
	vec4 c = colour * matcap_color[i];
	float intensity = matcap_intensity[i];
	float lit = matcap_emission[i];
#ifdef AUDIO_LINK
	int k = 3 + i * 3;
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
	c.rgb = mix(c.rgb, c.rgb * base.rgb, matcap_base_mix[i]);
	float m = channel(masks, matcap_mask_channel[i], matcap_mask_invert[i]);
	if (matcap_circle[i].x != 0.0) {
		float d = distance(vec2(0.5), st);
		float w = fwidth(d);
		m *= 1.0 - clamp(smoothstep(clamp(matcap_circle[i].y - matcap_circle[i].z * 0.5, 0.0, 1.0) - w, clamp(matcap_circle[i].y + matcap_circle[i].z * 0.5, 0.0, 1.0) + w, d), 0.0, 1.0);
	}
	base.a *= mix(1.0, c.a, m * matcap_alpha_override[i]);
	m = masked(m, matcap_global[i], matcap_global_blend[i], mesh_uv);
	float share = m * c.a;
	base.rgb = mix(base.rgb, c.rgb, matcap_blend[i].x * share * 0.999999);
	base.rgb *= mix(vec3(1.0), c.rgb, matcap_blend[i].y * share);
	base.rgb += c.rgb * matcap_blend[i].z * share;
	base.rgb = mix(base.rgb, 1.0 - (1.0 - base.rgb) * (1.0 - c.rgb), matcap_screen[i] * share);
	base.rgb = mix(base.rgb, base.rgb + base.rgb * c.rgb, matcap_blend[i].w * share);
	glow += c.rgb * lit * share;
}

// One matcap slot, its texture sampled at the mip level its smoothness picks among the texture's.
#define MATCAP(I, TEX, TEX_SAMPLING, MASK, MASK_SAMPLING) { \
	vec3 n = normalize(mix(NORMAL, mapped, matcap_normal[I])); \
	vec2 st = matcap_uv(I, n, VIEW, normalize((INV_VIEW_MATRIX * vec4(n, 0.0)).xyz), world_view, mat3(VIEW_MATRIX)); \
	ivec2 size = textureSize(TEX, 0); \
	float lod = (1.0 - matcap_smoothness[I]) * floor(log2(float(max(size.x, size.y)))); \
	lod = (TEX_SAMPLING).x > 0.0 ? floor(lod + 0.5) : lod; \
	matcap(I, textureLod(TEX, vec2(st.x, 1.0 - st.y), lod), aw_sample(MASK, MASK_SAMPLING, unity_space(UV, matcap_mask_st[I])), st, UV, base, EMISSION); \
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
	vec3 c = map.rgb * mix(vec3(1.0), base, emission_base_mix[i]) * emission_color[i];
	float strength = emission_strength[i];
#ifdef AUDIO_LINK
	if (i == 0) {
		strength = audio_link_strength(strength, facing);
	}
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
void rim(int i, vec4 tex, vec4 mask, float facing, inout vec3 base, inout vec3 glow) {
	float m = channel(mask, rim_mask_channel[i], rim_mask_invert[i]);
	float v = pow(rim_invert[i] != 0 ? 1.0 - facing : facing, rim_power[i]) * mix(1.0, mask.a, rim_bias[i]);
#ifdef RIM_LEGACY
	// Poiyomi 6 and 7 take the width as the edge itself, where later Poiyomi maps a slider onto it.
	float width = rim_width[i];
#else
	float width = mix(-0.05, 1.0, rim_width[i]);
#endif
	vec4 color = tex * rim_color[i];
	// Poiyomi weighs the rim by its colour's alpha twice, once through the tinted texture.
	float r = (1.0 - smoothstep(min(rim_sharpness[i], width), width, v)) * rim_color[i].a * color.a * m;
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
#endif

void fragment() {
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
	base.a = clamp(base.a + alpha_offset, 0.0, 1.0);
#ifdef OUTLINE
	base.rgb = mix(vec3(1.0), base.rgb, outline_tint_mix) * outline_color;
	// Godot turns a back face's normal toward the view; Unity lights the outline's back faces by their own normals.
	NORMAL = FRONT_FACING ? NORMAL : -NORMAL;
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
#if defined(MATCAP0) || defined(MATCAP1) || defined(RIM0) || defined(RIM1) || defined(DECAL_HUE) || defined(CUBEMAP)
	vec3 mapped = NORMAL;
#ifdef NORMAL_MAPPED
	// Unity's UnpackScaleNormal: x and y scaled, z rebuilt.
	vec2 bump = (aw_sample(normal_map, SAMPLING_normal_map, unity_space(UV, normal_map_st)).xy * 2.0 - 1.0) * normal_scale;
	vec3 bent = TANGENT * bump.x + BINORMAL * bump.y + NORMAL * sqrt(clamp(1.0 - dot(bump, bump), 0.0, 1.0));
	mapped = dot(TANGENT, TANGENT) > 0.0 ? normalize(bent) : NORMAL;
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
		vec4 cube = vec4(0.21763764082, 0.21763764082, 0.21763764082, 0.5);
#endif
		cube.rgb *= cubemap_color;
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
#if defined(MATCAP0) || defined(MATCAP1)
	vec3 world_view = normalize((INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
#endif
#ifdef MATCAP0
	MATCAP(0, matcap0_texture, SAMPLING_matcap0_texture, matcap0_mask, SAMPLING_matcap0_mask)
#endif
#ifdef MATCAP1
	MATCAP(1, matcap1_texture, SAMPLING_matcap1_texture, matcap1_mask, SAMPLING_matcap1_mask)
#endif
#ifdef RIM0
	rim(0, aw_sample(rim0_texture, SAMPLING_rim0_texture, unity_space(UV, rim_texture_st[0])), aw_sample(rim0_mask, SAMPLING_rim0_mask, unity_space(UV, rim_mask_st[0])), abs(dot(VIEW, mix(NORMAL, mapped, rim_normal[0]))), base.rgb, EMISSION);
#endif
#ifdef RIM1
	rim(1, aw_sample(rim1_texture, SAMPLING_rim1_texture, unity_space(UV, rim_texture_st[1])), aw_sample(rim1_mask, SAMPLING_rim1_mask, unity_space(UV, rim_mask_st[1])), abs(dot(VIEW, mix(NORMAL, mapped, rim_normal[1]))), base.rgb, EMISSION);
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
#ifdef EMISSION_REPLACE
	// Poiyomi's lerp overshoots past a greatest channel of one and clamps the lit colour at zero; a lit share below
	// zero would darken the emission added past it instead.
	float lerp_by = max(replaced.r, max(replaced.g, replaced.b));
	float keep = max(1.0 - lerp_by, 0.0);
	EMISSION += clamp(replaced, 0.0, 1.0) * lerp_by;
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
	if (clearcoat_gsaa.x >= 0.0) {
		vec3 du = dFdx(coat_normal);
		vec3 dv = dFdy(coat_normal);
		float kernel = min(2.0 * clearcoat_gsaa.x * (dot(du, du) + dot(dv, dv)), clearcoat_gsaa.y);
		rough = sqrt(sqrt(clamp(rough * rough * rough * rough + kernel, 0.0, 1.0)));
	}
	float brdf = max(rough * rough, 0.002);
	float facing = abs(dot(NORMAL, VIEW));
	// Unity's world X is glTF's negated; Unity's lowest of seven reflection mips is the roughest.
	vec3 mirrored = reflect(-(INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz, normalize(coat_normal));
	vec3 environment = textureLod(clearcoat_fallback, vec3(-mirrored.x, mirrored.yz), rough * 6.0).rgb;
	float f90 = CLEARCOAT_F0 + mix(CLEARCOAT_F0, 1.0, clearcoat_fresnel) * clearcoat_fresnel;
	float grazing = pow(1.0 - facing, 5.0);
	float occlusion = 1.0;
#ifdef OCCLUSION
	vec4 ao = mix(vec4(1.0), aw_sample(occlusion_map, SAMPLING_occlusion_map, unity_space(occlusion_uv == 1 ? UV2 : UV, occlusion_map_st)), occlusion_strengths);
	occlusion = min(min(ao.r, ao.g), min(ao.b, ao.a));
	occlusion = occlusion_global > 0 ? mask_blend(occlusion, global_mask(occlusion_global, UV), occlusion_global_blend) : occlusion;
#endif
	coat_reflection = environment * mix(CLEARCOAT_F0, f90, grazing) / (brdf * brdf + 1.0) * clearcoat_reflection_tint * strength.z * occlusion;
	coat = vec4(strength.x, strength.w * occlusion, brdf, facing);
	EMISSION += clamp(coat_reflection * coat_visibility(brdf, vec3(1.0), facing) * strength.x, 0.0, 1.0) * (1.0 - clearcoat_lit_fallback);
#endif
#ifdef RAMP
	ramp_masks = vec3(mix(1.0, aw_sample(ramp_occlusion, SAMPLING_ramp_occlusion, unity_space(UV, ramp_occlusion_st)).r, ramp_occlusion_strength),
		mix(1.0, aw_sample(ramp_detail, SAMPLING_ramp_detail, unity_space(UV, ramp_detail_st)).r, ramp_detail_strength),
		aw_sample(ramp_shadow_mask, SAMPLING_ramp_shadow_mask, unity_space(UV, ramp_shadow_mask_st)).r * ramp_shadow);
#endif
#ifdef SHADOW
#ifdef SHADOW_OWN_ST
	vec4 tex = aw_sample(shadow_texture, SAMPLING_shadow_texture, unity_space(UV, shadow_st));
#else
	vec4 tex = aw_sample(shadow_texture, SAMPLING_shadow_texture, unity_space(UV, uv_transform));
#endif
	shade = mix(mix(base.rgb, tex.rgb, tex.a), base.rgb * mix(vec3(1.0), tex.rgb, tex.a), shadow_texture_tints) * shadow_color;
	shade = mix(shade, shade * base.rgb, shadow_main);
	shade2 = base.rgb * shadow2_color.rgb;
	shade2 = mix(shade2, shade2 * base.rgb, shadow_main);
#endif
#ifdef EMISSION_REPLACE
	ALBEDO *= keep;
#ifdef SHADOW
	shade *= keep;
	shade2 *= keep;
#endif
#endif
	ROUGHNESS = 1.0;
	METALLIC = 0.0;
	SPECULAR = 0.0;
#if defined(SQUARE_ROOT_BLEND)
	vec4 fit = square_root_blend(ALBEDO + EMISSION, base.a);
	ALBEDO *= fit.rgb;
	EMISSION *= fit.rgb;
	shade *= fit.rgb;
	shade2 *= fit.rgb;
	ALPHA = fit.a;
#elif defined(BLEND)
	ALPHA = base.a;
#elif defined(CUTOUT)
	ALPHA = base.a;
	ALPHA_SCISSOR_THRESHOLD = alpha_cutoff;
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

// lilToon's toon edge: 0 below the border's blurred band, 1 above it.
float edge(float value, float border, float blur, float range) {
	float low = clamp(border - 0.5 * blur - range, 0.0, 1.0);
	float high = clamp(border + 0.5 * blur, 0.0, 1.0);
	return clamp((value - low) / max(high - low, 1e-4), 0.0, 1.0);
}

void light() {
#ifdef TERM
	vec3 diffuse_before = DIFFUSE_LIGHT;
	vec3 specular_before = SPECULAR_LIGHT;
	float band = 1.0;
#endif
	vec3 light = LIGHT_COLOR / PI * (LIGHT_IS_DIRECTIONAL ? 1.0 : ATTENUATION);
#ifdef AMBIENT_UNDER_CAP
	// Poiyomi's own light colour takes the ambient probe into the directional light, each weighed by its luminance
	// (the weights its monochrome takes), before the cap. Godot adds its ambient past the cap; it comes off the
	// diffuse light below.
	if (LIGHT_IS_DIRECTIONAL) {
		vec3 normal_light = light + avatar_ambient;
		float a = dot(avatar_ambient, monochrome_weights);
		float l = dot(normal_light, monochrome_weights);
		light = (avatar_ambient + normal_light) * (a * a + l * l) / max((a + l) * (a + l), 1e-8);
	}
#endif
	light = clamp(light, vec3(light_floor), vec3(light_cap));
	light = mix(light, vec3(dot(light, monochrome_weights)), monochrome);
	light = mix(light, vec3(1.0), unlit);
#ifdef CLEARCOAT
	{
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
#if defined(LAMBERT)
	DIFFUSE_LIGHT += light * max(dot(NORMAL, LIGHT), 0.0) * (LIGHT_IS_DIRECTIONAL ? ATTENUATION : 1.0);
#elif defined(SHADOW)
	float lambert = clamp(0.5 * dot(NORMAL, LIGHT) + 0.5, 0.0, 1.0);
	float cast = LIGHT_IS_DIRECTIONAL ? ATTENUATION : 1.0;
	float received = lambert * mix(1.0, cast, shadow_receive);
	float lit = mix(1.0, edge(received, shadow_border, shadow_blur, 0.0), shadow_strength);
	float edged = edge(received, shadow_border, shadow_blur, shadow_edge_range);
	vec3 dark = mix(shade, shade2, shadow2_color.a * (1.0 - edge(lambert * mix(1.0, cast, shadow2_receive), shadow2_border, shadow2_blur, 0.0)));
	// Godot multiplies DIFFUSE_LIGHT by ALBEDO, the lit colour; the shadow colour's share goes past it.
	dark = mix(min(dark, LIT_ALBEDO), LIT_ALBEDO, edged * shadow_edge_color);
	DIFFUSE_LIGHT += light * lit;
	SPECULAR_LIGHT += light * (1.0 - lit) * dark;
#ifdef TERM
	band = lit;
#endif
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
		vec3 lit_by = ramp_type == 0 ? mix(indirect * ramp_masks.x, direct, ramped)
			: ramp_type == 3 ? mix(clamp(direct * ramp_start_color, 0.0, 1.0), clamp(indirect * ramp_end_color * ramp_masks.x, 0.0, 1.0), smoothstep(ramp_gradient.x, ramp_gradient.y, 1.0 - map))
			: mix(ramped * direct * ramp_masks.x, direct, ramped);
		DIFFUSE_LIGHT += max(lit_by, vec3(ramp_floor)) - avatar_ambient;
#ifdef TERM
		band = ramped.r;
#endif
	} else {
		DIFFUSE_LIGHT += light * max(dot(NORMAL, LIGHT), 0.0);
	}
#elif defined(AMBIENT_UNDER_CAP)
	DIFFUSE_LIGHT += light - (LIGHT_IS_DIRECTIONAL ? avatar_ambient : vec3(0.0));
#else
	DIFFUSE_LIGHT += light;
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
