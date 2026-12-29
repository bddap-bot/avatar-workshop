// Both shaders' toon edge: 0 below the border's blurred band, 1 above it, the band reaching `range` further down and
// widened by `widen`.
float edge(float value, float border, float blur, float range, float widen) {
	float low = clamp(border - 0.5 * blur - range, 0.0, 1.0);
	float high = clamp(border + 0.5 * blur, 0.0, 1.0);
	return clamp((value - low) / clamp(high - low + widen, 1e-5, 1.0), 0.0, 1.0);
}

#if defined(SURFACE) || defined(LIL_REFLECTION)
// Both shaders' GGX highlight, its roughness `r` squared from the perceptual one.
float ggx_highlight(float ndl, float ndv, float ndh, float r) {
	if (ndl <= 0.0) {
		return 0.0;
	}
	float visible = 0.5 / (ndl * (ndv * (1.0 - r) + r) + ndv * (ndl * (1.0 - r) + r) + 1e-5);
	float d = (ndh * r * r - ndh) * ndh + 1.0;
	return visible * r * r / (d * d + 1e-7) * max(0.00001, ndl);
}
#endif

#ifdef LILTOON
// lilToon's lit colour as its forward pass draws it (lil_pass_forward_normal.hlsl): each light's shading, then the
// layers it blends over the lit colour. toon.gdshaderinc fills the varyings in fragment() and calls lil_lit in light().

