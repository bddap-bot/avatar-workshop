extends RefCounted

## lilToon and Poiyomi materials lit from the shadow and light settings each record saved (README.md, "lilToon and
## Poiyomi").

const Sps := preload("res://addons/avatar_workshop/sps.gd")
const RenderState := preload("res://addons/avatar_workshop/render_state.gd")
const INCLUDES: Array[String] = [RenderState.SQUARE_ROOT_BLEND, Sps.INCLUDE, RenderState.PARTICLE_BILLBOARD, RenderState.UNITY_SPACE, "res://addons/avatar_workshop/liltoon.gdshaderinc", "res://addons/avatar_workshop/toon.gdshaderinc"]

const POIYOMI_FLAT := 5
const POIYOMI_MULTILAYER := 1
const POIYOMI_REALISTIC := 6
const POIYOMI_SKIN := 3
const POIYOMI_CLOTH := 7
const POIYOMI_SHADEMAP := 4
## Poiyomi 6 and 7's `_LightingType` that lights as Unity's Standard shader does.
const POIYOMI_RAMP_REALISTIC := 2
## Poiyomi declares these HDR without a Gamma flag, so its locker bakes their saved values in unconverted.
const POIYOMI_UNCONVERTED: Array[String] = ["_EmissionColor", "_EmissionColor1", "_EmissionColor2", "_EmissionColor3", "_GlitterColor", "_GlobalThemeColor0", "_GlobalThemeColor1", "_GlobalThemeColor2", "_GlobalThemeColor3", "_PPTint"]
## The keyword that compiles in each of Poiyomi's decal slots and its matcaps, and the toggle that sets it.
const DECAL_KEYWORDS: Array[String] = ["GEOM_TYPE_BRANCH", "GEOM_TYPE_BRANCH_DETAIL", "GEOM_TYPE_FROND", "DEPTH_OF_FIELD_COC_VIEW"]
const DECAL_TOGGLES: Array[String] = ["_DecalEnabled", "_DecalEnabled1", "_DecalEnabled2", "_DecalEnabled3"]
const MATCAP_KEYWORDS: Array[String] = ["POI_MATCAP0", "COLOR_GRADING_HDR_3D", "POI_MATCAP2", "POI_MATCAP3"]
const MATCAP_TOGGLES: Array[String] = ["_MatcapEnable", "_Matcap2Enable", "_Matcap3Enable", "_Matcap4Enable"]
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
	_tile_discard(record, u, defines)
	var out := RenderState.state_material(INCLUDES, state, priority)
	out.next_pass = _outline(record, textures, u, defines, modes) if str(record.shader) == "poiyomi" else _liltoon_outline(record, textures, u, defines, modes)
	if out.next_pass != null:
		out.next_pass.render_priority = out.render_priority + (1 if state.sorted else 0)
	return out


## The UV tiles a record hides, which both shaders read under the same names: whole triangles, or pixels where it says so.
static func _tile_discard(record: Dictionary, u: Dictionary, defines: Array[String]) -> void:
	if not (_on(record, "_UDIMDiscardCompile") if str(record.shader) == "liltoon" else _compiled(record, "POI_UDIMDISCARD", "_EnableUDIMDiscardOptions")):
		return
	var rows := PackedVector4Array()
	var hides := false
	for y in 4:
		var row := Vector4()
		for x in 4:
			var name := "_UDIMDiscardRow%d_%d" % [y, x]
			row[x] = RenderState.number_or(record, name, 0.0)
			hides = hides or row[x] != 0.0 or RenderState.clipped(record, name)
		rows.append(row)
	if not hides:
		return
	defines.append("TILE_DISCARD")
	u.tile_discard = rows
	var uv := _int(record, "_UDIMDiscardUV", 0)
	var from: String = {1: "UV2", 2: "CUSTOM0.xy", 3: "CUSTOM0.zw"}.get(uv, "UV")
	if _int(record, "_UDIMDiscardMode", 0) != 1:
		defines.append("TILE_DISCARD_VERTEX " + from)
	elif from.begins_with("CUSTOM0"):
		defines.append_array(["TILE_DISCARD_VARYING " + from, "TILE_DISCARD_PIXEL tile_uv"])
	else:
		defines.append("TILE_DISCARD_PIXEL " + from)


## Poiyomi's outline pass in its basic mode, or null (README.md, "lilToon and Poiyomi").
static func _outline(record: Dictionary, textures: Array, base: Dictionary, defines: Array[String], modes: Array[String]) -> ShaderMaterial:
	var width := RenderState.number_or(record, "_LineWidth", 1.0)
	if not RenderState.outlined(record):
		return null
	var u := base.duplicate()
	var d: Array[String] = ["OUTLINE"]
	# Poiyomi's outline pass draws no matcap, rim light, decal, CubeMap, emission or clear coat.
	for x in defines:
		if not (x.begins_with("MATCAP") or x.begins_with("RIM") or x.begins_with("DECAL") or x.begins_with("CUBEMAP") or x.begins_with("EMISSION") or x == "FALLBACK_EMISSION" or x == "CLEARCOAT" or x == "SURFACE" or x == "OCCLUSION" or x == "AUDIO_LINK" or x == "LIGHT_MASKED" or x == "THEME_HUE" or x.begins_with("GLITTER")):
			d.append(x)
	if RenderState.number_or(record, "_OutlineSpace", 0.0) == 1.0:
		d.append("OUTLINE_WORLD")
	u.outline_width = width / 100.0
	# 9.3 brought its post-processing to the outline.
	if "POIYOMI_9_3" not in defines:
		u.post_scale = Vector3.ONE
		u.post_lift = 0.0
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
	# one testing depth always, or of a record that uses the stencil, draws in the transparent pass, as a blended one does.
	if ("BLEND" in defines or "OPAQUE_SORTED" in defines or always) and RenderState.number_or(record, "_OutlineZWrite", 1.0) == 1.0:
		m.append("depth_draw_always")
	if RenderState.number_or(record, "_OutlineLit", 1.0) != 1.0:
		m.append("unshaded")
		d.append("OUTLINE_UNLIT")
	return RenderState.shader_material(INCLUDES, m, d, u, RenderState.stencil(record, "_OutlineStencil"))


