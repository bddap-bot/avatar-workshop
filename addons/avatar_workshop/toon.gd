extends RefCounted

## lilToon and Poiyomi materials lit from the shadow and light settings each record saved (README.md, "lilToon and
## Poiyomi").

const Sps := preload("res://addons/avatar_workshop/sps.gd")
const RenderState := preload("res://addons/avatar_workshop/render_state.gd")
const INCLUDES: Array[String] = [RenderState.SQUARE_ROOT_BLEND, Sps.INCLUDE, RenderState.PARTICLE_BILLBOARD, RenderState.UNITY_SPACE, "res://addons/avatar_workshop/toon.gdshaderinc"]

const POIYOMI_FLAT := 5
## `_LightingColorMode`'s Poi Custom, which weighs the ambient probe into the light colour.
const POIYOMI_CUSTOM_LIGHT_COLOR := 0
const POIYOMI_MULTILAYER := 1
const POIYOMI_REALISTIC := 6
const POIYOMI_SHADEMAP := 4
## Poiyomi 6 and 7's `_LightingType` that lights as Unity's Standard shader does.
const POIYOMI_RAMP_REALISTIC := 2
## Poiyomi declares these HDR without a Gamma flag, so its locker bakes their saved values in unconverted.
const POIYOMI_UNCONVERTED: Array[String] = ["_EmissionColor", "_EmissionColor1", "_EmissionColor2", "_EmissionColor3", "_GlobalThemeColor0", "_GlobalThemeColor1", "_GlobalThemeColor2", "_GlobalThemeColor3"]
## The keyword that compiles in each of Poiyomi's decal slots and its first two matcaps, and the toggle that sets it.
const DECAL_KEYWORDS: Array[String] = ["GEOM_TYPE_BRANCH", "GEOM_TYPE_BRANCH_DETAIL", "GEOM_TYPE_FROND", "DEPTH_OF_FIELD_COC_VIEW"]
const DECAL_TOGGLES: Array[String] = ["_DecalEnabled", "_DecalEnabled1", "_DecalEnabled2", "_DecalEnabled3"]
const MATCAP_KEYWORDS: Array[String] = ["POI_MATCAP0", "COLOR_GRADING_HDR_3D"]
const MATCAP_TOGGLES: Array[String] = ["_MatcapEnable", "_Matcap2Enable"]
## avatar_core's `audio_link::poiyomi::Band` values, in the order of Poiyomi's band selector.
const AUDIO_LINK_BANDS: Array[String] = ["bass", "lowMid", "highMid", "treble", "volume"]
## The keyword that compiles in each of Poiyomi's four emissions; `_EnableEmission`, numbered past the first, sets it.
const EMISSION_KEYWORDS: Array[String] = ["_EMISSION", "POI_EMISSION_1", "POI_EMISSION_2", "POI_EMISSION_3"]
## The shadow defaults each shader declares; lilToon samples its shadow colour texture at the main texture's UVs and
## lets it replace the base colour, Poiyomi samples it through its own tiling and offset and tints the base colour.
const LILTOON_SHADOWS := {"color": Color(0.82, 0.76, 0.85), "second": Color(0.68, 0.66, 0.79, 1), "second_border": 0.15, "second_blur": 0.1, "edge": Color(1, 0.1, 0), "edge_range": 0.08, "own_st": false}
const POIYOMI_SHADOWS := {"color": Color(0.7, 0.75, 0.85), "second": Color(0, 0, 0, 0), "second_border": 0.5, "second_blur": 0.3, "edge": Color(1, 0, 0), "edge_range": 0.0, "own_st": true}


static func toon(record: Variant) -> bool:
	return record is Dictionary and str(record.get("shader", "")) in ["liltoon", "poiyomi"]


## `record`'s material, or null for a record that is neither lilToon nor Poiyomi. `textures` holds the model's textures
## by index and `cubemaps` its cube textures, `fallback` is glTF's material for the record, `priority` its order among
## sorted materials (`RenderState.sorted`), and `plug` whether it bends a plug (`sps.gdshaderinc`). Asks the renderer nothing back, so it is
## safe on a worker.
static func material(record: Variant, textures: Array, fallback: Material, priority: int, plug: bool, cubemaps: Array = []) -> ShaderMaterial:
	if not toon(record):
		return null
	var cut: Variant = RenderState.cutoff(record)
	var state := RenderState.base_state(record, textures, cut if cut is float else -1.0)
	var u: Dictionary = state.uniforms
	var defines: Array[String] = state.defines
	var modes: Array[String] = state.modes
	if plug:
		defines.append_array(Sps.defines())
	if str(record.shader) == "liltoon":
		if RenderState.number_or(record, "_UseEmission", 0.0) != 0.0 and RenderState.number_or(record, "_EmissionBlendMode", 1.0) == 1.0:
			var tint := RenderState.color_or(record, "_EmissionColor", Color.WHITE)
			u.emission = Vector3(tint.r, tint.g, tint.b) * tint.a * RenderState.number_or(record, "_EmissionBlend", 1.0)
			RenderState.bind(record, textures, u, "_EmissionMap", "emission_texture", "emission_uv")
			defines.append("LIL_EMISSION")
		elif fallback is BaseMaterial3D and fallback.emission_enabled:
			var e: Color = (fallback.emission as Color).srgb_to_linear() * fallback.emission_energy_multiplier
			u.emission = Vector3(e.r, e.g, e.b)
			if fallback.emission_texture != null:
				u.emission_texture = fallback.emission_texture
			u.emission_uv = Vector4(fallback.uv1_scale.x, fallback.uv1_scale.y, fallback.uv1_offset.x, fallback.uv1_offset.y)
			defines.append("FALLBACK_EMISSION")
		_liltoon(record, textures, u, defines)
	else:
		_poiyomi(record, textures, cubemaps, u, defines)
	var out := RenderState.state_material(INCLUDES, state, priority)
	if str(record.shader) == "poiyomi":
		out.next_pass = _outline(record, textures, u, defines, modes)
		if out.next_pass != null:
			out.next_pass.render_priority = out.render_priority + (1 if state.sorted else 0)
	return out


