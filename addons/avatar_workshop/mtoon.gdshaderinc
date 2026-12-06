uniform vec4 base_color = vec4(1.0);
uniform sampler2D base_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
// Unity's tiling (xy) and offset (zw) of the base texture.
uniform vec4 uv_transform = vec4(1.0, 1.0, 0.0, 0.0);
uniform float alpha_cutoff = 0.5;
uniform vec3 shade_color = vec3(0.0);
uniform sampler2D shade_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
uniform float shading_shift = 0.0;
uniform float shading_toony = 0.9;
uniform sampler2D shift_texture : hint_default_black, filter_linear_mipmap, repeat_enable;
uniform float shift_texture_scale = 1.0;
uniform sampler2D normal_texture : hint_normal, filter_linear_mipmap, repeat_enable;
uniform float normal_scale = 1.0;
uniform vec3 emissive = vec3(0.0);
uniform sampler2D emissive_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
uniform vec3 rim_color = vec3(0.0);
uniform float rim_lighting_mix = 1.0;
uniform float rim_fresnel_power = 5.0;
uniform float rim_lift = 0.0;
uniform sampler2D rim_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
uniform vec3 matcap_color = vec3(1.0);
uniform sampler2D matcap_texture : source_color, hint_default_black, filter_linear_mipmap, repeat_disable;
uniform vec3 outline_color = vec3(0.0);
uniform float outline_width = 0.0;
uniform float outline_lighting_mix = 1.0;
uniform float outline_screen_scale = 2.0;
uniform float outline_screen_max_distance = 0.0;
uniform float outline_screen_fade = 2.0;
uniform sampler2D outline_width_texture : hint_default_white, filter_linear, repeat_enable;
uniform sampler2D uv_animation_mask : hint_default_white, filter_linear, repeat_enable;
// Scroll x and y in Unity's UV space per second, rotation in turns per second.
uniform vec3 uv_animation_speed = vec3(0.0);

#ifdef V0
#define MASK_CHANNEL r
#else
#define MASK_CHANNEL b
#endif

// A mesh UV through the base texture's Unity tiling and offset, back in Godot's space.
vec2 unity_uv(vec2 uv) {
	vec2 st = vec2(uv.x, 1.0 - uv.y) * uv_transform.xy + uv_transform.zw;
	return vec2(st.x, 1.0 - st.y);
}