## lilToon's outline pass, which its shaders named Outline have, or null.
static func _liltoon_outline(record: Dictionary, textures: Array, base: Dictionary, defines: Array[String], modes: Array[String]) -> ShaderMaterial:
	var width := RenderState.number_or(record, "_OutlineWidth", 0.08)
	if not RenderState.outlined(record):
		return null
	var u := {}
	for k: String in ["alpha_cutoff", "uv_transform", "light_floor", "light_cap", "monochrome", "unlit"]:
		if base.has(k):
			u[k] = base[k]
	for k: String in base:
		if k.begins_with("alpha_mask") or k.begins_with("tile_discard"):
			u[k] = base[k]
	u.outline_width = width / 100.0
	u.outline_fixed_share = RenderState.number_or(record, "_OutlineFixWidth", 0.5)
	u.outline_tint_mix = 1.0
	_bind_image(record, textures, u, "_OutlineTex", "base_texture")
	if RenderState.bind(record, textures, u, "_OutlineWidthMask", "outline_mask"):
		u.outline_mask_st = base.uv_transform
	var c := _tint(record, "_OutlineColor", Color(0.6, 0.56, 0.73))
	u.base_color = Vector4(1, 1, 1, c.w)
	u.lil_outline_color = Vector3(c.x, c.y, c.z)
	u.lil_outline_lit_color = _tint(record, "_OutlineLitColor", Color(1, 0.2, 0, 0))
	u.lil_outline_lit = _floats(record, ["_OutlineLitScale", "_OutlineLitOffset", "_OutlineLitShadowReceive", "_OutlineLitApplyTex"], [10.0, -8.0, 0.0, 0.0])
	u.lil_outline_lighting = RenderState.number_or(record, "_OutlineEnableLighting", 1.0)
	u.lil_outline_squared = "BLEND" in defines and _int(record, "_OutlineSrcBlend", 5) == 5
	var d: Array[String] = ["OUTLINE"]
	for x in defines:
		if x in ["LILTOON", "BLEND", "BLEND_OVER", "SQUARE_ROOT_BLEND", "BLEND_ADD", "CUTOUT", "OPAQUE_SORTED", "ALPHA_MASK"] or x.begins_with("SPS") or x.begins_with("TILE_DISCARD"):
			d.append(x)
	var cull := _int(record, "_OutlineCull", 1)
	var m: Array[String] = ["cull_disabled" if cull == 0 else "cull_back" if cull == 2 else "cull_front"]
	for x in modes.slice(1):
		if x != "depth_draw_always" and x != "depth_test_disabled":
			m.append(x)
	if ("BLEND" in defines or "OPAQUE_SORTED" in defines) and _on(record, "_OutlineZWrite", 1.0):
		m.append("depth_draw_always")
	return RenderState.shader_material(INCLUDES, m, d, u, RenderState.stencil(record, "_OutlineStencil"))


