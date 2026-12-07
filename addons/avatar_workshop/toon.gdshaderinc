uniform vec4 base_color = vec4(1.0);
uniform sampler2D base_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
// Unity's tiling (xy) and offset (zw) of the base texture.
uniform vec4 uv_transform = vec4(1.0, 1.0, 0.0, 0.0);
uniform float alpha_offset = 0.0;
uniform float alpha_cutoff = 0.5;
uniform vec3 emission = vec3(0.0);
uniform sampler2D emission_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
// Godot's UV scale (xy) and offset (zw) of the emission texture.
uniform vec4 emission_uv = vec4(1.0, 1.0, 0.0, 0.0);
// The light colour each light gives, clamped to [floor, cap], greyed by monochrome and raised toward white by unlit.
uniform float light_floor = 0.0;
uniform float light_cap = 1.0;
uniform float monochrome = 0.0;
uniform vec3 monochrome_weights = vec3(0.333333);
uniform float unlit = 0.0;
uniform vec3 shadow_color = vec3(1.0);
uniform sampler2D shadow_texture : source_color, hint_default_transparent, filter_linear_mipmap, repeat_enable;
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
uniform sampler2D matcap_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
uniform vec4 matcap_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 matcap_color = vec4(1.0);
uniform float matcap_border = 0.43;
uniform float matcap_base_mix = 0.0;
// Poiyomi's replace, multiply, add and mixed shares.
uniform vec4 matcap_blend = vec4(0.0);
uniform float matcap_screen = 0.0;
uniform float matcap_emission = 0.0;
uniform sampler2D matcap_mask : hint_default_white, filter_linear_mipmap, repeat_enable;
uniform vec4 matcap_mask_channel = vec4(1.0, 0.0, 0.0, 0.0);
uniform vec4 matcap_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float matcap_mask_invert = 0.0;

#include "res://addons/avatar_workshop/square_root_blend.gdshaderinc"
#include "res://addons/avatar_workshop/sps.gdshaderinc"
#include "res://addons/avatar_workshop/particle_billboard.gdshaderinc"

varying vec3 shade;
varying vec3 shade2;

void vertex() {
#if defined(PARTICLE_BILLBOARD) || defined(PARTICLE_BILLBOARD_Y)
	particle_billboard(MODEL_MATRIX, VIEW_MATRIX, INV_VIEW_MATRIX, INSTANCE_CUSTOM.x, MODELVIEW_MATRIX, MODELVIEW_NORMAL_MATRIX);
#endif
#ifdef SPS
	sps_bend(VERTEX_ID, MODEL_MATRIX, VERTEX, NORMAL, TANGENT);
#endif
}

vec2 unity_space(vec2 uv, vec4 st) {
	vec2 s = vec2(uv.x, 1.0 - uv.y) * st.xy + st.zw;
	return vec2(s.x, 1.0 - s.y);
}

void fragment() {
	vec4 base = base_color * texture(base_texture, unity_space(UV, uv_transform));
	base.a = clamp(base.a + alpha_offset, 0.0, 1.0);
	EMISSION = emission * texture(emission_texture, UV * emission_uv.xy + emission_uv.zw).rgb;
#ifdef MATCAP
	vec2 st;
#ifdef MATCAP_TOP_PINCH
	vec3 up = normalize(mat3(VIEW_MATRIX) * vec3(0.0, 1.0, 0.0));
	up = normalize(up - VIEW * dot(VIEW, up));
	st = vec2(dot(normalize(cross(up, VIEW)), NORMAL), dot(up, NORMAL));
#else
	// Poiyomi's view-space normal without the skew off-centre views give it.
	vec3 detail = NORMAL * vec3(-1.0, -1.0, 1.0);
	vec3 across = VIEW * vec3(-1.0, -1.0, 1.0) + vec3(0.0, 0.0, 1.0);
	st = (across * dot(across, detail) / across.z - detail).xy;
#endif
	st = (st * matcap_border + 0.5) * matcap_st.xy + matcap_st.zw;
	vec4 matcap = texture(matcap_texture, vec2(st.x, 1.0 - st.y)) * matcap_color;
	matcap.rgb = mix(matcap.rgb, matcap.rgb * base.rgb, matcap_base_mix);
	float mask = dot(texture(matcap_mask, unity_space(UV, matcap_mask_st)), matcap_mask_channel);
	float share = mix(mask, 1.0 - mask, matcap_mask_invert) * matcap.a;
	base.rgb = mix(base.rgb, matcap.rgb, matcap_blend.x * share);
	base.rgb *= mix(vec3(1.0), matcap.rgb, matcap_blend.y * share);
	base.rgb += matcap.rgb * matcap_blend.z * share;
	base.rgb = mix(base.rgb, 1.0 - (1.0 - base.rgb) * (1.0 - matcap.rgb), matcap_screen * share);
	base.rgb = mix(base.rgb, base.rgb + base.rgb * matcap.rgb, matcap_blend.w * share);
	EMISSION += matcap.rgb * matcap_emission * share;
#endif
	ALBEDO = base.rgb;
#ifdef SHADOW
#ifdef SHADOW_OWN_ST
	vec4 tex = texture(shadow_texture, unity_space(UV, shadow_st));
#else
	vec4 tex = texture(shadow_texture, unity_space(UV, uv_transform));
#endif
	shade = mix(mix(base.rgb, tex.rgb, tex.a), base.rgb * mix(vec3(1.0), tex.rgb, tex.a), shadow_texture_tints) * shadow_color;
	shade = mix(shade, shade * base.rgb, shadow_main);
	shade2 = base.rgb * shadow2_color.rgb;
	shade2 = mix(shade2, shade2 * base.rgb, shadow_main);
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
}

// lilToon's toon edge: 0 below the border's blurred band, 1 above it.
float edge(float value, float border, float blur, float range) {
	float low = clamp(border - 0.5 * blur - range, 0.0, 1.0);
	float high = clamp(border + 0.5 * blur, 0.0, 1.0);
	return clamp((value - low) / max(high - low, 1e-4), 0.0, 1.0);
}

void light() {
	vec3 light = LIGHT_COLOR / PI * (LIGHT_IS_DIRECTIONAL ? 1.0 : ATTENUATION);
	light = clamp(light, vec3(light_floor), vec3(light_cap));
	light = mix(light, vec3(dot(light, monochrome_weights)), monochrome);
	light = mix(light, vec3(1.0), unlit);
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
	dark = mix(min(dark, ALBEDO), ALBEDO, edged * shadow_edge_color);
	DIFFUSE_LIGHT += light * lit;
	SPECULAR_LIGHT += light * (1.0 - lit) * dark;
#else
	DIFFUSE_LIGHT += light;
#endif
}
