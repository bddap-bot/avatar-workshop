// Follows square_root_blend.gdshaderinc, sps.gdshaderinc, particle_billboard.gdshaderinc and unity_space.gdshaderinc in each shader mtoon.gd makes (RenderState.shader_material).
uniform vec4 base_color = vec4(1.0);
uniform sampler2D base_texture : source_color, hint_default_white, FILTER_base_texture, repeat_enable;
// Unity's tiling (xy) and offset (zw) of the base texture.
uniform vec4 uv_transform = vec4(1.0, 1.0, 0.0, 0.0);
uniform float alpha_cutoff = 0.5;
uniform vec3 shade_color = vec3(0.0);
uniform sampler2D shade_texture : source_color, hint_default_white, FILTER_shade_texture, repeat_enable;
uniform float shading_shift = 0.0;
uniform float shading_toony = 0.9;
uniform sampler2D shift_texture : hint_default_black, FILTER_shift_texture, repeat_enable;
uniform float shift_texture_scale = 1.0;
uniform sampler2D normal_texture : hint_normal, FILTER_normal_texture, repeat_enable;
uniform float normal_scale = 1.0;
uniform vec3 emissive = vec3(0.0);
uniform sampler2D emissive_texture : source_color, hint_default_white, FILTER_emissive_texture, repeat_enable;
uniform vec3 rim_color = vec3(0.0);
uniform float rim_lighting_mix = 1.0;
uniform float rim_fresnel_power = 5.0;
uniform float rim_lift = 0.0;
uniform sampler2D rim_texture : source_color, hint_default_white, FILTER_rim_texture, repeat_enable;
uniform vec3 matcap_color = vec3(1.0);
uniform sampler2D matcap_texture : source_color, hint_default_black, FILTER_matcap_texture, repeat_disable;
uniform vec3 outline_color = vec3(0.0);
uniform float outline_width = 0.0;
uniform float outline_lighting_mix = 1.0;
uniform float outline_screen_scale = 2.0;
uniform float outline_screen_max_distance = 0.0;
uniform float outline_screen_fade = 2.0;
uniform sampler2D outline_width_texture : hint_default_white, FILTER_outline_width_texture, repeat_enable;
uniform sampler2D uv_animation_mask : hint_default_white, FILTER_uv_animation_mask, repeat_enable;
// Scroll x and y in Unity's UV space per second, rotation in turns per second.
uniform vec3 uv_animation_speed = vec3(0.0);

#ifdef V0
#define MASK_CHANNEL r
#else
#define MASK_CHANNEL b
#endif

varying vec3 shade;
varying float shift;
varying vec3 lit_rim;
varying vec3 normal;

void vertex() {
#if defined(PARTICLE_BILLBOARD) || defined(PARTICLE_BILLBOARD_Y)
	particle_billboard(MODEL_MATRIX, VIEW_MATRIX, INV_VIEW_MATRIX, INSTANCE_CUSTOM.x, MODELVIEW_MATRIX, MODELVIEW_NORMAL_MATRIX);
#endif
#ifdef SPS
	sps_bend(VERTEX_ID, MODEL_MATRIX, VERTEX, NORMAL, TANGENT);
#endif
#ifdef OUTLINE
	float width = outline_width;
#ifdef OUTLINE_TEXTURE
#ifdef V0
	width *= textureLod(outline_width_texture, unity_space(UV, uv_transform), 0.0).r;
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
	float time = CLOCK * aw_sample(uv_animation_mask, SAMPLING_uv_animation_mask, vec2(st.x, 1.0 - st.y)).MASK_CHANNEL;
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
	vec4 base = base_color * aw_sample(base_texture, SAMPLING_base_texture, uv);
	shade = shade_color * aw_sample(shade_texture, SAMPLING_shade_texture, uv).rgb * tint;
	shift = shading_shift;
#ifdef SHIFT_TEXTURE
	shift += aw_sample(shift_texture, SAMPLING_shift_texture, uv).r * shift_texture_scale;
#endif
	normal = NORMAL;
#ifdef NORMAL_TEXTURE
	vec3 m = aw_sample(normal_texture, SAMPLING_normal_texture, uv).xyz * 2.0 - 1.0;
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
	rim += matcap_color * aw_sample(matcap_texture, SAMPLING_matcap_texture, 0.5 + 0.5 * vec2(dot(x, normal), -dot(y, normal))).rgb;
#endif
#ifdef RIM_TEXTURE
	rim *= aw_sample(rim_texture, SAMPLING_rim_texture, uv).rgb;
#endif
	lit_rim = rim * rim_lighting_mix * tint;
	ALBEDO = base.rgb * tint;
	EMISSION = (emissive * aw_sample(emissive_texture, SAMPLING_emissive_texture, uv).rgb + rim * (1.0 - rim_lighting_mix)) * tint;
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