static func _liltoon(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	u.light_floor = RenderState.number_or(record, "_LightMinLimit", 0.05)
	u.light_cap = RenderState.number_or(record, "_LightMaxLimit", 1.0)
	u.monochrome = RenderState.number_or(record, "_MonochromeLighting", 0.0)
	u.unlit = RenderState.number_or(record, "_AsUnlit", 0.0)
	RenderState.declare_ambient()
	defines.append("LILTOON")
	if "BLEND" in defines:
		u.alpha_cutoff = RenderState.number_or(record, "_Cutoff", 0.001)
	u.lil_flip_normal = RenderState.number_or(record, "_FlipNormal", 0.0) != 0.0
	u.lil_aa = RenderState.number_or(record, "_AAStrength", 1.0)
	if _on(record, "_UseBumpMap") and _bind_over_main(record, textures, u, "_BumpMap", "normal_map"):
		defines.append("NORMAL_MAPPED")
		u.normal_scale = RenderState.number_or(record, "_BumpScale", 1.0)
	_liltoon_alpha_mask(record, textures, u, defines)
	if _on(record, "_UseShadow"):
		defines.append("SHADOW")
		_shadows(record, textures, u, defines, LILTOON_SHADOWS)
		u.lil_shadow_normal = Vector2(RenderState.number_or(record, "_ShadowNormalStrength", 1.0), RenderState.number_or(record, "_Shadow2ndNormalStrength", 1.0))
	if _on(record, "_UseMain2ndTex"):
		defines.append("LIL_LAYER")
		RenderState.bind(record, textures, u, "_Main2ndTex", "lil_layer_texture", "lil_layer_st")
		u.lil_layer_st = RenderState.tiling(record, "_Main2ndTex")
		_bind_image(record, textures, u, "_Main2ndBlendMask", "lil_layer_mask")
		var turn := _vector(record, "_Main2ndTex_ScrollRotate", Vector4.ZERO)
		u.lil_layer_turn = Vector4(turn.x, turn.y, RenderState.number_or(record, "_Main2ndTexAngle", 0.0), turn.w)
		u.lil_layer_color = _tint(record, "_Color2nd", Color.WHITE)
		u.lil_layer_lighting = RenderState.number_or(record, "_Main2ndEnableLighting", 1.0)
		u.lil_layer_modes = Vector4i(_int(record, "_Main2ndTex_UVMode", 0), _int(record, "_Main2ndTexBlendMode", 0), _int(record, "_Main2ndTexAlphaMode", 0), _int(record, "_Main2ndTex_Cull", 0))
		u.lil_layer_decal = _on(record, "_Main2ndTexIsDecal")
	if _on(record, "_UseRimShade"):
		defines.append("LIL_RIM_SHADE")
		u.lil_rim_shade_color = _tint(record, "_RimShadeColor", Color(0.5, 0.5, 0.5))
		u.lil_rim_shade_edge = _floats(record, ["_RimShadeNormalStrength", "_RimShadeBorder", "_RimShadeBlur", "_RimShadeFresnelPower"], [1.0, 0.5, 1.0, 1.0])
		_bind_image(record, textures, u, "_RimShadeMask", "lil_rim_shade_mask")
	if _on(record, "_UseReflection"):
		defines.append("LIL_REFLECTION")
		u.lil_surface = _floats(record, ["_Smoothness", "_Metallic", "_Reflectance", "_GSAAStrength"], [1.0, 0.0, 0.04, 0.0])
		u.lil_reflection_color = _tint(record, "_ReflectionColor", Color.WHITE)
		_bind_over_main(record, textures, u, "_SmoothnessTex", "lil_smoothness_texture")
		_bind_over_main(record, textures, u, "_MetallicGlossMap", "lil_metallic_texture")
		_bind_over_main(record, textures, u, "_ReflectionColorTex", "lil_reflection_texture")
		u.lil_specular_edge = Vector3(RenderState.number_or(record, "_SpecularNormalStrength", 1.0), RenderState.number_or(record, "_SpecularBorder", 0.5), RenderState.number_or(record, "_SpecularBlur", 0.0))
		u.lil_specular_modes = Vector4i(_int(record, "_ApplySpecular", 1), _int(record, "_ApplySpecularFA", 1), _int(record, "_SpecularToon", 1), _int(record, "_ReflectionBlendMode", 1))
		u.lil_reflection_fades = _on(record, "_ReflectionApplyTransparency", 1.0)
	_liltoon_matcaps(record, textures, u, defines)
	if _on(record, "_UseRim"):
		defines.append("LIL_RIM")
		u.lil_rim_color = _tint(record, "_RimColor", Color(0.66, 0.5, 0.48))
		u.lil_rim_indirect_color = _tint(record, "_RimIndirColor", Color.WHITE)
		_bind_over_main(record, textures, u, "_RimColorTex", "lil_rim_texture")
		u.lil_rim_edge = _floats(record, ["_RimNormalStrength", "_RimBorder", "_RimBlur", "_RimFresnelPower"], [1.0, 0.5, 0.65, 3.5])
		u.lil_rim_shares = _floats(record, ["_RimMainStrength", "_RimEnableLighting", "_RimShadowMask", "_RimDirStrength"], [0.0, 1.0, 0.5, 0.0])
		u.lil_rim_direction = _floats(record, ["_RimDirRange", "_RimIndirRange", "_RimIndirBorder", "_RimIndirBlur"], [0.0, 0.0, 0.5, 0.1])
		u.lil_rim_blend = _int(record, "_RimBlendMode", 1)
		u.lil_rim_fades = _on(record, "_RimApplyTransparency", 1.0)
		u.lil_rim_back_hidden = _on(record, "_RimBackfaceMask", 1.0)


static func _liltoon_alpha_mask(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var mode := _int(record, "_AlphaMaskMode", 0)
	if mode == 0 or not ("BLEND" in defines or "CUTOUT" in defines):
		return
	defines.append("ALPHA_MASK")
	_bind_over_main(record, textures, u, "_AlphaMask", "alpha_mask")
	u.alpha_mask_mode = mode
	u.alpha_mask_range = Vector2(RenderState.number_or(record, "_AlphaMaskScale", 1.0), RenderState.number_or(record, "_AlphaMaskValue", 0.0))


## lilToon's two matcaps, LIL_MATCAP0 and LIL_MATCAP1.
static func _liltoon_matcaps(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var unit := Vector4(1, 1, 0, 0)
	var vectors := {"st": PackedVector4Array([unit, unit]), "mask_st": PackedVector4Array([unit, unit]), "color": PackedVector4Array([Vector4.ONE, Vector4.ONE]), "shares": PackedVector4Array([Vector4.ZERO, Vector4.ZERO])}
	var floats := {"normal": PackedFloat32Array([1, 1]), "lod": PackedFloat32Array([0, 0])}
	var ints := {"blend": PackedInt32Array([1, 1]), "flags": PackedInt32Array([0, 0])}
	var any := false
	for i in 2:
		var p := "_MatCap" if i == 0 else "_MatCap2nd"
		if not _on(record, "_UseMatCap" if i == 0 else "_UseMatCap2nd"):
			continue
		any = true
		defines.append("LIL_MATCAP%d" % i)
		var m := {}
		if RenderState.bind(record, textures, m, p + "Tex", "texture"):
			u["lil_matcap%d_texture" % i] = m.texture
		vectors.st[i] = RenderState.tiling(record, p + "Tex")
		if RenderState.bind(record, textures, m, p + "BlendMask", "mask"):
			u["lil_matcap%d_mask" % i] = m.mask
			vectors.mask_st[i] = _over_main(u, m.mask_st)
		vectors.color[i] = _tint(record, p + "Color", Color.WHITE)
		vectors.shares[i] = _floats(record, [p + "Blend", p + "MainStrength", p + "EnableLighting", p + "ShadowMask"], [1.0, 0.0, 1.0, 0.0])
		floats.normal[i] = RenderState.number_or(record, p + "NormalStrength", 1.0)
		floats.lod[i] = RenderState.number_or(record, p + "Lod", 0.0)
		ints.blend[i] = _int(record, p + "BlendMode", 1)
		ints.flags[i] = int(_on(record, p + "ZRotCancel", 1.0)) | int(_on(record, p + "Perspective", 1.0)) << 1 | int(_on(record, p + "ApplyTransparency", 1.0)) << 2 | int(_on(record, p + "BackfaceMask")) << 3
	if any:
		for table: Dictionary in [vectors, floats, ints]:
			for k: String in table:
				u["lil_matcap_" + k] = table[k]


static func _on(record: Dictionary, name: String, default := 0.0) -> bool:
	return RenderState.number_or(record, name, default) != 0.0


static func _int(record: Dictionary, name: String, default: int) -> int:
	return int(RenderState.number_or(record, name, default))


static func _floats(record: Dictionary, names: Array[String], defaults: Array[float]) -> Vector4:
	var out := Vector4()
	for i in 4:
		out[i] = RenderState.number_or(record, names[i], defaults[i])
	return out


static func _tint(record: Dictionary, name: String, default: Color) -> Vector4:
	var c := RenderState.color_or(record, name, default)
	return Vector4(c.r, c.g, c.b, c.a)


## Binds the texture of a property the shader samples at another's tiling.
static func _bind_image(record: Dictionary, textures: Array, u: Dictionary, property: String, uniform: String) -> void:
	var t := RenderState.bound_texture(record, textures, property)
	if t != null:
		u[uniform] = t


## Binds a texture lilToon tiles over the main texture's own tiling.
static func _bind_over_main(record: Dictionary, textures: Array, u: Dictionary, property: String, uniform: String) -> bool:
	if not RenderState.bind(record, textures, u, property, uniform):
		return false
	u[uniform + "_st"] = _over_main(u, u[uniform + "_st"])
	return true


static func _over_main(u: Dictionary, st: Vector4) -> Vector4:
	var main: Vector4 = u.get("uv_transform", Vector4(1, 1, 0, 0))
	return Vector4(main.x * st.x, main.y * st.y, main.z * st.x + st.z, main.w * st.y + st.w)


static func _poiyomi(record: Dictionary, textures: Array, cubemaps: Array, u: Dictionary, defines: Array[String]) -> void:
	u.alpha_offset = 1.0 if RenderState.number_or(record, "_AlphaForceOpaque", 0.0) == 1.0 else RenderState.number_or(record, "_AlphaMod", 0.0)
	# A property 9.3 brought.
	if RenderState.number(record, "_Anisotropy") != null:
		defines.append("POIYOMI_9_3")
	if _on(record, "_AlphaPremultiply"):
		defines.append("PREMULTIPLIED")
	var alpha_mode := _int(record, "_MainAlphaMaskMode", 2)
	if alpha_mode != 0 and ("BLEND" in defines or "CUTOUT" in defines) and RenderState.bind(record, textures, u, "_AlphaMask", "alpha_mask"):
		defines.append("ALPHA_MASK")
		var inverted := _on(record, "_AlphaMaskInvert")
		u.alpha_mask_mode = alpha_mode
		u.alpha_mask_range = Vector2(RenderState.number_or(record, "_AlphaMaskBlendStrength", 1.0), RenderState.number_or(record, "_AlphaMaskValue", 0.0) * (-1.0 if inverted else 1.0))
		u.alpha_mask_invert = inverted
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
	_glitter(record, textures, u, defines)
	_emissions(record, textures, u, defines)
	_audio_link(record, u, defines)
	_post(record, u, defines)
	_surface(record, textures, cubemaps, u, defines)
	if defines.any(func(x: String) -> bool: return x.begins_with("MATCAP") or x.begins_with("RIM") or x in ["DECAL_HUE", "CUBEMAP", "SURFACE", "GLITTER"]) and RenderState.bind(record, textures, u, "_BumpMap", "normal_map"):
		defines.append("NORMAL_MAPPED")
		u.normal_scale = RenderState.number_or(record, "_BumpScale", 1.0)
	_clearcoat(record, textures, cubemaps, u, defines)
	if legacy:
		_ramp_lighting(record, textures, u, defines)
		return
	var mode := int(RenderState.number_or(record, "_LightingMode", POIYOMI_FLAT))
	if mode != POIYOMI_REALISTIC:
		defines.append("AMBIENT_UNDER_CAP")
	if mode != POIYOMI_REALISTIC or "MATCAP_LIT" in defines or "EMISSION_FLUORESCENT" in defines:
		RenderState.declare_ambient()
		defines.append("LIGHT_COLOR_MODE")
		u.light_color_mode = _int(record, "_LightingColorMode", 0)
		u.light_color_unlit = RenderState.number_or(record, "_Unlit_Intensity", 1.0)
	match mode:
		POIYOMI_FLAT:
			pass
		POIYOMI_REALISTIC:
			defines.append("LAMBERT")
		POIYOMI_MULTILAYER:
			defines.append("SHADOW")
			_shadows(record, textures, u, defines, POIYOMI_SHADOWS)
			u.shadow_unambient = RenderState.number_or(record, "_LightingIgnoreAmbientColor", 1.0)
		POIYOMI_SKIN:
			RenderState.declare_ambient()
			defines.append("SKIN")
			var lut := {}
			if RenderState.bind(record, textures, lut, "_SkinLUT", "texture"):
				u.skin_lut = lut.texture
			RenderState.bind(record, textures, u, "_SkinThicknessMap", "skin_thickness")
			u.skin_thickness_shape = Vector2(float(_on(record, "_SkinThicknessMapInvert")), RenderState.number_or(record, "_SkinThicknessPower", 1.0))
			u.skin_scatter = RenderState.number_or(record, "_SssScale", 1.0)
			u.shadow_unambient = RenderState.number_or(record, "_LightingIgnoreAmbientColor", 1.0)
			var under := RenderState.color_or(record, "_LightingShadowColor", Color.WHITE)
			u.shadow_color = Vector3(under.r, under.g, under.b)
			u.shadow_strength = RenderState.number_or(record, "_ShadowStrength", 1.0)
		_:
			defines.append("SHADOW")
			var tint: Color = RenderState.color_or(record, "_1st_ShadeColor" if mode == POIYOMI_SHADEMAP else "_LightingShadowColor", Color.WHITE)
			u.shadow_color = Vector3(tint.r, tint.g, tint.b)
			u.shadow_border = 0.5
			u.shadow_blur = 0.2
			u.shadow_strength = RenderState.number_or(record, "_ShadowStrength", 1.0)
			u.shadow_receive = 1.0


## Poiyomi's multipliers on the light, the emission and the lit colour, and where the record compiles its post-processing
## in, that colour's tint, brightness and lightness. A record whose clips set one draws by POST from its first build: a
## copy keeps its shader as clips move its values (`Restyler.restyle`).
static func _post(record: Dictionary, u: Dictionary, defines: Array[String]) -> void:
	u.emission_post = RenderState.number_or(record, "_PPEmissionMultiplier", 1.0)
	var light := Vector2(RenderState.number_or(record, "_PPLightingMultiplier", 1.0), RenderState.number_or(record, "_PPLightingAddition", 0.0))
	var scale := Vector3.ONE * maxf(RenderState.number_or(record, "_PPFinalColorMultiplier", 1.0), 0.0)
	var lift := 0.0
	var names: Array[String] = ["_PPLightingMultiplier", "_PPLightingAddition", "_PPFinalColorMultiplier"]
	if _compiled(record, "POSTPROCESS", "_PostProcess"):
		names.append_array(["_PPTint", "_PPRGB", "_PPBrightness", "_PPLightness"])
		var tint := _color(record, "_PPTint")
		var rgb := _vector(record, "_PPRGB", Vector4.ONE)
		scale *= Vector3(tint.r * rgb.x, tint.g * rgb.y, tint.b * rgb.z) * RenderState.number_or(record, "_PPBrightness", 1.0)
		lift = RenderState.number_or(record, "_PPLightness", 0.0)
	if light == Vector2(1.0, 0.0) and scale == Vector3.ONE and lift == 0.0 and not names.any(func(name: String) -> bool: return RenderState.clipped(record, name)):
		return
	RenderState.declare_ambient()
	defines.append("POST")
	u.post_light = light
	u.post_scale = scale
	u.post_lift = lift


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


## Poiyomi's four matcaps (README.md, "lilToon and Poiyomi"), each where `_compiled` compiles it in: MATCAP0 to MATCAP3.
static func _matcaps(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var floats := {"border": PackedFloat32Array(), "rotation": PackedFloat32Array(), "smoothness": PackedFloat32Array(), "base_mix": PackedFloat32Array(), "screen": PackedFloat32Array(), "emission": PackedFloat32Array(), "alpha_override": PackedFloat32Array(), "normal": PackedFloat32Array(), "intensity": PackedFloat32Array(), "light_mask": PackedFloat32Array(), "hue_speed": PackedFloat32Array()}
	var light_mixes := PackedFloat32Array()
	var ints := {"hued": PackedInt32Array(), "uv_mode": PackedInt32Array(), "mask_invert": PackedInt32Array(), "global": PackedInt32Array(), "global_blend": PackedInt32Array()}
	var vectors := {"st": PackedVector4Array(), "color": PackedVector4Array(), "blend": PackedVector4Array(), "mask_channel": PackedVector4Array(), "mask_st": PackedVector4Array(), "hue": PackedVector4Array()}
	var circles := PackedVector3Array()
	var any := false
	for i in 4:
		var p := "_Matcap" if i == 0 else "_Matcap%d" % (i + 1)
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
		var c := _themed(record, p + "Color", p + "ColorThemeIndex")
		vectors.color.append(Vector4(c.r, c.g, c.b, RenderState.color_or(record, p + "Color", Color.WHITE).a))
		floats.hue_speed.append(_theme_speed(record, p + "ColorThemeIndex", defines) if on else 0.0)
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
		floats.emission.append(RenderState.number_or(record, p + "EmissionStrength", 0.0) + RenderState.number_or(record, p + "AddToLight", 0.0))
		floats.alpha_override.append(RenderState.number_or(record, p + "AlphaOverride", 0.0))
		floats.normal.append(RenderState.number_or(record, p + "Normal", 1.0))
		floats.light_mask.append(RenderState.number_or(record, p + "LightMask", 0.0))
		if on and floats.light_mask[i] != 0.0:
			_light_masked(record, u, defines)
		light_mixes.append(RenderState.number_or(record, p + "LightColorMix", 0.0))
		if on and not defines.has("MATCAP_LIT") and (light_mixes[i] != 0.0 or RenderState.clipped(record, p + "LightColorMix")):
			RenderState.declare_sun()
			defines.append("MATCAP_LIT")
		var hued := on and _on(record, p + "HueShiftEnabled")
		if hued and not defines.has("MATCAP_HUE"):
			defines.append("MATCAP_HUE")
		ints.hued.append(int(hued))
		vectors.hue.append(_floats(record, [p + "HueShift", p + "HueShiftSpeed", p + "HueShiftColorSpace", p + "HueSelectOrShift"], [0.0, 0.0, 0.0, 1.0]))
		var circle := "_Matcap%dCircleMask" % (0 if i == 0 else i + 1)
		circles.append(Vector3(RenderState.number_or(record, circle + "Enabled", 0.0), RenderState.number_or(record, circle + "Border", 0.45), RenderState.number_or(record, circle + "Blur", 0.1)))
		ints.global.append(int(RenderState.number_or(record, p + "MaskGlobalMask", 0.0)))
		ints.global_blend.append(int(RenderState.number_or(record, p + "MaskGlobalMaskBlendType", 2.0)))
	if not any:
		return
	defines.append("MATCAPS")
	for table: Dictionary in [floats, ints, vectors]:
		for k: String in table:
			u["matcap_" + k] = table[k]
	u.matcap_circle = circles
	if defines.has("MATCAP_LIT"):
		u.matcap_light_mix = light_mixes


## Binds the cube texture `property` names; without one the shader reads `UNASSIGNED_CUBE`.
static func _bind_cube(record: Dictionary, cubemaps: Array, u: Dictionary, defines: Array[String], property: String, uniform: String, define: String) -> void:
	var cube := RenderState.cubemap(record, property)
	if cube >= 0 and cube < cubemaps.size() and cubemaps[cube] is Cubemap:
		defines.append(define)
		u[uniform] = cubemaps[cube]


## Poiyomi's CubeMap (README.md, "lilToon and Poiyomi"): its cube texture, sampled along the reflection, view or
## normal, blended into the base colour and added to the emission, as applyCubemap does.
static func _cubemap(record: Dictionary, textures: Array, cubemaps: Array, u: Dictionary, defines: Array[String]) -> void:
	if not _compiled(record, "_CUBEMAP", "_CubeMapEnabled"):
		return
	defines.append("CUBEMAP")
	_bind_cube(record, cubemaps, u, defines, "_CubeMap", "cubemap_texture", "CUBEMAP_TEXTURE")
	RenderState.bind(record, textures, u, "_CubeMapMask", "cubemap_mask")
	var c := _themed(record, "_CubeMapColor", "_CubeMapColorThemeIndex") * RenderState.number_or(record, "_CubeMapIntensity", 1.0)
	u.cubemap_color = Vector3(c.r, c.g, c.b)
	u.cubemap_hue_speed = _theme_speed(record, "_CubeMapColorThemeIndex", defines)
	var smooth := RenderState.number_or(record, "_CubeMapSmoothness", 1.0)
	u.cubemap_strengths = Vector4(RenderState.number_or(record, "_CubeMapBlendAmount", 1.0), RenderState.number_or(record, "_CubeMapEmissionStrength", 0.0), (1.0 - smooth) * (1.0 - smooth) * 8.0, RenderState.number_or(record, "_CubeMapWorldNormalsStrength", 1.0))
	u.cubemap_modes = Vector4i(int(RenderState.number_or(record, "_CubeMapUVMode", 1.0)), int(RenderState.number_or(record, "_CubemapBlendType", 0.0)), int(RenderState.number_or(record, "_CubeMapMaskUV", 0.0)), int(RenderState.number_or(record, "_CubeMapMaskInvert", 0.0) != 0.0))
	u.cubemap_mask_channel = RenderState.channel(record, "_CubeMapMaskChannel")
	u.cubemap_global = Vector2i(int(RenderState.number_or(record, "_CubeMapMaskGlobalMask", 0.0)), int(RenderState.number_or(record, "_CubeMapMaskGlobalMaskBlendType", 2.0)))


## Poiyomi's clear coat (README.md, "lilToon and Poiyomi"), reflecting its fallback cube texture or an unassigned one's grey.
static func _clearcoat(record: Dictionary, textures: Array, cubemaps: Array, u: Dictionary, defines: Array[String]) -> void:
	if not _compiled(record, "POI_CLEARCOAT", "_ClearCoatBRDF"):
		return
	defines.append("CLEARCOAT")
	_bind_cube(record, cubemaps, u, defines, "_ClearCoatFallback", "clearcoat_fallback", "CLEARCOAT_TEXTURE")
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
	_occlusion(record, textures, u, defines)


## Poiyomi's metallic and specular layer (README.md, "lilToon and Poiyomi"), reflecting its fallback cube texture or an unassigned one's grey.
static func _surface(record: Dictionary, textures: Array, cubemaps: Array, u: Dictionary, defines: Array[String]) -> void:
	if not _compiled(record, "MOCHIE_PBR", "_MochieBRDF"):
		return
	defines.append("SURFACE")
	_bind_cube(record, cubemaps, u, defines, "_MochieReflCube", "surface_fallback", "SURFACE_TEXTURE")
	RenderState.bind(record, textures, u, "_MochieMetallicMaps", "surface_maps")
	u.surface_strengths = _floats(record, ["_MochieMetallicMultiplier", "_MochieRoughnessMultiplier", "_MochieReflectionStrength", "_MochieSpecularStrength"], [0.0, 1.0, 1.0, 1.0])
	var channels := Vector4i()
	var inverted := Vector4i()
	for k in 4:
		channels[k] = _int(record, "_MochieMetallicMaps%sChannel" % ["Metallic", "Roughness", "ReflectionMask", "SpecularMask"][k], k)
		inverted[k] = int(_on(record, "_Mochie%sInvert" % ["MetallicMap", "RoughnessMap", "ReflectionMask", "SpecularMask"][k]))
	u.surface_channels = channels
	u.surface_invert = inverted
	u.surface_second = Vector2(RenderState.number_or(record, "_MochieRoughnessMultiplier2", 1.0), RenderState.number_or(record, "_MochieSpecularStrength2", 1.0) if _on(record, "_Specular2ndLayer") else 0.0)
	var shine := _tint(record, "_MochieSpecularTint", Color.WHITE)
	var reflection := _tint(record, "_MochieReflectionTint", Color.WHITE)
	u.surface_specular_tint = Vector3(shine.x, shine.y, shine.z)
	u.surface_reflection_tint = Vector3(reflection.x, reflection.y, reflection.z)
	var front: Variant = RenderState.number(record, "_RefSpecFresnel")
	# A material brought to 9.2 still saves the property 9.1 read.
	if front != null and not RenderState.declares(record, "_RefSpecFresnelStrength"):
		defines.append("SURFACE_FRESNEL_9_0")
		u.surface_fresnel_sides = Vector2(front, RenderState.number_or(record, "_RefSpecFresnelBack", front))
	else:
		u.surface_fresnel = RenderState.number_or(record, "_RefSpecFresnelStrength", 0.5)
	u.surface_gsaa = Vector2(RenderState.number_or(record, "_PoiGSAAVariance", 0.15) if _on(record, "_MochieGSAAEnabled", 1.0) else -1.0, RenderState.number_or(record, "_PoiGSAAThreshold", 0.1))
	u.surface_lit_fallback = RenderState.number_or(record, "_MochieLitFallback", 1.0)
	u.surface_normal_share = RenderState.number_or(record, "_PBRNormalSelect", 1.0)
	u.surface_unshadowed = _on(record, "_IgnoreCastedShadows")
	_occlusion(record, textures, u, defines)


## Poiyomi's ambient occlusion maps, which darken its clear coat and its metallic and specular layer.
static func _occlusion(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	if "OCCLUSION" in defines:
		return
	var mapped := RenderState.bind(record, textures, u, "_LightingAOMaps", "occlusion_map")
	var global := int(RenderState.number_or(record, "_LightDataAOGlobalMaskR", 0.0))
	if mapped or global > 0:
		defines.append("OCCLUSION")
		u.occlusion_strengths = Vector4(RenderState.number_or(record, "_LightDataAOStrengthR", 1.0), RenderState.number_or(record, "_LightDataAOStrengthG", 0.0), RenderState.number_or(record, "_LightDataAOStrengthB", 0.0), RenderState.number_or(record, "_LightDataAOStrengthA", 0.0))
		u.occlusion_uv = int(RenderState.number_or(record, "_LightingAOMapsUV", 0.0))
		u.occlusion_global = global
		u.occlusion_global_blend = int(RenderState.number_or(record, "_LightDataAOGlobalMaskBlendTypeR", 2.0))


## Compiles in the layers that hide where the light does not reach, by the light map of the record's lighting mode;
## Poiyomi 6's and 7's light map is not drawn.
static func _light_masked(record: Dictionary, u: Dictionary, defines: Array[String]) -> void:
	if "LIGHT_MASKED" in defines or _saves_lighting_type(record):
		return
	defines.append("LIGHT_MASKED")
	match int(RenderState.number_or(record, "_LightingMode", POIYOMI_FLAT)):
		POIYOMI_FLAT:
			u.light_map_kind = 1 if _on(record, "_ForceFlatRampedLightmap", 1.0) else 0
		POIYOMI_SKIN, POIYOMI_REALISTIC, POIYOMI_CLOTH:
			u.light_map_kind = 2
		_:
			u.light_map_kind = 3


## Poiyomi's round glitter that glints by its angle and adds to the emission (README.md, "lilToon and Poiyomi").
static func _glitter(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	if not _compiled(record, "_SUNDISK_SIMPLE", "_GlitterEnable") or _on(record, "_GlitterMode") or _on(record, "_GlitterShape") or _on(record, "_GlitterBlendType"):
		return
	defines.append("GLITTER")
	RenderState.bind(record, textures, u, "_GlitterTexture", "glitter_texture")
	RenderState.bind(record, textures, u, "_GlitterColorMap", "glitter_colors")
	RenderState.bind(record, textures, u, "_GlitterMask", "glitter_mask")
	u.glitter_mask_channel = RenderState.channel(record, "_GlitterMaskChannel")
	u.glitter_masking = Vector3i(int(_on(record, "_GlitterMaskInvert")), _int(record, "_GlitterMaskGlobalMask", 0), _int(record, "_GlitterMaskGlobalMaskBlendType", 2))
	var tint := _themed(record, "_GlitterColor", "_GlitterColorThemeIndex")
	u.glitter_color = Vector4(tint.r, tint.g, tint.b, tint.a)
	u.glitter_hue_speed = _theme_speed(record, "_GlitterColorThemeIndex", defines)
	u.glitter_layers = _int(record, "_GlitterLayers", 2)
	var pan := _vector(record, "_GlitterUVPanning", Vector4.ZERO)
	u.glitter_cells = Vector4(RenderState.number_or(record, "_GlitterFrequency", 300.0), RenderState.number_or(record, "_GlitterRandomLocation", 1.0), pan.x, pan.y)
	var sizes := _vector(record, "_GlitterMinMaxSize", Vector4(0.1, 0.5, 0.0, 1.0))
	u.glitter_size = Vector3(-1.0 if _on(record, "_GlitterRandomSize") else RenderState.number_or(record, "_GlitterSize", 0.3), sizes.x, sizes.y)
	u.glitter_shine = _floats(record, ["_GlitterMinBrightness", "_GlitterBrightness", "_GlitterSpeed", "_GlitterAngleRange"], [0.0, 3.0, 10.0, 90.0])
	u.glitter_glint = Vector2(RenderState.number_or(record, "_GlitterBias", 0.8), RenderState.number_or(record, "_GlitterContrast", 300.0))
	u.glitter_shares = Vector3(RenderState.number_or(record, "_GlitterUseNormals", 0.0), RenderState.number_or(record, "_GlitterUseSurfaceColor", 0.0), RenderState.number_or(record, "_GlitterHideInShadow", 0.0))
	if u.glitter_shares.z != 0.0:
		_light_masked(record, u, defines)
	var saturations := _vector(record, "_GlitterMinMaxSaturation", Vector4(0.8, 1.0, 0.0, 1.0))
	var values := _vector(record, "_GlitterMinMaxBrightness", Vector4(0.8, 1.0, 0.0, 1.0))
	u.glitter_hues = Vector4(saturations.x if _on(record, "_GlitterRandomColors") else -1.0, saturations.y, values.x, values.y)


## Poiyomi's two rim lights in its own style (README.md, "lilToon and Poiyomi"), each its own define, RIM0 and RIM1;
## a `legacy` record's as Poiyomi 6 and 7 draw theirs, under RIM_LEGACY.
static func _rims(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String], legacy: bool) -> void:
	var floats := {"power": PackedFloat32Array([1, 1]), "width": PackedFloat32Array([0.8, 0.8]), "sharpness": PackedFloat32Array([0.25, 0.25]), "blend": PackedFloat32Array([1, 1]), "base_mix": PackedFloat32Array([0, 0]), "brightness": PackedFloat32Array([1, 1]), "emission": PackedFloat32Array([0, 0]), "bias": PackedFloat32Array([0, 0]), "normal": PackedFloat32Array([1, 1])}
	var ints := {"invert": PackedInt32Array([0, 0]), "mode": PackedInt32Array([0, 0]), "mask_invert": PackedInt32Array([0, 0])}
	var vectors := {"color": PackedVector4Array([Vector4.ONE, Vector4.ONE]), "texture_st": PackedVector4Array([Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0)]), "mask_st": PackedVector4Array([Vector4(1, 1, 0, 0), Vector4(1, 1, 0, 0)]), "mask_channel": PackedVector4Array([Vector4(1, 0, 0, 0), Vector4(1, 0, 0, 0)]), "shadow": PackedVector4Array([Vector4.ZERO, Vector4.ZERO])}
	var edge_pairs := PackedVector2Array([Vector2.ZERO, Vector2.ZERO])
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
		if not legacy and _on(record, p + "ShadowToggle"):
			_light_masked(record, u, defines)
			if not "RIM_SHADOWED" in defines:
				defines.append("RIM_SHADOWED")
			vectors.shadow[i] = Vector4(RenderState.number_or(record, p + "ShadowMaskStrength", 1.0), float(_on(record, p + "ShadowMaskInvert")), RenderState.number_or(record, p + "ShadowWidth", 0.0), RenderState.number_or(record, p + "ShadowMaskRampType", 0.0))
			var edges: Vector4 = _vector(record, p + "ShadowAlpha", Vector4(0, 0, 0, 1))
			edge_pairs[i] = Vector2(edges.x, edges.y)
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
	u.rim_shadow_edges = edge_pairs


## Poiyomi's four emissions (README.md, "lilToon and Poiyomi"), each where `_compiled` compiles it in: EMISSION0 to
## EMISSION3, with EMISSIONn_MAP and EMISSIONn_MASK where it binds them.
static func _emissions(record: Dictionary, textures: Array, u: Dictionary, defines: Array[String]) -> void:
	var floats := {"strength": PackedFloat32Array([0, 0, 0, 0]), "base_mix": PackedFloat32Array([0, 0, 0, 0]), "replace": PackedFloat32Array([0, 0, 0, 0]), "fluorescence": PackedFloat32Array([0, 0, 0, 0]), "center_out_speed": PackedFloat32Array([0, 0, 0, 0]), "scroll_velocity": PackedFloat32Array([0, 0, 0, 0]), "scroll_interval": PackedFloat32Array([1, 1, 1, 1]), "scroll_width": PackedFloat32Array([0, 0, 0, 0]), "scroll_offset": PackedFloat32Array([0, 0, 0, 0]), "hue_speed": PackedFloat32Array([0, 0, 0, 0])}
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
		floats.hue_speed[i] = _theme_speed(record, "_EmissionColor%sThemeIndex" % n, defines)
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
		floats.fluorescence[i] = RenderState.number_or(record, "_EmissionFluorescence" + n, 0.0)
		if not "EMISSION_FLUORESCENT" in defines and (floats.fluorescence[i] != 0.0 or RenderState.clipped(record, "_EmissionFluorescence" + n)):
			RenderState.declare_sun()
			defines.append("EMISSION_FLUORESCENT")
		ints.center_out[i] = int(RenderState.number_or(record, "_EmissionCenterOutEnabled" + n, 0.0) == 1.0)
		floats.center_out_speed[i] = RenderState.number_or(record, "_EmissionCenterOutSpeed" + n, 5.0)
		if _emission_scrolls(record, i):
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
## texture `audio_link`: each emission's add, multiply and centre-out, and each matcap's intensity, emission and
## alpha adds, as AUDIO_LINK.
static func _audio_link(record: Dictionary, u: Dictionary, defines: Array[String]) -> void:
	var terms: Variant = record.get(RenderState.AUDIO_LINK_TERMS)
	if not terms is Dictionary:
		return
	defines.append("AUDIO_LINK")
	RenderState.declare_audio_link()
	u.audio_link_on = 1.0 if RenderState.number_or(record, terms.anim_toggle_property, terms.anim_toggle) != 0.0 else 0.0
	u.audio_link_texel = PackedInt32Array(terms.texels)
	if terms.get("overrides") is Array:
		u.audio_link_overridden = true
		u.audio_link_override = Vector4(terms.overrides[0], terms.overrides[1], terms.overrides[2], terms.overrides[3])
	var bands := PackedInt32Array()
	var ranges := PackedVector2Array()
	var slots := []
	var center_outs := PackedVector2Array()
	for slot in 4:
		var e: Variant = terms.emissions[slot]
		for k: String in ["add", "multiply", "center_out"]:
			slots.append(e.get(k) if e is Dictionary else null)
		center_outs.append(Vector2(slots[-1].size, slots[-1].duration) if slots[-1] is Dictionary else Vector2(0, 1))
	for slot in 4:
		var m: Variant = terms.matcaps[slot]
		for k: String in ["intensity_add", "emission_add", "alpha_add"]:
			slots.append(m.get(k) if m is Dictionary else null)
	for t: Variant in slots:
		bands.append(AUDIO_LINK_BANDS.find(t.band) if t is Dictionary else -1)
		ranges.append(Vector2(t.range[0], t.range[1]) if t is Dictionary else Vector2.ZERO)
	u.audio_link_band = bands
	u.audio_link_range = ranges
	u.audio_link_center_out = center_outs


## The linear colour `name`, or the theme colour its `theme` index picks (1 to 4, as poiThemeColor reads it).
static func _themed(record: Dictionary, name: String, theme: String) -> Color:
	var i := _theme_index(record, theme)
	return _theme(record, i) if i >= 0 else _color(record, name)


## Which theme colour the property `theme` picks, 0 to 3, or -1 for none.
static func _theme_index(record: Dictionary, theme: String) -> int:
	var i := int(RenderState.number_or(record, theme, 0.0))
	return i - 1 if i >= 1 and i <= 4 else -1


## The colour `name` as Poiyomi's shader receives it, linear unless its locker baked it in unconverted.
static func _color(record: Dictionary, name: String) -> Color:
	if name in POIYOMI_UNCONVERTED and not RenderState.reads(record, RenderState.read_under(record, name)):
		var saved: Variant = RenderState.saved_color(record, name)
		if saved is Color:
			return saved
	return RenderState.color_or(record, name, Color.WHITE)


## Poiyomi's theme colour `i` in linear light, turned by its saved hue, saturation and value at its HDR exposure, as
## its calculateGlobalThemes turns it.
static func _theme(record: Dictionary, i: int) -> Color:
	var c := _color(record, "_GlobalThemeColor%d" % i)
	var scale := maxf(1.0, maxf(c.r, maxf(c.g, c.b)))
	var sdr := Color(c.r / scale, c.g / scale, c.b / scale)
	var turned := Color.from_hsv(fposmod(sdr.h + RenderState.number_or(record, "_GlobalThemeHue%d" % i, 0.0), 1.0), clampf(sdr.s + RenderState.number_or(record, "_GlobalThemeSaturation%d" % i, 0.0), 0.0, 1.0), clampf(sdr.v + RenderState.number_or(record, "_GlobalThemeValue%d" % i, 0.0), 0.0, 1.0))
	return Color(turned.r * scale, turned.g * scale, turned.b * scale)


## Whether an emission of `record` scrolls over the mesh's positions or colours.
static func scrolls(record: Variant) -> bool:
	return record is Dictionary and str(record.get("shader")) == "poiyomi" and range(4).any(func(i: int) -> bool: return _emission_scrolls(record, i))


static func _emission_scrolls(record: Dictionary, i: int) -> bool:
	var n := "" if i == 0 else str(i)
	return _compiled(record, EMISSION_KEYWORDS[i], "_EnableEmission" + n) and RenderState.number_or(record, "_ScrollingEmission" + n, 0.0) == 1.0


## The turns per twenty seconds of the theme colour the `theme` index picks, with THEME_HUE where one can turn.
static func _theme_speed(record: Dictionary, theme: String, defines: Array[String]) -> float:
	var picked := _theme_index(record, theme)
	for i in range(4) if RenderState.clipped(record, theme) else [picked]:
		var name := "_GlobalThemeHueSpeed%d" % i
		if i >= 0 and (_on(record, name) or RenderState.clipped(record, name)) and not "THEME_HUE" in defines:
			defines.append("THEME_HUE")
	return RenderState.number_or(record, "_GlobalThemeHueSpeed%d" % picked, 0.0) if picked >= 0 else 0.0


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