#ifdef SQUARE_ROOT_BLEND
// The scene buffer holds the square root of linear light, so the blend mixes square roots, where UniVRM mixes linear
// light: a colour s at alpha a over d should store √(a·s + (1 - a)·d). Fitted by least squares as a line in the stored
// value √d over 0-1, its slope is the share of the buffer kept, one for all channels (luminance-weighted) as blending
// has one alpha, and each channel's intercept is what the colour, scaled by rgb, adds under premultiplied blending.
// Exact for black layers. s is the unlit colour, as light() alone sees the lit one; the scale applies to the lit one.
vec4 square_root_blend(vec3 s, float a) {
	vec3 c = max(a * s, vec3(1e-6));
	float k = max(1.0 - a, 1e-6);
	vec3 mean = 0.5 * (sqrt(c + k) + c / sqrt(k) * asinh(sqrt(k / c)));
	// ((c + k)^1.5 - c^1.5) / 3k without the difference, which an opaque texel's k near 0 would cancel away.
	vec3 moment = (2.0 * c + k + sqrt(c * (c + k))) / (3.0 * (sqrt(c + k) + sqrt(c)));
	float kept = clamp(dot(12.0 * moment - 6.0 * mean, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
	vec3 intercept = max(mean - 0.5 * kept, vec3(0.0));
	return vec4(min(intercept * intercept / max(s, vec3(1e-4)), vec3(1.0)), 1.0 - kept);
}
#endif

#include "res://addons/avatar_workshop/sps.gdshaderinc"

varying vec3 shade;
varying float shift;
varying vec3 lit_rim;
varying vec3 normal;

void vertex() {
#ifdef SPS
	sps_bend(VERTEX_ID, MODEL_MATRIX, VERTEX, NORMAL, TANGENT);
#endif
#ifdef OUTLINE
	float width = outline_width;
#ifdef OUTLINE_TEXTURE
#ifdef V0
	width *= textureLod(outline_width_texture, unity_uv(UV), 0.0).r;
#else
	width *= textureLod(outline_width_texture, UV, 0.0).g;
#endif
#endif
#ifdef OUTLINE_SCREEN
	// UniVRM's clip-space offset: a share of the view's height, kept from growing past a distance.
	vec4 clip = PROJECTION_MATRIX * (MODELVIEW_MATRIX * vec4(VERTEX, 1.0));
	vec3 n = normalize(mat3(MODELVIEW_MATRIX) * NORMAL);
	vec2 across = normalize((PROJECTION_MATRIX * vec4(n, 0.0)).xy);
	across.x *= abs(PROJECTION_MATRIX[0][0] / PROJECTION_MATRIX[1][1]);
	float reach = outline_screen_max_distance > 0.0 ? outline_screen_max_distance : abs(PROJECTION_MATRIX[1][1]);
	clip.xy += across * outline_screen_scale * width * min(clip.w, reach) * clamp(1.0 - pow(abs(n.z), outline_screen_fade), 0.0, 1.0);
	POSITION = clip;
#else
	// A world width keeps its length however the model is scaled.
	VERTEX += NORMAL * width / length(mat3(MODEL_MATRIX) * NORMAL);
#endif
#endif
}

void fragment() {
	vec2 st = vec2(UV.x, 1.0 - UV.y) * uv_transform.xy + uv_transform.zw;
#ifdef UV_ANIMATION
	float time = TIME * texture(uv_animation_mask, vec2(st.x, 1.0 - st.y)).MASK_CHANNEL;
	st += uv_animation_speed.xy * time;
	float turn = 6.28318530718 * fract(uv_animation_speed.z * time);
	st = mat2(vec2(cos(turn), sin(turn)), vec2(-sin(turn), cos(turn))) * (st - 0.5) + 0.5;
#endif
	vec2 uv = vec2(st.x, 1.0 - st.y);
#ifdef OUTLINE
	vec3 tint = outline_color * outline_lighting_mix;
#else
	vec3 tint = vec3(1.0);
#endif
	vec4 base = base_color * texture(base_texture, uv);
	shade = shade_color * texture(shade_texture, uv).rgb * tint;
	shift = shading_shift;
#ifdef SHIFT_TEXTURE
	shift += texture(shift_texture, uv).r * shift_texture_scale;
#endif
	normal = NORMAL;
#ifdef NORMAL_TEXTURE
	vec3 m = texture(normal_texture, uv).xyz * 2.0 - 1.0;
	m.xy *= normal_scale;
	normal = normalize(TANGENT * m.x + BINORMAL * m.y + NORMAL * m.z);
#endif
#ifdef OUTLINE
	normal = -normal;
#endif
	vec3 rim = rim_color * pow(clamp(1.0 - dot(normal, VIEW) + rim_lift, 0.0, 1.0), rim_fresnel_power);
#ifdef MATCAP
	vec3 x = normalize(vec3(VIEW.z, 0.0, -VIEW.x));
	vec3 y = cross(VIEW, x);
	rim += matcap_color * texture(matcap_texture, 0.5 + 0.5 * vec2(dot(x, normal), -dot(y, normal))).rgb;
#endif
#ifdef RIM_TEXTURE
	rim *= texture(rim_texture, uv).rgb;
#endif
	lit_rim = rim * rim_lighting_mix * tint;
	ALBEDO = base.rgb * tint;
	EMISSION = (emissive * texture(emissive_texture, uv).rgb + rim * (1.0 - rim_lighting_mix)) * tint;
#ifdef OUTLINE
	EMISSION += outline_color * (1.0 - outline_lighting_mix);
#endif
	NORMAL = normal;
	ROUGHNESS = 1.0;
	METALLIC = 0.0;
	SPECULAR = 0.0;
#if defined(SQUARE_ROOT_BLEND)
	vec4 fit = square_root_blend(ALBEDO + EMISSION, base.a);
	ALBEDO *= fit.rgb;
	EMISSION *= fit.rgb;
	shade *= fit.rgb;
	lit_rim *= fit.rgb;
	ALPHA = fit.a;
#elif defined(BLEND)
	ALPHA = base.a;
#elif defined(CUTOUT)
	ALPHA = base.a;
	ALPHA_SCISSOR_THRESHOLD = alpha_cutoff;
#endif
}

void light() {
	vec3 light = LIGHT_COLOR / PI;
	float shading = clamp((dot(normal, LIGHT) + shift + 1.0 - shading_toony) / max(2.0 - 2.0 * shading_toony, 1e-5), 0.0, 1.0);
	if (LIGHT_IS_DIRECTIONAL) {
		shading *= ATTENUATION;
	} else {
		light *= ATTENUATION;
	}
	// Godot multiplies DIFFUSE_LIGHT by ALBEDO, the lit colour; the shade colour's share goes past it.
	DIFFUSE_LIGHT += light * shading;
	SPECULAR_LIGHT += light * ((1.0 - shading) * shade + lit_rim);
}
