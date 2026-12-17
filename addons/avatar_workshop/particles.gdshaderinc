// Follows square_root_blend.gdshaderinc, particle_billboard.gdshaderinc and unity_space.gdshaderinc in each shader
// RenderState.particles makes: Unity's built-in particle shaders, which tint the main texture by the material's colour
// and each particle's, then add the emission colour times the emission map, both at the main texture's UVs.
uniform vec4 base_color = vec4(1.0);
uniform sampler2D base_texture : source_color, hint_default_white, FILTER_base_texture, repeat_enable;
// Unity's tiling (xy) and offset (zw) of the base texture.
uniform vec4 uv_transform = vec4(1.0, 1.0, 0.0, 0.0);
uniform float alpha_cutoff = 0.5;
uniform vec3 emission = vec3(0.0);
uniform sampler2D emission_texture : source_color, hint_default_white, FILTER_emission_texture, repeat_enable;
uniform float metallic = 0.0;
uniform float smoothness = 0.5;
uniform sampler2D normal_texture : hint_normal, FILTER_normal_texture, repeat_enable;
uniform float normal_scale = 1.0;

void vertex() {
#if defined(PARTICLE_BILLBOARD) || defined(PARTICLE_BILLBOARD_Y)
	particle_billboard(MODEL_MATRIX, VIEW_MATRIX, INV_VIEW_MATRIX, INSTANCE_CUSTOM.x, MODELVIEW_MATRIX, MODELVIEW_NORMAL_MATRIX);
#endif
}

void fragment() {
	vec2 uv = unity_space(UV, uv_transform);
	vec4 texel = aw_sample(base_texture, SAMPLING_base_texture, uv);
#ifdef LEGACY_PREMULTIPLY
	// Its fixed-function combine: the texture times the particle's alpha alone.
	vec4 c = texel * COLOR.a;
#else
	vec4 c = base_color * texel * COLOR;
#endif
	// Unity saturates the alpha a doubled legacy tint can push past 1, which would weight a blend's destination below 0.
	c.a = min(c.a, 1.0);
#ifdef PREMULTIPLY
	c.rgb *= c.a;
#endif
#ifdef MULTIPLY
	// Particles/Multiply's combine fades the colour to white as its alpha falls, so a clear texel leaves the buffer as
	// it was.
	c = vec4(mix(vec3(1.0), c.rgb, c.a), 1.0);
#endif
	vec3 glow = emission * aw_sample(emission_texture, SAMPLING_emission_texture, uv).rgb;
#ifdef LIT
	ALBEDO = c.rgb;
	EMISSION = glow;
	METALLIC = metallic;
	ROUGHNESS = 1.0 - smoothness;
#ifdef NORMAL_TEXTURE
	NORMAL_MAP = aw_sample(normal_texture, SAMPLING_normal_texture, uv).rgb;
	NORMAL_MAP_DEPTH = normal_scale;
#endif
#else
	ALBEDO = c.rgb + glow;
#endif
#ifdef HALVED_MULTIPLY
	// The blend lands at half the product (RenderState.halved_multiply); the doubled colour restores it.
	ALBEDO *= 2.0;
	EMISSION *= 2.0;
#endif
#if defined(SQUARE_ROOT_BLEND)
	vec4 fit = square_root_blend(ALBEDO + EMISSION, c.a);
	ALBEDO *= fit.rgb;
	EMISSION *= fit.rgb;
	ALPHA = fit.a;
#elif defined(BLEND)
	ALPHA = c.a;
#elif defined(CUTOUT)
	ALPHA = c.a;
	ALPHA_SCISSOR_THRESHOLD = alpha_cutoff;
#endif
}
