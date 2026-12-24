## A model's scene, built once by Godot's glTF importer from `AvatarModel.glb()` and packed, then instanced with its own
## `AvatarEvaluator` for each avatar that wears it.


const MToon = preload("res://addons/avatar_workshop/mtoon.gd")
const Sps = preload("res://addons/avatar_workshop/sps.gd")
const RenderState = preload("res://addons/avatar_workshop/render_state.gd")
const Toon = preload("res://addons/avatar_workshop/toon.gd")
const ToonStandard = preload("res://addons/avatar_workshop/toon_standard.gd")
const KEPT := &"avatar_workshop_images"
## The meta a restyled material keeps the passes after it in while the values bound on it draw none.
const DETACHED := &"avatar_workshop_detached"
## The meta a restyled material keeps what it was last drawn from in: `{values, read, known}`, the values bound on it and
## its record's `RenderState.READ` and `RenderState.KNOWN`.
const DRAWN := &"avatar_workshop_drawn"
## The meta a shader the extension makes for a particle billboard keeps the shader it was made of in.
const PLAIN := &"avatar_workshop_plain"
## Unity's Standard particle shaders' own keywords; `_SOFTPARTICLES_ON` is left out, since any shader may compile it.
const PARTICLE_KEYWORDS: Array[String] = ["_COLOROVERLAY_ON", "_COLORCOLOR_ON", "_COLORADDSUBDIFF_ON", "_FADING_ON", "_DISTORTION_ON"]
## The properties shaders bind their pass state to by convention, which the exporter resolves into the record's own
## culling, blend and depth state that every port draws.
const PASS_STATE_PROPERTIES: Array[String] = ["_Cull", "_Culling", "_ZWrite", "_ZTest", "_SrcBlend", "_DstBlend", "_SrcBlendAlpha", "_DstBlendAlpha", "_BlendOp", "_BlendOpAlpha"]


## Registered on load, ahead of every extension registered before it, so it sees each image before any of those fills
## it. One registered later with `first_priority` runs ahead of it, and each image that one fills draws without
## mipmaps; one registered later without it runs behind.
static func _static_init() -> void:
	GLTFDocument.register_gltf_document_extension(Keeper.new(), true)


