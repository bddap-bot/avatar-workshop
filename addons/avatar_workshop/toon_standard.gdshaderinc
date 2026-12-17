// Included after square_root_blend, sps, particle_billboard and unity_space (toon_standard.gd's INCLUDES), whose functions it calls.
uniform vec4 base_color = vec4(1.0);
uniform sampler2D base_texture : source_color, hint_default_white, FILTER_base_texture, repeat_enable;
uniform vec4 uv_transform = vec4(1.0, 1.0, 0.0, 0.0);
uniform bool vertex_color = false;
#ifdef RAMP_SRGB
uniform sampler2D ramp : source_color, hint_default_white, FILTER_ramp, repeat_disable;
#else
uniform sampler2D ramp : hint_default_white, FILTER_ramp, repeat_disable;
#endif
uniform vec4 ramp_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float shadow_boost = 0.0;
uniform float shadow_albedo = 0.5;
uniform float min_brightness = 0.0;
uniform bool limit_brightness = true;
uniform vec3 emission = vec3(0.0);
uniform sampler2D emission_texture : source_color, hint_default_white, FILTER_emission_texture, repeat_enable;
uniform vec4 emission_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform int emission_uv = 0;
uniform sampler2D normal_texture : hint_normal, FILTER_normal_texture, repeat_enable;
uniform vec4 normal_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float normal_scale = 1.0;
uniform sampler2D occlusion_texture : hint_default_white, FILTER_occlusion_texture, repeat_enable;
uniform vec4 occlusion_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 occlusion_channel = vec4(0.0, 1.0, 0.0, 0.0);
uniform float occlusion_strength = 1.0;
uniform sampler2D matcap_texture : source_color, hint_default_white, FILTER_matcap_texture, repeat_enable;
uniform sampler2D matcap_mask : hint_default_white, FILTER_matcap_mask, repeat_enable;
uniform vec4 matcap_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 matcap_mask_channel = vec4(1.0, 0.0, 0.0, 0.0);
uniform int matcap_type = 0;
uniform float matcap_strength = 1.0;
uniform vec3 rim_color = vec3(1.0);
uniform float rim_albedo_tint = 0.0;
uniform float rim_intensity = 0.5;
uniform float rim_range = 0.7;
uniform float rim_sharpness = 0.1;
uniform bool rim_environmental = false;
uniform sampler2D detail_mask : hint_default_white, FILTER_detail_mask, repeat_enable;
uniform vec4 detail_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 detail_mask_channel = vec4(0.0, 0.0, 0.0, 1.0);
uniform sampler2D detail_texture : source_color, hint_default_transparent, FILTER_detail_texture, repeat_enable;
uniform vec4 detail_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform sampler2D detail_normal_texture : hint_normal, FILTER_detail_normal_texture, repeat_enable;
uniform vec4 detail_normal_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform float detail_normal_scale = 1.0;
uniform int detail_mode = 0;
uniform int detail_uv = 0;
uniform float hue_shift = 0.0;
uniform float detail_hue_shift = 0.0;
uniform float emission_hue_shift = 0.0;
uniform sampler2D hue_shift_mask : hint_default_white, FILTER_hue_shift_mask, repeat_enable;
uniform vec4 hue_shift_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 hue_shift_mask_channel = vec4(0.0, 1.0, 0.0, 0.0);
uniform sampler2D color_mask : hint_default_transparent, FILTER_color_mask, repeat_enable;
uniform vec4 color_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 color_mask_colors[4];
uniform vec4 color_mask_emission = vec4(0.0);
uniform int color_mask_mode = 0;
global uniform vec3 avatar_ambient;

varying float occlusion;
varying vec3 rim_light;
varying vec3 lit_normal;
// The albedo other lights than the directional one take: Unity adds an additive matcap in its base pass alone.
varying vec3 added_albedo;
// Unity adds its minimum brightness in every pass, of the albedo before the matcap.
varying vec3 base_albedo;

// Unity's linear-space unity_ColorSpaceDouble.
const float COLOR_SPACE_DOUBLE = 4.59479380;

