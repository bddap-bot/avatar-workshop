extends SceneTree

const MToon = preload("res://addons/avatar_workshop/mtoon.gd")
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


func record(name: String, properties: Dictionary, state := {}) -> Dictionary:
	var r := {"shader": "mtoon", "shaderName": name, "properties": properties, "declared": properties, "keywords": [], "renderQueue": 2000, "cull": "back", "depthWrite": true, "depthTest": "lessEqual"}
	r.merge(state, true)
	return r


func _init() -> void:
	var white := ImageTexture.create_from_image(Image.create(2, 2, false, Image.FORMAT_RGBA8))
	var textures := [white, null]
	var blend := {"srcColor": "srcAlpha", "dstColor": "oneMinusSrcAlpha", "srcAlpha": "one", "dstAlpha": "oneMinusSrcAlpha", "colorOp": "add", "alphaOp": "add"}
	var v0 := record("VRM/MToon", {
		"_ShadeShift": f(-0.2), "_ShadeToony": f(0.8), "_OutlineWidthMode": f(1), "_OutlineWidth": f(0.5), "_OutlineColorMode": f(1),
		"_OutlineLightingMix": f(0.5), "_BumpScale": f(2.0), "_BlendMode": f(3), "_UvAnimScrollY": f(0.25),
		"_Color": c(0.5, 0.5, 0.5, 0.25), "_ShadeColor": c(0.5, 1, 0), "_MainTex": t(0, [2, 1], [0, 0.25]), "_BumpMap": t(0), "_SphereAdd": t(0),
	}, {"renderQueue": 2502, "cull": "off", "blend": blend, "depthWrite": true})
	var m := MToon.material(v0, textures)
	var half := Color(0.5, 0.5, 0.5).srgb_to_linear().r
	check(m.get_shader_parameter("base_color").is_equal_approx(Vector4(half, half, half, 0.25)), "colours are decoded from sRGB, alpha kept linear, and reach the shader as vectors")
	var toony := lerpf(0.8, 1.0, 0.4)
	check(is_equal_approx(m.get_shader_parameter("shading_toony"), toony) and is_equal_approx(m.get_shader_parameter("shading_shift"), 0.2 - (1.0 - toony)), "0.x shading shift and toony as three-vrm converts them")
	check(is_equal_approx(m.next_pass.get_shader_parameter("outline_width"), 0.005) and m.next_pass.get_shader_parameter("outline_lighting_mix") == 0.5, "0.x outline width in centimetres becomes metres")
	check(m.get_shader_parameter("uv_transform").is_equal_approx(Vector4(2, 1, 0, -0.25)), "Unity's tiling and offset become glTF's on a flipped V")
	check(m.get_shader_parameter("uv_animation_speed") == Vector3(0, -0.25, 0) and m.shader.code.contains("#define UV_ANIMATION"), "0.x scrolls V the other way")
	check(m.get_shader_parameter("matcap_color") == Vector3.ONE, "a 0.x sphere texture adds at full strength")
	check(m.shader.code.contains("cull_disabled") and m.shader.code.contains("depth_draw_always") and m.shader.code.contains("#define BLEND"), "render modes follow the record's blending, depth writes and culling")
	check(m.shader.code.contains("#define NORMAL_TEXTURE") and m.shader.code.contains("#define MATCAP"), "optional textures turn their features on")
	check(m.render_priority == -36 and m.next_pass.render_priority == -35, "depth-writing transparency draws first, in its queue's order, each outline right after its own material")
	check(m.next_pass is ShaderMaterial and m.next_pass.shader.code.contains("cull_front") and m.next_pass.shader.code.contains("#define OUTLINE") and not m.next_pass.shader.code.contains("cull_disabled"), "an outline is a front-culled next pass")
	check(m.shader == MToon.material(v0, textures).shader, "materials alike share one shader")
	var copied := MToon.copy(m)
	check(copied != m and copied.shader == m.shader and copied.render_priority == m.render_priority and copied.get_shader_parameter("base_color") == m.get_shader_parameter("base_color") and copied.next_pass != m.next_pass and copied.next_pass.get_shader_parameter("outline_width") == m.next_pass.get_shader_parameter("outline_width"), "a copy has its own material and outline, alike")
	var v1 := record("VRM10/MToon10", {
		"_AlphaMode": f(1), "_Cutoff": f(0.3), "_ShadingShiftFactor": f(-0.1), "_ShadingToonyFactor": f(0.95), "_EmissionColor": c(2, 1, 0),
		"_MatcapColor": c(0.5, 0.5, 0.5), "_MatcapTex": t(null), "_ShadingShiftTex": t(0), "_ShadingShiftTexScale": f(0.5),
		"_OutlineWidthMode": f(2), "_OutlineWidth": f(0.01), "_OutlineWidthTex": t(0), "_RimTex": t(1),
	}, {"renderQueue": 2450})
	var n := MToon.material(v1, textures)
	check(n.shader.code.contains("#define CUTOUT") and n.shader.code.contains("cull_back") and is_equal_approx(n.get_shader_parameter("alpha_cutoff"), 0.3), "1.0 cut-out")
	check(n.get_shader_parameter("shading_shift") == -0.1 and n.get_shader_parameter("shading_toony") == 0.95 and n.get_shader_parameter("shift_texture_scale") == 0.5 and n.shader.code.contains("SHIFT_TEXTURE"), "1.0 shading as stored")
	check(n.get_shader_parameter("emissive") == Vector3(2, 1, 0), "1.0 emission is linear, its strength kept")
	check(n.get_shader_parameter("matcap_color").is_equal_approx(Vector3(half, half, half)) and not n.shader.code.contains("MATCAP"), "a matcap colour without a texture adds nothing")
	check(not n.shader.code.contains("RIM_TEXTURE"), "a texture index with no texture turns nothing on")
	check(n.next_pass.shader.code.contains("OUTLINE_SCREEN") and n.next_pass.shader.code.contains("OUTLINE_TEXTURE") and n.next_pass.get_shader_parameter("outline_width") == 0.01, "1.0 screen outline with its width texture")
	check(MToon.material(record("VRM10/MToon10", {"_OutlineWidthMode": f(1), "_OutlineWidth": f(0)}), textures).next_pass == null, "a zero-width outline draws nothing")
	check(MToon.material({"shader": "standard", "properties": {}}, textures) == null, "other shaders are not MToon's")
	var bad := MToon.material({"shader": "mtoon", "shaderName": 4, "properties": {"_Color": {"color": ["a", 1, 1, 1]}, "_ShadeColor": {"color": [INF, 0, 0, 1]}, "_ShadeToony": {"float": NAN}, "_OutlineWidthMode": {"float": "wide"}, "_MainTex": {"texture": {"texture": 99, "tiling": [NAN, 1], "offset": [0, 0]}}, "_SphereAdd": 3}, "cull": [], "blend": "yes"}, textures)
	check(bad.get_shader_parameter("base_color") == Vector4(1, 1, 1, 1) and bad.get_shader_parameter("uv_transform") == Vector4(1, 1, 0, 0) and is_equal_approx(bad.get_shader_parameter("shading_toony"), lerpf(0.9, 1.0, 0.5)) and bad.next_pass == null and bad.shader.code.contains("cull_back") and not bad.shader.code.contains("BLEND"), "malformed values fall back to MToon's defaults")
	print("mtoon: %s (%d checks)" % ["ok" if failures == 0 else "FAILED", count])
	quit(0 if failures == 0 else 1)
