// Follows square_root_blend.gdshaderinc, sps.gdshaderinc and particle_billboard.gdshaderinc in each shader toon.gd makes (RenderState.shader_material).
uniform vec4 base_color = vec4(1.0);
uniform sampler2D base_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
// Unity's tiling (xy) and offset (zw) of the base texture.
uniform vec4 uv_transform = vec4(1.0, 1.0, 0.0, 0.0);
uniform float alpha_offset = 0.0;
uniform float alpha_cutoff = 0.5;
uniform float dither_gradient = 0.1;
uniform float dither_bias = 0.0;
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
uniform float hue_shift = 0.0;
uniform float hue_shift_speed = 0.0;
// 0: OKLab, 1: HSV, between: a mix of the two.
uniform float hue_space = 0.0;
uniform float gamma = 1.0;
uniform float saturation = 0.0;
uniform float brightness = 0.0;
uniform sampler2D adjust_mask : hint_default_white, filter_linear_mipmap, repeat_enable;
uniform vec4 adjust_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform int rim_invert[2];
uniform float rim_power[2];
uniform float rim_width[2];
uniform float rim_sharpness[2];
// 0 add, 1 replace, 2 multiply, 3 mixed, 4 screen.
uniform int rim_mode[2];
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
uniform sampler2D rim0_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
uniform sampler2D rim1_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
uniform sampler2D rim0_mask : hint_default_white, filter_linear_mipmap, repeat_enable;
uniform sampler2D rim1_mask : hint_default_white, filter_linear_mipmap, repeat_enable;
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
uniform float outline_width = 0.0;
uniform float outline_fixed_share = 0.0;
uniform float outline_max_distance = 1.0;
uniform sampler2D outline_mask : hint_default_white, filter_linear_mipmap, repeat_enable;
uniform vec4 outline_mask_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 outline_mask_channel = vec4(1.0, 0.0, 0.0, 0.0);
uniform vec3 outline_color = vec3(1.0);
uniform float outline_tint_mix = 0.0;

varying vec3 shade;
varying vec3 shade2;

vec2 unity_space(vec2 uv, vec4 st) {
	vec2 s = vec2(uv.x, 1.0 - uv.y) * st.xy + st.zw;
	return vec2(s.x, 1.0 - s.y);
}

void vertex() {
#if defined(PARTICLE_BILLBOARD) || defined(PARTICLE_BILLBOARD_Y)
	particle_billboard(MODEL_MATRIX, VIEW_MATRIX, INV_VIEW_MATRIX, INSTANCE_CUSTOM.x, MODELVIEW_MATRIX, MODELVIEW_NORMAL_MATRIX);
#endif
#ifdef SPS
	sps_bend(VERTEX_ID, MODEL_MATRIX, VERTEX, NORMAL, TANGENT);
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

#ifdef HUE_SHIFT
// HUE_SET sets the hue to the shift instead of turning it.
vec3 hue_shifted(vec3 c, float shift) {
	vec3 lms = pow(max(mat3(vec3(0.4122214708, 0.2119034982, 0.0883024619), vec3(0.5363325363, 0.6806995451, 0.2817188376), vec3(0.0514459929, 0.1073969566, 0.6299787005)) * c, vec3(0.0)), vec3(1.0 / 3.0));
	vec3 lab = mat3(vec3(0.2104542553, 1.9779984951, 0.0259040371), vec3(0.7936177850, -2.4285922050, 0.7827717662), vec3(-0.0040720468, 0.4505937099, -0.8086757660)) * lms;
#ifdef HUE_SET
	lab.yz = vec2(length(lab.yz), 0.0);
	float select = 0.0;
#else
	float select = 1.0;
#endif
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
	return mix(from_oklab, rgb, clamp(hue_space, 0.0, 1.0));
}
#endif

#if defined(RIM0) || defined(RIM1)
void rim(int i, vec4 tex, vec4 mask, float facing, inout vec3 base, inout vec3 glow) {
	float m = dot(mask, rim_mask_channel[i]);
	m = rim_mask_invert[i] != 0 ? 1.0 - m : m;
	float v = pow(rim_invert[i] != 0 ? 1.0 - facing : facing, rim_power[i]) * mix(1.0, mask.a, rim_bias[i]);
	float width = mix(-0.05, 1.0, rim_width[i]);
	vec4 color = tex * rim_color[i];
	// Poiyomi weighs the rim by its colour's alpha twice, once through the tinted texture.
	float r = (1.0 - smoothstep(min(rim_sharpness[i], width), width, v)) * rim_color[i].a * color.a * m;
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
}
#endif

void fragment() {
	vec4 base = base_color * texture(base_texture, unity_space(UV, uv_transform));
#ifdef COLOR_ADJUST
	vec4 adjust = texture(adjust_mask, unity_space(UV, adjust_mask_st));
#ifdef HUE_SHIFT
	// Unity's _Time.x is seconds over 20.
	float turn = hue_shift + hue_shift_speed * TIME / 20.0;
#ifdef HUE_OFFSET
	base.rgb = hue_shifted(base.rgb, fract(turn - (1.0 - adjust.r)));
#else
	base.rgb = mix(base.rgb, hue_shifted(base.rgb, turn), adjust.r);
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
	// Unity counts screen pixels up from the bottom.
	ivec2 cell = ivec2(int(FRAGCOORD.x), int(VIEWPORT_SIZE.y - FRAGCOORD.y)) % 8;
	base.a = clamp(base.a - (BAYER[cell.y * 8 + cell.x] - dither_bias) * (1.0 - base.a) * dither_gradient, 0.0, 1.0);
#endif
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
#ifdef RIM0
	rim(0, texture(rim0_texture, unity_space(UV, rim_texture_st[0])), texture(rim0_mask, unity_space(UV, rim_mask_st[0])), abs(dot(VIEW, NORMAL)), base.rgb, EMISSION);
#endif
#ifdef RIM1
	rim(1, texture(rim1_texture, unity_space(UV, rim_texture_st[1])), texture(rim1_mask, unity_space(UV, rim_mask_st[1])), abs(dot(VIEW, NORMAL)), base.rgb, EMISSION);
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