void vertex() {
#if defined(PARTICLE_BILLBOARD) || defined(PARTICLE_BILLBOARD_Y)
	particle_billboard(MODEL_MATRIX, VIEW_MATRIX, INV_VIEW_MATRIX, INSTANCE_CUSTOM.x, MODELVIEW_MATRIX, MODELVIEW_NORMAL_MATRIX);
#endif
#ifdef SPS
	sps_bend(VERTEX_ID, MODEL_MATRIX, VERTEX, NORMAL, TANGENT);
#endif
}

vec3 hued(vec3 c, float angle, float mask) {
	if (angle == 0.0) {
		return c;
	}
	const vec3 k = vec3(0.57735);
	vec3 turned = c * cos(angle) + cross(k, c) * sin(angle) + k * dot(k, c) * (1.0 - cos(angle));
	return mix(c, turned, mask);
}

vec3 unpacked(vec4 texel, float scale) {
	vec2 xy = (texel.xy * 2.0 - 1.0) * scale;
	return vec3(xy, sqrt(1.0 - clamp(dot(xy, xy), 0.0, 1.0)));
}

vec3 diffuse(vec3 albedo, vec3 bright, vec3 light, float attenuation, vec3 ambient) {
	vec3 lit = mix(albedo * shadow_albedo * attenuation, vec3(1.0), bright) * light + ambient;
	return limit_brightness ? clamp(lit, 0.0, 1.0) : lit;
}

