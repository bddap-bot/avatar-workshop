extends SceneTree

## Blends layers as a buffer of square roots does, with `square_root_blend`'s alpha and scale, over the stored
## backgrounds 0.3 to 1, and requires each to stay near Unity's linear mix: one layer, a stack of faint ones, whose
## errors add, glowing ones, black ones exactly, and layers lit otherwise than their colour says.

const WIDTH := 64
const CODE := "#define SQUARE_ROOT_BLEND
#include \"res://addons/avatar_workshop/square_root_blend.gdshaderinc\"
uniform vec3 color;
uniform float alpha;
uniform int layers;
uniform vec3 light_shown;
uniform bool glows;
void fragment() {
	vec3 stored = vec3(mix(0.3, 1.0, UV.x));
	vec3 light = stored * stored;
	vec4 fit = square_root_blend(color, alpha);
	for (int i = 0; i < layers; i++) {
		stored = sqrt(light_shown * fit.rgb) * (glows ? fit.a : 1.0) + (glows ? 1.0 : 1.0 - fit.a) * stored;
		light = glows ? light + alpha * light_shown : mix(light, light_shown, alpha);
	}
	vec3 off = abs(stored - sqrt(light));
	COLOR = vec4(any(isnan(off)) ? vec3(1.0) : off, 1.0);
}
"
var failures := 0


func _initialize() -> void:
	run.call_deferred()


## The largest difference in any channel, in stored values.
func off(color: Vector3, alpha: float, layers: int, glows: bool, lit: Vector3) -> float:
	var view := SubViewport.new()
	view.size = Vector2i(WIDTH, 1)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var sheet := ColorRect.new()
	sheet.size = view.size
	var material := ShaderMaterial.new()
	material.shader = Shader.new()
	material.shader.code = "shader_type canvas_item;\n" + ("#define BLEND_ADD\n" if glows else "#define BLEND_OVER\n") + CODE
	material.set_shader_parameter("glows", glows)
	material.set_shader_parameter("light_shown", lit)
	material.set_shader_parameter("color", color)
	material.set_shader_parameter("alpha", alpha)
	material.set_shader_parameter("layers", layers)
	sheet.material = material
	view.add_child(sheet)
	root.add_child(view)
	for i in 3:
		await process_frame
	await RenderingServer.frame_post_draw
	var image := view.get_texture().get_image()
	view.free()
	var most := 0.0
	for x in WIDTH:
		var c := image.get_pixel(x, 0)
		most = maxf(most, maxf(c.r, maxf(c.g, c.b)))
	return most


func run() -> void:
	for case: Array in [
		["twenty faint bright layers", Vector3(1.14, 1.98, 0.0), 0.006, 20, false, 0.16],
		["ten faint grey layers", Vector3(0.2, 0.2, 0.2), 0.03, 10, false, 0.03],
		["half a white layer", Vector3(1.0, 1.0, 1.0), 0.5, 1, false, 0.03],
		["a thin white layer", Vector3(1.0, 1.0, 1.0), 0.1, 1, false, 0.03],
		["half a black layer", Vector3.ZERO, 0.5, 1, false, 0.005],
		["an opaque layer", Vector3(0.6, 0.6, 0.6), 1.0, 1, false, 0.005],
		["a dark opaque layer", Vector3(0.005, 0.005, 0.005), 1.0, 1, false, 0.005],
		["ten faint glowing layers", Vector3(0.36, 0.75, 0.15), 0.03, 10, true, 0.15],
		["a glowing layer", Vector3(0.1, 0.4, 0.8), 1.0, 1, true, 0.2],
		["a glowing layer in the shade", Vector3(1.0, 1.0, 1.0), 1.0, 1, true, 0.13, Vector3(0.05, 0.05, 0.05)],
		["a highlight on a black glowing layer", Vector3.ZERO, 1.0, 1, true, 0.33, Vector3(0.5, 0.5, 0.5)],
		["a highlight on a red layer", Vector3(1.0, 0.0, 0.0), 0.5, 1, false, 0.35, Vector3(1.0, 0.5, 0.5)],
	]:
		var most: float = await off(case[1], case[2], case[3], case[4], case[6] if case.size() > 6 else case[1])
		print("%s: %.3f off, at most %.3f" % [case[0], most, case[5]])
		if most > case[5]:
			printerr("FAIL: %s: %.3f off Unity's linear mix, more than %.3f" % [case[0], most, case[5]])
			failures += 1
	print("square_root_blend_render: %s" % ("ok" if failures == 0 else "FAILED"))
	quit(0 if failures == 0 else 1)
