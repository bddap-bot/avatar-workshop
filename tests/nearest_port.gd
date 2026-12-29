extends SceneTree

const AvatarScene = preload("res://addons/avatar_workshop/avatar_scene.gd")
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


func unknown(name: String, declared: Dictionary, keywords: Array = []) -> Dictionary:
	return {"shader": "unknown", "shaderName": name, "declared": declared, "properties": {}, "keywords": keywords, "renderQueue": 2000, "cull": "back"}


func _init() -> void:
	var toon := unknown("Test/Bespoke Toon", {"shader_master_label": f(0), "_LightingMode": f(5), "_Color": c(0.5, 0.5, 0.5), "_TestExtra": f(1), "_TestOff": f(0), "_ZTest": f(4), "_Cull": f(2), "_TestEmptySlot": {"texture": {"tiling": [1, 1], "offset": [0, 0]}}})
	var older_toon := unknown("Test/Older Toon", {"shader_master_label": f(0), "_LightingType": f(1)})
	var label_only := unknown("Test/Labelled", {"shader_master_label": f(0), "_Color": c(1, 1, 1)})
	var lil := unknown("Test/Lil Variant", {"_lilToonVersion": f(45), "_Color": c(1, 1, 1), "_TestRipple": f(2)})
	var emitter := unknown("Test/Emitter", {"_Color": c(1, 1, 1), "_TestPulse": f(1)}, ["_TEST_ADD_ON", "_COLORCOLOR_ON", "_EMISSION"])
	var warp := unknown("Test/Warp", {"_Color": c(1, 1, 1)}, ["_DISTORTION_ON"])
	var plain := unknown("Test/Plain", {"_Color": c(1, 1, 1), "_MainTex": {"texture": {"tiling": [1, 1], "offset": [0, 0]}}, "_TestUnused": f(3)})
	var locked := unknown("Test/Locked Toon", {"shader_master_label": f(0), "_LightingMode": f(5), "_Color_Locked": c(1, 1, 1), "_TestShimmer_Locked": f(1)})
	locked[RenderState.RENAMED] = {"_Color": "_Color_Locked"}
	var relocked := unknown("Test/Relocked", {"_Color": c(1, 1, 1), "_Color_Locked": c(1, 1, 1)})
	relocked[RenderState.RENAMED] = {"_Color": "_Color_Locked"}
	relocked["live"] = ["_Color_Locked"]
	var empty := {"shader": "unknown", "shaderName": "", "declared": {}, "properties": {}}
	var ported := {"shader": "poiyomi", "shaderName": "Test/Ported", "declared": {"_TestUnread": f(1)}}
	var mobile := {"shader": "vrchat-mobile", "shaderName": "VRChat/Mobile/Test Diffuse", "declared": {"_MainTex": {"texture": {"tiling": [1, 1], "offset": [0, 0]}}, "_TestGloss": f(1)}}
	var mobile_toon := {"shader": "vrchat-mobile", "shaderName": "VRChat/Mobile/Toon Standard", "declared": {}}
	var mobile_particles := {"shader": "vrchat-mobile", "shaderName": "VRChat/Mobile/Particles/Test", "declared": {}}

	check(AvatarScene.nearest_port(toon) == "poiyomi" and AvatarScene.nearest_port(older_toon) == "poiyomi", "Thry's editor label with a Poiyomi lighting mode, current or 6 and 7's, takes Poiyomi's port")
	check(AvatarScene.nearest_port(label_only) == "fallback", "the editor label alone, without a Poiyomi lighting mode, does not")
	check(AvatarScene.nearest_port(lil) == "liltoon", "a declared lilToon version takes lilToon's port")
	check(AvatarScene.nearest_port(emitter) == "particles" and AvatarScene.nearest_port(warp) == "particles", "Unity's particle colour-mode and distortion keywords take the particle shaders' port")
	check(AvatarScene.nearest_port(plain) == "fallback" and AvatarScene.nearest_port(empty) == "fallback", "any other record keeps the glTF fallback")

	var records: Array = [toon, older_toon, label_only, lil, emitter, warp, plain, locked, empty, ported, mobile, mobile_toon, mobile_particles, relocked]
	var materials: Array = []
	for i in records.size():
		materials.append(StandardMaterial3D.new())
	var packed := {"materials": materials, "textures": [], "cubemaps": []}
	var report := AvatarScene.nearest_ports(records, packed)
	var by := {}
	for r: Dictionary in report:
		by[r.material] = r
	check(report.size() == 11 and not by.has(9) and not by.has(11) and not by.has(12), "every record of an unported shader is reported, and none of a ported one")
	check(not AvatarScene.unported(unknown("UI/Default", {})) and not AvatarScene.unported(unknown("UI/Unlit/Transparent", {})), "nor transparent UI, which the fallback draws as it is")
	check(by.has(10) and by[10].port == "fallback" and by[10].undrawn == PackedStringArray(["_TestGloss"]) and mobile.shader == "vrchat-mobile", "a VRChat mobile shader no port of its own draws is reported, drawn by the fallback")
	check([0, 1, 2, 3, 4, 5, 6, 7, 8].all(func(i: int) -> bool: return by[i].shader == records[i].shaderName), "each report names its record's shader")
	check(["poiyomi", "poiyomi", "fallback", "liltoon", "particles", "particles", "fallback", "poiyomi", "fallback"] == [0, 1, 2, 3, 4, 5, 6, 7, 8].map(func(i: int) -> String: return by[i].port), "each report names the port chosen")
	check(toon.shader == "poiyomi" and lil.shader == "liltoon" and emitter.shader == "particles" and plain.shader == "unknown", "the chosen port's family becomes the record's, the fallback's leaves it unknown")
	check("_TestExtra" in by[0].undrawn and not "_Color" in by[0].undrawn, "Poiyomi's port leaves a property it never reads undrawn, not one it reads")
	check(not "_TestOff" in by[0].undrawn and not "_TestEmptySlot" in by[0].undrawn, "a zero and an empty texture slot draw nothing to leave undrawn")
	check(not "_ZTest" in by[0].undrawn and not "_Cull" in by[0].undrawn, "the pass state the record carries is drawn")
	check("_TestRipple" in by[3].undrawn and not "_Color" in by[3].undrawn, "lilToon's port the same")
	check(by[4].undrawn == PackedStringArray(["_COLORCOLOR_ON", "_TEST_ADD_ON", "_TestPulse"]), "the particle port leaves its unread keywords undrawn too, the one that chose it among them, and draws the emission keyword it reads")
	check(by[5].undrawn == PackedStringArray(["_DISTORTION_ON"]), "distortion alone, chosen by, is undrawn")
	check(by[6].undrawn == PackedStringArray(["_TestUnused"]), "the fallback draws its colour and main texture and leaves the rest undrawn")
	check(not "_Color_Locked" in by[7].undrawn and "_TestShimmer_Locked" in by[7].undrawn, "a property read under its locked shader's name is drawn")
	check(by[13].undrawn.is_empty(), "a held property whose renamed copy is live is drawn from that copy, and neither is left undrawn")
	check(by[8].undrawn.is_empty() and not records[0].has(RenderState.READ), "a record with nothing saved leaves nothing undrawn, and no record keeps the reads")

	var drawn_toon: Variant = AvatarScene.Restyler.drawn(packed, 0, toon, RenderState.priorities(records), PackedInt32Array())
	var drawn_emitter: Variant = AvatarScene.Restyler.drawn(packed, 4, emitter, RenderState.priorities(records), PackedInt32Array())
	var drawn_plain: Variant = AvatarScene.Restyler.drawn(packed, 6, plain, RenderState.priorities(records), PackedInt32Array())
	check(drawn_toon is ShaderMaterial and (drawn_toon as ShaderMaterial).shader.code.contains("toon.gdshaderinc"), "a record given Poiyomi's port draws by it")
	check(drawn_emitter is ShaderMaterial and (drawn_emitter as ShaderMaterial).shader.code.contains("particles.gdshaderinc"), "a record given the particle port draws by it")
	check(drawn_plain is StandardMaterial3D, "a record left to the fallback draws by it")
	print("nearest port: %s (%d checks)" % ["ok" if failures == 0 else "FAILED", count])
	quit(0 if failures == 0 else 1)