## `{scene, model, json, textures, cubemaps, unported, ...binding}` safe to share between instances, or `{error}` naming why the model has
## no scene. `state` carries what the host's glTF document extensions read; the scene nodes it names are freed on
## return. The textures are made from the images the import decodes, as the host's extensions leave them, for an
## extension registered before this script loads or without `first_priority` (`_static_init`). Safe to call off the
## main thread.
static func pack(model: AvatarModel, state := GLTFState.new()) -> Dictionary:
	_keep_images(state)
	var doc := GLTFDocument.new()
	var err := doc.append_from_buffer(model.glb(), "", state)
	var decoded := _kept(state)
	if err != OK:
		return {"error": "glTF: %s" % error_string(err)}
	var root := doc.generate_scene(state) as Node3D
	if root == null:
		return {"error": "glTF: no scene"}
	var json: Dictionary = JSON.parse_string(model.model())
	var records: Array = json.get("materials", [])
	for i in records.size():
		if records[i] is Dictionary:
			records[i][RenderState.RENAMED] = model.renamed_properties(i)
			var terms: Variant = model.audio_link(i)
			if terms is Dictionary:
				records[i][RenderState.AUDIO_LINK_TERMS] = terms
	var named := {}
	_name_all(root, root, named)
	var skeletons: Array[NodePath] = []
	var bones := PackedStringArray()
	var nodes: Array[NodePath] = []
	var meshes: Array[NodePath] = []
	var gltf_skeletons := state.get_skeletons()
	for n: GLTFNode in state.get_nodes():
		var sk: Skeleton3D = gltf_skeletons[n.skeleton].get_godot_skeleton() if n.skeleton >= 0 else null
		var boned := sk != null and sk.find_bone(n.resource_name) >= 0
		skeletons.append(root.get_path_to(sk) if boned else NodePath())
		bones.append(n.resource_name if boned else "")
		var at: NodePath = named.get(n.resource_name, NodePath())
		# A joint's own mesh hangs under a BoneAttachment3D, by the joint's name.
		var own: NodePath = at if not boned or not at.is_empty() and root.get_node(at) is MeshInstance3D else NodePath()
		meshes.append(own if not own.is_empty() and root.get_node(own) is MeshInstance3D else NodePath())
		# glTF ignores a skinned mesh's own transform, and the importer moves the mesh under its skeleton.
		nodes.append(NodePath() if n.skin >= 0 else own)
	var renderers: Array[NodePath] = []
	for r: Dictionary in json.get("renderers", []):
		renderers.append(meshes[int(r["node"])])
	# The importer drops the morph weights a node or its mesh holds, the renderer's authored blendshape weights.
	var gltf_nodes: Array = state.json.get("nodes", [])
	var gltf_meshes: Array = state.json.get("meshes", [])
	for i in mini(gltf_nodes.size(), meshes.size()):
		var node: Dictionary = gltf_nodes[i]
		if meshes[i].is_empty() or not node.has("mesh"):
			continue
		var weights: Array = node.get("weights", gltf_meshes[int(node.mesh)].get("weights", []))
		var mesh := root.get_node(meshes[i]) as MeshInstance3D
		for k in mini(weights.size(), mesh.get_blend_shape_count()):
			mesh.set_blend_shape_value(k, float(weights[k]))
	var spaces := _root_spaces(state, root, meshes)
	for n in root.find_children("*", "", true, false):
		n.owner = root
	var images := _unity_textures(state, model, decoded)
	var particle_meshes := {}
	var gltf_meshes_built := state.get_meshes()
	for ps: Dictionary in json.get("particleSystems", []):
		var m: Variant = (ps.get("renderer", {}) as Dictionary).get("m_Mesh", {}).get("mesh")
		if (m is float or m is int) and int(m) >= 0 and int(m) < gltf_meshes_built.size() and not particle_meshes.has(int(m)):
			particle_meshes[int(m)] = (gltf_meshes_built[int(m)] as GLTFMesh).mesh.get_mesh()
	var textures: Array[Texture2D] = []
	var gltf_textures := state.get_textures()
	for i in gltf_textures.size():
		var src := gltf_textures[i].src_image
		var texture: Texture2D = images[src] if src >= 0 and src < images.size() else null
		if texture != null:
			var sampling := model.texture_sampling(i)
			if texture.get_meta(RenderState.SAMPLING, sampling) != sampling:
				texture = texture.duplicate()
			texture.set_meta(RenderState.SAMPLING, sampling)
			texture.set_meta(RenderState.SRGB, model.image_srgb(src))
		textures.append(texture)
	var gltf_materials: Array = state.json.get("materials", [])
	var materials_built := state.get_materials()
	for i in mini(materials_built.size(), gltf_materials.size()):
		var t: Variant = (gltf_materials[i] as Dictionary).get("pbrMetallicRoughness", {}).get("baseColorTexture", {}).get("index")
		if materials_built[i] is BaseMaterial3D and (t is float or t is int) and int(t) >= 0 and int(t) < gltf_textures.size():
			(materials_built[i] as BaseMaterial3D).texture_filter = RenderState.texture_filter(model.texture_sampling(int(t)))
	var cubemaps: Array[Cubemap] = []
	for i in (json.get("cubemaps", []) as Array).size():
		var faces := model.cubemap(i)
		var cube: Cubemap = null
		if faces.size() == 6:
			cube = Cubemap.new()
			cube.create_from_images(faces)
		else:
			push_warning("cubemap %d does not decode; its materials draw without it" % i)
		cubemaps.append(cube)
	var unported := nearest_ports(records, {"materials": materials_built, "textures": textures, "cubemaps": cubemaps})
	var scene := PackedScene.new()
	err = scene.pack(root)
	root.free()
	if err != OK:
		return {"error": "pack: %s" % error_string(err)}
	return {"scene": scene, "model": model, "json": json, "skeletons": skeletons, "bones": bones, "nodes": nodes, "renderers": renderers, "spaces": spaces, "materials": state.get_materials(), "textures": textures, "cubemaps": cubemaps, "particle_meshes": particle_meshes, "unported": unported}