## Poiyomi's outline pass in its basic mode, or null (README.md, "lilToon and Poiyomi").
static func _outline(record: Dictionary, textures: Array, base: Dictionary, defines: Array[String], modes: Array[String]) -> ShaderMaterial:
	var width := RenderState.number_or(record, "_LineWidth", 1.0)
	if RenderState.number_or(record, "_EnableOutlines", 0.0) != 1.0 or width <= 0.0 or RenderState.number_or(record, "_OutlineExpansionMode", 1.0) != 1.0:
		return null
	var u := base.duplicate()
	var d: Array[String] = ["OUTLINE"]
	# Poiyomi's outline pass draws no matcap, rim light, decal, CubeMap, emission or clear coat.
	for x in defines:
		if not (x.begins_with("MATCAP") or x.begins_with("RIM") or x.begins_with("DECAL") or x.begins_with("CUBEMAP") or x.begins_with("EMISSION") or x == "FALLBACK_EMISSION" or x == "CLEARCOAT" or x == "OCCLUSION" or x == "AUDIO_LINK"):
			d.append(x)
	if RenderState.number_or(record, "_OutlineSpace", 0.0) == 1.0:
		d.append("OUTLINE_WORLD")
	u.outline_width = width / 100.0
	if RenderState.number_or(record, "_OutlineFixedSize", 1.0) == 1.0:
		u.outline_fixed_share = RenderState.number_or(record, "_OutlineFixWidth", 0.5)
		u.outline_max_distance = RenderState.number_or(record, "_OutlinesMaxDistance", 1.0)
	if RenderState.bind(record, textures, u, "_OutlineMask", "outline_mask"):
		u.outline_mask_channel = RenderState.channel(record, "_OutlineMaskChannel")
	var c: Color = RenderState.color_or(record, "_LineColor", Color.WHITE)
	u.outline_color = Vector3(c.r, c.g, c.b)
	u.outline_tint_mix = RenderState.number_or(record, "_OutlineTintMix", 0.0)
	u.shadow_strength = RenderState.number_or(record, "_ShadowStrength", 1.0) * RenderState.number_or(record, "_OutlineShadowStrength", 0.0)
	var cull := int(RenderState.number_or(record, "_OutlineCull", 1.0))
	var m: Array[String] = ["cull_disabled" if cull == 0 else "cull_back" if cull == 2 else "cull_front"]
	for x in modes.slice(1):
		if x != "depth_draw_always" and x != "depth_test_disabled":
			m.append(x)
	# Unity's compare function 0 (disabled) passes always, as 8 does.
	var always := RenderState.number_or(record, "_OutlineZTest", 4.0) in [0.0, 8.0]
	if always:
		m.append("depth_test_disabled")
	# An opaque outline stays in the opaque pass, depth written whatever it records, so it draws before transparents;
	# one testing depth always draws in the transparent pass, as a blended one does.
	if ("BLEND" in defines or always) and RenderState.number_or(record, "_OutlineZWrite", 1.0) == 1.0:
		m.append("depth_draw_always")
	if RenderState.number_or(record, "_OutlineLit", 1.0) != 1.0:
		m.append("unshaded")
	return RenderState.shader_material(INCLUDES, m, d, u)


static func _liltoon(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	u.light_floor = RenderState.number_or(record, "_LightMinLimit", 0.05)
	u.light_cap = RenderState.number_or(record, "_LightMaxLimit", 1.0)
	u.monochrome = RenderState.number_or(record, "_MonochromeLighting", 0.0)
	u.unlit = RenderState.number_or(record, "_AsUnlit", 0.0)
	if RenderState.number_or(record, "_UseShadow", 0.0) == 0.0:
		return
	defines.append("SHADOW")
	_shadows(record, textures, u, defines, LILTOON_SHADOWS)


static func _poiyomi(record: Dictionary, textures: Array, cubemaps: Array, u: Dictionary, defines: Array[String]) -> void:
	u.alpha_offset = 1.0 if RenderState.number_or(record, "_AlphaForceOpaque", 0.0) == 1.0 else RenderState.number_or(record, "_AlphaMod", 0.0)
	if RenderState.number_or(record, "_AlphaDithering", 0.0) == 1.0:
		defines.append("DITHER")
		u.dither_gradient = RenderState.number_or(record, "_AlphaDitherGradient", 0.1)
		u.dither_bias = RenderState.number_or(record, "_AlphaDitherBias", 0.0)
	u.light_floor = RenderState.number_or(record, "_LightingMinLightBrightness", 0.0)
	u.light_cap = RenderState.number_or(record, "_LightingCap", 1.0) if RenderState.number_or(record, "_LightingCapEnabled", 1.0) == 1.0 else 1e4
	u.monochrome = RenderState.number_or(record, "_LightingMonochromatic", 0.0)
	u.monochrome_weights = Vector3(0.299, 0.587, 0.114)
	_color_adjust(record, textures, u, defines)
	if _compiled(record, "POI_GLOBALMASK_TEXTURES", "_GlobalMaskTexturesEnable"):
		var st := PackedVector4Array([Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0)])
		for i in 4:
			var mask := {}
			if RenderState.bind(record, textures, mask, "_GlobalMaskTexture%d" % i, "texture"):
				u["global_mask%d" % i] = mask.texture
				st[i] = mask.texture_st
		u.global_mask_st = st
	_decals(record, textures, u, defines)
	_cubemap(record, textures, cubemaps, u, defines)
	_matcaps(record, textures, u, defines)
	var legacy := _saves_lighting_type(record)
	_rims(record, textures, u, defines, legacy)
	_emissions(record, textures, u, defines)
	_audio_link(record, u, defines)
	u.emission_post = RenderState.number_or(record, "_PPEmissionMultiplier", 1.0)
	if defines.any(func(x: String) -> bool: return x.begins_with("MATCAP") or x.begins_with("RIM") or x == "DECAL_HUE" or x == "CUBEMAP") and RenderState.bind(record, textures, u, "_BumpMap", "normal_map"):
		defines.append("NORMAL_MAPPED")
		u.normal_scale = RenderState.number_or(record, "_BumpScale", 1.0)
	_clearcoat(record, textures, cubemaps, u, defines)
	if legacy:
		_ramp_lighting(record, textures, u, defines)
		return
	var mode := int(RenderState.number_or(record, "_LightingMode", POIYOMI_FLAT))
	match mode:
		POIYOMI_FLAT:
			if int(RenderState.number_or(record, "_LightingColorMode", 0.0)) == POIYOMI_CUSTOM_LIGHT_COLOR:
				RenderState.declare_ambient()
				defines.append("AMBIENT_UNDER_CAP")
		POIYOMI_REALISTIC:
			defines.append("LAMBERT")
		POIYOMI_MULTILAYER:
			defines.append("SHADOW")
			_shadows(record, textures, u, defines, POIYOMI_SHADOWS)
		_:
			defines.append("SHADOW")
			var tint: Color = RenderState.color_or(record, "_1st_ShadeColor" if mode == POIYOMI_SHADEMAP else "_LightingShadowColor", Color.WHITE)
			u.shadow_color = Vector3(tint.r, tint.g, tint.b)
			u.shadow_border = 0.5
			u.shadow_blur = 0.2
			u.shadow_strength = RenderState.number_or(record, "_ShadowStrength", 1.0)
			u.shadow_receive = 1.0


