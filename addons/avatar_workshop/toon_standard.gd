extends RefCounted

## VRChat's mobile Toon Standard drawn from the properties its records declare (README.md, "VRChat Mobile").

const Sps := preload("res://addons/avatar_workshop/sps.gd")
const RenderState := preload("res://addons/avatar_workshop/render_state.gd")
const INCLUDES: Array[String] = [RenderState.SQUARE_ROOT_BLEND, Sps.INCLUDE, RenderState.PARTICLE_BILLBOARD, RenderState.UNITY_SPACE, "res://addons/avatar_workshop/toon_standard.gdshaderinc"]
const SHADER := "VRChat/Mobile/Toon Standard"
## Keywords this port leaves undrawn (USE_SPECULAR, USE_AUDIOLINK) are absent.
const KEYWORDS := {"USE_NORMAL_MAPS": "NORMAL_TEXTURE", "USE_OCCLUSION_MAP": "OCCLUSION", "USE_DETAIL_MAPS": "DETAIL", "USE_MATCAP": "MATCAP", "USE_RIMLIGHT": "RIM", "USE_HUE_SHIFT": "HUE_SHIFT", "USE_COLOR_MASK": "COLOR_MASK"}


static func toon_standard(record: Variant) -> bool:
	return record is Dictionary and record.get("shaderName") == SHADER


## `record`'s material, or null for a record of another shader. `textures` holds the model's textures by index,
## `priority` is its order among sorted materials (`RenderState.sorted`) and `plug` whether it bends a plug (`sps.gdshaderinc`). Asks the
## renderer nothing back, so it is safe on a worker.
static func material(record: Variant, textures: Array, priority: int, plug: bool) -> ShaderMaterial:
	if not toon_standard(record):
		return null
	# Unity keeps a material's values when its shader changes, and this shader is opaque whatever blend those name:
	# with what it declares saved, it reads that alone.
	var r: Dictionary = record.duplicate()
	if r.get("declared") is Dictionary and not (r.declared as Dictionary).is_empty():
		r.erase("properties")
	r.erase("blend")
	RenderState.declare_ambient()
	var state := RenderState.base_state(r, textures, -1.0)
	var u: Dictionary = state.uniforms
	var defines: Array[String] = state.defines
	if plug:
		defines.append_array(Sps.defines())
	if "cull_front" in state.modes:
		defines.append("CULL_FRONT")
	for k: String in KEYWORDS:
		if RenderState.keyword(record, k):
			defines.append(KEYWORDS[k])
	u.vertex_color = RenderState.number_or(r, "_VertexColor", 0.0) != 0.0
	if RenderState.bind(r, textures, u, "_Ramp", "ramp") and (u.ramp as Texture2D).get_meta(RenderState.SRGB, false):
		defines.append("RAMP_SRGB")
	u.shadow_boost = RenderState.number_or(r, "_ShadowBoost", 0.0)
	u.shadow_albedo = RenderState.number_or(r, "_ShadowAlbedo", 0.5)
	u.min_brightness = RenderState.number_or(r, "_MinBrightness", 0.0)
	u.limit_brightness = RenderState.number_or(r, "_LimitBrightness", 1.0) != 0.0
	var glow := RenderState.color_or(r, "_EmissionColor", Color.BLACK) * RenderState.number_or(r, "_EmissionStrength", 1.0)
	u.emission = Vector3(glow.r, glow.g, glow.b)
	RenderState.bind(r, textures, u, "_EmissionMap", "emission_texture")
	u.emission_uv = int(RenderState.number_or(r, "_EmissionUV", 0.0) == 1.0)
	RenderState.bind(r, textures, u, "_BumpMap", "normal_texture")
	u.normal_scale = RenderState.number_or(r, "_BumpScale", 1.0)
	RenderState.bind(r, textures, u, "_OcclusionMap", "occlusion_texture")
	u.occlusion_channel = RenderState.channel(r, "_OcclusionMapChannel", 1)
	u.occlusion_strength = RenderState.number_or(r, "_OcclusionStrength", 1.0)
	RenderState.bind(r, textures, u, "_Matcap", "matcap_texture")
	RenderState.bind(r, textures, u, "_MatcapMask", "matcap_mask")
	u.matcap_mask_channel = RenderState.channel(r, "_MatcapMaskChannel", 0)
	u.matcap_type = int(RenderState.number_or(r, "_MatcapType", 0.0))
	u.matcap_strength = RenderState.number_or(r, "_MatcapStrength", 1.0)
	var rim := RenderState.color_or(r, "_RimColor", Color.WHITE)
	u.rim_color = Vector3(rim.r, rim.g, rim.b)
	u.rim_albedo_tint = RenderState.number_or(r, "_RimAlbedoTint", 0.0)
	u.rim_intensity = RenderState.number_or(r, "_RimIntensity", 0.5)
	u.rim_range = 1.0 - RenderState.number_or(r, "_RimRange", 0.3)
	u.rim_sharpness = RenderState.number_or(r, "_RimSharpness", 0.1)
	u.rim_environmental = RenderState.number_or(r, "_RimEnvironmental", 0.0) != 0.0
	RenderState.bind(r, textures, u, "_DetailMask", "detail_mask")
	u.detail_mask_channel = RenderState.channel(r, "_DetailMaskChannel", 3)
	RenderState.bind(r, textures, u, "_DetailAlbedoMap", "detail_texture")
	RenderState.bind(r, textures, u, "_DetailNormalMap", "detail_normal_texture")
	u.detail_normal_scale = RenderState.number_or(r, "_DetailNormalMapScale", 1.0)
	u.detail_mode = int(RenderState.number_or(r, "_DetailMode", 0.0))
	u.detail_uv = int(RenderState.number_or(r, "_DetailUV", 0.0) == 1.0)
	u.hue_shift = RenderState.number_or(r, "_HueShift", 0.0)
	u.detail_hue_shift = RenderState.number_or(r, "_DetailHueShift", 0.0)
	u.emission_hue_shift = RenderState.number_or(r, "_EmissionHueShift", 0.0)
	RenderState.bind(r, textures, u, "_HueShiftMask", "hue_shift_mask")
	u.hue_shift_mask_channel = RenderState.channel(r, "_HueShiftMaskChannel", 1)
	RenderState.bind(r, textures, u, "_ColorMask", "color_mask")
	var colors := []
	var strengths := Vector4.ZERO
	for i in 4:
		var c := RenderState.color_or(r, "_ColorMaskColor%d" % (i + 1), Color.WHITE)
		colors.append(Vector4(c.r, c.g, c.b, c.a))
		strengths[i] = RenderState.number_or(r, "_ColorMaskEmissionStrength%d" % (i + 1), 0.0)
	u.color_mask_colors = colors
	u.color_mask_emission = strengths
	u.color_mask_mode = int(RenderState.number_or(r, "_ColorMaskBlendMode", 0.0))
	return RenderState.state_material(INCLUDES, state, priority)