// Whether a back face keeps its normal turned toward the view.
uniform bool lil_flip_normal = false;
uniform float lil_aa = 1.0;
// How far each layer turns from the mesh's normal to the normal map's.
uniform vec2 lil_shadow_normal = vec2(1.0);
uniform sampler2D lil_layer_texture : source_color, hint_default_white, FILTER_lil_layer_texture, repeat_enable;
uniform sampler2D lil_layer_mask : SRGB_lil_layer_mask hint_default_white, FILTER_lil_layer_mask, repeat_enable;
uniform vec4 lil_layer_st = vec4(1.0, 1.0, 0.0, 0.0);
// Scroll (xy), turn (z) and turning speed (w).
uniform vec4 lil_layer_turn = vec4(0.0);
uniform vec4 lil_layer_color = vec4(1.0);
uniform float lil_layer_lighting = 1.0;
// Its UV set, blend mode, alpha mode and hidden faces (1 front, 2 back).
uniform ivec4 lil_layer_modes = ivec4(0);
uniform bool lil_layer_decal = false;
uniform vec4 lil_rim_shade_color = vec4(0.5, 0.5, 0.5, 1.0);
// Normal strength, border, blur and fresnel power.
uniform vec4 lil_rim_shade_edge = vec4(1.0, 0.5, 1.0, 1.0);
uniform sampler2D lil_rim_shade_mask : SRGB_lil_rim_shade_mask hint_default_white, FILTER_lil_rim_shade_mask, repeat_enable;
// Smoothness, metallic, reflectance and GSAA strength.
uniform vec4 lil_surface = vec4(1.0, 0.0, 0.04, 0.0);
uniform sampler2D lil_smoothness_texture : SRGB_lil_smoothness_texture hint_default_white, FILTER_lil_smoothness_texture, repeat_enable;
uniform vec4 lil_smoothness_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform sampler2D lil_metallic_texture : SRGB_lil_metallic_texture hint_default_white, FILTER_lil_metallic_texture, repeat_enable;
uniform vec4 lil_metallic_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
uniform vec4 lil_reflection_color = vec4(1.0);
uniform sampler2D lil_reflection_texture : source_color, hint_default_white, FILTER_lil_reflection_texture, repeat_enable;
uniform vec4 lil_reflection_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
// Normal strength, border and blur of its specular highlight.
uniform vec3 lil_specular_edge = vec3(1.0, 0.5, 0.0);
// Whether the directional light and the others give a highlight, whether it is toon, and its blend mode.
uniform ivec4 lil_specular_modes = ivec4(1, 1, 1, 1);
uniform bool lil_reflection_fades = true;
uniform sampler2D lil_matcap0_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
uniform sampler2D lil_matcap1_texture : source_color, hint_default_white, filter_linear_mipmap, repeat_enable;
uniform sampler2D lil_matcap0_mask : SRGB_lil_matcap0_mask hint_default_white, FILTER_lil_matcap0_mask, repeat_enable;
uniform sampler2D lil_matcap1_mask : SRGB_lil_matcap1_mask hint_default_white, FILTER_lil_matcap1_mask, repeat_enable;
uniform vec4 lil_matcap_st[2];
uniform vec4 lil_matcap_mask_st[2];
uniform vec4 lil_matcap_color[2];
// Blend, main colour's share, lighting and shadow mask.
uniform vec4 lil_matcap_shares[2];
uniform float lil_matcap_normal[2];
uniform float lil_matcap_lod[2];
uniform int lil_matcap_blend[2];
// Upright whatever the camera's roll, seen along the view rather than the camera's axis, faded by the surface's alpha,
// hidden on back faces: one bit each.
uniform int lil_matcap_flags[2];
uniform vec4 lil_rim_color = vec4(1.0);
uniform vec4 lil_rim_indirect_color = vec4(1.0);
uniform sampler2D lil_rim_texture : source_color, hint_default_white, FILTER_lil_rim_texture, repeat_enable;
uniform vec4 lil_rim_texture_st = vec4(1.0, 1.0, 0.0, 0.0);
// Normal strength, border, blur and fresnel power.
uniform vec4 lil_rim_edge = vec4(1.0, 0.5, 0.65, 3.5);
// Main colour's share, lighting, shadow mask and the light direction's strength.
uniform vec4 lil_rim_shares = vec4(0.0, 1.0, 0.5, 0.0);
// The direct and indirect ranges, the indirect border and blur.
uniform vec4 lil_rim_direction = vec4(0.0, 0.0, 0.5, 0.1);
uniform int lil_rim_blend = 1;
uniform bool lil_rim_fades = true;
uniform bool lil_rim_back_hidden = true;
#ifdef OUTLINE
uniform vec3 lil_outline_color = vec3(1.0);
uniform vec4 lil_outline_lit_color = vec4(0.0);
// Its facing to the light's scale and offset, whether shadows fall on it, and whether it tints the line's texture.
uniform vec4 lil_outline_lit = vec4(10.0, -8.0, 0.0, 0.0);
uniform float lil_outline_lighting = 1.0;
uniform bool lil_outline_squared = false;
#endif
varying vec4 lil_mesh_normal_alpha;
varying vec4 lil_normal_front;
#define lil_mesh_normal lil_mesh_normal_alpha.xyz
#define lil_alpha lil_mesh_normal_alpha.w
#define lil_normal lil_normal_front.xyz
#define lil_front lil_normal_front.w
#ifdef LIL_LAYER
varying vec4 lil_layer;
#endif
#ifdef LIL_RIM_SHADE
varying float lil_rim_shaded;
#endif
#ifdef LIL_REFLECTION
// Its colour, then the smoothness and the metallic share.
varying vec4 lil_reflected;
varying vec2 lil_polish;
#endif
#ifdef LIL_MATCAP0
varying vec4 lil_matcap0;
varying vec3 lil_matcap0_share;
#endif
#ifdef LIL_MATCAP1
varying vec4 lil_matcap1;
varying vec3 lil_matcap1_share;
#endif
#ifdef LIL_RIM
varying vec4 lil_rim_tint;
#endif

// lilBlendColor: 0 replaces, 1 adds, 2 screens, 3 multiplies.
vec3 lil_blend(vec3 under, vec3 over, vec3 share, int mode) {
	vec3 c = mode == 0 ? over : mode == 1 ? under + over : mode == 2 ? max(under + over - under * over, under) : under * over;
	return mix(under, c, share);
}

