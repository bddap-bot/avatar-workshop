extends SceneTree

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
var failures := 0
var count := 0


func check(ok: bool, label: String) -> void:
	count += 1
	if not ok:
		printerr("FAIL: " + label)
		failures += 1


func f(v: float) -> Dictionary:
	return {"float": v}


func c(r: float, g: float, b: float, a := 1.0) -> Dictionary:
	return {"color": [r, g, b, a]}


func tex(i: int, tiling := [1.0, 1.0], offset := [0.0, 0.0]) -> Dictionary:
	return {"texture": {"texture": i, "tiling": tiling, "offset": offset}}


func mix() -> Dictionary:
	return {"srcColor": "srcAlpha", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "one", "colorOp": "add", "alphaOp": "add"}


func code(m: ShaderMaterial) -> String:
	return m.shader.code


func near(a: Variant, b: Variant) -> bool:
	return a is Vector4 and b is Vector4 and a.is_equal_approx(b) or a is Vector2 and b is Vector2 and a.is_equal_approx(b) or a is Vector3 and b is Vector3 and a.is_equal_approx(b) or (a is float and b is float and is_equal_approx(a, b))


func _init() -> void:
	var image := Image.create(2, 2, false, Image.FORMAT_RGBA8)
	var textures: Array = [ImageTexture.create_from_image(image), ImageTexture.create_from_image(image)]
	check(Toon.material({"shader": "mtoon"}, textures, null, 0, false) == null and Toon.material({"shader": "standard"}, textures, null, 0, false) == null and Toon.material("malformed", textures, null, 0, false) == null, "only lilToon and Poiyomi records are drawn as toon")

	var lil := Toon.material({"shader": "liltoon", "cull": "off", "declared": {"_Color": c(0.5, 0.5, 0.5, 0.75), "_MainTex": tex(1, [2.0, 1.0], [0.25, 0.0]), "_UseShadow": f(0), "_LightMinLimit": f(0.1), "_LightMaxLimit": f(0.8), "_AsUnlit": f(0.25)}}, textures, null, 0, false)
	var half := Color(0.5, 0.5, 0.5).srgb_to_linear().r
	check(near(lil.get_shader_parameter("base_color"), Vector4(half, half, half, 0.75)), "the base colour is decoded from sRGB, its alpha kept")
	check(lil.get_shader_parameter("base_texture") == textures[1] and near(lil.get_shader_parameter("uv_transform"), Vector4(2, 1, 0.25, 0)), "the main texture by index, with Unity's tiling and offset")
	check(near(lil.get_shader_parameter("light_floor"), 0.1) and near(lil.get_shader_parameter("light_cap"), 0.8) and near(lil.get_shader_parameter("unlit"), 0.25), "lilToon's light limits and unlit share")
	check(not code(lil).contains("SHADOW") and not code(lil).contains("BLEND") and code(lil).contains("cull_disabled"), "lilToon without shadows lights flat, opaque, two-sided")

	var shaded := Toon.material({"shader": "liltoon", "declared": {"_UseShadow": f(1), "_ShadowColor": c(0.5, 0.25, 1.0), "_ShadowBorder": f(0.4), "_ShadowBlur": f(0.2), "_ShadowStrength": f(0.6), "_Shadow2ndColor": c(0.0, 0.0, 0.0, 0.5), "_Shadow2ndBorder": f(0.2), "_ShadowColorTex": tex(0), "_ShadowMainStrength": f(0.3), "_ShadowBorderRange": f(0.05)}}, textures, null, 0, false)
	var sc := Color(0.5, 0.25, 1.0).srgb_to_linear()
	check(code(shaded).contains("#define SHADOW") and near(shaded.get_shader_parameter("shadow_color"), Vector3(sc.r, sc.g, sc.b)), "lilToon's shadow colour, linear")
	check(near(shaded.get_shader_parameter("shadow_border"), 0.4) and near(shaded.get_shader_parameter("shadow_blur"), 0.2) and near(shaded.get_shader_parameter("shadow_strength"), 0.6), "its border, blur and strength")
	check(near(shaded.get_shader_parameter("shadow2_color"), Vector4(0, 0, 0, 0.5)) and near(shaded.get_shader_parameter("shadow2_border"), 0.2), "its second shadow by the colour's alpha")
	check(shaded.get_shader_parameter("shadow_texture") == textures[0] and near(shaded.get_shader_parameter("shadow_main"), 0.3) and near(shaded.get_shader_parameter("shadow_edge_range"), 0.05), "its shadow colour texture, main colour share and border range")

	var flat := Toon.material({"shader": "poiyomi", "renderQueue": 2460, "blend": mix(), "depthWrite": true, "declared": {"_LightingMode": f(5), "_Color": c(0.2, 0.2, 0.2), "_AlphaMod": f(-0.15), "_LightingCap": f(2.0), "_LightingMinLightBrightness": f(0.05)}}, textures, null, -6, false)
	check(not code(flat).contains("SHADOW") and not code(flat).contains("LAMBERT"), "Poiyomi's Flat mode lights by the light colour alone")
	check(code(flat).contains("#define AMBIENT_UNDER_CAP") and not code(Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": f(6)}}, textures, null, 0, false)).contains("AMBIENT_UNDER_CAP"), "its light colour takes the ambient light under the cap, but under Realistic")
	check(near(flat.get_shader_parameter("alpha_offset"), -0.15) and near(flat.get_shader_parameter("light_cap"), 2.0) and near(flat.get_shader_parameter("light_floor"), 0.05), "its alpha offset, light cap and minimum brightness")
	check(code(flat).contains("#define BLEND") and code(flat).contains("blend_mix") and code(flat).contains("depth_draw_always") and flat.render_priority == -6, "a blended record mixes in its queue's order with its depth writes")
	check(Toon.material({"shader": "poiyomi", "declared": {"_LightingCapEnabled": f(0), "_LightingCap": f(1.0)}}, textures, null, 0, false).get_shader_parameter("light_cap") > 100.0, "a disabled cap does not clamp")
	check(near(Toon.material({"shader": "poiyomi", "declared": {"_AlphaForceOpaque": f(1), "_AlphaMod": f(-0.5)}}, textures, null, 0, false).get_shader_parameter("alpha_offset"), 1.0), "forced opacity lifts alpha to one")

	check(code(Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": f(6)}}, textures, null, 0, false)).contains("#define LAMBERT"), "Realistic lights as Lambert")
	var layered := Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": f(1), "_ShadowColor": c(0.7, 0.75, 0.85), "_ShadowBorder": f(0.3)}}, textures, null, 0, false)
	var lc := Color(0.7, 0.75, 0.85).srgb_to_linear()
	check(code(layered).contains("#define SHADOW") and near(layered.get_shader_parameter("shadow_color"), Vector3(lc.r, lc.g, lc.b)) and near(layered.get_shader_parameter("shadow_border"), 0.3), "Multilayer Math shades as lilToon's shadows")
	var layered_more := Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": f(1), "_ShadowColorTex": tex(0), "_ShadowMainStrength": f(0.5), "_ShadowReceive": f(1)}}, textures, null, 0, false)
	check(layered_more.get_shader_parameter("shadow_texture") == textures[0] and near(layered_more.get_shader_parameter("shadow_main"), 0.5) and near(layered_more.get_shader_parameter("shadow_receive"), 1.0) and near(layered_more.get_shader_parameter("shadow_edge_color"), Vector3(1, 0, 0)), "with its shadow colour texture, main colour share, shadow receiving and its own default border colour")
	check(near(layered_more.get_shader_parameter("shadow2_color"), Vector4(0, 0, 0, 0)) and near(layered_more.get_shader_parameter("shadow2_blur"), 0.3), "Poiyomi's own defaults: no second shadow unless saved")
	var tiled := Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": f(1), "_MainTex": tex(1, [2.0, 2.0]), "_ShadowColorTex": tex(0, [3.0, 1.0], [0.5, 0.0])}}, textures, null, 0, false)
	var lil_tiled := Toon.material({"shader": "liltoon", "declared": {"_UseShadow": f(1), "_MainTex": tex(1, [2.0, 2.0]), "_ShadowColorTex": tex(0, [3.0, 1.0])}}, textures, null, 0, false)
	check(code(tiled).contains("#define SHADOW_OWN_ST") and near(tiled.get_shader_parameter("shadow_st"), Vector4(3, 1, 0.5, 0)) and not code(lil_tiled).contains("SHADOW_OWN_ST") and near(lil_tiled.get_shader_parameter("uv_transform"), Vector4(2, 2, 0, 0)) and near(tiled.get_shader_parameter("shadow_texture_tints"), 1.0) and lil_tiled.get_shader_parameter("shadow_texture_tints") == null, "Poiyomi samples its shadow texture through its own tiling, lilToon at the main texture's UVs")
	var shademap := Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": f(4), "_1st_ShadeColor": c(0.5, 0.5, 0.5), "_LightingShadowColor": c(1, 0, 0), "_ShadowStrength": f(0.5)}}, textures, null, 0, false)
	check(code(shademap).contains("#define SHADOW") and near(shademap.get_shader_parameter("shadow_color"), Vector3(half, half, half)) and near(shademap.get_shader_parameter("shadow_strength"), 0.5), "ShadeMap falls back to one band in its first shade colour")
	var ramp := Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": f(0), "_LightingShadowColor": c(1, 0, 0)}}, textures, null, 0, false)
	check(code(ramp).contains("#define SHADOW") and near(ramp.get_shader_parameter("shadow_color"), Vector3(1, 0, 0)), "a mode without its own form falls back to one band in its shadow tint")
	check(not code(Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": {"float": INF}}}, textures, null, 0, false)).contains("SHADOW"), "a missing or malformed mode is Poiyomi's default, Flat")

	var matcap := Toon.material({"shader": "poiyomi", "keywords": ["POI_MATCAP0", "COLOR_GRADING_HDR_3D"], "declared": {"_LightingMode": f(5), "_MatcapEnable": f(0), "_MatcapUVMode": f(1), "_Matcap": tex(0, [1.0, 1.0], [0.1, 0.0]), "_MatcapColor": c(1, 1, 1), "_MatcapIntensity": f(0.5), "_MatcapReplace": f(0.2), "_MatcapMultiply": f(1), "_MatcapAdd": f(0.3), "_MatcapMixed": f(0.4), "_MatcapBorder": f(0.5), "_MatcapBaseColorMix": f(1), "_MatcapMask": tex(1), "_MatcapMaskChannel": f(2), "_MatcapMaskInvert": f(1), "_Matcap2UVMode": f(2), "_Matcap2": tex(1), "_Matcap2Smoothness": f(0.25), "_Matcap2Rotation": f(0.5), "_Matcap2Multiply": f(0.75), "_Matcap2CircleMaskEnabled": f(1), "_Matcap2CircleMaskBorder": f(0.3), "_Matcap2MaskGlobalMask": f(3), "_Matcap2MaskGlobalMaskBlendType": f(4)}}, textures, null, 0, false)
	check(code(matcap).contains("#define MATCAP0") and code(matcap).contains("#define MATCAP1") and matcap.get_shader_parameter("matcap0_texture") == textures[0] and near(matcap.get_shader_parameter("matcap_st")[0], Vector4(1, 1, 0.1, 0)) and matcap.get_shader_parameter("matcap_uv_mode") == PackedInt32Array([1, 2, 1, 1]), "Poiyomi's first two matcaps, by their keywords, whatever their toggles, each with its texture's offset and UV mode")
	check(near(matcap.get_shader_parameter("matcap_color")[0], Vector4(1, 1, 1, 1)) and matcap.get_shader_parameter("matcap_intensity") == PackedFloat32Array([0.5, 1, 1, 1]) and near(matcap.get_shader_parameter("matcap_blend")[0], Vector4(0.2, 1, 0.3, 0.4)) and matcap.get_shader_parameter("matcap_base_mix") == PackedFloat32Array([1, 0, 0, 0]), "the first's colour and intensity; its replace, multiply, add and mixed shares and base colour share")
	check(matcap.get_shader_parameter("matcap0_mask") == textures[1] and near(matcap.get_shader_parameter("matcap_mask_channel")[0], Vector4(0, 0, 1, 0)) and matcap.get_shader_parameter("matcap_mask_invert") == PackedInt32Array([1, 0, 0, 0]), "its mask's channel, inverted")
	check(matcap.get_shader_parameter("matcap1_texture") == textures[1] and near(matcap.get_shader_parameter("matcap_blend")[1], Vector4(0, 0.75, 0, 0)) and matcap.get_shader_parameter("matcap_smoothness") == PackedFloat32Array([1, 0.25, 1, 1]) and matcap.get_shader_parameter("matcap_rotation") == PackedFloat32Array([0, 0.5, 0, 0]), "the second's texture, shares at Poiyomi's defaults where unsaved (no replace), smoothness and rotation")
	check(near(matcap.get_shader_parameter("matcap_circle")[1], Vector3(1, 0.3, 0.1)) and near(matcap.get_shader_parameter("matcap_circle")[0], Vector3(0, 0.45, 0.1)) and matcap.get_shader_parameter("matcap_global") == PackedInt32Array([0, 3, 0, 0]) and matcap.get_shader_parameter("matcap_global_blend") == PackedInt32Array([2, 4, 2, 2]), "its circle mask and global mask")
	var terms := {"anim_toggle": 1.0, "anim_toggle_property": "_AudioLinkAnimToggle_Locked", "smoothing": [0.5, 0.0, 0.0, 0.0], "texels": [1859, 128, 256, 384, 2824], "overrides": null, "emissions": [{"add": {"band": "treble", "range": [0.0, 2.0]}, "multiply": null, "center_out": {"band": "volume", "range": [0.5, 1.0], "size": 0.25, "duration": -0.5}}, null, null, null], "matcaps": [null, {"alpha_add": {"band": "lowMid", "range": [-1.0, 0.0]}, "emission_add": null, "intensity_add": null}, null, null]}
	var linked := {"shader": "poiyomi", "keywords": ["_EMISSION"], "declared": {"_EnableOutlines": f(1), "_LineWidth": f(1)}, RenderState.AUDIO_LINK_TERMS: terms}
	var audio_link := Toon.material(linked, textures, null, 0, false)
	check(code(audio_link).contains("#define AUDIO_LINK") and audio_link.get_shader_parameter("audio_link_texel") == PackedInt32Array([1859, 128, 256, 384, 2824]) and near(audio_link.get_shader_parameter("audio_link_on"), 1.0), "AudioLink terms compile AUDIO_LINK in, reading the texels the core names, on at the anim toggle's rest value")
	check(audio_link.get_shader_parameter("audio_link_band") == PackedInt32Array([3, -1, 4, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 1, -1, -1, -1, -1, -1, -1]) and near(audio_link.get_shader_parameter("audio_link_range")[0], Vector2(0, 2)) and near(audio_link.get_shader_parameter("audio_link_range")[2], Vector2(0.5, 1)) and near(audio_link.get_shader_parameter("audio_link_range")[17], Vector2(-1, 0)) and near(audio_link.get_shader_parameter("audio_link_center_out")[0], Vector2(0.25, -0.5)), "each term's band and range by slot, absent ones -1: the emission's add and centre-out, the second matcap's alpha add")
	check(audio_link.next_pass != null and not code(audio_link.next_pass).contains("AUDIO_LINK"), "the outline pass draws no AudioLink")
	var off := linked.duplicate(true)
	off.declared["_AudioLinkAnimToggle_Locked"] = f(0)
	check(near(Toon.material(off, textures, null, 0, false).get_shader_parameter("audio_link_on"), 0.0), "the anim toggle, under the name its shader renamed it to, holds AudioLink off at 0")
	check(not code(Toon.material({"shader": "poiyomi", "keywords": ["_EMISSION"], "declared": {"_EnableAudioLink": f(1)}}, textures, null, 0, false)).contains("AUDIO_LINK"), "a record without the core's terms draws no AudioLink")
	var bumped := Toon.material({"shader": "poiyomi", "declared": {"_MatcapEnable": f(1), "_Matcap": tex(0), "_MatcapNormal": f(0.25), "_BumpMap": tex(1, [4.0, 4.0]), "_BumpScale": f(0.5)}}, textures, null, 0, false)
	check(code(bumped).contains("#define NORMAL_MAPPED") and bumped.get_shader_parameter("normal_map") == textures[1] and near(bumped.get_shader_parameter("normal_map_st"), Vector4(4, 4, 0, 0)) and is_equal_approx(bumped.get_shader_parameter("normal_scale"), 0.5) and is_equal_approx(bumped.get_shader_parameter("matcap_normal")[0], 0.25) and not code(Toon.material({"shader": "poiyomi", "declared": {"_BumpMap": tex(1)}}, textures, null, 0, false)).contains("NORMAL_MAPPED"), "a matcap turns toward the normal map's normal by its strength; no matcap, no normal map read")
	check(code(Toon.material({"shader": "poiyomi", "declared": {"_MatcapEnable": f(1), "_Matcap": tex(0)}}, textures, null, 0, false)).contains("#define MATCAP0") and not code(Toon.material({"shader": "poiyomi", "declared": {"_MatcapEnable": f(0), "_Matcap": tex(0)}}, textures, null, 0, false)).contains("MATCAP"), "a matcap whose toggle is on is drawn without its keyword, as a locked shader compiles it; one with neither is not")

	var decals := Toon.material({"shader": "poiyomi", "keywords": ["GEOM_TYPE_BRANCH", "GEOM_TYPE_FROND", "POI_GLOBALMASK_TEXTURES"], "declared": {"_DecalEnabled": f(0), "_DecalTexture": tex(0, [2.0, 1.0]), "_DecalColor": c(0.5, 0.5, 0.5, 0.5), "_DecalBlendType": f(2), "_DecalBlendAlpha": f(0.4), "_DecalAlphaIntensity": f(1.5), "_DecalPosition": {"vector": [0.25, 0.75, 0, 0]}, "_DecalScale": {"vector": [0.5, 0.25, 1, 0]}, "_DecalSideOffset": {"vector": [0.1, 0, 0, 0.2]}, "_DecalRotation": f(30), "_DecalRotationSpeed": f(2), "_Decal0MaskChannel": f(2), "_Decal0FaceMask": f(1), "_Decal0GlobalMask": f(6), "_Decal0GlobalMaskBlendType": f(0), "_DecalOverrideAlpha": f(3), "_Decal0OverrideAlphaMode": f(1), "_DecalTiled": f(1), "_DecalSymmetryMode": f(2), "_DecalTextureUV": f(1), "_DecalEmissionStrength": f(3), "_DecalTexture1": tex(1), "_DecalTexture2": {"texture": {"tiling": [1, 1], "offset": [0, 0]}}, "_DecalMask": tex(1), "_GlobalMaskTexture1": tex(0, [1.0, 3.0])}}, textures, null, 0, false)
	check(code(decals).contains("#define DECAL0\n") and code(decals).contains("#define DECAL2\n") and decals.get_shader_parameter("decal2_texture") == null and not code(decals).contains("DECAL1") and not code(decals).contains("DECAL3"), "Poiyomi's decals by their keywords, one without a texture drawing its colour alone")
	check(decals.get_shader_parameter("decal0_texture") == textures[0] and decals.get_shader_parameter("decal1_texture") == null and near(decals.get_shader_parameter("decal_st")[0], Vector4(2, 1, 0, 0)) and near(decals.get_shader_parameter("decal_color")[0], Vector4(half, half, half, 0.5)) and near(decals.get_shader_parameter("decal_color")[2], Vector4.ONE), "the first's texture, tiling and linear colour; an unsaved colour is white")
	check(near(decals.get_shader_parameter("decal_place")[0], Vector4(0.25, 0.75, 0.5, 0.25)) and near(decals.get_shader_parameter("decal_side")[0], Vector4(0.1, 0, 0, 0.2)) and near(decals.get_shader_parameter("decal_spin")[0], Vector2(30, 2)) and near(decals.get_shader_parameter("decal_place")[2], Vector4(0.5, 0.5, 1, 1)), "its position, scale, side offsets and spin; Poiyomi's defaults where unsaved")
	check(decals.get_shader_parameter("decal_blend") == PackedFloat32Array([2, 0, 0, 0]) and decals.get_shader_parameter("decal_alpha") == PackedFloat32Array([0.4, 1, 1, 1]) and decals.get_shader_parameter("decal_intensity") == PackedFloat32Array([1.5, 1, 1, 1]) and decals.get_shader_parameter("decal_emission") == PackedFloat32Array([3, 0, 0, 0]), "its blend type, blend alpha, alpha intensity and emission")
	check(near(decals.get_shader_parameter("decal_mask_channel")[0], Vector4(0, 0, 1, 0)) and near(decals.get_shader_parameter("decal_mask_channel")[3], Vector4(0, 0, 0, 1)) and decals.get_shader_parameter("decal_mask") == textures[1], "its mask channel, each slot's own by default")
	check(decals.get_shader_parameter("decal_faces") == PackedInt32Array([1, 0, 0, 0]) and decals.get_shader_parameter("decal_global") == PackedInt32Array([6, 0, 0, 0]) and decals.get_shader_parameter("decal_global_blend") == PackedInt32Array([0, 2, 2, 2]) and decals.get_shader_parameter("decal_override") == PackedInt32Array([3, 0, 0, 0]) and decals.get_shader_parameter("decal_override_bounds") == PackedInt32Array([1, 0, 0, 0]), "its face mask, global mask and alpha override")
	check(decals.get_shader_parameter("decal_tiled") == PackedInt32Array([1, 0, 0, 0]) and decals.get_shader_parameter("decal_symmetry") == PackedInt32Array([2, 0, 0, 0]) and decals.get_shader_parameter("decal_uv") == PackedInt32Array([1, 0, 0, 0]), "its tiling, symmetry and UV set")
	check(decals.get_shader_parameter("global_mask1") == textures[0] and decals.get_shader_parameter("global_mask0") == null and near(decals.get_shader_parameter("global_mask_st")[1], Vector4(1, 3, 0, 0)), "the global mask textures, each with its tiling")
	check(Toon.material({"shader": "poiyomi", "declared": {"_GlobalMaskTexturesEnable": f(1), "_GlobalMaskTexture2": tex(1)}}, textures, null, 0, false).get_shader_parameter("global_mask2") == textures[1] and Toon.material({"shader": "poiyomi", "declared": {"_GlobalMaskTexture2": tex(1)}}, textures, null, 0, false).get_shader_parameter("global_mask2") == null, "global mask textures whose toggle is on are bound without their keyword; with neither they are not")
	check(code(Toon.material({"shader": "poiyomi", "declared": {"_DecalEnabled3": f(1), "_DecalTexture3": tex(0)}}, textures, null, 0, false)).contains("#define DECAL3\n") and not code(Toon.material({"shader": "poiyomi", "declared": {"_DecalEnabled": f(0), "_DecalTexture": tex(0)}}, textures, null, 0, false)).contains("DECAL"), "a decal whose toggle is on is drawn without its keyword; one with neither is not")

	var cube := Cubemap.new()
	var coated := Toon.material({"shader": "poiyomi", "keywords": ["POI_CLEARCOAT"], "declared": {"_ClearCoatBRDF": f(0), "_ClearCoatFallback": {"texture": {"cubemap": 1, "tiling": [1, 1], "offset": [0, 0]}}, "_ClearCoatMaps": tex(1), "_ClearCoatStrength": f(0.5), "_ClearCoatSmoothness": f(0.8), "_ClearCoatMapsRoughnessChannel": f(4), "_ClearCoatSmoothnessMapInvert": f(1), "_ClearCoatSpecularStrengthGlobalMask": f(2), "_ClearCoatSpecularStrengthGlobalMaskBlendType": f(5), "_ClearCoatReflectionTint": c(0.5, 0.5, 0.5), "_ClearcoatFresnelStrength": f(0.25), "_ClearCoatGSAAEnabled": f(0), "_ClearCoatLitFallback": f(0)}}, textures, null, 0, false, [null, cube])
	check(code(coated).contains("#define CLEARCOAT") and coated.get_shader_parameter("clearcoat_fallback") == cube and code(coated).contains("#define CLEARCOAT_TEXTURE") and coated.get_shader_parameter("clearcoat_maps") == textures[1], "Poiyomi's clear coat by its keyword, reflecting its fallback cube texture, with its maps")
	var old_sheen := {"_RefSpecFresnel": f(1), "_RefSpecFresnelBack": f(0.25)}
	var sheen := {"shader": "poiyomi", "keywords": ["MOCHIE_PBR"], "declared": old_sheen}
	var old := Toon.material(sheen, textures, null, 0, false)
	check(code(old).contains("#define SURFACE_FRESNEL_9_0") and old.get_shader_parameter("surface_fresnel_sides") == Vector2(1, 0.25) and not code(old).contains("#define SURFACE_TEXTURE"), "a metallic layer that names no cube samples none, by 9.1's fresnel")
	var upgraded := Toon.material(sheen.merged({"declared": {"_RefSpecFresnelStrength": f(0.75)}, "properties": old_sheen}, true), textures, null, 0, false)
	check(not code(upgraded).contains("SURFACE_FRESNEL_9_0") and near(upgraded.get_shader_parameter("surface_fresnel"), 0.75), "a material brought to 9.2 draws its fresnel, whatever 9.1 left saved")
	var missing := Toon.material(sheen.merged({"declared": {}, "properties": old_sheen.merged({"_RefSpecFresnelStrength": f(0.75)})}, true), textures, null, 0, false)
	check(not code(missing).contains("SURFACE_FRESNEL_9_0"), "and so does one whose shader was missing at export")
	check(near(coated.get_shader_parameter("clearcoat_strengths"), Vector4(0.5, 0.8, 1, 1)) and coated.get_shader_parameter("clearcoat_channels") == Vector4i(0, 4, 2, 3) and coated.get_shader_parameter("clearcoat_invert") == Vector4i(0, 1, 0, 0) and coated.get_shader_parameter("clearcoat_global") == Vector4i(0, 0, 0, 2) and coated.get_shader_parameter("clearcoat_global_blend") == Vector4i(2, 2, 2, 5), "its strengths, map channels, inversions and global masks")
	check(near(coated.get_shader_parameter("clearcoat_reflection_tint"), Vector3(half, half, half)) and near(coated.get_shader_parameter("clearcoat_fresnel"), 0.25) and near(coated.get_shader_parameter("clearcoat_gsaa"), Vector2(-1, 0.1)) and near(coated.get_shader_parameter("clearcoat_lit_fallback"), 0.0), "its linear tint, fresnel, GSAA off and an unlit fallback")
	var occluded := Toon.material({"shader": "poiyomi", "keywords": ["POI_CLEARCOAT"], "declared": {"_LightingAOMaps": tex(1), "_LightDataAOStrengthG": f(0.5), "_LightDataAOGlobalMaskR": f(3), "_LightDataAOGlobalMaskBlendTypeR": f(5)}}, textures, null, 0, false)
	check(code(occluded).contains("#define OCCLUSION") and occluded.get_shader_parameter("occlusion_map") == textures[1] and near(occluded.get_shader_parameter("occlusion_strengths"), Vector4(1, 0.5, 0, 0)) and occluded.get_shader_parameter("occlusion_global") == 3 and occluded.get_shader_parameter("occlusion_global_blend") == 5, "a clear coat darkened by Poiyomi's ambient occlusion maps, their strengths and global mask")
	check(occluded.get_shader_parameter("occlusion_uv") == 0 and Toon.material({"shader": "poiyomi", "keywords": ["POI_CLEARCOAT"], "declared": {"_LightingAOMaps": tex(1), "_LightingAOMapsUV": f(1)}}, textures, null, 0, false).get_shader_parameter("occlusion_uv") == 1, "the maps read the UV set they name")
	check(code(Toon.material({"shader": "poiyomi", "keywords": ["POI_CLEARCOAT"], "declared": {"_LightDataAOGlobalMaskR": f(1)}}, textures, null, 0, false)).contains("#define OCCLUSION"), "a global mask darkens the coat without the maps, as Poiyomi applies it either way")
	check(not code(coated).contains("OCCLUSION") and not code(Toon.material({"shader": "poiyomi", "declared": {"_LightingAOMaps": tex(1)}}, textures, null, 0, false)).contains("OCCLUSION"), "occlusion only with its maps or a global mask, and only for the clear coat that reads it")
	check(code(Toon.material({"shader": "poiyomi", "declared": {"_ClearCoatBRDF": f(1)}}, textures, null, 0, false)).contains("#define CLEARCOAT") and not code(Toon.material({"shader": "poiyomi", "declared": {"_ClearCoatBRDF": f(0)}}, textures, null, 0, false)).contains("CLEARCOAT"), "a clear coat whose toggle is on is drawn without its keyword; one with neither is not")

	var adjusted := Toon.material({"shader": "poiyomi", "declared": {"_MainColorAdjustToggle": f(1), "_MainHueShiftToggle": f(1), "_MainHueShift": f(0.25), "_MainHueShiftSpeed": f(0.5), "_MainHueShiftColorSpace": f(1), "_MainHueShiftSelectOrShift": f(0), "_MainHueShiftReplace": f(0), "_MainGamma": f(1.5), "_Saturation": f(-0.5), "_MainBrightness": f(0.8), "_MainColorAdjustTexture": tex(1, [2.0, 1.0])}}, textures, null, 0, false)
	check(code(adjusted).contains("#define COLOR_ADJUST") and code(adjusted).contains("#define HUE_SHIFT") and near(adjusted.get_shader_parameter("hue_select_or_shift"), 0.0) and code(adjusted).contains("#define HUE_OFFSET") and near(adjusted.get_shader_parameter("hue_shift"), 0.25) and near(adjusted.get_shader_parameter("hue_shift_speed"), 0.5) and near(adjusted.get_shader_parameter("hue_space"), 1.0), "Poiyomi's hue shift, its speed and colour space, setting the hue and offsetting by the mask")
	check(near(adjusted.get_shader_parameter("gamma"), 1.5) and near(adjusted.get_shader_parameter("saturation"), -0.5) and near(adjusted.get_shader_parameter("brightness"), 0.8) and adjusted.get_shader_parameter("adjust_mask") == textures[1] and near(adjusted.get_shader_parameter("adjust_mask_st"), Vector4(2, 1, 0, 0)), "its gamma, saturation, brightness and adjustment mask")
	var unshifted := code(Toon.material({"shader": "poiyomi", "declared": {"_MainColorAdjustToggle": f(1), "_MainHueShiftToggle": f(0), "_MainHueShiftSelectOrShift": f(0)}}, textures, null, 0, false))
	check(unshifted.contains("#define COLOR_ADJUST") and not unshifted.contains("HUE_"), "a hue shift left off is not drawn")
	check(not code(Toon.material({"shader": "poiyomi", "declared": {"_MainColorAdjustToggle": f(0), "_Saturation": f(-1)}}, textures, null, 0, false)).contains("COLOR_ADJUST"), "colour adjustment left off is not drawn")
	var dithered := Toon.material({"shader": "poiyomi", "declared": {"_AlphaDithering": f(1), "_AlphaDitherGradient": f(0.2), "_AlphaDitherBias": f(0.1)}}, textures, null, 0, false)
	check(code(dithered).contains("#define DITHER") and near(dithered.get_shader_parameter("dither_gradient"), 0.2) and near(dithered.get_shader_parameter("dither_bias"), 0.1) and not code(flat).contains("DITHER"), "Poiyomi's alpha dithering, its gradient and bias")
	var rims := Toon.material({"shader": "poiyomi", "declared": {"_EnableRimLighting": f(1), "_RimLightingInvert": f(1), "_RimPower": f(2), "_RimWidth": f(0.6), "_RimSharpness": f(0.1), "_RimPoiBlendMode": f(2), "_RimBlendStrength": f(0.4), "_RimBaseColorMix": f(1), "_RimBrightness": f(2.5), "_RimLightColor": c(0.5, 0.5, 0.5, 0.5), "_RimMask": tex(1), "_RimMaskChannel": f(3), "_RimMaskInvert": f(1), "_RimBiasIntensity": f(0.5), "_RimStrength": f(3), "_EnableRim2Lighting": f(1), "_RimPoi2BlendMode": f(4), "_Rim2Tex": tex(0, [1.0, 2.0]), "_Rim2MaskChannel": f(7)}}, textures, null, 0, false)
	check(code(rims).contains("#define RIM0") and code(rims).contains("#define RIM1") and rims.get_shader_parameter("rim_invert") == PackedInt32Array([1, 0]) and rims.get_shader_parameter("rim_power") == PackedFloat32Array([2, 1]) and rims.get_shader_parameter("rim_width") == PackedFloat32Array([0.6, 0.8]) and rims.get_shader_parameter("rim_sharpness") == PackedFloat32Array([0.1, 0.25]), "Poiyomi's two rim lights, each with its invert, power, width and sharpness, Poiyomi's defaults where unsaved")
	check(rims.get_shader_parameter("rim_mode") == PackedInt32Array([2, 4]) and rims.get_shader_parameter("rim_blend") == PackedFloat32Array([0.4, 1]) and rims.get_shader_parameter("rim_base_mix") == PackedFloat32Array([1, 0]) and rims.get_shader_parameter("rim_brightness") == PackedFloat32Array([2.5, 1]) and near(rims.get_shader_parameter("rim_color")[0], Vector4(half, half, half, 0.5)) and near(rims.get_shader_parameter("rim_color")[1], Vector4.ONE), "their blend modes, blend alphas, base colour shares, brightness and linear colours")
	check(rims.get_shader_parameter("rim0_mask") == textures[1] and near(rims.get_shader_parameter("rim_mask_channel")[0], Vector4(0, 0, 0, 1)) and rims.get_shader_parameter("rim_mask_invert") == PackedInt32Array([1, 0]) and rims.get_shader_parameter("rim_bias") == PackedFloat32Array([0.5, 0]) and rims.get_shader_parameter("rim_emission") == PackedFloat32Array([3, 0]), "the first's mask channel, inverted, its bias and emission")
	check(rims.get_shader_parameter("rim1_texture") == textures[0] and near(rims.get_shader_parameter("rim_texture_st")[1], Vector4(1, 2, 0, 0)) and rims.get_shader_parameter("rim0_texture") == null and near(rims.get_shader_parameter("rim_mask_channel")[1], Vector4(1, 0, 0, 0)), "the second's texture with its tiling; a channel past alpha reads red")
	var rim_bumped := Toon.material({"shader": "poiyomi", "declared": {"_EnableRimLighting": f(1), "_EnableRim2Lighting": f(1), "_Is_NormalMapToRim2Light": f(0.25), "_BumpMap": tex(1)}}, textures, null, 0, false)
	check(code(rim_bumped).contains("#define NORMAL_MAPPED") and rim_bumped.get_shader_parameter("normal_map") == textures[1] and rim_bumped.get_shader_parameter("rim_normal") == PackedFloat32Array([1, 0.25]), "a rim light alone reads the normal map, turning toward its normal by its strength, all the way where unsaved")
	var other := code(Toon.material({"shader": "poiyomi", "declared": {"_EnableRimLighting": f(1), "_RimStyle": f(1)}}, textures, null, 0, false))
	check(not other.contains("#define RIM0") and not other.contains("#define RIM1"), "a rim light in another style is not drawn")

	var lined := Toon.material({"shader": "poiyomi", "renderQueue": 3000, "blend": mix(), "declared": {"_EnableOutlines": f(1), "_LineWidth": f(0.05), "_LineColor": c(0.5, 0.5, 0.5), "_OutlineTintMix": f(1), "_OutlineMask": tex(1), "_OutlineMaskChannel": f(2), "_OutlineFixWidth": f(0.25), "_OutlinesMaxDistance": f(2), "_EnableRimLighting": f(1)}, "keywords": ["POI_MATCAP0", "GEOM_TYPE_BRANCH", "POI_CLEARCOAT"]}, textures, null, 4, false)
	var outline := lined.next_pass as ShaderMaterial
	if outline == null:
		check(false, "Poiyomi's outline is the next pass")
		outline = ShaderMaterial.new()
	check(outline != null and code(outline).contains("#define OUTLINE") and code(outline).contains("cull_front") and code(outline).contains("depth_draw_always") and code(outline).contains("blend_mix") and outline.render_priority == 5, "Poiyomi's outline is the next pass: front faces culled, depth written, blended as the base right after it")
	check(near(outline.get_shader_parameter("outline_width"), 0.0005) and near(outline.get_shader_parameter("outline_color"), Vector3(half, half, half)) and near(outline.get_shader_parameter("outline_tint_mix"), 1.0), "its width in metres, linear line colour and tint share")
	check(outline.get_shader_parameter("outline_mask") == textures[1] and near(outline.get_shader_parameter("outline_mask_channel"), Vector4(0, 0, 1, 0)) and near(outline.get_shader_parameter("outline_fixed_share"), 0.25) and near(outline.get_shader_parameter("outline_max_distance"), 2.0), "its mask channel and fixed-size share and distance")
	check(not code(outline).contains("MATCAP") and not code(outline).contains("RIM0") and not code(outline).contains("DECAL") and not code(outline).contains("CLEARCOAT") and code(lined).contains("MATCAP") and code(lined).contains("DECAL0") and code(lined).contains("CLEARCOAT") and not code(outline).contains("EMISSION"), "the outline draws without the base's matcap, rim light, decals, clear coat or emission")
	var unlined := Toon.material({"shader": "poiyomi", "declared": {"_EnableOutlines": f(1), "_LineWidth": f(0.1), "_OutlineLit": f(0), "_OutlineCull": f(0), "_OutlineZWrite": f(0), "_OutlineSpace": f(1), "_OutlineFixedSize": f(0)}}, textures, null, 0, false).next_pass as ShaderMaterial
	check(unlined.render_priority == 0 and code(unlined).contains("cull_disabled") and not code(unlined).contains("depth_draw") and code(unlined).contains("#define OUTLINE_WORLD") and code(unlined).contains("unshaded") and unlined.get_shader_parameter("outline_fixed_share") == null, "an opaque record's outline, unculled, unshaded, in the opaque pass whatever its depth writes, in world space, at a fixed width")
	var bare := Toon.material({"shader": "poiyomi", "blend": mix(), "declared": {"_EnableOutlines": f(1), "_OutlineZWrite": f(0)}}, textures, null, 2, false).next_pass as ShaderMaterial
	check(code(bare).contains("blend_mix") and not code(bare).contains("depth_draw") and not code(bare).contains("unshaded"), "a blended record's outline without depth writes, lit")
	var shaded_line := Toon.material({"shader": "poiyomi", "declared": {"_LightingMode": f(4), "_ShadowStrength": f(0.8), "_EnableOutlines": f(1), "_OutlineShadowStrength": f(0.5), "_OutlineCull": f(2)}}, textures, null, 0, false).next_pass as ShaderMaterial
	check(shaded_line != null and near(shaded_line.get_shader_parameter("shadow_strength"), 0.4) and code(shaded_line).contains("cull_back"), "the outline's shadow strength scales the base's, and it culls back faces when the record says so")
	check(Toon.material({"shader": "poiyomi", "declared": {"_EnableOutlines": f(1), "_LineWidth": f(0)}}, textures, null, 0, false).next_pass == null and Toon.material({"shader": "poiyomi", "declared": {"_EnableOutlines": f(0)}}, textures, null, 0, false).next_pass == null and Toon.material({"shader": "poiyomi", "declared": {"_EnableOutlines": f(1), "_OutlineExpansionMode": f(2)}}, textures, null, 0, false).next_pass == null and Toon.material({"shader": "liltoon", "declared": {"_EnableOutlines": f(1)}}, textures, null, 0, false).next_pass == null, "no outline at zero width, when off, in another mode, or on lilToon")

	var cut := Toon.material({"shader": "poiyomi", "declared": {"_Mode": f(1), "_Cutoff": f(0.35)}}, textures, null, 0, false)
	check(code(cut).contains("#define CUTOUT") and near(cut.get_shader_parameter("alpha_cutoff"), 0.35), "a cut-out record clips at its cutoff")
	var glowing := StandardMaterial3D.new()
	glowing.emission_enabled = true
	glowing.emission = Color(1, 0.5, 0)
	glowing.emission_energy_multiplier = 2.0
	glowing.emission_texture = textures[0]
	var e := Color(1, 0.5, 0).srgb_to_linear() * 2.0
	var lit := Toon.material({"shader": "liltoon"}, textures, glowing, 0, false)
	check(near(lit.get_shader_parameter("emission"), Vector3(e.r, e.g, e.b)) and lit.get_shader_parameter("emission_texture") == textures[0] and code(lit).contains("#define FALLBACK_EMISSION"), "without a lilToon layer the glTF fallback emits in linear space")
	var layer := {"_UseEmission": f(1), "_EmissionMap": tex(1, [2.0, 3.0]), "_EmissionColor": c(0, 1, 0)}
	var own := Toon.material({"shader": "liltoon", "declared": layer}, textures, glowing, 0, false)
	check(near(own.get_shader_parameter("emission"), Vector3.UP) and own.get_shader_parameter("emission_texture") == textures[1] and near(own.get_shader_parameter("emission_uv"), Vector4(2, 3, 0, 0)), "lilToon's additive layer takes precedence and has its own tiling")
	layer._EmissionBlendMode = f(3)
	check(code(Toon.material({"shader": "liltoon", "declared": layer}, textures, glowing, 0, false)).contains("#define FALLBACK_EMISSION"), "a multiplying layer keeps the fallback")

	check(not code(Toon.material({"shader": "poiyomi"}, textures, glowing, 0, false)).contains("FALLBACK_EMISSION"), "Poiyomi's emission is its own, not the glTF fallback's")
	var plain := {"shader": "poiyomi", "declared": {"_PPLightingAddition": f(0), "_PPBrightness": f(0.5)}}
	check(not code(Toon.material(plain, textures, null, 0, false)).contains("#define POST"), "a record at rest, its post-processing not compiled in, pays for no multiplier")
	check(code(Toon.material(plain.merged({RenderState.CLIPPED: PackedStringArray(["_PPLightingAddition"])}), textures, null, 0, false)).contains("#define POST"), "one whose clips set the addition draws by it from its first build")
	var posted_line := Toon.material({"shader": "poiyomi", "declared": {"_EnableOutlines": f(1), "_PPFinalColorMultiplier": f(0.5), "_PPLightingMultiplier": f(0.5)}}, textures, null, 0, false).next_pass as ShaderMaterial
	check(posted_line.get_shader_parameter("post_light") == Vector2(0.5, 0) and posted_line.get_shader_parameter("post_scale") == Vector3.ONE, "the outline takes the light's multiplier and not the final colour's")
	var tile_record := {"shader": "poiyomi", "keywords": ["POI_UDIMDISCARD"], "declared": {"_UDIMDiscardRow0_1": f(0), "_EnableOutlines": f(1)}}
	check(not code(Toon.material(tile_record, textures, null, 0, false)).contains("#define TILE_DISCARD"), "a record that hides no UV tile pays nothing to look")
	var hiding := Toon.material(tile_record.merged({RenderState.CLIPPED: PackedStringArray(["_UDIMDiscardRow0_1"])}), textures, null, 0, false)
	check(code(hiding).contains("#define TILE_DISCARD_VERTEX UV\n") and code(hiding.next_pass).contains("#define TILE_DISCARD_VERTEX UV\n"), "one whose clips hide a tile looks from its first build, its outline too")
	var lil_line := Toon.material({"shader": "liltoon", "shaderName": "Hidden/lilToonOutline", "declared": {"_OutlineWidth": f(5), "_UDIMDiscardCompile": f(1), "_UDIMDiscardRow1_2": f(1)}}, textures, null, 0, false).next_pass as ShaderMaterial
	check(code(lil_line).contains("#define TILE_DISCARD_VERTEX UV\n") and lil_line.get_shader_parameter("tile_discard")[1] == Vector4(0, 0, 1, 0), "lilToon's outline hides the tiles its surface does")
	for slot in 4:
		var suffix := "" if slot == 0 else str(slot)
		var moving := {"shader": "poiyomi", "declared": {"_EnableEmission" + suffix: f(1), "_ScrollingEmission" + suffix: f(1)}}
		check(Toon.scrolls(moving) and not Toon.scrolls(moving.merged({"shader": "liltoon"}, true)), "emission %d scrolls" % slot)
	var fluorescent := {"shader": "poiyomi", "declared": {"_EnableEmission1": f(1), "_EmissionStrength1": f(1), "_EmissionFluorescence1": f(0)}}
	check(not code(Toon.material(fluorescent, textures, null, 0, false)).contains("#define EMISSION_FLUORESCENT") and code(Toon.material(fluorescent.merged({RenderState.CLIPPED: PackedStringArray(["_EmissionFluorescence1"])}), textures, null, 0, false)).contains("#define EMISSION_FLUORESCENT"), "an emission reads the sun where its fluorescence is set or a clip sets it")
	var lit_ball := {"shader": "poiyomi", "keywords": ["POI_MATCAP0"], "declared": {"_MatcapLightColorMix": f(0)}}
	check(not code(Toon.material(lit_ball, textures, null, 0, false)).contains("#define MATCAP_LIT") and code(Toon.material(lit_ball.merged({RenderState.CLIPPED: PackedStringArray(["_MatcapLightColorMix"])}), textures, null, 0, false)).contains("#define MATCAP_LIT"), "a matcap reads the light's colour where its share is not zero or clips set it")
	var emitting := Toon.material({"shader": "poiyomi", "keywords": ["POI_EMISSION_1"], "declared": {"_EnableEmission": f(1), "_EmissionStrength": f(2), "_EmissionColor": c(0.5, 0.5, 0.5), "_EmissionReplace0": f(1), "_EmissionMask": tex(1, [2.0, 1.0]), "_EmissionMaskChannel": f(1), "_EmissionMaskInvert": f(1), "_EmissionBlinkingEnabled": f(1), "_EmissiveBlink_Min": f(0.5), "_EmissionColor1ThemeIndex": f(1), "_GlobalThemeColor0": c(1, 0, 0), "_GlobalThemeSaturation0": f(-1), "_EmissionMap1": tex(0), "_EmissionMap1UV": f(1)}}, textures, null, 0, false)
	check(code(emitting).contains("#define EMISSION0") and code(emitting).contains("#define EMISSION1") and code(emitting).contains("#define EMISSION1_MAP") and code(emitting).contains("#define EMISSION0_MASK") and not code(emitting).contains("EMISSION0_MAP") and not code(emitting).contains("EMISSION1_MASK") and code(emitting).contains("#define EMISSION_REPLACE") and not code(emitting).contains("EMISSION_SCROLL") and not code(emitting).contains("#define EMISSION2"), "Poiyomi's emissions draw by their toggle or keyword, a map or mask sampled where one is bound, replacing where a slot replaces")
	check(emitting.get_shader_parameter("emission_strength") == PackedFloat32Array([2, 0, 0, 0]) and emitting.get_shader_parameter("emission_replace") == PackedFloat32Array([1, 0, 0, 0]) and near(emitting.get_shader_parameter("emission_color")[0], Vector3(half, half, half)), "each slot's strength, replace share and linear colour")
	check(emitting.get_shader_parameter("emission0_mask") == textures[1] and near(emitting.get_shader_parameter("emission_mask_st")[0], Vector4(2, 1, 0, 0)) and near(emitting.get_shader_parameter("emission_mask_channel")[0], Vector4(0, 1, 0, 0)) and emitting.get_shader_parameter("emission_mask_invert") == PackedInt32Array([1, 0, 0, 0]), "the first's mask with its tiling, channel and invert")
	check(near(emitting.get_shader_parameter("emission_blink")[0], Vector4(0.5, 1, 4, 0)) and near(emitting.get_shader_parameter("emission_blink")[1], Vector4(1, 1, 0, 0)), "a blinking slot's least and greatest strength and speed; a steady one's are one")
	check(near(emitting.get_shader_parameter("emission_color")[1], Vector3(1, 1, 1)) and emitting.get_shader_parameter("emission1_map") == textures[0] and emitting.get_shader_parameter("emission_map_uv") == PackedInt32Array([0, 1, 0, 0]), "the second takes theme colour 0, its saturation taken away, and its map on the second UV set")
	var themed := {"_EnableEmission": f(1), "_EmissionColorThemeIndex": f(1), "_GlobalThemeColor0": c(0, 0.5, 1), "_CubeMapColor": c(0.5, 0.5, 0.5)}
	var unlocked := Toon.material({"shader": "poiyomi", "keywords": ["_CUBEMAP"], "declared": themed}, textures, null, 0, false)
	var locked := Toon.material({"shader": "poiyomi", "shaderName": "Hidden/Locked/.poiyomi/Poiyomi Toon/0", "live": [], "keywords": ["_CUBEMAP"], "declared": themed.merged({"_EmissionColor1": c(0.5, 0.5, 0.5), "_EnableEmission1": f(1)})}, textures, null, 0, false)
	check(near(unlocked.get_shader_parameter("emission_color")[0], Vector3(0, half, 1)) and near(locked.get_shader_parameter("emission_color")[0], Vector3(0, 0.5, 1)) and near(locked.get_shader_parameter("emission_color")[1], Vector3(0.5, 0.5, 0.5)), "a locked shader's HDR colours hold their saved values, as its locker writes them; an unlocked shader's are linear")
	var emission := func(record: Dictionary) -> Vector3: return Toon.material(record, textures, null, 0, false).get_shader_parameter("emission_color")[0]
	var held := {"shader": "poiyomi", "shaderName": "Hidden/Locked/.poiyomi/Poiyomi Toon/0", "declared": themed, "live": []}
	var turning := Toon.material({"shader": "poiyomi", "declared": themed.merged({"_GlobalThemeHueSpeed0": f(3), "_GlobalThemeHueSpeed1": f(5)})}, textures, null, 0, false)
	check(turning.get_shader_parameter("emission_hue_speed")[0] == 3.0 and code(turning).contains("#define THEME_HUE") and not code(unlocked).contains("THEME_HUE"), "a theme colour with a hue speed turns the emission that picks it")
	var picks := {"shader": "poiyomi", RenderState.CLIPPED: PackedStringArray(["_EmissionColorThemeIndex"]), "declared": themed.merged({"_EmissionColorThemeIndex": f(0), "_GlobalThemeHueSpeed0": f(3)}, true)}
	check(code(Toon.material(picks, textures, null, 0, false)).contains("#define THEME_HUE"), "as it can one a clip has pick it")
	var sped := {"shader": "poiyomi", RenderState.CLIPPED: PackedStringArray(["_GlobalThemeHueSpeed0"]), "declared": themed}
	check(code(Toon.material(sped, textures, null, 0, false)).contains("#define THEME_HUE"), "or one a clip sets turning")
	var others := Toon.material({"shader": "poiyomi", "keywords": ["_CUBEMAP", "_SUNDISK_SIMPLE"], "declared": {"_CubeMapColorThemeIndex": f(1), "_GlitterColorThemeIndex": f(2), "_GlobalThemeHueSpeed0": f(3), "_GlobalThemeHueSpeed1": f(5)}}, textures, null, 0, false)
	check(others.get_shader_parameter("cubemap_hue_speed") == 3.0 and others.get_shader_parameter("glitter_hue_speed") == 5.0 and code(others).contains("#define THEME_HUE"), "the CubeMap and the glitter turn as the theme colours they pick")
	var capped := {"shader": "poiyomi", "keywords": ["COLOR_GRADING_HDR_3D"], "declared": {"_Matcap2Enable": f(1), "_Matcap2ColorThemeIndex": f(1), "_Matcap2Color": {"color": [1.0, 1.0, 1.0, 0.25]}, "_GlobalThemeColor0": c(1, 0, 0), "_GlobalThemeSaturation0": f(-1), "_GlobalThemeHueSpeed0": f(3)}}
	var theme_matcap := Toon.material(capped, textures, null, 0, false)
	check(theme_matcap.get_shader_parameter("matcap_color")[1] == Vector4(1, 1, 1, 0.25) and theme_matcap.get_shader_parameter("matcap_hue_speed")[1] == 3.0 and code(theme_matcap).contains("#define THEME_HUE"), "a matcap takes the theme colour it picks, its saturation taken away, at its own alpha, and turns with it")
	var bright := Toon.material(capped.merged({"declared": capped.declared.merged({"_GlobalThemeSaturation0": f(0)}, true)}, true), textures, null, 0, false)
	check(bright.get_shader_parameter("matcap_color")[1] == Vector4(1, 0, 0, 0.25), "or with its saturation kept")
	var kept := held.merged({"live": ["_GlobalThemeColor0"]}, true)
	var clip := {"_GlobalThemeColor0": {1: 0.25}}
	check(near(emission.call(kept), Vector3(0, half, 1)) and near(emission.call(RenderState.animated(kept, clip)), Vector3(0, Color(0.25, 0.25, 0.25).srgb_to_linear().r, 1)), "one the locker keeps live under its own name is linear, at rest and under a clip")
	check(near(emission.call(RenderState.animated(held, clip)), Vector3(0, 0.5, 1)), "a clip on one it wrote in as a constant changes nothing")
	var renamed := held.merged({"live": ["_GlobalThemeColor0_Part"], "declared": themed.merged({"_GlobalThemeColor0_Part": c(0, 0.5, 1)}), RenderState.RENAMED: {"_GlobalThemeColor0": "_GlobalThemeColor0_Part"}}, true)
	check(near(emission.call(renamed), Vector3(0, half, 1)) and near(emission.call(RenderState.animated(renamed, {"_GlobalThemeColor0_Part": {1: 0.25}})), Vector3(0, Color(0.25, 0.25, 0.25).srgb_to_linear().r, 1)), "as is one it renamed, which a clip sets under that name")
	check(near(locked.get_shader_parameter("cubemap_color"), Vector3(half, half, half)), "and its other colours are linear")
	check(code(locked).contains("#define CUBEMAP") and not code(locked).contains("CUBEMAP_TEXTURE"), "its CubeMap draws by its keyword, Poiyomi's constant grey where no cube is bound")
	# A clip's change is drawn once it moves a value the build read, under that name or another.
	var worn := {"shader": "poiyomi", "shaderName": "Test/Toon", "declared": {"_Color": c(1, 1, 1), "_LightingCap": f(0.75), "_TestUndrawn": f(1), "_AlphaMod_Locked": f(0)}, RenderState.RENAMED: {"_AlphaMod": "_AlphaMod_Locked"}}
	var packed := {"json": {"materials": [worn]}, "materials": [StandardMaterial3D.new()], "textures": textures, "cubemaps": []}
	var redrawn := Toon.material(worn, textures, null, 0, false)
	var restyler := AvatarScene.Restyler.new(packed, [0] as Array[int], PackedInt32Array())
	var bind := func(red: float, undrawn: float, alpha: float) -> void:
		restyler.restyle(redrawn, 0, {"_Color": {0: red}, "_TestUndrawn": {-1: undrawn}, "_AlphaMod_Locked": {-1: alpha}}, false)
	bind.call(0.0, 1.0, 0.0)
	check(redrawn.get_shader_parameter("base_color").x == 0.0, "a clip's colour is drawn")
	redrawn.set_shader_parameter("base_color", Vector4.ONE)
	bind.call(0.0, 2.0, 0.0)
	check(redrawn.get_shader_parameter("base_color") == Vector4.ONE, "a value the build never read builds nothing again")
	bind.call(0.0, 2.0, 0.5)
	check(redrawn.get_shader_parameter("alpha_offset") == 0.5 and redrawn.get_shader_parameter("base_color").x == 0.0, "one it read under another name does")
	bind.call(1.0, 2.0, 0.5)
	check(redrawn.get_shader_parameter("base_color").x == 1.0 and redrawn.get_shader_parameter("light_cap") == 0.75, "a later colour is drawn over what the record still holds")
	bind.call(0.0, 2.0, 0.5)
	for values: Dictionary in [{}, {"_AlphaMod_Locked": {-1: 0.25}}]:
		restyler.restyle(redrawn, 0, values, false)
		check(redrawn.get_shader_parameter("base_color").x == 1.0, "a value clips no longer set is the record's again")
	restyler.restyle(redrawn, 0, {"_AlphaMod_Locked": {-1: 0.25}, "_Color": {0: 0.0}}, false)
	check(redrawn.get_shader_parameter("base_color").x == 0.0, "and is drawn when they set it again")
	var copies: Array[ShaderMaterial] = [Toon.material(worn, textures, null, 0, false), Toon.material(worn, textures, null, 0, false)]
	var reds := func() -> Array: return copies.map(func(m: ShaderMaterial) -> float: return m.get_shader_parameter("base_color").x)
	restyler.restyle(copies[0], 0, {"_Color": {0: 0.0}}, false)
	check(reds.call() == [0.0, 1.0], "a restyler draws a clip's value at once")
	restyler.behind = true
	for red: float in [0.0, 1.0]:
		for m in copies:
			restyler.restyle(m, 0, {"_Color": {0: red}}, false)
	check(reds.call() == [0.0, 1.0], "one behind leaves each copy as it was while a worker builds")
	restyler._start()
	for m in copies:
		restyler.restyle(m, 0, {"_Color": {0: 0.0}}, false)
	restyler._land()
	check(reds.call() == [1.0, 1.0] and restyler._task >= 0, "then draws the latest value bound before the build began, and starts on those bound since")
	restyler.restyle(copies[0], 0, {"_Color": {0: 0.5}}, true)
	check(reds.call()[0] == Color(0.5, 0, 0).srgb_to_linear().r, "a copy coming on screen is drawn at once")
	restyler._land()
	check(reds.call() == [Color(0.5, 0, 0).srgb_to_linear().r, 0.0], "and keeps that over a build of it begun before")
	restyler.restyle(copies[0], 0, {"_Color": {0: 0.0}}, false)
	AvatarScene.Restyler.finish()
	check(reds.call() == [0.0, 0.0] and AvatarScene.Restyler._busy.is_empty(), "finishing draws them all")
	restyler.restyle(copies[0], 0, {"_Color": {0: 1.0}}, false)
	check(reds.call() == [1.0, 0.0], "and has each later one drawn at once")
	AvatarScene.Restyler._ending = false
	restyler.restyle(copies[0], 0, {"_Color": {0: 0.0}}, false)
	AvatarScene.Restyler.finish()
	AvatarScene.Restyler._ending = false
	restyler.restyle(copies[0], 0, {"_Color": {0: 0.0}, "_TestUndrawn": {-1: 2.0}}, false)
	restyler._start()
	check(restyler._task < 0 and AvatarScene.Restyler._busy.is_empty(), "a value no build read starts none")
	var plugged := AvatarScene.Restyler.new(packed, [0] as Array[int], PackedInt32Array([0]))
	plugged.behind = true
	plugged.restyle(copies[0], 0, {"_Color": {0: 1.0}}, false)
	check(reds.call()[0] == 1.0, "a plug's copy, which its evaluator finishes, is drawn at once")
	var lined_glow := Toon.material({"shader": "poiyomi", "declared": {"_EnableEmission": f(1), "_EnableOutlines": f(1)}}, textures, null, 0, false).next_pass as ShaderMaterial
	check(lined_glow != null and not code(lined_glow).contains("EMISSION0"), "the outline draws no emission")

	var setting: Variant = ProjectSettings.get_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, false)
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, true)
	var fitted := Toon.material({"shader": "poiyomi", "blend": mix()}, textures, null, 0, false)
	var added := Toon.material({"shader": "poiyomi", "blend": {"srcColor": "one", "dstColor": "one"}}, textures, null, 0, false)
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, setting)
	check(code(fitted).contains("#define SQUARE_ROOT_BLEND") and code(fitted).contains("blend_premul_alpha") and not code(fitted).contains("BLEND_ADD\n"), "over a square-root scene buffer, alpha mixing fits linear mixing")
	check(code(added).contains("#define SQUARE_ROOT_BLEND") and code(added).contains("#define BLEND_ADD\n") and code(added).contains("blend_add"), "and an additive blend fits what it adds")
	check(code(Toon.material({"shader": "liltoon"}, textures, null, 0, true)).contains("#define SPS"), "a plug material bends")

	var junk := Toon.material({"shader": "poiyomi", "declared": {"_Color": {"color": ["x", 1]}, "_MainTex": {"texture": {"texture": 99, "tiling": ["a"], "offset": null}}, "_LightingMode": {"float": INF}, "_ShadowStrength": "bad", "_Matcap": tex(-3), "_DecalPosition": {"vector": ["a", 0, 0, 0]}, "_ClearCoatFallback": {"texture": {"cubemap": 7}}}, "keywords": ["POI_MATCAP0", "GEOM_TYPE_BRANCH", "POI_CLEARCOAT"]}, textures, null, 0, false)
	check(junk != null and near(junk.get_shader_parameter("base_color"), Vector4(1, 1, 1, 1)) and junk.get_shader_parameter("base_texture") == null and near(junk.get_shader_parameter("uv_transform"), Vector4(1, 1, 0, 0)) and junk.get_shader_parameter("matcap0_texture") == null and near(junk.get_shader_parameter("decal_place")[0], Vector4(0.5, 0.5, 1, 1)) and junk.get_shader_parameter("clearcoat_fallback") == null, "malformed values fall back to the shaders' defaults")
	var sampler := RegEx.create_from_string("(?m)^uniform sampler2D (\\w+) : (.*)$")
	for port in ["toon", "liltoon", "toon_standard"]:
		var found := sampler.search_all((load("res://addons/avatar_workshop/%s.gdshaderinc" % port) as ShaderInclude).code)
		check(not found.is_empty(), "%s declares textures" % port)
		for m in found:
			var hints := m.get_string(2)
			check(hints.contains("source_color") or hints.contains("hint_normal") or hints.begins_with("SRGB_%s " % m.get_string(1)), "%s's %s is read as its import encodes it" % [port, m.get_string(1)])
	for shader: String in ["poiyomi", "liltoon"]:
		var op: String = "PassOp" if shader == "poiyomi" else "Pass"
		var writer := {"shader": shader, "shaderName": "Test/Outline", "declared": {"_EnableOutlines": f(1), "_Stencil" + op: f(2), "_StencilRef": f(5), "_OutlineStencil" + op: f(2), "_OutlineStencilRef": f(6)}}
		var both := Toon.material(writer, textures, null, 0, false)
		check(code(both).contains("stencil_mode write, 5;") and code(both.next_pass).contains("stencil_mode write, 6;"), shader + ": a body and its outline each write their own stencil value")
		check(code(both.next_pass).contains("depth_draw_always"), shader + ": an outline sorted with its body still writes depth")
		check(not code(Toon.material(writer.merged({"blend": mix()}), textures, null, 0, false)).contains("OPAQUE_SORTED"), shader + ": a blended writer keeps its blend")
	print("toon: %s (%d checks)" % ["ok" if failures == 0 else "FAILED", count])
	quit(0 if failures == 0 else 1)
