// A glTF material as Godot's importer gives it, for a plug that bends (sps.gdshaderinc): what its StandardMaterial3D
// draws, but its vertices bent.
// Follows sps.gdshaderinc in each shader sps.gd makes (RenderState.shader_material).
uniform vec4 albedo : source_color = vec4(1.0);
uniform sampler2D albedo_texture : source_color, hint_default_white, FILTER_albedo_texture, repeat_enable;
uniform float metallic = 0.0;
uniform float roughness = 1.0;
uniform sampler2D metallic_texture : hint_default_white, FILTER_metallic_texture, repeat_enable;
uniform vec4 metallic_channel = vec4(0.0, 0.0, 1.0, 0.0);
uniform sampler2D roughness_texture : hint_roughness_g, FILTER_roughness_texture, repeat_enable;
uniform vec4 roughness_channel = vec4(0.0, 1.0, 0.0, 0.0);
uniform sampler2D normal_texture : hint_normal, FILTER_normal_texture, repeat_enable;
uniform float normal_scale = 1.0;
uniform sampler2D ao_texture : hint_default_white, FILTER_ao_texture, repeat_enable;
uniform vec4 ao_channel = vec4(1.0, 0.0, 0.0, 0.0);
uniform float ao_light_affect = 0.0;
uniform vec3 emission : source_color = vec3(0.0);
uniform sampler2D emission_texture : source_color, hint_default_black, FILTER_emission_texture, repeat_enable;
uniform float emission_energy = 1.0;
uniform float alpha_scissor = 0.5;
uniform vec3 uv1_scale = vec3(1.0);
uniform vec3 uv1_offset = vec3(0.0);

void vertex() {
	sps_bend(VERTEX_ID, MODEL_MATRIX, VERTEX, NORMAL, TANGENT);
	UV = UV * uv1_scale.xy + uv1_offset.xy;
}

void fragment() {
	vec4 base = albedo * aw_sample(albedo_texture, ONE_LEVEL_albedo_texture, UV);
#ifdef VERTEX_COLOR
	base *= COLOR;
#endif
	ALBEDO = base.rgb;
#ifdef BLEND
	ALPHA = base.a;
#endif
#ifdef SCISSOR
	ALPHA = base.a;
	ALPHA_SCISSOR_THRESHOLD = alpha_scissor;
#endif
	METALLIC = dot(aw_sample(metallic_texture, ONE_LEVEL_metallic_texture, UV), metallic_channel) * metallic;
	ROUGHNESS = dot(aw_sample(roughness_texture, ONE_LEVEL_roughness_texture, UV), roughness_channel) * roughness;
#ifdef NORMAL_TEXTURE
	NORMAL_MAP = aw_sample(normal_texture, ONE_LEVEL_normal_texture, UV).rgb;
	NORMAL_MAP_DEPTH = normal_scale;
#endif
#ifdef AO
	AO = dot(aw_sample(ao_texture, ONE_LEVEL_ao_texture, UV), ao_channel);
	AO_LIGHT_AFFECT = ao_light_affect;
#endif
#ifdef EMISSION_MULTIPLY
	EMISSION = emission * aw_sample(emission_texture, ONE_LEVEL_emission_texture, UV).rgb * emission_energy;
#else
	EMISSION = (emission + aw_sample(emission_texture, ONE_LEVEL_emission_texture, UV).rgb) * emission_energy;
#endif
}