## Thry's editor label alone is no sign of Poiyomi: other shaders draw their inspectors with it too.
static func nearest_port(record: Dictionary) -> String:
	if RenderState.number(record, "shader_master_label") != null and (RenderState.number(record, "_LightingMode") != null or RenderState.number(record, "_LightingType") != null):
		return "poiyomi"
	if RenderState.number(record, "_lilToonVersion") != null:
		return "liltoon"
	if PARTICLE_KEYWORDS.any(func(k: String) -> bool: return RenderState.keyword(record, k)):
		return "particles"
	return "fallback"


static func unported(record: Variant) -> bool:
	if not record is Dictionary:
		return false
	match record.get("shader"):
		"unknown":
			return true
		"vrchat-mobile":
			return not ToonStandard.toon_standard(record) and not RenderState.particle_shader(record)
	return false


## A record's family becomes its nearest port's, so `instance` and `_restyle` draw it by that port. Undrawn: the
## keywords and the set properties (a zero number or an empty texture slot draws nothing in any shader) its build
## never reads.
static func nearest_ports(records: Array, packed: Dictionary) -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	var priorities := RenderState.priorities(records)
	for i in records.size():
		var record: Variant = records[i]
		if not unported(record):
			continue
		var port := nearest_port(record)
		if port != "fallback":
			record.shader = port
		var probe: Dictionary = record.duplicate()
		var read := {}
		for name in PASS_STATE_PROPERTIES:
			read[name] = true
		probe[RenderState.READ] = read
		if i < (packed.materials as Array).size():
			_drawn(packed, i, probe, priorities, PackedInt32Array())
		var properties: Variant = record.get("declared") if record.get("declared") is Dictionary and not (record.declared as Dictionary).is_empty() else record.get("properties")
		var undrawn := PackedStringArray()
		if properties is Dictionary:
			for name: String in properties:
				if not read.has(name) and _draws(properties[name]):
					undrawn.append(name)
		if record.get("keywords") is Array:
			for k: Variant in record.keywords:
				if not read.has(str(k)):
					undrawn.append(str(k))
		undrawn.sort()
		var shader := str(record.get("shaderName", ""))
		out.append({"material": i, "shader": shader, "port": port, "undrawn": undrawn})
		push_warning("material %d: no port draws shader \"%s\"; drawn by %s, %d undrawn: %s" % [i, shader, port, undrawn.size(), ", ".join(undrawn)])
	return out


static func _draws(value: Variant) -> bool:
	if not value is Dictionary:
		return false
	for k: String in ["float", "int"]:
		if value.has(k):
			return value[k] != 0
	if value.has("texture"):
		var t: Variant = value.texture
		return t is Dictionary and (t.has("texture") or t.has("cubemap"))
	return true


## By skinned mesh, what places its vertices in the space its shader reads positions in: Unity draws one in its root
## bone's, unscaled. The bone's rest stands for its pose.
static func _root_spaces(state: GLTFState, root: Node, meshes: Array[NodePath]) -> Dictionary:
	var out := {}
	var gltf_nodes: Array = state.json.get("nodes", [])
	for i in mini(gltf_nodes.size(), meshes.size()):
		var skin: Dictionary = state.json.skins[int(gltf_nodes[i].skin)] if gltf_nodes[i].has("skin") else {}
		if meshes[i].is_empty() or not skin.has("skeleton"):
			continue
		var mesh := root.get_node(meshes[i]) as MeshInstance3D
		var skeleton := mesh.get_node_or_null(mesh.skeleton) as Skeleton3D
		var bone := skeleton.find_bone(state.get_nodes()[int(skin.skeleton)].resource_name) if skeleton != null else -1
		if bone >= 0:
			out[meshes[i]] = skeleton.get_bone_global_rest(bone).orthonormalized().affine_inverse()
	return out