void fragment() {
	vec2 uvs[2] = vec2[](UV, UV2);
	vec4 albedo = base_color * aw_sample(base_texture, SAMPLING_base_texture, unity_space(UV, uv_transform));
	if (vertex_color) {
		albedo.rgb *= COLOR.rgb;
	}
#ifdef HUE_SHIFT
	float hue_mask = dot(aw_sample(hue_shift_mask, SAMPLING_hue_shift_mask, unity_space(UV, hue_shift_mask_st)), hue_shift_mask_channel);
	albedo.rgb = hued(albedo.rgb, hue_shift, hue_mask);
#endif
	vec3 glow = aw_sample(emission_texture, SAMPLING_emission_texture, unity_space(uvs[emission_uv], emission_texture_st)).rgb * emission;
#ifdef HUE_SHIFT
	glow = hued(glow, emission_hue_shift, hue_mask);
#endif
#ifdef COLOR_MASK
	vec4 masks = aw_sample(color_mask, SAMPLING_color_mask, unity_space(UV, color_mask_st));
	float grey = dot(albedo.rgb, vec3(0.3, 0.59, 0.11));
	for (int i = 0; i < 4; i++) {
		if (color_mask_mode == 0) {
			albedo.rgb = mix(albedo.rgb, grey * color_mask_colors[i].rgb, masks[i] * color_mask_colors[i].a);
		} else if (color_mask_mode == 1) {
			albedo.rgb = mix(albedo.rgb, min(vec3(1.0), grey + color_mask_colors[i].rgb), masks[i] * color_mask_colors[i].a);
		}
		glow += color_mask_colors[i].rgb * masks[i] * color_mask_emission[i];
	}
#endif
	occlusion = 1.0;
#ifdef OCCLUSION
	occlusion = mix(1.0, dot(aw_sample(occlusion_texture, SAMPLING_occlusion_texture, unity_space(UV, occlusion_texture_st)), occlusion_channel), occlusion_strength);
#endif
	vec3 bump = vec3(0.0, 0.0, 1.0);
#ifdef NORMAL_TEXTURE
	bump = unpacked(aw_sample(normal_texture, SAMPLING_normal_texture, unity_space(UV, normal_texture_st)), normal_scale);
#endif
#ifdef DETAIL
	float detail = dot(aw_sample(detail_mask, SAMPLING_detail_mask, unity_space(UV, detail_mask_st)), detail_mask_channel);
	vec4 detail_texel = aw_sample(detail_texture, SAMPLING_detail_texture, unity_space(uvs[detail_uv], detail_texture_st));
#ifdef HUE_SHIFT
	detail_texel.rgb = hued(detail_texel.rgb, detail_hue_shift, hue_mask);
#endif
#ifdef NORMAL_TEXTURE
	vec3 detail_bump = unpacked(aw_sample(detail_normal_texture, SAMPLING_detail_normal_texture, unity_space(uvs[detail_uv], detail_normal_texture_st)), detail_normal_scale * detail);
	bump = normalize(vec3(bump.xy + detail_bump.xy, bump.z * detail_bump.z));
#endif
	if (detail_mode == 0) {
		albedo.rgb = mix(albedo.rgb, detail_texel.rgb, detail_texel.a * detail);
	} else if (detail_mode == 1) {
		albedo.rgb += detail_texel.rgb * detail;
	} else if (detail_mode == 2) {
		albedo.rgb *= mix(vec3(1.0), detail_texel.rgb, detail);
	} else if (detail_mode == 3) {
		albedo.rgb *= mix(vec3(1.0), detail_texel.rgb * COLOR_SPACE_DOUBLE, detail);
	}
#endif
	// Unity negates a back face's whole tangent-space normal. Godot turns a back face's NORMAL alone, and only where
	// both faces draw: culling front faces, it turns none.
#ifdef CULL_FRONT
	lit_normal = -normalize(TANGENT * bump.x + BINORMAL * bump.y + NORMAL * bump.z);
#else
	lit_normal = normalize((FRONT_FACING ? 1.0 : -1.0) * (TANGENT * bump.x + BINORMAL * bump.y) + NORMAL * bump.z);
#endif
	vec3 lit = albedo.rgb;
	added_albedo = lit;
	base_albedo = lit;
#ifdef MATCAP
	// VRChat's matcap UV about world up. Godot's axes mirror Unity's X, which turns the right vector a cross product
	// makes: cross(up, view) here is Unity's cross(view, up).
	vec3 view = (INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz;
	vec3 n = (INV_VIEW_MATRIX * vec4(lit_normal, 0.0)).xyz;
	vec3 up = normalize(vec3(0.0, 1.0, 0.0) - view * view.y);
	vec3 right = normalize(cross(up, view));
	vec2 st = vec2(dot(right, n), dot(up, n)) * 0.5 + 0.5;
	vec3 matcap = aw_sample(matcap_texture, SAMPLING_matcap_texture, vec2(st.x, 1.0 - st.y)).rgb;
	float strength = matcap_strength * dot(aw_sample(matcap_mask, SAMPLING_matcap_mask, unity_space(UV, matcap_mask_st)), matcap_mask_channel);
	if (matcap_type == 0) {
		lit += matcap * strength;
	} else if (matcap_type == 1) {
		lit *= mix(vec3(1.0), matcap, strength);
		added_albedo = lit;
	}
#endif
	ALBEDO = lit;
	AO = occlusion;
	EMISSION = glow + min_brightness * albedo.rgb;
#ifdef RIM
	float rim = smoothstep(rim_range - rim_sharpness, rim_range + rim_sharpness, clamp(1.0 - abs(dot(VIEW, lit_normal)), 0.0, 1.0));
	rim_light = rim * rim_intensity * rim_color * mix(vec3(1.0), albedo.rgb, rim_albedo_tint);
	// An environmental rim takes the ambient light here and the light's colour in light().
	EMISSION += rim_light * (rim_environmental ? avatar_ambient * occlusion : vec3(1.0));
#endif
	NORMAL = lit_normal;
	ROUGHNESS = 1.0;
	METALLIC = 0.0;
	SPECULAR = 0.0;
}

void light() {
	vec3 light = LIGHT_COLOR / PI;
	float ndl = 0.5 * dot(lit_normal, LIGHT) + 0.5;
	vec3 ramped = textureLod(ramp, unity_space(vec2(ndl, 0.5), ramp_st), 0.0).rgb;
	if (LIGHT_IS_DIRECTIONAL) {
		// Toon Standard receives no shadows, so its directional light's attenuation is 1. Godot adds the ambient
		// light times the albedo and AO itself; the clamp takes it in, so it comes back off.
		vec3 ambient = avatar_ambient * occlusion;
		DIFFUSE_LIGHT += diffuse(ALBEDO, min(vec3(1.0), ramped * occlusion + shadow_boost), light, 1.0, ambient) - ambient;
#ifdef RIM
		if (rim_environmental) {
			SPECULAR_LIGHT += rim_light * light;
		}
#endif
	} else {
		vec3 bright = min(vec3(1.0), ramped * ATTENUATION * occlusion + shadow_boost * ATTENUATION);
		SPECULAR_LIGHT += added_albedo * diffuse(added_albedo, bright, light, ATTENUATION, vec3(0.0)) + min_brightness * base_albedo;
	}
}