// lilTooningScale, its band widened to a pixel.
float lil_edge(float value, float border, float blur, float range) {
	return edge(value, border, blur, range, fwidth(value) * lil_aa);
}

#ifdef LIL_LAYER
// lilToon's UVs of its second colour layer, in Unity's texture space.
vec2 lil_layer_space(vec2 uv, float time) {
	vec4 st = lil_layer_st + vec4(0.0, 0.0, lil_layer_turn.xy) * time;
	float a = lil_layer_turn.z + lil_layer_turn.w * time;
	vec2 d = uv - 0.5;
	return (vec2(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) + 0.5) * st.xy + st.zw;
}
#endif

#if defined(LIL_MATCAP0) || defined(LIL_MATCAP1)
// lilCalcMatCapUV over the view-space normal, `up` the world's up in view space, in Unity's texture space.
vec2 lil_matcap_uv(int i, vec3 view, vec3 up) {
	vec3 n = normalize(mix(lil_mesh_normal, lil_normal, lil_matcap_normal[i]));
	vec3 axis = (lil_matcap_flags[i] & 2) != 0 ? view : vec3(0.0, 0.0, 1.0);
	vec3 y = (lil_matcap_flags[i] & 1) != 0 ? up : vec3(0.0, 1.0, 0.0);
	y = normalize(y - axis * dot(axis, y));
	return (vec2(dot(cross(y, axis), n), dot(y, n)) * lil_matcap_st[i].xy + lil_matcap_st[i].zw) * 0.5 + 0.5;
}

// Matcap `i`'s colour over the lit colour `lit`: its sample `c` times its colour, its shares by channel in `share`.
vec3 lil_matcap(int i, vec4 c, vec3 share, vec3 albedo, vec3 light, float band, bool added, vec3 lit) {
	if (added) {
		c.rgb *= lil_matcap_blend[i] < 3 ? light * lil_matcap_shares[i].z : vec3(1.0);
	} else {
		c.rgb = mix(c.rgb, c.rgb * light, lil_matcap_shares[i].z);
	}
	c.a = mix(c.a, c.a * band, lil_matcap_shares[i].w);
	c.a *= (lil_matcap_flags[i] & 4) != 0 ? lil_alpha : 1.0;
	c.a *= (lil_matcap_flags[i] & 8) != 0 ? lil_front : 1.0;
	c.rgb = mix(c.rgb, c.rgb * albedo, lil_matcap_shares[i].y);
	return lil_blend(lit, c.rgb, lil_matcap_shares[i].x * c.a * share, lil_matcap_blend[i]);
}
#endif

#ifdef LIL_REFLECTION
// lilCalcSpecular of the light along `to_light`, `attenuated` by its shadow.
vec3 lil_specular(vec3 view, vec3 to_light, vec3 f0, float attenuated) {
	vec3 n = mix(lil_mesh_normal, lil_normal, lil_specular_edge.x);
	vec3 h = normalize(view + to_light);
	float nh = clamp(dot(n, h), 0.0, 1.0);
	float rough = (1.0 - lil_polish.x) * (1.0 - lil_polish.x);
	if (lil_specular_modes.z != 0) {
		return vec3(lil_edge(pow(nh, 1.0 / max(rough, 1e-5)), lil_specular_edge.y, lil_specular_edge.z, 0.0));
	}
	float nv = clamp(dot(n, view), 0.0, 1.0);
	float nl = clamp(dot(n, to_light), 0.0, 1.0);
	float lh = clamp(dot(to_light, h), 0.0, 1.0);
	float r = max(rough, 0.002);
	return ggx_highlight(nl, nv, nh, r) * attenuated * (f0 + (1.0 - f0) * pow(1.0 - lh, 5.0));
}
#endif
#endif