## A new instance of a packed scene with its own evaluator bound to it and its own materials, each drawn as `_drawn`
## draws its record, and the material values clips bind drawn as `_restyle` draws them: `{root, evaluator}`, or
## `{error}`. Safe off the main thread; the root is outside the tree.
static func instance(packed: Dictionary) -> Dictionary:
	var evaluator: Variant = AvatarEvaluator.create(packed.model)
	if evaluator is String:
		return {"error": evaluator}
	var root := (packed.scene as PackedScene).instantiate() as Node3D
	var held: Array = []
	var bones := PackedInt32Array()
	var placed: Array = []
	for i in (packed.nodes as Array).size():
		var sk := root.get_node_or_null(packed.skeletons[i]) as Skeleton3D if not (packed.skeletons[i] as NodePath).is_empty() else null
		held.append(sk)
		bones.append(sk.find_bone(packed.bones[i]) if sk else -1)
		placed.append(root.get_node_or_null(packed.nodes[i]) if not (packed.nodes[i] as NodePath).is_empty() else null)
	var renderers: Array = (packed.renderers as Array).map(func(p: NodePath) -> Variant: return root.get_node_or_null(p) if not p.is_empty() else null)
	var plugs: PackedInt32Array = evaluator.sps_materials()
	var records: Array = packed.json.get("materials", [])
	var priorities := RenderState.priorities(records)
	var materials: Array[Material] = []
	for i in (packed.materials as Array).size():
		materials.append(_drawn(packed, i, records[i] if i < records.size() else null, priorities, plugs))
	var restyle := func(target: Material, i: int, values: Dictionary) -> void:
		_restyle(packed, i, values, priorities, plugs, target)
	evaluator.bind(held, bones, placed, renderers, materials, restyle)
	evaluator.bind_particles(_particles(packed, evaluator, root))
	for path: NodePath in packed.spaces:
		var space: Transform3D = packed.spaces[path]
		for row in 3:
			(root.get_node(path) as MeshInstance3D).set_instance_shader_parameter("root_space_" + "xyz"[row], Vector4(space.basis.x[row], space.basis.y[row], space.basis.z[row], space.origin[row]))
	return {"root": root, "evaluator": evaluator}


## glTF material `i`'s own material as `record` draws it: an MToon record's by `mtoon.gd`, a lilToon or Poiyomi
## record's by `toon.gd`, a VRChat Toon Standard record's by `toon_standard.gd`, a Unity or VRChat mobile particle
## shader's by `RenderState.particles`, and any other record's glTF fallback as
## `RenderState.apply` draws it; one that bends a plug by `sps.gd`.
static func _drawn(packed: Dictionary, i: int, record: Variant, priorities: Array[int], plugs: PackedInt32Array) -> Material:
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


## Draws `values`, the material properties clips bind on a renderer (`RenderState.animated`), on `target`, that
## renderer's own copy of glTF material `i`: the material `_drawn` makes of the record with those values gives each
## pass of `target` the uniforms it sets, or a fallback copy its colour, UV scale and offset and roughness. `target` keeps its own
## shaders, as Unity keeps a material's compiled keywords under animated values, except under lilToon, whose layers
## are switched by values it reads as it draws. A change to values its builds have read
## none of leaves it as it is: the build is a function of what it reads, and an avatar's clips change values no port
## draws on every frame.
static func _restyle(packed: Dictionary, i: int, values: Dictionary, priorities: Array[int], plugs: PackedInt32Array, target: Material) -> void:
	var records: Array = packed.json.get("materials", [])
	if i >= records.size() or not records[i] is Dictionary:
		return
	var last: Dictionary = target.get_meta(DRAWN, {})
	if not last.is_empty():
		var changed := values.merged(last.values).keys().filter(func(name: String) -> bool: return values.get(name) != last.values.get(name))
		if not changed.any(func(name: String) -> bool: return last.read.has(name.trim_suffix("_ST"))):
			return
	var record := RenderState.animated(records[i], values)
	record[RenderState.READ] = last.get("read", {})
	record[RenderState.KNOWN] = last.get("known", {})
	var drawn := _drawn(packed, i, record, priorities, plugs)
	target.set_meta(DRAWN, {"values": values, "read": record[RenderState.READ], "known": record[RenderState.KNOWN]})
	if target is BaseMaterial3D and drawn is BaseMaterial3D:
		for p: StringName in [&"albedo_color", &"uv1_scale", &"uv1_offset", &"roughness"]:
			target.set(p, drawn.get(p))
		return
	while target is ShaderMaterial and drawn is ShaderMaterial:
		if str(record.get("shader", "")) == "liltoon" and target.shader.get_meta(PLAIN, target.shader) != drawn.shader:
			(target as ShaderMaterial).shader = (drawn as ShaderMaterial).shader
		for u: String in drawn.get_meta(RenderState.PARAMS, []):
			(target as ShaderMaterial).set_shader_parameter(u, (drawn as ShaderMaterial).get_shader_parameter(u))
		if target.next_pass == null and drawn.next_pass != null:
			target.next_pass = target.get_meta(DETACHED, drawn.next_pass)
		elif target.next_pass != null and drawn.next_pass == null:
			# A value that leaves the record no outline, a zero width, draws none.
			target.set_meta(DETACHED, target.next_pass)
			target.next_pass = null
		target = target.next_pass
		drawn = drawn.next_pass


