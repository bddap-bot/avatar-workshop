extends SceneTree

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
const MToon = preload("res://addons/avatar_workshop/mtoon.gd")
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


func t(i: Variant, tiling := [1, 1], offset := [0, 0]) -> Dictionary:
	return {"texture": {"texture": i, "tiling": tiling, "offset": offset}} if i != null else {"texture": {"tiling": tiling, "offset": offset}}


func record(version: String, properties: Dictionary, state := {}) -> Dictionary:
	var r := {"shader": "mtoon", "shaderName": "VRM/MToon" if version == "0.x" else "VRM10/MToon10", "version": version, "properties": {}, "declared": properties, "keywords": [], "renderQueue": 2000, "cull": "back", "depthWrite": true, "depthTest": "lessEqual"}
	r.merge(state, true)
	return r


func _init() -> void:
	var white := ImageTexture.create_from_image(Image.create(2, 2, false, Image.FORMAT_RGBA8))
	var textures := [white, null]
	var blend := {"srcColor": "srcAlpha", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "oneMinusSrcAlpha", "colorOp": "add", "alphaOp": "add"}
	var v0 := record("0.x", {
		"_ShadeShift": f(-0.2), "_ShadeToony": f(0.8), "_OutlineWidthMode": f(1), "_OutlineWidth": f(0.5), "_OutlineColorMode": f(1),
		"_OutlineLightingMix": f(0.5), "_BumpScale": f(2.0), "_BlendMode": f(3), "_UvAnimScrollY": f(0.25),
		"_Color": c(0.5, 0.5, 0.5, 0.25), "_ShadeColor": c(0.5, 1, 0), "_MainTex": t(0, [2, 1], [0, 0.25]), "_BumpMap": t(0), "_SphereAdd": t(0),
	}, {"renderQueue": 2502, "cull": "off", "blend": blend, "depthWrite": true})
	var later := record("1.0", {"_AlphaMode": f(2)}, {"renderQueue": 3001, "blend": blend, "depthWrite": false})
	var both := MToon.materials([later, v0, {"shader": "standard"}], textures)
	var m: ShaderMaterial = both[1]
	var half := Color(0.5, 0.5, 0.5).srgb_to_linear().r
	check(m.get_shader_parameter("base_color").is_equal_approx(Vector4(half, half, half, 0.25)), "colours are decoded from sRGB, alpha kept linear, and reach the shader as vectors")
	var toony := lerpf(0.8, 1.0, 0.4)
	check(is_equal_approx(m.get_shader_parameter("shading_toony"), toony) and is_equal_approx(m.get_shader_parameter("shading_shift"), 0.2 - (1.0 - toony)), "0.x shading shift and toony as three-vrm converts them")
	check(is_equal_approx(m.next_pass.get_shader_parameter("outline_width"), 0.005) and m.next_pass.get_shader_parameter("outline_lighting_mix") == 0.5, "0.x outline width in centimetres becomes metres")
	check(m.get_shader_parameter("uv_transform") == Vector4(2, 1, 0, 0.25) and m.get_shader_parameter("uv_animation_speed") == Vector3(0, 0.25, 0) and m.shader.code.contains("#define UV_ANIMATION"), "tiling, offset and UV animation stay in Unity's UV space")
	check(m.shader.code.contains("#define V0") and not both[0].shader.code.contains("#define V0"), "0.x reads its width and mask textures' own channels")
	check(both[2] == null, "a record that is not MToon has no MToon material")
	check(m.get_shader_parameter("matcap_color") == Vector3.ONE, "a 0.x sphere texture adds at full strength")
	check(m.shader.code.contains("cull_disabled") and m.shader.code.contains("depth_draw_always") and m.shader.code.contains("#define BLEND"), "render modes follow the record's blending, depth writes and culling")
	check(m.shader.code.contains("#define NORMAL_TEXTURE") and m.shader.code.contains("#define MATCAP"), "optional textures turn their features on")
	check(not both[0].shader.code.contains("depth_draw_always") and both[0].shader.code.contains("#define BLEND"), "a blend that writes no depth leaves the default depth draw")
	check(m.get_shader_parameter("normal_scale") == 2.0, "the normal scale reaches the shader")
	var cut: ShaderMaterial = MToon.materials([record("0.x", {"_BlendMode": f(1), "_OutlineWidthMode": f(1), "_OutlineWidth": f(1), "_OutlineColorMode": f(0), "_OutlineLightingMix": f(0.5)}, {"renderQueue": 2450})], textures)[0]
	check(cut.shader.code.contains("#define CUTOUT") and cut.next_pass.get_shader_parameter("outline_lighting_mix") == 0.0, "0.x cut-out by its blend mode; a fixed outline colour mixes in no light")
	check(not m.shader.code.contains("SQUARE_ROOT_BLEND") and not m.shader.code.contains("blend_premul_alpha"), "blended materials mix in linear light by default")
	var setting: Variant = ProjectSettings.get_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, false)
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, true)
	var root_mixed: Array = MToon.materials([v0, record("0.x", {"_BlendMode": f(1)}, {"renderQueue": 2450})], textures)
	ProjectSettings.set_setting(RenderState.SQUARE_ROOT_SCENE_BUFFER, setting)
	check(root_mixed[0].shader.code.contains("blend_premul_alpha") and root_mixed[0].shader.code.contains("#define SQUARE_ROOT_BLEND") and root_mixed[0].next_pass.shader.code.contains("blend_premul_alpha") and root_mixed[0].next_pass.shader.code.contains("#define SQUARE_ROOT_BLEND") and not root_mixed[1].shader.code.contains("SQUARE_ROOT_BLEND"), "over a square-root scene buffer, blended materials and their outlines fit linear mixing; cut-outs do not blend")
	check(m.render_priority < both[0].render_priority and m.next_pass.render_priority == m.render_priority + 1 and both[0].render_priority <= 0, "blended materials draw in their queues' order, each outline right after its own material")
	check(m.next_pass is ShaderMaterial and m.next_pass.shader.code.contains("cull_front") and m.next_pass.shader.code.contains("#define OUTLINE") and not m.next_pass.shader.code.contains("cull_disabled"), "an outline is a front-culled next pass")
	var again: ShaderMaterial = MToon.materials([v0], textures)[0]
	check(again != m and again.shader == m.shader, "each call makes its own materials; materials alike share one shader")
	var v1 := record("1.0", {
		"_AlphaMode": f(1), "_Cutoff": f(0.3), "_ShadingShiftFactor": f(-0.1), "_ShadingToonyFactor": f(0.95), "_EmissionColor": c(2, 1, 0),
		"_MatcapColor": c(0.5, 0.5, 0.5), "_MatcapTex": t(null), "_ShadingShiftTex": t(0), "_ShadingShiftTexScale": f(0.5),
		"_OutlineWidthMode": f(2), "_OutlineWidth": f(0.01), "_OutlineWidthTex": t(0), "_RimTex": t(1),
	}, {"renderQueue": 2450})
	var n: ShaderMaterial = MToon.materials([v1], textures)[0]
	check(n.shader.code.contains("#define CUTOUT") and n.shader.code.contains("cull_back") and is_equal_approx(n.get_shader_parameter("alpha_cutoff"), 0.3), "1.0 cut-out")
	check(n.get_shader_parameter("shading_shift") == -0.1 and n.get_shader_parameter("shading_toony") == 0.95 and n.get_shader_parameter("shift_texture_scale") == 0.5 and n.shader.code.contains("SHIFT_TEXTURE"), "1.0 shading as stored")
	check(n.get_shader_parameter("emissive") == Vector3(2, 1, 0), "1.0 emission is linear, its strength kept")
	check(n.get_shader_parameter("matcap_color").is_equal_approx(Vector3(half, half, half)) and not n.shader.code.contains("MATCAP"), "a matcap colour without a texture adds nothing")
	check(not n.shader.code.contains("RIM_TEXTURE"), "a texture index with no texture turns nothing on")
	check(n.next_pass.shader.code.contains("OUTLINE_SCREEN") and n.next_pass.shader.code.contains("OUTLINE_TEXTURE") and n.next_pass.get_shader_parameter("outline_width") == 0.01, "1.0 screen outline with its width texture")
	check(MToon.materials([record("1.0", {"_OutlineWidthMode": f(1), "_OutlineWidth": f(0)})], textures)[0].next_pass == null, "a zero-width outline draws nothing")
	var bad: ShaderMaterial = MToon.materials([{"shader": "mtoon", "version": 4, "renderQueue": "x", "declared": {"_Color": {"color": ["a", 1, 1, 1]}, "_ShadeColor": {"color": [INF, 0, 0, 1]}, "_ShadingToonyFactor": {"float": NAN}, "_OutlineWidthMode": {"float": "wide"}, "_MainTex": {"texture": {"texture": 99, "tiling": "x", "offset": [0, 0]}}, "_MatcapTex": 3}, "cull": [], "blend": "yes", "depthWrite": "no"}, 7], textures)[0]
	check(bad.get_shader_parameter("base_color") == Vector4(1, 1, 1, 1) and bad.get_shader_parameter("uv_transform") == Vector4(1, 1, 0, 0) and bad.get_shader_parameter("shading_toony") == 0.9 and bad.next_pass == null and bad.shader.code.contains("cull_back") and not bad.shader.code.contains("BLEND"), "malformed values fall back to MToon's defaults")
	var worn := record("0.x", {"_ShadeColor": c(1, 1, 1), "_MainTex": t(0)})
	var packed := {"json": {"materials": [worn]}, "materials": [StandardMaterial3D.new()], "textures": textures, "cubemaps": []}
	var redrawn: ShaderMaterial = MToon.materials([worn], textures)[0]
	var restyler := AvatarScene.Restyler.new(packed, [0] as Array[int], PackedInt32Array())
	for x: float in [0.0, 0.25]:
		restyler.restyle(redrawn, 0, {"_ShadeColor": {0: x}, "_MainTex_ST": {0: 1.0}}, false)
		check(is_equal_approx(redrawn.get_shader_parameter("shade_color").x, Color(x, 0, 0).srgb_to_linear().r), "a clip's colour is drawn each time it changes")
	restyler.restyle(redrawn, 0, {"_ShadeColor": {0: 0.25}, "_MainTex_ST": {0: 3.0}}, false)
	check(redrawn.get_shader_parameter("uv_transform") == Vector4(3, 1, 0, 0), "and its tiling")
	print("mtoon: %s (%d checks)" % ["ok" if failures == 0 else "FAILED", count])
	quit(0 if failures == 0 else 1)