## Whether `record` is Poiyomi 6's or 7's, which save `_LightingType` and no `_LightingMode`; a later record can keep
## their other properties from an upgrade.
static func _saves_lighting_type(record: Dictionary) -> bool:
	return RenderState.number(record, "_LightingType") != null and RenderState.number(record, "_LightingMode") == null


## Poiyomi 6 and 7's lighting, which their records save as `_LightingType` in place of `_LightingMode` (README.md,
## "lilToon and Poiyomi").
static func _ramp_lighting(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var kind := int(RenderState.number_or(record, "_LightingType", 1.0))
	if kind == POIYOMI_RAMP_REALISTIC:
		defines.append("LAMBERT")
		return
	RenderState.declare_ambient()
	defines.append("RAMP")
	var ramp := {}
	if RenderState.bind(record, textures, ramp, "_ToonRamp", "texture"):
		u.toon_ramp = ramp.texture
		if (ramp.texture as Texture2D).get_meta(RenderState.SRGB, false):
			defines.append("RAMP_SRGB")
	u.ramp_type = kind
	u.ramp_offset = RenderState.number_or(record, "_ShadowOffset", 0.0)
	u.ramp_shadow = RenderState.number_or(record, "_ShadowStrength", 1.0)
	u.ramp_indirect_share = RenderState.number_or(record, "_LightingIndirectContribution", 0.2)
	u.ramp_attenuation = RenderState.number_or(record, "_AttenuationMultiplier", 0.0)
	u.ramp_no_indirect = Vector2(RenderState.number_or(record, "_LightingNoIndirectThreshold", 0.01), RenderState.number_or(record, "_LightingNoIndirectMultiplier", 0.5))
	u.ramp_gradient = Vector2(RenderState.number_or(record, "_LightingGradientStart", 0.0), RenderState.number_or(record, "_LightingGradientEnd", 0.5))
	var start := RenderState.color_or(record, "_LightingStartColor", Color.WHITE)
	var end := RenderState.color_or(record, "_LightingEndColor", Color.WHITE)
	u.ramp_start_color = Vector3(start.r, start.g, start.b)
	u.ramp_end_color = Vector3(end.r, end.g, end.b)
	u.ramp_floor = u.light_floor
	u.light_floor = 0.0
	if RenderState.bind(record, textures, u, "_LightingAOTex", "ramp_occlusion"):
		u.ramp_occlusion_strength = RenderState.number_or(record, "_AOStrength", 1.0)
	RenderState.bind(record, textures, u, "_LightingShadowMask", "ramp_shadow_mask")
	if RenderState.bind(record, textures, u, "_LightingDetailShadows", "ramp_detail"):
		u.ramp_detail_strength = RenderState.number_or(record, "_LightingDetailStrength", 1.0)


## Poiyomi's colour adjustment (README.md, "lilToon and Poiyomi").
static func _color_adjust(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	if RenderState.number_or(record, "_MainColorAdjustToggle", 0.0) != 1.0:
		return
	defines.append("COLOR_ADJUST")
	if RenderState.number_or(record, "_MainHueShiftToggle", 0.0) == 1.0:
		defines.append("HUE_SHIFT")
		u.hue_shift = RenderState.number_or(record, "_MainHueShift", 0.0)
		u.hue_shift_speed = RenderState.number_or(record, "_MainHueShiftSpeed", 0.0)
		u.hue_space = RenderState.number_or(record, "_MainHueShiftColorSpace", 0.0)
		u.hue_select_or_shift = RenderState.number_or(record, "_MainHueShiftSelectOrShift", 1.0)
		if RenderState.number_or(record, "_MainHueShiftReplace", 1.0) == 0.0:
			defines.append("HUE_OFFSET")
	u.gamma = RenderState.number_or(record, "_MainGamma", 1.0)
	u.saturation = RenderState.number_or(record, "_Saturation", 0.0)
	u.brightness = RenderState.number_or(record, "_MainBrightness", 0.0)
	RenderState.bind(record, textures, u, "_MainColorAdjustTexture", "adjust_mask")


## Whether Poiyomi compiles in the feature `keyword` names, which its `toggle` sets. A locked shader defines the
## keywords it was locked with, and Unity then drops them from the material's own list, so the toggle stands for it.
static func _compiled(record: Dictionary, keyword: String, toggle: String) -> bool:
	return RenderState.keyword(record, keyword) or RenderState.number_or(record, toggle, 0.0) == 1.0


## Poiyomi's four decals (README.md, "lilToon and Poiyomi"), each where `_compiled` compiles it in.
static func _decals(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var floats := {"blend": PackedFloat32Array(), "alpha": PackedFloat32Array(), "intensity": PackedFloat32Array(), "emission": PackedFloat32Array()}
	var ints := {"tiled": PackedInt32Array(), "faces": PackedInt32Array(), "symmetry": PackedInt32Array(), "uv": PackedInt32Array(), "override": PackedInt32Array(), "override_bounds": PackedInt32Array(), "global": PackedInt32Array(), "global_blend": PackedInt32Array()}
	var vectors := {"color": PackedVector4Array(), "st": PackedVector4Array(), "place": PackedVector4Array(), "side": PackedVector4Array(), "mask_channel": PackedVector4Array()}
	var spins := PackedVector2Array()
	var hues := PackedVector4Array()
	var hue_on := PackedInt32Array()
	var hue_angle := PackedFloat32Array()
	var any := false
	for i in 4:
		var n := "" if i == 0 else str(i)
		var on := _compiled(record, DECAL_KEYWORDS[i], DECAL_TOGGLES[i])
		any = any or on
		if on:
			defines.append("DECAL%d" % i)
			var t := {}
			if RenderState.bind(record, textures, t, "_DecalTexture" + n, "texture"):
				u["decal%d_texture" % i] = t.texture
		var c: Color = RenderState.color_or(record, "_DecalColor" + n, Color.WHITE)
		vectors.color.append(Vector4(c.r, c.g, c.b, c.a))
		var tex: Variant = RenderState.texture(record, "_DecalTexture" + n)
		vectors.st.append(tex.st if tex != null else Vector4(1, 1, 0, 0))
		var position: Vector4 = _vector(record, "_DecalPosition" + n, Vector4(0.5, 0.5, 0, 0))
		var scale: Vector4 = _vector(record, "_DecalScale" + n, Vector4(1, 1, 1, 0))
		vectors.place.append(Vector4(position.x, position.y, scale.x, scale.y))
		vectors.side.append(_vector(record, "_DecalSideOffset" + n, Vector4.ZERO))
		vectors.mask_channel.append(RenderState.channel(record, "_Decal%dMaskChannel" % i, i))
		spins.append(Vector2(RenderState.number_or(record, "_DecalRotation" + n, 0.0), RenderState.number_or(record, "_DecalRotationSpeed" + n, 0.0)))
		floats.blend.append(RenderState.number_or(record, "_DecalBlendType" + n, 0.0))
		floats.alpha.append(RenderState.number_or(record, "_DecalBlendAlpha" + n, 1.0))
		floats.intensity.append(RenderState.number_or(record, "_DecalAlphaIntensity" + n, 1.0))
		floats.emission.append(RenderState.number_or(record, "_DecalEmissionStrength" + n, 0.0))
		ints.tiled.append(int(RenderState.number_or(record, "_DecalTiled" + n, 0.0) != 0.0))
		ints.faces.append(int(RenderState.number_or(record, "_Decal%dFaceMask" % i, 0.0)))
		ints.symmetry.append(int(RenderState.number_or(record, "_DecalSymmetryMode" + n, 0.0)))
		ints.uv.append(int(RenderState.number_or(record, "_DecalTexture%sUV" % n, 0.0)))
		ints.override.append(int(RenderState.number_or(record, "_DecalOverrideAlpha" + n, 0.0)))
		ints.override_bounds.append(int(RenderState.number_or(record, "_Decal%dOverrideAlphaMode" % i, 0.0)))
		ints.global.append(int(RenderState.number_or(record, "_Decal%dGlobalMask" % i, 0.0)))
		ints.global_blend.append(int(RenderState.number_or(record, "_Decal%dGlobalMaskBlendType" % i, 2.0)))
		var hued := on and RenderState.number_or(record, "_DecalHueShiftEnabled" + n, 0.0) != 0.0
		hue_on.append(int(hued))
		hues.append(Vector4(RenderState.number_or(record, "_DecalHueShift" + n, 0.0), RenderState.number_or(record, "_DecalHueShiftSpeed" + n, 0.0), RenderState.number_or(record, "_DecalHueShiftColorSpace" + n, 0.0), RenderState.number_or(record, "_DecalHueShiftSelectOrShift" + n, 1.0)))
		hue_angle.append(RenderState.number_or(record, "_Decal%dHueAngleStrength" % i, 0.0))
		if hued and not defines.has("DECAL_HUE"):
			defines.append("DECAL_HUE")
	if not any:
		return
	RenderState.bind(record, textures, u, "_DecalMask", "decal_mask")
	for table: Dictionary in [floats, ints, vectors]:
		for k: String in table:
			u["decal_" + k] = table[k]
	u.decal_spin = spins
	u.decal_hue_on = hue_on
	u.decal_hue = hues
	u.decal_hue_angle = hue_angle


## Poiyomi's first two matcaps (README.md, "lilToon and Poiyomi"), each where `_compiled` compiles it in: MATCAP0 and MATCAP1.
static func _matcaps(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var floats := {"border": PackedFloat32Array(), "rotation": PackedFloat32Array(), "smoothness": PackedFloat32Array(), "base_mix": PackedFloat32Array(), "screen": PackedFloat32Array(), "emission": PackedFloat32Array(), "alpha_override": PackedFloat32Array(), "normal": PackedFloat32Array(), "intensity": PackedFloat32Array()}
	var ints := {"uv_mode": PackedInt32Array(), "mask_invert": PackedInt32Array(), "global": PackedInt32Array(), "global_blend": PackedInt32Array()}
	var vectors := {"st": PackedVector4Array(), "color": PackedVector4Array(), "blend": PackedVector4Array(), "mask_channel": PackedVector4Array(), "mask_st": PackedVector4Array()}
	var circles := PackedVector3Array()
	var any := false
	for i in 2:
		var p := "_Matcap" if i == 0 else "_Matcap2"
		var on := _compiled(record, MATCAP_KEYWORDS[i], MATCAP_TOGGLES[i])
		any = any or on
		if on:
			defines.append("MATCAP%d" % i)
		var m := {}
		vectors.st.append(Vector4(1, 1, 0, 0))
		if RenderState.bind(record, textures, m, p, "texture"):
			u["matcap%d_texture" % i] = m.texture
			vectors.st[i] = m.texture_st
		vectors.mask_st.append(Vector4(1, 1, 0, 0))
		if RenderState.bind(record, textures, m, p + "Mask", "mask"):
			u["matcap%d_mask" % i] = m.mask
			vectors.mask_st[i] = m.mask_st
		var c: Color = RenderState.color_or(record, p + "Color", Color.WHITE)
		vectors.color.append(Vector4(c.r, c.g, c.b, c.a))
		floats.intensity.append(RenderState.number_or(record, p + "Intensity", 1.0))
		vectors.blend.append(Vector4(RenderState.number_or(record, p + "Replace", 1.0 if i == 0 else 0.0), RenderState.number_or(record, p + "Multiply", 0.0), RenderState.number_or(record, p + "Add", 0.0), RenderState.number_or(record, p + "Mixed", 0.0)))
		vectors.mask_channel.append(RenderState.channel(record, p + "MaskChannel"))
		ints.uv_mode.append(int(RenderState.number_or(record, p + "UVMode", 1.0)))
		ints.mask_invert.append(int(RenderState.number_or(record, p + "MaskInvert", 0.0) != 0.0))
		floats.border.append(RenderState.number_or(record, p + "Border", 0.5))
		floats.rotation.append(RenderState.number_or(record, p + "Rotation", 0.0))
		floats.smoothness.append(RenderState.number_or(record, p + "Smoothness", 1.0))
		floats.base_mix.append(RenderState.number_or(record, p + "BaseColorMix", 0.0))
		floats.screen.append(RenderState.number_or(record, p + "Screen", 0.0))
		floats.emission.append(RenderState.number_or(record, p + "EmissionStrength", 0.0))
		floats.alpha_override.append(RenderState.number_or(record, p + "AlphaOverride", 0.0))
		floats.normal.append(RenderState.number_or(record, p + "Normal", 1.0))
		var circle := "_Matcap%dCircleMask" % (0 if i == 0 else 2)
		circles.append(Vector3(RenderState.number_or(record, circle + "Enabled", 0.0), RenderState.number_or(record, circle + "Border", 0.45), RenderState.number_or(record, circle + "Blur", 0.1)))
		ints.global.append(int(RenderState.number_or(record, p + "MaskGlobalMask", 0.0)))
		ints.global_blend.append(int(RenderState.number_or(record, p + "MaskGlobalMaskBlendType", 2.0)))
	if not any:
		return
	for table: Dictionary in [floats, ints, vectors]:
		for k: String in table:
			u["matcap_" + k] = table[k]
	u.matcap_circle = circles


## Poiyomi's CubeMap (README.md, "lilToon and Poiyomi"): its cube texture, sampled along the reflection, view or
## normal, blended into the base colour and added to the emission, as applyCubemap does.
static func _cubemap(record: Dictionary, textures: Array, cubemaps: Array, u: Dictionary, defines: Array[String]) -> void:
	if not _compiled(record, "_CUBEMAP", "_CubeMapEnabled"):
		return
	defines.append("CUBEMAP")
	var cube := RenderState.cubemap(record, "_CubeMap")
	if cube >= 0 and cube < cubemaps.size() and cubemaps[cube] is Cubemap:
		defines.append("CUBEMAP_TEXTURE")
		u.cubemap_texture = cubemaps[cube]
	RenderState.bind(record, textures, u, "_CubeMapMask", "cubemap_mask")
	var c := _themed(record, "_CubeMapColor", "_CubeMapColorThemeIndex") * RenderState.number_or(record, "_CubeMapIntensity", 1.0)
	u.cubemap_color = Vector3(c.r, c.g, c.b)
	var smooth := RenderState.number_or(record, "_CubeMapSmoothness", 1.0)
	u.cubemap_strengths = Vector4(RenderState.number_or(record, "_CubeMapBlendAmount", 1.0), RenderState.number_or(record, "_CubeMapEmissionStrength", 0.0), (1.0 - smooth) * (1.0 - smooth) * 8.0, RenderState.number_or(record, "_CubeMapWorldNormalsStrength", 1.0))
	u.cubemap_modes = Vector4i(int(RenderState.number_or(record, "_CubeMapUVMode", 1.0)), int(RenderState.number_or(record, "_CubemapBlendType", 0.0)), int(RenderState.number_or(record, "_CubeMapMaskUV", 0.0)), int(RenderState.number_or(record, "_CubeMapMaskInvert", 0.0) != 0.0))
	u.cubemap_mask_channel = RenderState.channel(record, "_CubeMapMaskChannel")
	u.cubemap_global = Vector2i(int(RenderState.number_or(record, "_CubeMapMaskGlobalMask", 0.0)), int(RenderState.number_or(record, "_CubeMapMaskGlobalMaskBlendType", 2.0)))


## Poiyomi's clear coat (README.md, "lilToon and Poiyomi"), reflecting its fallback cube texture.
static func _clearcoat(record: Dictionary, textures: Array, cubemaps: Array, u: Dictionary, defines: Array[String]) -> void:
	if not _compiled(record, "POI_CLEARCOAT", "_ClearCoatBRDF"):
		return
	defines.append("CLEARCOAT")
	var cube := RenderState.cubemap(record, "_ClearCoatFallback")
	if cube >= 0 and cube < cubemaps.size() and cubemaps[cube] is Cubemap:
		u.clearcoat_fallback = cubemaps[cube]
	RenderState.bind(record, textures, u, "_ClearCoatMaps", "clearcoat_maps")
	u.clearcoat_strengths = Vector4(RenderState.number_or(record, "_ClearCoatStrength", 1.0), RenderState.number_or(record, "_ClearCoatSmoothness", 1.0), RenderState.number_or(record, "_ClearCoatReflectionStrength", 1.0), RenderState.number_or(record, "_ClearCoatSpecularStrength", 1.0))
	var names := ["ClearCoatMask", "Roughness", "ReflectionMask", "SpecularMask"]
	var channels := Vector4i()
	for k in 4:
		channels[k] = int(RenderState.number_or(record, "_ClearCoatMaps%sChannel" % names[k], k))
	u.clearcoat_channels = channels
	u.clearcoat_invert = Vector4i(int(RenderState.number_or(record, "_ClearCoatMaskInvert", 0.0) != 0.0), int(RenderState.number_or(record, "_ClearCoatSmoothnessMapInvert", 0.0) != 0.0), int(RenderState.number_or(record, "_ClearCoatReflectionMaskInvert", 0.0) != 0.0), int(RenderState.number_or(record, "_ClearCoatSpecularMaskInvert", 0.0) != 0.0))
	var globals := ["_ClearCoatGlobalMask", "_ClearCoatSmoothnessGlobalMask", "_ClearCoatReflectionStrengthGlobalMask", "_ClearCoatSpecularStrengthGlobalMask"]
	var masks := Vector4i()
	var blends := Vector4i()
	for k in 4:
		masks[k] = int(RenderState.number_or(record, globals[k], 0.0))
		blends[k] = int(RenderState.number_or(record, globals[k] + "BlendType", 2.0))
	u.clearcoat_global = masks
	u.clearcoat_global_blend = blends
	var spec: Color = RenderState.color_or(record, "_ClearCoatSpecularTint", Color.WHITE)
	var refl: Color = RenderState.color_or(record, "_ClearCoatReflectionTint", Color.WHITE)
	u.clearcoat_specular_tint = Vector3(spec.r, spec.g, spec.b)
	u.clearcoat_reflection_tint = Vector3(refl.r, refl.g, refl.b)
	u.clearcoat_fresnel = RenderState.number_or(record, "_ClearcoatFresnelStrength", 0.5)
	u.clearcoat_exposure_occlusion = RenderState.number_or(record, "_ClearcoatExposureOcclusion", 0.0)
	u.clearcoat_gsaa = Vector2(RenderState.number_or(record, "_ClearCoatGSAAVariance", 0.15) if RenderState.number_or(record, "_ClearCoatGSAAEnabled", 1.0) == 1.0 else -1.0, RenderState.number_or(record, "_ClearCoatGSAAThreshold", 0.1))
	u.clearcoat_lit_fallback = RenderState.number_or(record, "_ClearCoatLitFallback", 1.0)
	var mapped := RenderState.bind(record, textures, u, "_LightingAOMaps", "occlusion_map")
	var global := int(RenderState.number_or(record, "_LightDataAOGlobalMaskR", 0.0))
	if mapped or global > 0:
		defines.append("OCCLUSION")
		u.occlusion_strengths = Vector4(RenderState.number_or(record, "_LightDataAOStrengthR", 1.0), RenderState.number_or(record, "_LightDataAOStrengthG", 0.0), RenderState.number_or(record, "_LightDataAOStrengthB", 0.0), RenderState.number_or(record, "_LightDataAOStrengthA", 0.0))
		u.occlusion_uv = int(RenderState.number_or(record, "_LightingAOMapsUV", 0.0))
		u.occlusion_global = global
		u.occlusion_global_blend = int(RenderState.number_or(record, "_LightDataAOGlobalMaskBlendTypeR", 2.0))


## Poiyomi's two rim lights in its own style (README.md, "lilToon and Poiyomi"), each its own define, RIM0 and RIM1;
## a `legacy` record's as Poiyomi 6 and 7 draw theirs, under RIM_LEGACY.
static func _rims(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String], legacy: bool) -> void:
	var floats := {"power": PackedFloat32Array([1, 1]), "width": PackedFloat32Array([0.8, 0.8]), "sharpness": PackedFloat32Array([0.25, 0.25]), "blend": PackedFloat32Array([1, 1]), "base_mix": PackedFloat32Array([0, 0]), "brightness": PackedFloat32Array([1, 1]), "emission": PackedFloat32Array([0, 0]), "bias": PackedFloat32Array([0, 0]), "normal": PackedFloat32Array([1, 1])}
	var ints := {"invert": PackedInt32Array([0, 0]), "mode": PackedInt32Array([0, 0]), "mask_invert": PackedInt32Array([0, 0])}
	var vectors := {"color": PackedVector4Array([Vector4.ONE, Vector4.ONE]), "texture_st": PackedVector4Array([Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0)]), "mask_st": PackedVector4Array([Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0)]), "mask_channel": PackedVector4Array([Vector4(1, 0, 0, 0), Vector4(1, 0, 0, 0)])}
	var any := false
	for i in 2:
		var p := "_Rim" if i == 0 else "_Rim2"
		if RenderState.number_or(record, "_EnableRimLighting" if i == 0 else "_EnableRim2Lighting", 0.0) != 1.0 or RenderState.number_or(record, p + "Style", 0.0) != 0.0:
			continue
		any = true
		defines.append("RIM%d" % i)
		for k in ["power", "width", "sharpness", "brightness"]:
			floats[k][i] = RenderState.number_or(record, p + k.capitalize(), floats[k][i])
		floats.blend[i] = RenderState.number_or(record, p + "BlendStrength", 1.0)
		floats.base_mix[i] = RenderState.number_or(record, p + "BaseColorMix", 0.0)
		floats.emission[i] = RenderState.number_or(record, p + "Strength", 0.0)
		floats.bias[i] = RenderState.number_or(record, p + "BiasIntensity", 0.0)
		floats.normal[i] = RenderState.number_or(record, "_Is_NormalMapToRimLight" if i == 0 else "_Is_NormalMapToRim2Light", 1.0)
		ints.invert[i] = int(RenderState.number_or(record, p + "LightingInvert", 0.0) != 0.0)
		ints.mask_invert[i] = int(RenderState.number_or(record, p + "MaskInvert", 0.0) != 0.0)
		ints.mode[i] = int(RenderState.number_or(record, "_RimPoiBlendMode" if i == 0 else "_RimPoi2BlendMode", 0.0))
		var c: Color = RenderState.color_or(record, p + "LightColor", Color.WHITE)
		vectors.color[i] = Vector4(c.r, c.g, c.b, c.a)
		if legacy:
			floats.blend[i] = RenderState.number_or(record, p + "LightColorBias", 0.0)
			floats.brightness[i] = RenderState.number_or(record, p + "Brighten", 0.0)
			floats.normal[i] = RenderState.number_or(record, p + "LightNormal", 1.0)
			floats.power[i] = 1.0
			floats.base_mix[i] = 0.0
			floats.bias[i] = 0.0
			ints.mask_invert[i] = 0
			# An unbound noise texture is black, which widens the edge; a bound one is not read.
			floats.width[i] = RenderState.number_or(record, p + "Width", 0.8) + (0.5 * RenderState.number_or(record, p + "WidthNoiseStrength", 0.1) if RenderState.bound_texture(record, textures, p + "WidthNoiseTexture") == null else 0.0)
		var rim := {}
		if RenderState.bind(record, textures, rim, p + "Tex", "texture"):
			u["rim%d_texture" % i] = rim.texture
			vectors.texture_st[i] = rim.texture_st
		if RenderState.bind(record, textures, rim, p + "Mask", "mask"):
			u["rim%d_mask" % i] = rim.mask
			vectors.mask_st[i] = rim.mask_st
		vectors.mask_channel[i] = RenderState.channel(record, p + "MaskChannel")
	if not any:
		return
	if legacy:
		defines.append("RIM_LEGACY")
	for table: Dictionary in [floats, ints, vectors]:
		for k: String in table:
			u["rim_" + k] = table[k]


## Poiyomi's four emissions (README.md, "lilToon and Poiyomi"), each where `_compiled` compiles it in: EMISSION0 to
## EMISSION3, with EMISSIONn_MAP and EMISSIONn_MASK where it binds them.
static func _emissions(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var floats := {"strength": PackedFloat32Array([0, 0, 0, 0]), "base_mix": PackedFloat32Array([0, 0, 0, 0]), "replace": PackedFloat32Array([0, 0, 0, 0]), "center_out_speed": PackedFloat32Array([0, 0, 0, 0]), "scroll_velocity": PackedFloat32Array([0, 0, 0, 0]), "scroll_interval": PackedFloat32Array([1, 1, 1, 1]), "scroll_width": PackedFloat32Array([0, 0, 0, 0]), "scroll_offset": PackedFloat32Array([0, 0, 0, 0])}
	var ints := {"map_uv": PackedInt32Array([0, 0, 0, 0]), "mask_uv": PackedInt32Array([0, 0, 0, 0]), "mask_invert": PackedInt32Array([0, 0, 0, 0]), "global": PackedInt32Array([0, 0, 0, 0]), "global_blend": PackedInt32Array([2, 2, 2, 2]), "center_out": PackedInt32Array([0, 0, 0, 0]), "scroll": PackedInt32Array([0, 0, 0, 0]), "scroll_vertex_color": PackedInt32Array([0, 0, 0, 0])}
	var unit := Vector4(1, 1, 0, 0)
	var vectors := {"color": PackedVector3Array([Vector3.ONE, Vector3.ONE, Vector3.ONE, Vector3.ONE]), "map_st": PackedVector4Array([unit, unit, unit, unit]), "mask_st": PackedVector4Array([unit, unit, unit, unit]), "pan": PackedVector4Array([Vector4.ZERO, Vector4.ZERO, Vector4.ZERO, Vector4.ZERO]), "mask_channel": PackedVector4Array([Vector4(1, 0, 0, 0), Vector4(1, 0, 0, 0), Vector4(1, 0, 0, 0), Vector4(1, 0, 0, 0)]), "blink": PackedVector4Array([Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0)]), "scroll_direction": PackedVector3Array([Vector3.ZERO, Vector3.ZERO, Vector3.ZERO, Vector3.ZERO])}
	var any := false
	for i in 4:
		var n := "" if i == 0 else str(i)
		if not _compiled(record, EMISSION_KEYWORDS[i], "_EnableEmission" + n):
			continue
		any = true
		defines.append("EMISSION%d" % i)
		var e := {}
		if RenderState.bind(record, textures, e, "_EmissionMap" + n, "map"):
			u["emission%d_map" % i] = e.map
			vectors.map_st[i] = e.map_st
			defines.append("EMISSION%d_MAP" % i)
		if RenderState.bind(record, textures, e, "_EmissionMask" + n, "mask"):
			u["emission%d_mask" % i] = e.mask
			vectors.mask_st[i] = e.mask_st
			defines.append("EMISSION%d_MASK" % i)
		var c := _themed(record, "_EmissionColor" + n, "_EmissionColor%sThemeIndex" % n)
		vectors.color[i] = Vector3(c.r, c.g, c.b)
		var map_pan: Vector4 = _vector(record, "_EmissionMap%sPan" % n, Vector4.ZERO)
		var mask_pan: Vector4 = _vector(record, "_EmissionMask%sPan" % n, Vector4.ZERO)
		vectors.pan[i] = Vector4(map_pan.x, map_pan.y, mask_pan.x, mask_pan.y)
		vectors.mask_channel[i] = RenderState.channel(record, "_EmissionMask%sChannel" % n)
		if RenderState.number_or(record, "_EmissionBlinkingEnabled" + n, 0.0) == 1.0:
			vectors.blink[i] = Vector4(RenderState.number_or(record, "_EmissiveBlink_Min" + n, 0.0), RenderState.number_or(record, "_EmissiveBlink_Max" + n, 1.0), RenderState.number_or(record, "_EmissiveBlink_Velocity" + n, 4.0), RenderState.number_or(record, "_EmissionBlinkingOffset" + n, 0.0))
		floats.strength[i] = RenderState.number_or(record, "_EmissionStrength" + n, 0.0)
		floats.base_mix[i] = RenderState.number_or(record, "_EmissionBaseColorAsMap" + n, 0.0)
		floats.replace[i] = RenderState.number_or(record, "_EmissionReplace%d" % i, 0.0)
		if floats.replace[i] != 0.0 and not "EMISSION_REPLACE" in defines:
			defines.append("EMISSION_REPLACE")
		ints.center_out[i] = int(RenderState.number_or(record, "_EmissionCenterOutEnabled" + n, 0.0) == 1.0)
		floats.center_out_speed[i] = RenderState.number_or(record, "_EmissionCenterOutSpeed" + n, 5.0)
		if RenderState.number_or(record, "_ScrollingEmission" + n, 0.0) == 1.0:
			ints.scroll[i] = 1
			ints.scroll_vertex_color[i] = int(RenderState.number_or(record, "_EmissionScrollingVertexColor" + n, 0.0) != 0.0)
			if not "EMISSION_SCROLL" in defines:
				defines.append("EMISSION_SCROLL")
			var d: Vector4 = _vector(record, "_EmissiveScroll_Direction" + n, Vector4(0, -10, 0, 0))
			vectors.scroll_direction[i] = Vector3(d.x, d.y, d.z)
			floats.scroll_velocity[i] = RenderState.number_or(record, "_EmissiveScroll_Velocity" + n, 10.0)
			floats.scroll_interval[i] = RenderState.number_or(record, "_EmissiveScroll_Interval" + n, 20.0)
			floats.scroll_width[i] = RenderState.number_or(record, "_EmissiveScroll_Width" + n, 10.0)
			floats.scroll_offset[i] = RenderState.number_or(record, "_EmissionScrollingOffset" + n, 0.0)
		ints.map_uv[i] = int(RenderState.number_or(record, "_EmissionMap%sUV" % n, 0.0))
		ints.mask_uv[i] = int(RenderState.number_or(record, "_EmissionMask%sUV" % n, 0.0))
		ints.mask_invert[i] = int(RenderState.number_or(record, "_EmissionMaskInvert" + n, 0.0) != 0.0)
		ints.global[i] = int(RenderState.number_or(record, "_EmissionMask%dGlobalMask" % i, 0.0))
		ints.global_blend[i] = int(RenderState.number_or(record, "_EmissionMask%dGlobalMaskBlendType" % i, 2.0))
	if not any:
		return
	for table: Dictionary in [floats, ints, vectors]:
		for k: String in table:
			u["emission_" + k] = table[k]


## Poiyomi's AudioLink terms as the core reads them from the record (`RenderState.AUDIO_LINK_TERMS`), over the host's global
## texture `audio_link`: the first emission's add, multiply and centre-out, and each matcap's intensity, emission and
## alpha adds, as AUDIO_LINK.
static func _audio_link(record: Dictionary, u: Dictionary, defines: Array[String]) -> void:
	var terms: Variant = record.get(RenderState.AUDIO_LINK_TERMS)
	if not terms is Dictionary:
		return
	defines.append("AUDIO_LINK")
	RenderState.declare_audio_link()
	u.audio_link_on = 1.0 if RenderState.number_or(record, terms.anim_toggle_property, terms.anim_toggle) != 0.0 else 0.0
	u.audio_link_texel = PackedInt32Array(terms.texels)
	var bands := PackedInt32Array()
	var ranges := PackedVector2Array()
	var emission: Variant = terms.get("emission")
	var slots: Array = [emission.get("add") if emission is Dictionary else null, emission.get("multiply") if emission is Dictionary else null, emission.get("center_out") if emission is Dictionary else null]
	for slot in 2:
		var m: Variant = terms.matcaps[slot]
		for k: String in ["intensity_add", "emission_add", "alpha_add"]:
			slots.append(m.get(k) if m is Dictionary else null)
	for t: Variant in slots:
		bands.append(AUDIO_LINK_BANDS.find(t.band) if t is Dictionary else -1)
		ranges.append(Vector2(t.range[0], t.range[1]) if t is Dictionary else Vector2.ZERO)
	u.audio_link_band = bands
	u.audio_link_range = ranges
	if slots[2] is Dictionary:
		u.audio_link_center_out = Vector2(slots[2].size, slots[2].duration)


## The linear colour `name`, or the theme colour its `theme` index picks (1 to 4, as poiThemeColor reads it).
static func _themed(record: Dictionary, name: String, theme: String) -> Color:
	var i := int(RenderState.number_or(record, theme, 0.0))
	return _theme(record, i - 1) if i >= 1 and i <= 4 else _color(record, name)


## The colour `name` as Poiyomi's shader receives it, linear unless its locker baked it in unconverted.
static func _color(record: Dictionary, name: String) -> Color:
	if name in POIYOMI_UNCONVERTED and _baked(record, name):
		var saved: Variant = RenderState.saved_color(record, name)
		if saved is Color:
			return saved
	return RenderState.color_or(record, name, Color.WHITE)


## Whether Poiyomi's locker wrote `name` into `record`'s shader as a constant: it keeps a property live, under its own
## name or another, only where animation sets it, and Unity hands a live colour over linear.
static func _baked(record: Dictionary, name: String) -> bool:
	var renamed: Variant = record.get(RenderState.RENAMED)
	var animated: Variant = record.get(RenderState.ANIMATED)
	return str(record.get("shaderName", "")).begins_with("Hidden/Locked/") and not (renamed is Dictionary and renamed.has(name)) and not (animated is Dictionary and animated.names.has(name))


## Poiyomi's theme colour `i` in linear light, turned by its saved hue, saturation and value at its HDR exposure, as
## its calculateGlobalThemes turns it.
static func _theme(record: Dictionary, i: int) -> Color:
	var c := _color(record, "_GlobalThemeColor%d" % i)
	var scale := maxf(1.0, maxf(c.r, maxf(c.g, c.b)))
	var sdr := Color(c.r / scale, c.g / scale, c.b / scale)
	var turned := Color.from_hsv(fposmod(sdr.h + RenderState.number_or(record, "_GlobalThemeHue%d" % i, 0.0), 1.0), clampf(sdr.s + RenderState.number_or(record, "_GlobalThemeSaturation%d" % i, 0.0), 0.0, 1.0), clampf(sdr.v + RenderState.number_or(record, "_GlobalThemeValue%d" % i, 0.0), 0.0, 1.0))
	return Color(turned.r * scale, turned.g * scale, turned.b * scale)


## lilToon's shadows, which Poiyomi's Multilayer Math saves under the same names, each missing property at its own
## shader's default.
static func _shadows(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String], defaults: Dictionary) -> void:
	var first: Color = RenderState.color_or(record, "_ShadowColor", defaults.color)
	u.shadow_color = Vector3(first.r, first.g, first.b)
	u.shadow_border = RenderState.number_or(record, "_ShadowBorder", 0.5)
	u.shadow_blur = RenderState.number_or(record, "_ShadowBlur", 0.1)
	u.shadow_strength = RenderState.number_or(record, "_ShadowStrength", 1.0)
	u.shadow_receive = RenderState.number_or(record, "_ShadowReceive", 0.0)
	u.shadow2_receive = RenderState.number_or(record, "_Shadow2ndReceive", 0.0)
	var second: Color = RenderState.color_or(record, "_Shadow2ndColor", defaults.second)
	u.shadow2_color = Vector4(second.r, second.g, second.b, second.a)
	u.shadow2_border = RenderState.number_or(record, "_Shadow2ndBorder", defaults.second_border)
	u.shadow2_blur = RenderState.number_or(record, "_Shadow2ndBlur", defaults.second_blur)
	u.shadow_main = RenderState.number_or(record, "_ShadowMainStrength", 0.0)
	var tex: Variant = RenderState.texture(record, "_ShadowColorTex")
	if RenderState.bound_texture(record, textures, "_ShadowColorTex") != null:
		u.shadow_texture = RenderState.bound_texture(record, textures, "_ShadowColorTex")
		if defaults.own_st:
			defines.append("SHADOW_OWN_ST")
			u.shadow_st = tex.st
			u.shadow_texture_tints = 1.0
	var edge: Color = RenderState.color_or(record, "_ShadowBorderColor", defaults.edge)
	u.shadow_edge_color = Vector3(edge.r, edge.g, edge.b)
	u.shadow_edge_range = RenderState.number_or(record, "_ShadowBorderRange", defaults.edge_range)


static func _vector(record: Dictionary, name: String, default: Vector4) -> Vector4:
	var v: Variant = RenderState.vector(record, name)
	return v if v is Vector4 else default