## A multimesh under `root` for each particle system, which `bind_particles` gives its material. Each is top level:
## `apply` places it in global space at the root the frame was evaluated with, unscaled, the frame its particles are
## written in.
static func _particles(packed: Dictionary, evaluator: AvatarEvaluator, root: Node3D) -> Array:
	var out := []
	for i in (packed.json.get("particleSystems", []) as Array).size():
		var look := evaluator.particle_look(i)
		var meshed: bool = look.mode == "Mesh"
		if look.mode == "None" or meshed and not packed.particle_meshes.has(look.mesh):
			out.append(null)
			continue
		var multimesh := MultiMesh.new()
		multimesh.transform_format = MultiMesh.TRANSFORM_3D
		multimesh.use_colors = true
		multimesh.use_custom_data = true
		multimesh.mesh = packed.particle_meshes.get(look.mesh) if meshed else QuadMesh.new()
		var drawn := MultiMeshInstance3D.new()
		drawn.name = "particles %d" % i
		drawn.multimesh = multimesh
		drawn.top_level = true
		root.add_child(drawn)
		drawn.owner = root
		out.append(drawn)
	return out


## Has the import into `state` keep each image it decodes, whichever extension or decoder fills it.
static func _keep_images(state: GLTFState) -> void:
	state.set_meta(KEPT, [])


## The images the import into `state` kept, by name; `state` stops keeping them.
static func _kept(state: GLTFState) -> Dictionary:
	var out := {}
	for image: Image in state.get_meta(KEPT, []):
		out[image.resource_name] = image
	state.remove_meta(KEPT)
	return out


## Sees each image first, while it is still empty, and keeps it as the extensions and decoders after it fill it.
class Keeper extends GLTFDocumentExtension:
	func _parse_image_data(state: GLTFState, _data: PackedByteArray, _mime: String, image: Image) -> Error:
		if state.has_meta(KEPT):
			(state.get_meta(KEPT) as Array).append(image)
		return OK


## `state`'s images, as its import decoded them (`decoded`, from `_kept`), each copied with the mip levels Unity builds
## for it (`AvatarModel.mipmapped`), which Godot's runtime glTF import leaves out, and a greyscale one widened to RGB,
## which Godot would sample as linear rather than sRGB. The document's `BaseMaterial3D`s take the new textures and
## `state` drops the old. Reads no texture back from the renderer, so a worker may call it while the main thread waits.
static func _unity_textures(state: GLTFState, model: AvatarModel, decoded: Dictionary) -> Array[Texture2D]:
	var images := state.get_images()
	var swapped := {}
	var out: Array[Texture2D] = []
	for i in images.size():
		var image: Image = decoded.get(images[i].resource_name) if images[i] != null else null
		if image == null or image.is_empty():
			if images[i] != null:
				push_error("glTF image %d was filled by an extension registered with first_priority after avatar_scene.gd loaded; it draws without mipmaps" % i)
			out.append(images[i])
			continue
		image = image.duplicate()
		if image.get_format() == Image.FORMAT_L8:
			image.convert(Image.FORMAT_RGB8)
		elif image.get_format() == Image.FORMAT_LA8:
			image.convert(Image.FORMAT_RGBA8)
		var made := ImageTexture.create_from_image(model.mipmapped(i, image))
		made.resource_name = images[i].resource_name
		swapped[images[i]] = made
		out.append(made)
	for m in state.get_materials():
		if m is BaseMaterial3D:
			for p in BaseMaterial3D.TEXTURE_MAX:
				if swapped.has(m.get_texture(p)):
					m.set_texture(p, swapped[m.get_texture(p)])
	state.set_images(out)
	return out


static func _name_all(n: Node, root: Node, named: Dictionary) -> void:
	if n is Node3D and not n is Skeleton3D and n != root:
		named[String(n.name)] = root.get_path_to(n)
	for c in n.get_children():
		_name_all(c, root, named)
