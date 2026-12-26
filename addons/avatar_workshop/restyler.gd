extends RefCounted

## Draws the values clips bind on one avatar's own copies of its materials, as the evaluator's `apply` hands them over.

const MToon = preload("res://addons/avatar_workshop/mtoon.gd")
const Sps = preload("res://addons/avatar_workshop/sps.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const ToonStandard = preload("res://addons/avatar_workshop/toon_standard.gd")
## The meta a restyled material keeps the passes after it in while the values bound on it draw none.
const DETACHED := &"avatar_workshop_detached"
## The meta a restyled material keeps what it was last drawn from in: `{values, read, known}`, the values bound on it and
## its record's `RenderState.READ` and `RenderState.KNOWN`.
const DRAWN := &"avatar_workshop_drawn"
## The meta a shader the extension makes for a particle billboard keeps the shader it was made of in.
const PLAIN := &"avatar_workshop_plain"

## Whether a lilToon or Poiyomi record, which takes milliseconds to build, is built on a worker, its copy drawing as
## it did until then: the copies built together take their values in one frame. The main thread sets it, and calls `apply`
## from then on.
var behind := false

static var _busy: Array[RefCounted] = []
static var _ending := false

var _packed: Dictionary
var _priorities: Array[int]
var _plugs: PackedInt32Array
## Each copy to its record's index and the latest values bound on it, not yet being built.
var _asked := {}
var _task := -1
## Each copy the task builds to the next `DRAWN` meta after it, with its `material`.
var _built := {}


func _init(packed: Dictionary, priorities: Array[int], plugs: PackedInt32Array) -> void:
	_packed = packed
	_priorities = priorities
	_plugs = plugs


## Draws `values`, the material properties clips bind on a renderer (`RenderState.animated`), on `target`, that
## renderer's own copy of glTF material `i`: the material `drawn` makes of the record with those values gives each
## pass of `target` the uniforms it sets, or a fallback copy its colour, UV scale and offset and roughness. `target` keeps its own
## shaders, as Unity keeps a material's compiled keywords under animated values, except under lilToon, whose layers
## are switched by values it reads as it draws. A change to values its builds have read
## none of leaves it as it is: the build is a function of what it reads, and an avatar's clips change values no port
## draws on every frame. A `target` that `appears`, coming on screen with this frame, is drawn before this returns.
func restyle(target: Material, i: int, values: Dictionary, appears: bool) -> void:
	# The evaluator finishes a plug's copy and a billboard's as this returns.
	var finished: bool = i in _plugs or target is ShaderMaterial and target.shader.has_meta(PLAIN)
	if behind and not appears and not finished and not _ending and Toon.toon(_record(i)):
		if not self in _busy:
			_busy.append(self)
			_start.call_deferred()
		_asked[target] = [i, values]
		return
	_asked.erase(target)
	_built.erase(target)
	var last: Dictionary = target.get_meta(DRAWN, {})
	if _redraws(i, values, last):
		_dress(target, _redrawn(i, values, last))


func _start() -> void:
	if _task >= 0:
		return
	for target: Material in _asked:
		var last: Dictionary = target.get_meta(DRAWN, {})
		if _redraws(_asked[target][0], _asked[target][1], last):
			_built[target] = {}
	var jobs := []
	for target: Material in _built:
		var last: Dictionary = target.get_meta(DRAWN, {})
		# Its own of what it adds to: `restyle` may draw the copy itself meanwhile.
		jobs.append([_asked[target][0], _asked[target][1], {"read": last.get("read", {}).duplicate(), "known": last.get("known", {}).duplicate(true)}, _built[target]])
	_asked = {}
	if jobs.is_empty():
		_busy.erase(self)
		return
	_task = WorkerThreadPool.add_task(func() -> void:
		for job: Array in jobs:
			job[3].merge(_redrawn(job[0], job[1], job[2]))
		_land.call_deferred())


func _land() -> void:
	if _task < 0:
		return
	WorkerThreadPool.wait_for_task_completion(_task)
	_task = -1
	for target: Material in _built:
		_dress(target, _built[target])
	_built = {}
	_start()


## Draws every avatar's values still being built, and from then on each as it is bound: a program calls it before it
## ends.
static func finish() -> void:
	_ending = true
	for r: Object in _busy.duplicate():
		while r in _busy:
			r._start()
			r._land()


## glTF material `i`'s own material as `record` draws it: an MToon record's by `mtoon.gd`, a lilToon or Poiyomi
## record's by `toon.gd`, a VRChat Toon Standard record's by `toon_standard.gd`, a Unity or VRChat mobile particle
## shader's by `RenderState.particles`, and any other record's glTF fallback as
## `RenderState.apply` draws it; one that bends a plug by `sps.gd`.
static func drawn(packed: Dictionary, i: int, record: Variant, priorities: Array[int], plugs: PackedInt32Array) -> Material:
	var gltf := packed.materials[i] as Material
	var priority: int = priorities[i] if i < priorities.size() else 0
	if MToon.mtoon(record):
		return MToon.material(record, packed.textures, priority, i in plugs)
	var toon := Toon.material(record, packed.textures, gltf, priority, i in plugs, packed.cubemaps)
	if toon != null:
		return toon
	var toon_standard := ToonStandard.material(record, packed.textures, priority, i in plugs)
	if toon_standard != null:
		return toon_standard
	var particles := RenderState.particles(record, packed.textures, priority)
	if particles != null:
		return particles
	if gltf is BaseMaterial3D and record is Dictionary:
		gltf = RenderState.apply(record, gltf, priority)
	if i in plugs and gltf is BaseMaterial3D:
		return Sps.standard(gltf)
	return gltf.duplicate()


func _record(i: int) -> Variant:
	var records: Array = _packed.json.get("materials", [])
	return records[i] if i < records.size() else null


## Whether `values` draw record `i` otherwise than `last`, a `DRAWN` meta or {}, did.
func _redraws(i: int, values: Dictionary, last: Dictionary) -> bool:
	if not _record(i) is Dictionary:
		return false
	if last.is_empty():
		return true
	var changed := values.merged(last.values).keys().filter(func(name: String) -> bool: return values.get(name) != last.values.get(name))
	return changed.any(func(name: String) -> bool: return last.read.has(name.trim_suffix("_ST")))


## The next `DRAWN` meta after `last`, and the `material` they draw of a `shader` family's record.
func _redrawn(i: int, values: Dictionary, last: Dictionary) -> Dictionary:
	var record := RenderState.animated(_record(i), values)
	record[RenderState.READ] = last.get("read", {})
	record[RenderState.KNOWN] = last.get("known", {})
	var material := drawn(_packed, i, record, _priorities, _plugs)
	return {"values": values, "read": record[RenderState.READ], "known": record[RenderState.KNOWN], "shader": str(record.get("shader", "")), "material": material}


static func _dress(target: Material, next: Dictionary) -> void:
	var from: Material = next.material
	target.set_meta(DRAWN, {"values": next.values, "read": next.read, "known": next.known})
	if target is BaseMaterial3D and from is BaseMaterial3D:
		for p: StringName in [&"albedo_color", &"uv1_scale", &"uv1_offset", &"roughness"]:
			target.set(p, from.get(p))
		return
	while target is ShaderMaterial and from is ShaderMaterial:
		if next.shader == "liltoon" and target.shader.get_meta(PLAIN, target.shader) != from.shader:
			(target as ShaderMaterial).shader = (from as ShaderMaterial).shader
		for u: String in from.get_meta(RenderState.PARAMS, []):
			(target as ShaderMaterial).set_shader_parameter(u, (from as ShaderMaterial).get_shader_parameter(u))
		if target.next_pass == null and from.next_pass != null:
			target.next_pass = target.get_meta(DETACHED, from.next_pass)
		elif target.next_pass != null and from.next_pass == null:
			# A value that leaves the record no outline, a zero width, draws none.
			target.set_meta(DETACHED, target.next_pass)
			target.next_pass = null
		target = target.next_pass
		from = from.next_pass
