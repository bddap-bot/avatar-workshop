# Avatar Workshop

Portable Godot 4 avatar runtime components, licensed under MIT OR Apache-2.0.
Copy `addons/avatar_workshop/` into a Godot 4.6 project, with the evaluation core's extension built into
`addons/avatar_workshop/bin/` (below). No editor plugin activation or network access is required.

## Avatar model

The data model every importer writes and every runtime reads, designed from VRChat avatars
with VRM as one importer, is specified in [docs/model.md](docs/model.md).
What of a VRChat or VRM avatar the runtime draws, approximates or loses is in
[docs/compatibility.md](docs/compatibility.md).

The Rust crate [`avatar-core`](avatar-core) holds its types, the `.glb` reader and writer
(`read`, `write`) and [the `AW_avatar` JSON schema](avatar-core/schema/AW_avatar.schema.json)
generated from the types. `avatar-core/fixtures/synthetic.glb` is the model's synthetic
fixture, with every section filled.

The reader parses a JSON chunk of at most `MAX_JSON_BYTES`. Reader and writer refuse a model
whose references do not resolve, in the glTF document or in the model itself; a refusal names
its place as a JSON pointer into `AW_avatar`. Whether an avatar is affordable (triangles,
texture sizes, PhysBone counts) is the host's quality policy, applied to a model after it is
read; the crate has none.

In `avatar-core/`, `nix-shell --run 'cargo test'` checks that the fixture round-trips through
reader and writer unchanged, that the checked-in schema and fixture equal the generated ones
(after changing the types, `AW_BLESS=1 cargo test` regenerates both), and that 10,000 fuzzed
invalid files are each refused with a reason and none panics. `nix-shell --run 'cargo build
--lib --target aarch64-linux-android --target wasm32-unknown-unknown'` builds it for Android
and the web.

## PhysBones

`avatar_core::physbones` runs a model's PhysBones. `PhysBones::new(&avatar)` builds each component's chain
from the glTF node tree; `advance(dt, &frame)` steps every chain at the fixed `STEP` (1/60 s) however often the
host calls it, interpolating the host's frames for steps between them and extrapolating past the last one, and
`local(physbone)` returns each simulated bone's local pose at the host's current time, blended between the
steps around it. A `Frame` carries, in the avatar's own space and scale (glTF axes, metres): the avatar root in
the world, every node's pose relative to it after animation and IK, every node's animated local pose (read
for chains marked animated; others keep the authored rest), every node's active flag and every component's
enabled flag. A chain runs while its component is enabled and active in the hierarchy. `grab`, `hold`,
`release` and `unpose` drive a hand, honouring the grab and pose filters; `parameters(physbone)` gives
`_IsGrabbed`, `_IsPosed`, `_Angle`, `_Stretch` and `_Squish`.

The semantics were measured against the SDK's own simulation through the reference harness, not taken from its
binaries. Simplified integration blends velocity toward pull by spring, and putting a bone back at its length or
within its limits leaves its velocity unchanged, but for the length stretch motion holds back; advanced moves the bone
by spring times its velocity, then toward its target by pull, so a chain at spring 1 still settles, and then back by
stiffness toward where it hung from its parent a step before, in the world's directions, whatever immobile is. Version
1.1 gravity turns the rest direction toward down; version 1.0 gravity is a force added after the pull, which
simplified integration scales by what spring leaves and advanced by what stiffness leaves, and under simplified
integration its share along the bone stays out of the velocity.
Falloff takes away its share of gravity times how closely the bone keeps its animated tilt from horizontal.
Under version 1.1 stretch motion moves a bone's length away from its rest length, each step, by its share of the way to
where the motion carries it, that share scaled down by most of stiffness under advanced integration, and back toward rest at
once; with none, only a grab stretches or squishes it.
Immobile all-motion follows the root's parent, world only the avatar's position, and node, a type VRChat lacks,
that node. Curves are read by depth along the chain. A chain whose root's parent, immobile node or collider is a
descendant of another chain's bones steps after that chain and reads its simulated pose. Gravity is not clamped
to the ±1 VRChat's inspector allows. Bones collide as spheres of their radius, times the world scale of the
root's parent, at their ends, except with a sphere or capsule outside which they stay and that does not treat bones
as spheres: that meets the bone's segment, and moves its end by all of the push freeing the point nearest it, or, for
a version 1.0 bone crossing it from outside, by as much along the line from its point nearest the bone's end through that
end. Bones of radius 0 pass through spheres
and capsules outside which they stay, but not planes; a bone a collider pushes is put back at a length its stretch
allows.

`cargo test --test physbones` replays recordings in `avatar-core/fixtures/reference/` (the probe, the
fixture's motion and its grabs, trimmed to what the replays read) and checks each field's probe, the chains under the probe's jumping parents
through the 150 frames after each jump, the switch probe's chains through the 150 after each return, the fixture's median error, grabs, poses and their filters, the parameters, and that 72, 90 and 120 Hz hosts agree with 60 Hz
within 1% of chain length, or the bound `rate_bound` names for a chain. `cargo run --release --example physbones -- RECORDING AVATAR.glb [--chains]` scores
any recording (`--names` prints chain names, `--all` scores the whole of it in place of its motion and settle steps), and `--example physbones_cost -- AVATAR.glb` times a joint step.

`avatar_core::constraints` solves VRChat's six constraint kinds and `avatar_core::contacts` its contacts, as the
SDK's dynamics do. A host gives the constraints each node's local pose and active flag as animation left them
(`Scene`), calls `solve_before_physbones` and, once the PhysBones' output is in the scene, `solve_after_physbones`
(`after_physbones` tells which constraints read a bone a PhysBone moves, directly or through another constraint),
and sets fields a curve drives with `set`. Each frame it then calls `Contacts::advance` with every node's world pose and active flag and the
senders outside the avatar (`Sender`: another player's part or a hand it tracks, the wearer's or another's, each
with an id that names it across frames); the avatar's own senders include the standard ones on the descriptor's
colliders (`contacts::standard_senders`), so the wearer's own body parts on enabled colliders need no `Sender`. It
reads each receiver's parameter from `values()`: 0 on the frame a receiver stops running, then none while it is not running, which leaves the parameter to
the animator. `cargo test --test dynamics` replays the dynamics probe and the fixture from
`avatar-core/fixtures/reference/` (trimmed to what the replay reads), placing what PhysBones move where
`moved.tsv` holds it, requiring every constrained target within
1e-4 m and 0.1° of `constrained.tsv` and every receiver parameter equal to `params.tsv` on every frame.
`cargo run --release --example dynamics -- RECORDING AVATAR.glb` scores any recording, numbering each target and
receiver parameter; `--names` prints their names.

`avatar_core::animator` runs the playable layers as VRChat stacks them: Unity's state machines with crossfades,
offsets, ordered interruption, sub-machines, synced layers and write defaults, every blend-tree algorithm,
layer masks and additive layers, humanoid clips as whole poses and their mirrors, the expression parameters
with their synced clamps and saved values, VRChat's built-in parameters as host inputs, the parameter driver
(local-only ones on the wearer's copy alone),
tracking, locomotion, layer-control and temporary-pose-space behaviours, and the descriptor's lip sync and
eyelids. A host sets built-ins (`set_builtin`), menu values (`set`), the eyelids' blink and look (`set_eyes`) and the head's animated pose
(`set_head`), calls `step(dt)`, and reads `parameters()`, each layer's state, `values()` per target,
`tracking`, `locomotion_disabled` and `view`; `saved()` and `restore` carry saved parameters across loads.
Its timing and blending rules were fitted to Av3Emulator's traces, the reference the harness records.
`cargo test --test animator` replays the fixture's recording in
`avatar-core/fixtures/reference/fixture-animator/`, stepping the core by the emulator's graph time from
`time.tsv` (its graph starts at a different frame for each avatar), setting on each frame the parameters `inputs.tsv` logs for it and driving contact and PhysBone parameters
from `dynamics.tsv`, and requires every parameter but those `dynamics.tsv` drives and every state sample to equal the recording's
and every recorded node, blendshape and material value, animated or not, to match within 1e-3. It also compares
each layer's state time from `clocks.tsv`, and the muscle, constraint and contact field values every curve binds,
and fails if a recording lacks a frame's state times, a bound field's value or a frame's row of `inputs.tsv`.
`cargo run --release --example animator -- RECORDING AVATAR.glb` scores any recording,
numbering each differing key and menu control; `--names` prints their names. Where the recording has
`humanoid.tsv` it also scores every humanoid bone's local rotation and the hips' position against it, and gives
each frame past 0.1° or 1e-4 m a cause: `animator` when posing the recording's own human stream lands within them,
`dynamics` on a bone PhysBones or constraints move, `tracked` while the emulator's tracking holds the bone's body
part or blends it back to animation, else `unexplained`.

## Humanoid poses

`avatar_core::humanoid::Human` poses the humanoid bones from the human stream as Unity's humanoid Avatar does:
each bone's local rotation from its muscles through the frame the exporter took from Unity (`pre · r · post⁻¹`,
`r` the twist and swing of each degree of freedom's angle), each bone but the hips at its position in the human
description's skeleton, an absent UpperChest's muscles added to the Chest, part
of the upper arm's, forearm's and leg bones' twist passed to the child bone, and the hips placed so that the
skeleton's centre of mass and body frame are the stream's `RootT` and `RootQ`. The frame evaluation poses the bones
with it after the animator. `cargo test --test humanoid` checks it against Unity's own `HumanPoseHandler` on the
fixture: `reference/Editor/HumanSamples.cs` writes `fixtures/reference/human-samples/`, and in its `duplicate/` the
fixture with an unmapped bone named like the head, exported as `fixtures/unity-duplicate.glb` (run it with
`-executeMethod AvatarWorkshop.Reference.HumanSamples.Run` and `AW_OUT` in a project with the VRChat SDK).

## Frame evaluation

`avatar_core::evaluate::Evaluator` is the one entry point a runtime drives: it owns a model's animator,
constraints, PhysBones and contacts and evaluates a frame in VRChat's order. `Evaluator::new(&avatar)` builds
them; each frame the host sets parameters (`set_builtin`, `set`, `set_eyes`, `set_head`; the `IsLocal` built-in
also decides which receivers run), drives grabs (`grab`, `hold`, `release`), and calls `evaluate(&Input)` with
the seconds since the last frame, the avatar root in the world, the root-space poses of the bones it moves
(tracked or IK-solved, in any order) and the senders outside the avatar. The frame runs the animator (not on a
frame with no time passed), applies its node transforms and the humanoid bones its human stream poses, active flags, PhysBone enabled flags and constraint and
contact fields over the rest pose, or over the last frame's pose on a constraint's target outside every PhysBone chain, places the host's poses, solves the constraints before PhysBones, advances
PhysBones (a stopped chain's bones hold the pose its last step left where animation does not pose them, or return to
animation if it resets when disabled; a chain switched back on takes its bones' current pose as its rest, so one that
hung stays hung, and its first step is 1.2 steps long; a chain the file has off stands still the first frame it is on; on
the first `evaluate` or `evaluate_animated` every chain
the file has on starts at the rest pose and takes 1.2 steps there, as the SDK's chains do on the frame the avatar loads, before its
animator first poses it, and one more for each frame `stand` says the avatar stood loaded before that, and that
frame's time then steps them toward its pose; no hand collider pushes a chain in
the first two steps after load, which the SDK's take before the hand colliders a recording adds on its first frame
join), solves the
constraints after them, advances contacts,
and sets each receiver's and PhysBone's parameters on the animator for the next frame, where a host's own `set`
before then wins. `output()` is the frame: every node's local pose and root-space pose, active flags, each
renderer's enabled flag, and the blendshape weights, material properties and slots the animator binds. The
reference replays drive it with what the recording's animation left (`evaluate_animated`) and, for the dynamics
replay, with the SDK's PhysBone output in place of the core's (`Input::held`); a runtime uses neither. Each replay
gives the recording's first frame a full step at any host rate, as the run does: on the probe scene's first recorded
frame its gravity chains have already moved as far as 2.2 steps from the file's pose take them.

`cargo run --release --example run -- RECORDING AVATAR.glb OUT [--frames N]` writes the core's reference run
of a model under a recording's scripted input: each frame the parameters `inputs.tsv` sets, the root of `track.tsv`,
and the humanoid trunk and limbs as `poses.tsv` holds them, every one from the first frame, as a host gives the pose
its IK solved (fingers, eyes and jaw stay the animator's), each frame stepped through `evaluate_clocked` by the harness's fixed frame time and its animator by the change in the emulator's graph time (`time.tsv`, which starts at 0 and on some avatars first advances a frame after the SDK's PhysBones first step). The harness counts frames from the editor's first and records from the one the emulator attaches on, `time.tsv`'s first, so the run has the avatar `stand` that many frames at the file's pose before it. `OUT/tips.tsv` holds every PhysBone tip each frame, and `params.tsv`,
`states.tsv` and `output.tsv` the animator's parameters, each layer's state and the frame output as change logs. Another runtime feeds its own evaluator the same script through `avatar_core::replay`: `Replay::new(&avatar, &mut evaluator, file)` reads it, and each `step(&mut evaluator)` plays its next frame on an evaluator never evaluated before the first.
Two runs write the same bytes; `cargo test --test evaluate` checks that on the fixture's recording.

`avatar_core::sps` bends plugs into sockets as VRCFury's SPS does in VRChat. VRCFury's build leaves three kinds of
renderer, each recognised by the material properties it declares: a socket's marker, whose material holds the socket
record (`_SPS_SocketHole` and the rest); a plug's resolver, a marker whose material holds the plug's baked length,
radius and tag rules; and the plug itself, drawn with materials holding its bake (`_SPS_Bake`, one little-endian float
per 8-bit RGBA texel: a version, each vertex's rest position, normal, tangent and bend weight in the plug's frame, then
per blendshape its weight at the bake and each vertex's deltas), joined to its resolver by their shared id. Each frame reads the records from the evaluated
avatar: each marker's world pose, whether its renderer draws, and the material values the animator binds over the
material's own. Each plug then takes a chain of up to five sockets: of the ten nearest its base, those its tag rules
admit (a socket carries up to eight tags, and each of the plug's include and exclude rules applies to its own avatar's
sockets, others' or both), each next one the nearest it can enter from the last within 1.6 plug lengths without
turning back or entering from behind; a socket may instead name the socket a plug continues to, a guided path, which
the chain follows past every rule. A hole, a socket in VRCFury's hole mode, ends the chain unless it names a next one.
The plug's axis follows cubic curves through the chain, measured in 50 chords each; past the last hole its cross-section
keeps its width for a twentieth of the plug's length and is gone at a tenth, and only a plug that allows overrun runs
on past the hole at all. `Output::plugs` holds each plug's bend, none for a plug left untouched: a weight (it rises
from 0 to 1 as the chain's first socket comes from 1.6 to 1.52 plug lengths away), the bake's scale, the rest length of
the farthest bending vertex, the curve sampled at `sps::SAMPLES` points from the base to there, each its position,
forward, up and the share of the cross-section left, and each blendshape's change since the bake. Other avatars' sockets come
in `Input::sockets`, each avatar's from its `Evaluator::sockets(player)`; `Evaluator::plugs` lists the plugs, their
bending materials and their bakes. `Plug::bent` gives a vertex as a bend leaves it, for a host that bends off the GPU. `cargo test --test sps` checks chain choice, reach, tag rules, guided paths and the tip past a hole on socket
records, and on the synthetic fixture with a plug added that the
bake reads back exactly, that a straight plug bends into a socket in front of it, and that a plug with no socket in
reach, or none it may enter, is left untouched; `fixtures/sps.glb`, the plug with a socket in front of it for the
Godot test, is regenerated with `AW_BLESS=1`.

## Godot extension

[`avatar-godot`](avatar-godot) is the evaluation core as a Godot 4.6 extension (gdext), which
`addons/avatar_workshop/avatar_core.gdextension` loads from `addons/avatar_workshop/bin/<platform>-<arch>/`
for Linux x86_64 and arm64, Windows x86_64 and Android arm64. `avatar-godot/install.sh` builds it for the
host; another target is `cargo build --release --target <triple>` in `avatar-godot/` with that target's linker, into the workspace's `target/<triple>/release/`.

- `AvatarModel.read(bytes)` returns the model a `.glb` with `AW_avatar` holds, or a VRM's through the
  importer, or the reason it refuses as a string. `document()` is the JSON of the glTF document the model's indices
  name, whose first buffer is `file()`, the bytes read, which the model shares until `release_file()`, which a host calls once `AvatarScene.pack` has read
  them; `model()` is the `AW_avatar` extension as JSON, less its clips and layers. All are safe off the main thread.
- `AvatarModel.release_freed()` at the end of the thread that read a file gives the system back what the read freed,
  which glibc keeps otherwise: gigabytes over a few large files.
- `AvatarScene.pack(model)` (`addons/avatar_workshop/avatar_scene.gd`) builds the model's scene once with Godot's
  glTF importer, each image as the host's `decode` returns it (a third argument, for a host that shrinks or refuses images) given mipmaps and a greyscale one widened to RGB so Godot reads it as sRGB, and packs it with what binds an evaluator to it, or returns `{error}`; `AvatarScene.instance(packed)`
  instantiates it with its own evaluator, `{root, evaluator, restyler}`, for each avatar wearing the model. Where a
  material's emission scrolls, each mesh whose skin names a root bone carries the meta `AvatarScene.ROOT_BONE`; a host's own copy of one needs it too, and the same parent, to scroll as it does. Setting `restyler.behind`
  builds the lilToon and Poiyomi materials its clips change on a worker, so they draw a few frames behind, but for one that comes on screen in that frame; `AvatarScene.Restyler.finish()`, on the
  main thread, draws what is still being built and builds the rest there from then on, as a program calls before it ends. It draws each
  lilToon and Poiyomi record with `toon.gd` (below), each VRChat Mobile Toon Standard one with `toon_standard.gd`, and every other record that is neither MToon nor a Unity particle shader's with its glTF fallback,
  but a record of a shader no port covers (an unknown family, or a VRChat mobile shader without a port of its own) by
  its nearest port (`AvatarScene.nearest_port`): Poiyomi's where it declares Thry's editor label and a Poiyomi lighting
  mode, lilToon's where it declares `_lilToonVersion`, the particle shaders' where it is compiled under one of Unity's
  Standard particle colour-mode, fading or distortion keywords, the glTF fallback otherwise. `pack` warns of each such
  record with the port chosen and what the port leaves undrawn (the keywords and the properties, other than a zero number,
  an empty texture slot and the pass state the record carries, its build never reads), and returns the same as `unported`, `[{material, shader, port,
  undrawn}]`,
  each in the record's render state (`render_state.gd`): opaque, cut out at the shader's cutoff, or blended as its pass blends colour (or, where the exporter could not read the
  pass, as its saved `_SrcBlend` and `_DstBlend` say), with the record's culling, blended materials in their render
  queues' order, a Unity particle shader's record as that shader draws (`RenderState.particles`): its main texture
  tinted by its `_Color` past glTF's clamp to 1 (a legacy shader's declared `_TintColor`, doubled) and each particle's
  colour, premultiplied by its alpha under `_ALPHAPREMULTIPLY_ON` (the legacy premultiplied shader takes the texture
  times the particle's alpha alone), plus its HDR `_EmissionColor` times `_EmissionMap`, both at the main texture's
  UVs as Unity samples them, where its `_EMISSION` keyword or `_EmissionEnabled` enables emission; unlit but for
  Particles/Standard Surface, which takes `_BumpMap` at `_BumpScale`, `_Metallic` and `_Glossiness`. lilToon,
  Poiyomi, MToon and particle materials share their culling, blend, cutout, base colour and main texture
  (`RenderState.base_state`) and Unity's UV space (`unity_space.gdshaderinc`); and each particle system as a top-level `MultiMeshInstance3D` under the root, which `apply()` places in Godot's global space at the root the frame was evaluated with, without its scale or mirror: the core simulates particles in the world under the whole root, scale and mirror included, and writes them relative to its position and rotation. `pack` takes the `GLTFState` a host's glTF document extensions read, and returns the glTF textures by index, as menu icons name them. Both are safe off the
  main thread; the root is outside the tree.
- `AvatarEvaluator` drives `Evaluator`: `set_parameter`, `set_builtin`, `set_eyes`, `set_head`, `pose(node,
  root_space)` for the bones the host moves, `evaluate(dt, root, others)`, `root` the avatar's root in Godot's global space (a host keeping its avatars in another space passes that space's global transform times the root), with each other avatar's `hands(player)` and `sockets(player)` (and
  `pose_parts`, `set_head_parts` and `evaluate_parts`, which take a pose's position and rotation, and `pose_parts` its scale, as given and, for a replay, an animator clock of its own; `stand` before the first frame;
  `pose_all` and `pose_bones`, which pose many nodes in one call, the latter from a skeleton's bones; `replay(model, dir)`
  before the first frame, which plays the script of the reference recording in `dir` through the core's `Replay`, one frame
  each `step()`, which returns the recording's frame number, null at its end),
  `grab`, `hold`, `release`, then `apply()` writes node poses, each bound particle system's live particles
  (`bind_particles`, after `bind`; `particle_look(system)` gives its render mode, alignment, mesh and node) and the
  material each draws, the one in its renderer's first slot as the frame's slot choices leave it, as its own copy
  billboarded as the renderer says: a `BaseMaterial3D`'s copy, or a `ShaderMaterial`'s, every pass drawn with its
  shader's particle billboard variant; renderer visibility (each renderer alone, its node and every ancestor active), blendshapes,
  material slots and each plug's bend onto the bound scene, and hides SPS's socket and resolver markers; call it each frame once the scene is in the tree, since Godot resets a renderer's visibility as it enters. `bind` gives each renderer its own slots.
  A renderer or particle system that clips bind material properties on draws its own copy of each material its slots
  hold, as Unity's renderer hands every material it draws the values it binds: when a value its builds have read changes,
  `bind`'s `restyle` callable (`restyler.gd`) builds the record again with them, through the builder that drew
  it (`toon.gd`, `toon_standard.gd`, `mtoon.gd`, `RenderState.particles`, or `RenderState.apply` for the glTF fallback, which takes the
  record's `_Color` sRGB-encoded and unclamped, as Unity's shaders do, `_MainTex`'s tiling and offset, and a Standard record's `_Glossiness` as its roughness where no texture holds its smoothness, and a metallic-setup Standard record's linear colour times 0.96, the diffuse share Unity's dielectric keeps and Godot's does not), and gives the copy every uniform that build set, keeping the copy's shaders as
  Unity keeps a material's keywords; a value that leaves the record no outline draws none. `shown`, `space`, `local`,
  `parameters`, `saved`, `states`, `physbone_bones`, `parent` (a top node, -1, is the core's avatar root) and `materials` (the animated material properties)
  read the last frame. A node or PhysBone index out of range is refused
  with an error.
- `AvatarAudioLink` computes the AudioLink texture ([below](#audiolink)): `step(delta, samples)` takes the seconds since
  the last frame and a `PackedVector2Array` of the newest left and right samples at 48 kHz, oldest first, and returns
  the texture's `WIDTH` × `HEIGHT` texels row by row; `Image.create_from_data(WIDTH, HEIGHT, false, Image.FORMAT_RF,
  texels.to_byte_array())` makes them an image. A `WorkerThreadPool` task may step it while nothing else calls the
  instance. `AvatarModel.audio_link(material)` gives a material's Poiyomi AudioLink terms as a dictionary of `Terms`'
  fields (bands by name, numbers as floats), or null.

Run `godot4 --headless --path . --script tests/core.gd` after `avatar-godot/install.sh`.

## Unity exporter

[`unity/com.avatarworkshop.exporter`](unity/com.avatarworkshop.exporter) is a Unity 2022.3 editor
package for projects with the VRChat Avatars SDK. It writes an avatar, as the SDK would upload it, to a
`.glb` with `AW_avatar`. It exports a copy of the avatar: legacy DynamicBones converted by the SDK, then
the SDK's build preprocess run, which applies build-time tools and strips EditorOnly objects. The scene
is left unchanged.

### From an empty project to a wearable file

Have the creator's Unity avatar package and its installation instructions ready. Use the shader
versions the creator specifies. The following steps start with an empty project.

1. Create a **3D (Built-In Render Pipeline)** project in Unity 2022.3.22f1. Close Unity.
   In `Packages/manifest.json`, inside `"dependencies"`, include `"com.unity.test-framework": "1.1.33"`
   if absent. The SDK's editor tests use NUnit even in an empty project.
2. Get the VRChat Avatars SDK (3.7.0 or newer) from the [official VPM listing](https://vrchat.github.io/packages/index.json). Find each package version and download its `url`.
   Use the Base and Avatars ZIPs of the same version (tested with 3.10.6).
   For each ZIP, read the `name` field in its `package.json`. Create a folder of exactly
   that name inside the project's `Packages` folder. Extract the ZIP there so the folder
   contains `package.json` directly.
3. Install the shader packages and other tools the avatar requires before importing the avatar.
   For example, unpack the VPM package ZIP for [Poiyomi Toon](https://github.com/poiyomi/PoiyomiToonShader/releases)
   9.2.43 or [lilToon](https://github.com/lilxyzw/lilToon/releases) 2.4.1 the same way.
   The SDK includes VRChat Mobile shaders.
4. Download and extract this repository outside the Unity project. Add the following entry inside
   `"dependencies"`, replacing the example with the absolute path to the folder containing the exporter's
   `package.json`. Use forward slashes even on Windows and a comma between entries.

   ```json
   "com.avatarworkshop.exporter": "file:/projects/avatar-workshop/unity/com.avatarworkshop.exporter"
   ```

5. Open the project, let Unity update APIs if prompted and wait for compilation to finish. Resolve any
   missing packages in the Console. Import the avatar via **Assets → Import Package → Custom Package**
   and open the supplied scene, or drag the prefab into a new scene and save it as `Assets/Avatar.unity`.
6. Select the object with the **VRC Avatar Descriptor** in the Hierarchy. Choose **Tools → Avatar Workshop →
   Export Avatar** and save as `avatar.glb` outside the project. Check the completion dialog for approximate shaders
   and unsupported features. The runtime recreates selected shader effects from material properties.
   The runtime can use a compatible shader or the glTF fallback for unknown shaders. Restore missing scripts or shaders before retrying a failed export.
7. Copy the finished file into the `avatars` folder under `~/.local/share/godot/app_userdata/Cairnfold`
   on Linux or `%APPDATA%\Godot\app_userdata\Cairnfold` on Windows. Create the folder if needed.
   Cairnfold checks this folder at startup and periodically while running. At startup it picks the most recently modified file. Later scans pick the most recently modified file among new files and those whose size or modification time changed. You can select an older file on the inventory wheel. A manual selection during a scan takes priority over that scan. A later scan can still pick a new or changed file.

For batch export, close the editor after saving the scene. Replace `Unity` below with the path to the editor executable. Supply the project's
absolute path, a scene path relative to the project and an absolute output filename. Read the `[aw]`
lines in `export.log`. The command exits on completion.

```sh
Unity -batchmode -projectPath "/projects/AvatarProject" -executeMethod AvatarWorkshop.Exporter.Batch.Run \
  -logFile "/projects/export.log" -awOut "/projects/avatar.glb" -awScene Assets/Avatar.unity
```

For multiple avatars add `-awAvatar "name of the root object"`. Otherwise leave exactly one avatar active.
Each texture is written at its imported size for the active build target; a PNG or JPEG source is copied
unchanged only when the import keeps its size. Any other texture that is readable 8-bit RGBA and no normal map is
stored as its own bytes, as a plug's bake needs them; the rest are drawn into an 8-bit target first.
A cube texture is written at every mip level Unity holds (a partial chain at its base level only), so a convolved reflection keeps Unity's blurred
levels. `avatar-core/fixtures/unity-cubemap.glb` is the fixture exported with a cube texture imported with Unity's
specular convolution, and `avatar-core/fixtures/reference/cubemap/levels.tsv` that texture's texels at each level as Unity holds
them; `reference/Editor/CubemapLevels.cs` writes both (run it with
`-executeMethod AvatarWorkshop.Reference.CubemapLevels.Run` and `AW_OUT` in a project with the VRChat SDK), and
`cargo test --test contract` requires the export to equal them.
Each glTF texture's sampler holds its filter mode (Point magnifies `NEAREST`; Point and Bilinear minify
`*_MIPMAP_NEAREST`, reading one mip level, and Trilinear `LINEAR_MIPMAP_LINEAR`), `textureAnisoLevels` its import's
anisotropy level, and `anisotropicTextures` the project's Anisotropic Textures quality setting, which under Forced On
lifts levels 1 to 9 to 9 and leaves level 0 unfiltered; a Point texture takes no anisotropy at any level, as the
texture sampling probe (below) shows. `AvatarScene` samples each texture by them (`AvatarModel.texture_sampling`):
nearest or blended texels, anisotropic at the project's `rendering/textures/default_filters/anisotropic_filtering_level`
(16x here; Godot offers no 9x), and a texture that reads one mip level, or blends two at an anisotropy other than the
sampler's, is read with a level-of-detail bias that lands Godot's sampler on the level, or the blend, llvmpipe's sampler
takes at the texture's own anisotropy. Poiyomi samples its decals with explicit
gradients, which llvmpipe filters isotropically whatever the anisotropy; a decal that reads one mip level reads the one that
filtering picks.
A material drawn by the glTF fallback takes its base colour texture's filter without that bias.
`toon.gd` and `toon_standard.gd` decode a mask, a ramp or any other map they read as data where its image was imported as sRGB
(`AvatarModel.image_srgb`), as Unity's sampler does, and read it as stored where it was not.
Each glTF image has an `imageMipmaps` record of its texture's mip import settings (filter, border, fade, coverage);
the runtime builds its levels from it (`avatar_core::mipmaps::chain`), and an export without it takes box-filtered
levels. `avatar-core/fixtures/unity-mip-levels` holds the levels Unity builds for two square images under seven
settings, each filter in each colour space with and without a border or a fade, and as a normal map under each filter;
`reference/Editor/MipLevels.cs` writes them (run it with `-executeMethod AvatarWorkshop.Reference.MipLevels.Run` and
`AW_OUT` in a project with the VRChat SDK), and `cargo test --test mipmaps` requires every level within one 8-bit step
of them, a normal map's x and y as Unity packs them. Unity's coverage preservation is
recorded and reported unsupported. A level whose width or height is odd is built from texel pairs, the odd texel
dropped, where Unity spreads all of them over the new level; borders and fades are measured on square colour
textures only.
A locked shader's material record lists as `live` the properties its code still reads from the material, the lock having
written the others in as constants while leaving them declared. `avatar-core/fixtures/unity-locked.glb` is the fixture
exported with a material of each kind, and `cargo test --test contract` holds the list against whether Unity draws the
material otherwise once each property is changed (`reference/Editor/LockedShader.cs` writes both, run as `MipLevels` is).
A texture whose import takes alpha as transparency is exported as Unity imported it: the import spreads the opaque pixels'
colour under the transparent ones, where the source file may hold any colour, and filtering mixes that in at an edge.
A shader with no port that grabs the screen (`GrabPass`), on a material with no texture but a normal map, gets a clear glTF
fallback, marked `clear` in its `extras`, since what it draws is the scene behind it. `avatar-core/fixtures/unity-glass.glb` is the fixture exported with
such a shader and such a texture, and `cargo test --test contract` checks both (`reference/Editor/Glass.cs` writes it, run
as `MipLevels` is).
A shader that Unity draws by its `Fallback`'s passes, having no subshader of its own that Unity can draw, is recorded with
those passes' render state. A state bound to a property the shader does not declare is read from the global of that name.
`avatar-core/fixtures/unity-panel.glb` is the fixture exported with a panel of `UI/Unlit/Transparent`, which needs both
rules, and `cargo test --test contract` holds its record against what Unity draws of that shader
(`reference/Editor/PanelShader.cs` writes both, run as `MipLevels` is).
A shader under another name whose source draws by Unity's Standard shader's own includes alone is recorded as `standard`,
with its own render state. `avatar-core/fixtures/unity-standard-copy.glb` is the fixture exported with such a copy, two-sided,
and with that copy given a vertex function, a pass or a second forward pass of its own, and `cargo test --test contract` checks them
(`reference/Editor/StandardCopy.cs` writes it, run as `MipLevels` is).
`avatar-core/fixtures/unity-synthetic.glb` is the `avatar.glb` of a [reference harness](#reference-harness)
recording of the fixture, and `cargo test` reads it. `cargo run --example read -- <file.glb>...`, run in `avatar-core/`, reads exports and prints
their sections and their `unsupported` report. Like every tool here that reads an avatar or its recording, it
prints numbers and counts by default, and names only with `--names`.

`unity/check.sh <project> <out> [scene] [avatar]` checks an export against Unity itself. With
`-awCensus <census.json>` the exporter also writes what Unity holds for the preprocessed avatar, read
straight from Unity's APIs: every serialized PhysBone field, the view position and the root's scale, component
counts by kind, renderer slots, every vertex stream, menus, controllers and curve bindings, and each material
texture's imported size, which the exported image must match. A playable layer left at the default counts and
exports the SDK's own default controller for it, with the mask imposed on it, as Av3Emulator runs them. The script exports with it, records the wall
time and peak RSS, and runs `avatar-core`'s `census` example, which prints one line per category and fails
when a count, a PhysBone field or any vertex value differs, or when a component the model cannot hold is
missing from `unsupported`.

## VRM importer

`avatar_core::vrm::import(bytes)` reads a VRM 0.x or 1.0 file into the model. Its accessors, skins, mesh targets and
binary chunk stay as they were, so meshes, skins and blendshapes arrive unchanged; a mesh's morph target names move to
its `extras.targetNames`, and the VRM extensions are removed. A VRM 0.x avatar, which faces -Z, has its scene's root
nodes turned half a turn about Y, a skinned mesh's own node left as it is, and its thumbs, expression presets,
collider offsets and MToon properties are read as VRM 0.x holds them.

- Humanoid bones become Unity's HumanBodyBones (VRM 1.0's thumb metacarpal is Unity's thumb proximal), with every
  node's rest pose as given and VRM 0.x's muscle limits on bones whose `useDefaultValues` is false.
- Spring bones become version 1.0 PhysBones with advanced integration, one per VRM 1.0 spring or VRM 0.x root, whose
  pull, spring and gravity make the PhysBone step equal VRM's spring step before collision (derived in
  `avatar-core/src/vrm/springs.rs`); VRM's per-joint values ride on curves over the chain. A spring with a center is
  fully immobile against that node, so its bone ends keep their velocity in the node's space. Colliders keep their
  shapes. VRM gives radii in world units; a collider's is divided by its node's world scale and a joint's by that of
  the spring root's parent, the scales the core multiplies them by.
- MToon becomes an `mtoon` material record that declares the `VRM10/MToon10` properties UniVRM gives a VRM 1.0
  material. A VRM 0.x material's are converted to them, and its record's `properties` holds the `VRM/MToon` ones the
  file saved. Other materials become `standard` records, or `unknown` ones for unlit shaders.
- Each expression becomes a clip at full weight unless a preset takes its name, in which case the importer reports and
  skips the custom expression. Each of VRChat's visemes takes the vowel that draws it. `faces` names the clips of the
  moods and of the file's own expressions. Blink and expression gaze drive each bound shape at its authored weight. In
  `set_eyes`, the first argument runs from open (0) to shut (1) and the X and Y inputs from -1 to 1 on each axis (+X
  avatar left, +Y up). Bone gaze supplies eye rotations and the gaze angles they are reached at. The head offset sets
  the view position.
- What the model cannot hold is in `unsupported`: node constraints, expression overrides and binary expressions,
  gravity not vertical, a texture transform's rotation, among others; each entry names its kind and a count.

`cargo test --test vrm` imports the files in [`avatar-core/fixtures/vrm/`](avatar-core/fixtures/vrm) (their
sources and licences are listed there) and checks that each round-trips through the writer and keeps its
skinned vertices under a bend and its blendshapes, that every MToon property reaches its record, that each
avatar faces +Z, that its visemes, eyelids, expression clips and `unsupported` report match the file, and, for
the two fixtures with spring bones and the synthetic VRMs the test builds (a spring with a center, in VRM 0.x and
1.0; a skeleton under a skinned mesh's node; a spring hanging from another spring's joint; gravity on short bones; upward gravity; a chain under a scaled
node and a collider on one), that every spring tip run through the core's PhysBones stays within 5% of its path length
of three-vrm's tip under the same motion, on every frame. `cargo run --release --example vrm -- AVATAR.vrm
[--bend] [--out MODEL.glb] [--springs RECORDING.tsv]` imports any file and prints its `unsupported` report, with
`--bend` how far its skinned vertices land from the source's under that bend, and with a recording each spring
tip's RMS distance from three-vrm's as a fraction of its path length.

[`vrm-reference/run.sh AVATAR.vrm > RECORDING.tsv`](vrm-reference) records three-vrm's spring bones
(`@pixiv/three-vrm-springbone` 3.5.5 on `three` 0.181.0, MIT, installed by `npm ci` from the lockfile on first
run) moving a file's spring bones at 60 Hz under a scripted motion of the avatar and its head. The script
patches three-vrm so that each joint measures its length to its child's position in the current step, so the
bone keeps its length as the VRM spring bone does; unpatched, three-vrm measures to the child's position from
before the joint's parent moved that step.

`python3 vrm-pack/pack.py AVATAR.vrm...`, run under `nix-shell -p python3 imagemagick libwebp oxipng`, makes VRM files
smaller in place: textures become lossless WebP, the metadata thumbnail shrinks to 256 pixels and morph targets
become sparse. It refuses a file whose arms do not rest in a T-pose, which humanoid motion assumes, or whose skin
lists a joint twice, which glTF forbids.
`python3 vrm-pack/test.py`, run in the same shell, tests it.

## MToon

`AvatarScene.instance` draws each `mtoon` material record with `mtoon.gd`: `material(record, textures, priority,
plug)` gives a record its `ShaderMaterial` (`materials(records, textures)` each record's), the outline its next pass,
from the `VRM10/MToon10` properties the record declares, and asks the renderer nothing back, so a worker can call it
while the main thread waits. Blended materials draw in their render queues' order, each outline right after its own
material. `mtoon.gdshaderinc` lights it with the scene's own lights: lit and shade colours and textures, shading shift
and toony ramp, shading-shift texture, tangent-space normal maps, emission, parametric rim, matcap and rim texture, UV
animation as UniVRM runs it in Unity's UV space, opaque, cut-out and blended alpha with transparent depth writes and
render queue order, one- or two-sided culling, and world- or screen-width outlines with their width texture, colour
and lighting mix; a screen outline is offset in clip space as UniVRM's is, MToon 0.x's held to its scaled maximum
distance and MToon 1.0's to the view's. Materials with the same features share one shader. Global illumination
equalization and MToon 0.x's light colour attenuation, shadow receiving and shading grade texture are not applied;
scene ambient light reaches the lit colour. Malformed values fall back to MToon's defaults.
[`vrm-reference/mtoon`](vrm-reference/mtoon) measures it against UniVRM.

## lilToon and Poiyomi

`AvatarScene.instance` draws each `liltoon` and `poiyomi` material record with `toon.gd`, lit as the shader lights
it from the record's saved properties (`toon.gdshaderinc`) in the record's render state.
When lilToon's first emission layer is enabled and additive, it adds the linear tint times the map to the lit
surface, weighted by the blend amount and both alphas. The map uses its own tiling and offset on UV0 and defaults
to white. Otherwise the material keeps the glTF fallback's emission. The second emission layer, other UV sets, scrolling, rotation, parallax, blend masks,
gradients, blinking, fluorescence, main colour mixing and transparent surface alpha in this term are omitted.
lilToon's second colour layer (its tiling, scroll, turn, decal placement, blend, alpha mode, mask, side and lighting share),
alpha mask, normal map, two matcaps, rim with its lit and unlit sides, rim shade, highlight and metallic follow its own
code (`liltoon.gdshaderinc`) in its order, and its outline, where the record names an outline shader, is the record's
next pass, by its width, mask, fixed-size share, texture and colours. Its third layer, the second layer's mirroring, MSDF, dissolve, distance fade, animation and
UV modes past UV1, matcaps' own normal maps and UV1 share, environment reflection, second normal map, anisotropy, backlight,
third shadow, shadow masks, backface colour, glitter, parallax, the main colour's dissolve and outline width by vertex colour or vector map are not drawn.
The base colour and texture, with Unity's tiling and offset, are lit by each light's colour clamped to the
shader's minimum and maximum, as both shaders clamp theirs, so a flat-lit surface lit past the maximum keeps its texture's
colour, whichever way it faces. lilToon with shadows on darkens toward its shadow colour (with its shadow colour
texture and main colour share) by its border, blur and strength over the half-Lambert term, then toward its second
shadow colour by that colour's alpha, border and blur, with its border colour across the band's range; its
monochrome and unlit shares apply. Poiyomi lights by its lighting mode: Flat by the light colour alone, Multilayer
Math with lilToon's shadows under the same property names, Realistic as Lambert, Skin by its lookup texture at the half-Lambert term
and its thickness map's scattering, and every other mode as one shadow
band in its shadow tint (ShadeMap's first shade colour), the nearest toon form. `_LightingIgnoreAmbientColor` says how far the shadow
of Multilayer Math and Skin leaves the ambient light out. Poiyomi's light cap, minimum brightness,
monochrome, alpha mask (replacing, multiplying, adding or subtracting, offset and inverted), alpha offset and premultiplication by alpha (before its emissions, or after them in 9.3) apply, and its alpha dithering lowers alpha by an 8x8 Bayer threshold over screen pixels,
counted up from the image's bottom as Unity counts them, whichever way the rows are drawn, less its bias, times its gradient and alpha's distance from one. Its colour
adjustment turns the base colour's hue (in OKLab, HSV or a mix; shifting or selecting it, replacing by the
adjustment mask's red or offsetting by it, turning at its speed), then applies its gamma, saturation and brightness,
each by its channel of that mask. Its UV tile discard, and lilToon's, hides each tile of its UV set whose value is above 0.001, whole triangles or by
pixel as the record says, in the outline too; a record whose clips set a tile is built to look (a mesh without that UV
set reads as tile row 1, where Unity reads row 0; a clip that changes a Poiyomi record's UV set or mode is not followed). Both
shaders' stencil test, and its Replace operation where a fragment is drawn or fails the depth test, draw with the stencil
reference value the record holds, an outline's with its own. A record that uses the stencil draws in the transparent pass in
its render queue's order, so eyes can show through the hair in front of them; an opaque one still casts its shadow under
the Mobile renderer, and none under Forward+. Other stencil operations, partial masks and separate front and back states
are ignored. A Poiyomi feature draws when its shader keyword is listed or its toggle is on, since
a locked shader drops the keywords it was locked with from the material's list. A record's property is read as its shader reads it
(`Material::resolve`, whose renames `AvatarScene.pack` gives each record as `renamed`): as the shader declares it,
unless a locked shader holds that as a constant, else as it declares the one property named it, `_` and more that the
shader reads (a locked shader renames a property animation sets to its name, `_` and a suffix), else at its declared or
saved value, which a locked shader bakes in and no clip moves. Its four decals mix into the base
colour first: each placed, scaled, side-offset, turned, tiled or clipped and mirrored by its symmetry mode on its UV
set, limited to front or back faces, cut by its mask channel and global mask, blended by its blend type at its alpha
and intensity, with its alpha override and emission, its colour first turned by its hue shift (in OKLab or HSV, set or
shifted, plus its angle strength times the view's facing on the normal map's normal, and its speed over time); a decal without a texture draws its colour alone. Then its four
matcaps, one implementation for all, mix in by replace, multiply, add, screen and mixed shares, colour or theme colour, intensity,
border, rotation, base colour share, mask, circle mask, global mask and alpha override, in the normal, top-pinch or
reflected UV mode, turned toward the normal map's normal by their normal strength and blurred by smoothness through
the texture's mip levels, by its share tinted by the sun (`RenderState.set_sun`); and then each of its two rim lights in Poiyomi's own style, by how far the view turns from the
surface (turned toward the normal map's normal by its normal strength, inverted, raised to its power, cut by its
width and sharpness, scaled by its mask and bias), in its colour,
texture, base colour share and brightness, added, replacing, multiplying, mixed or screened at its blend alpha,
with its emission. Its four emissions then each glow by their strength, map (on its UV set, panned, or read by
facing in centre-out mode) and its alpha, mask channel (inverted, then blended with its global mask), colour or theme
colour (the theme colour turned by its hue, by its hue speed over time, and by its saturation and value at its HDR exposure; a locked shader's
emission and theme colours keep their saved values, unconverted, as Poiyomi's locker bakes an HDR colour without a
Gamma flag, unless the record lists them as `live`, which are linear), base colour share,
scrolling over the mesh's position in its posed root bone's space or vertex colour and blinking at their speeds, faded by their fluorescence as the sun brightens; the share of them each replaces moves
the lit colour toward their clamped sum by its greatest channel, and then all of them add past it. Past a greatest
channel of one, Poiyomi's lerp overshoots and clamps the lit colour at zero before they add; here none of the lit
colour is left, which agrees where the lit colour or that channel of the replacing colour is zero. The lerp also takes
from point and spot lights, which Poiyomi adds after it. AudioLink moves each emission's strength and each
matcap's intensity, emission and alpha ([below](#audiolink)). The post-processing emission multiplier scales all of Poiyomi's emission. Its light multiplier and addition reach the directional light, after its cap, with the ambient light it takes in; its final colour
multiplier, and where its post-processing is compiled in that section's tint, channel scales, brightness and lightness,
reach the lit colour and not the emission; a clip that moves one moves the colour, since a record whose clips set one is
built to read them (`AvatarModel.clipped_properties`). Poiyomi 6's and 7's ramp lighting takes the final colour's
terms and not the light's. The section's hue, saturation, contrast, HDR, posterization and mask are not drawn. lilToon clamps the
directional light and the ambient light together, and so does Poiyomi in every lighting mode but Realistic, by its light
colour mode: its own weighs the two by their luminance, Standard leaves the ambient light out, UTS takes the greater and
OpenLit their sum. Both do so here once the host gives `RenderState.set_ambient`
the environment, again whenever its ambient light changes, which must be a colour source (one global value, whichever
viewport draws), or sets `RenderState.AMBIENT_UNIFORM` to the mean of its sky, in linear light, after
`RenderState.declare_ambient`. They then draw by that light in place of Godot's own ambient, and it comes off each
directional light's share, so a second directional light reads darker by it. Without it, and under Realistic, Godot's
ambient light adds past the cap, unshadowed. The surface colour that the sun's own colour moves (matcaps that take the
light's colour, fluorescent emissions) reads it from `RenderState.set_sun`, given the sun again whenever it changes, or
from `RenderState.SUN_UNIFORM` set to its linear colour times its energy after `RenderState.declare_sun`; until then it
is white. Each light is clamped on
its own, so several lights read brighter than either shader draws them. Poiyomi's outline in its
basic mode is the record's next pass: the surface pushed out along its normals by the line width in centimetres (in the
mesh's space, or the world's when the record picks world space), scaled by the outline mask's channel and its fixed-size
term (its share of the camera distance up to its maximum), culled as the record's outline sets, blended as the base
and, when blended, depth-written as its outline sets, in the line colour tinted by the colour-adjusted base colour by
its tint share, its back faces lit by their own normals as the base is lit, or unshaded, without matcaps, rim lights or
emission; from 9.3 the final colour's terms reach it too. Poiyomi's CubeMap, after the decals, reads its cube texture (Poiyomi's constant grey where none is bound)
along the reflected view, the view, the world normal or the mesh's normal at the mip level its smoothness picks, in
its colour and brightness, and by its mask (one channel on UV0 or UV1, blended with its global mask, then inverted)
and blend alpha replaces, multiplies or adds to the base colour, and adds to the emission by its emission strength;
its rotation, mask panning and other mask UV modes, hue shift, colour adjustment and hiding in shadow are not drawn. Poiyomi's clear coat adds, past the lit colour, its GGX highlight and its fallback cube texture's reflection
at the mip level its roughness picks (raised by geometric specular anti-aliasing), at its fresnel's reflectance, by
its strength, smoothness, reflection and specular maps, masks and tints, both darkened by its ambient occlusion maps
(the least of their channels, each weighed by its strength, read from UV0 or UV1, unpanned) and their global mask, lit by each light or unlit by its lit-fallback
share, each saturated on its own, so several lights can carry it past one where Poiyomi saturates the sum. Poiyomi's metallic and
specular layer (its `MOCHIE_PBR`) darkens the lit colour by its metallic share and adds past it two GGX highlights and its
fallback cube's reflection, by its packed maps, the same way, but the reflection takes the light as the surface's shading
leaves it (under Realistic, without the ambient light), at its version's fresnel: up to 9.1 it rises with the
smoothness, weighed by a share for front and one for back faces. The clear coat draws 9.2's fresnel in every version.
A clear coat or metallic layer that names no fallback cube reflects the grey Unity reads from an unassigned one; the
world's own reflection is never drawn. Its glitter scatters round grains in the cells of its frequency, by the hash its version draws from (9.3, told by
`_Anisotropy`, changed it), each glinting as its leaning normal meets the view, into the emission. Matcaps, rim lights
and glitter that hide in shadow do so by the light map of the lighting mode, from the directional light alone; Poiyomi 6's and 7's do not hide.
The post-processing emission multiplier scales a matcap's light add too, which Poiyomi adds past it.
Its other outline modes, lilToon's hue shift, Poiyomi's rim lights in other styles and their hue shifts, its environment rim, matcaps' own normal maps, anisotropics,
glitter's other modes, shapes, blend, rotation and hue shift, the metallic layer's global masks, split sampling and map panning, shadow masks, its alpha mask's panning and UV sets past UV0, its gradient and
light-direction matcap UV modes, its decals' mirrored UV modes, its emissions' glow in the dark, hue
shift, scrolling curve and UV sets past the second, its UV tile discard by face, and dissolve are not drawn. Malformed values
fall back to the shaders' defaults.

Poiyomi 6 and 7 records, which save `_LightingType` and no `_LightingMode`, light by their ramp texture. The light map is
half Lambert times the light's grey, the light's attenuation weighed by the attenuation multiplier, over that grey,
smoothed and scaled by the detail shadows; the ramp,
clamped at its ends, is read at it plus the shadow offset, mixed from white by the shadow mask's red times the shadow
strength. Type 0 mixes the indirect light (times the occlusion) toward the direct light by the ramp, type 1 the ramp
times the direct light, and the gradient type the start colour's direct light toward the end colour's indirect light
over the light map. The direct light is the clamped light plus the ambient light times the occlusion, mixed toward the
ambient light by the indirect contribution, and the indirect light the ambient light, each greyed by the monochrome
share; an indirect light under the threshold is the direct light times its multiplier, and the minimum brightness is a
floor. Their realistic type is drawn as Lambert; their second and third ramps and the toggle by which Unity's
Standard lighting picks the ramp are not drawn. Their rim light leans the colour toward the rim colour by its colour
bias and brightens it by its brighten share at its edge, cut at its width (widened by half its noise strength where no
noise texture is bound; a bound one is not read) and sharpness, and emits the result, leaned again, by its strength.

UniVRM blends in linear light, as stock Godot's renderers do. An engine patched to store the square root of linear
light in its scene buffer blends square roots instead, darkening a light blended layer over a dark one and a dark
layer over a light one (an outline is a blended material's second pass, drawn over the material itself). A project on
such an engine sets the project setting `avatar_workshop/rendering/square_root_scene_buffer`
(`RenderState.SQUARE_ROOT_SCENE_BUFFER`) to `true` before building materials: each MToon, lilToon, Poiyomi and Unity
particle shader material that mixes by alpha, with its outline, then
blends premultiplied, with the alpha and per-channel colour scale of a line fitted to the linear result at the stored
backgrounds 0.3 and 0.8, exact for black layers. One that adds has its strength fitted there, so a glow over near-black
draws dimmer than Unity's and one over near-white brighter. The fit takes the material's unlit colour, so it is closest where the
light leaves a colour about as bright as its albedo. A colour already multiplied by its alpha is fitted as it is. A Poiyomi
layer that a negative brightness takes below zero darkens what is behind it. The Mobile renderer's scene buffer stores
none below zero, so the layer lets through less by its unlit colour's luminance instead; Forward+ stores it, and darkens
twice.

## VRChat Mobile

`AvatarScene.instance` draws each record of VRChat's mobile Toon Standard shader with `toon_standard.gd`. Unity keeps
a material's values when its shader changes; a record that saves what Toon Standard declares is read from that alone.
`toon_standard.gdshaderinc` draws it opaque, written to depth and culled as its record says, and lights it as the
shader does. The directional light's colour passes through the shadow ramp texture, sampled at the half-Lambert term;
the occlusion, shadow boost and shadow tint apply, then the ambient light is added, and with Limit Brightness on the
sum is clamped to 1. Emission (map and colour), minimum brightness, matcap (additive or multiplicative, oriented to
world up, masked), rim light (albedo tint, environmental colour), normal and detail maps (four detail modes, either UV
set), occlusion map, hue shift and colour mask each apply when their keyword is on. Toon Standard receives no shadows
in VRChat, and draws none here. Its specular term and AudioLink are not drawn, and a scene with no directional light
lights it by the ambient light alone, where Unity lights it from the ambient probe as if it were a light; each further
directional light is lit as the first, where Unity lights one as its main light.
`RenderState.particles` draws VRChat's mobile particle shaders as Unity's own particle shaders: Particles/Multiply,
there and in Unity's legacy set, fades its colour to white as its alpha falls and multiplies the buffer by it. Every
other mobile shader draws by the glTF fallback and is reported unported (above).

On Godot's Mobile renderer without HDR 2D, a multiplying blend lands at half the product of the colours; particle
shaders double their colour there (`RenderState.halved_multiply`). Other shaders' multiplying blends are not corrected.
An engine that sets `SQUARE_ROOT_SCENE_BUFFER` is taken to draw the whole product, as it must leave a multiplying
surface's colour undivided by its buffer's range.

## AudioLink

`avatar_core::audio_link::AudioLink` computes the texture a VRChat world publishes as `_AudioTexture`, for the passes it
ports as [AudioLink](https://github.com/llealloo/audiolink)'s own shader computes them at its controller's defaults, so
every runtime's materials read the same texels. Step it once per rendered frame with the frame's seconds and the newest
left and right samples at 48 kHz, oldest first: the newest 4092 count, and fewer are preceded by silence. A mono source
passes its channel as both, and a source at another rate resamples first. Its 128 × 32 texture holds, in its one
channel, what AudioLink's red channel holds for the four bands with their history at 90 Hz (a frame longer than a
column fills the columns it skips between the two newest values, as AudioLink does), the spectrum, the 24 kHz waveform,
the VU, the autogain and the 16 filtered values per band. The colour chord, chronotensity, time and string passes are
left at 0. A step costs about 70 µs on one desktop core (`cargo run --release --example audio_link_cost`).

`audio_link::poiyomi::terms(material)` reads what a Poiyomi 9.2 material with AudioLink enabled does with it: its
anim toggle at rest (AudioLink acts only while it is non-zero) and the property name animation sets it through, which
a locked shader renames; its smoothing per band and band overrides; its four emissions' add, multiply and centre-out terms; and each
matcap slot's alpha, emission and intensity adds. Terms that change nothing at any band level are left out. Each value
is read as the material's shader reads it from the [material record](docs/model.md): its declared value, or that of
the property its locked shader reads in its place, else its saved value, else Poiyomi's default. `level`, `Terms::levels` and
`Terms::emission_strength` evaluate Poiyomi's arithmetic over a texture on the CPU, the reference each runtime's
shader is checked against; `Terms::texels` names the texel each band is read at through its smoothing.

`AvatarScene.pack` gives each record its terms (`RenderState.AUDIO_LINK_TERMS`), and `toon.gd` draws a Poiyomi record that
has any with that arithmetic over the global shader uniform `audio_link` (`RenderState.AUDIO_LINK_UNIFORM`), the
texture the host keeps there: `RenderState.declare_audio_link()` declares it, as in a world without AudioLink, unless the project does: Poiyomi reads a texture 16 texels wide or less as a world without AudioLink. The anim toggle is a material property like any other, so a clip that animates it turns
AudioLink on and off. The outline pass draws none of it.

`cargo test --test audio_link` checks the bands against values an out-of-tree numpy port of AudioLink's passes gave
for the same synthetic stereo signal, a 300 Hz tone filling the low mids alone, silence, short and non-finite input,
the history's roll, the filtered values' time constant, the VU and autogain, and the terms and Poiyomi's arithmetic
on constructed materials and textures.
`tests/render.sh audio_link_render.gd` draws Poiyomi quads over a synthetic texture and requires the first
emission's add, multiply and centre-out, an anim toggle animated off, and a matcap's intensity and emission adds to glow
as that arithmetic gives.

## Tests

`godot4 --headless --path . --script tests/core.gd` checks the Godot extension (above) and
`godot4 --headless --path . --script tests/mtoon.gd` the MToon materials from records, render modes and order,
optional features, linear colours and malformed input, `godot4 --headless --path . --script tests/toon.gd` the
lilToon and Poiyomi materials, `godot4 --headless --path . --script tests/render_state.gd`
the render state other material records draw with, and `godot4 --headless --path . --script tests/nearest_port.gd`
each rule of the nearest port and the report of what it leaves undrawn. `godot4 --headless --path . --script tests/skin_bindings.gd` checks skin bindings
(below). `tests/render.sh particle_billboard.gd` renders particle quads under the lilToon, MToon and Unity
particle shader billboard variants and an unlit particle record's emission, and `tests/render.sh toon_render.gd` Poiyomi's colour adjustment, alpha dithering and rim lights and Poiyomi 6 and 7's ramp lighting and rim light, and
`tests/render.sh toon_layers_render.gd` lilToon's layers and Poiyomi's metallic and specular layer, light masks, glitter
and skin against each shader's arithmetic, with Vulkan
(`VK_ICD_FILENAMES` naming lavapipe draws them on any host; without a `DISPLAY` it starts a private Xvfb).
`tests/render.sh depth_test_render.gd` draws, under each shader family's record and the glTF fallback, a quad
recording depth test `always` over a nearer one and one recording `lessEqual` behind it, and requires the `always`
one to write depth and sort in its render queue's order, and Poiyomi's outline to test depth by its own `_OutlineZTest`.
`tests/render.sh square_root_blend_render.gd` holds that line against the linear result, for one layer and for stacks.
`tests/render.sh stencil_render.gd` draws lilToon and Poiyomi quads that write the stencil behind nearer ones that test
it, and requires the nearer to show, or the writer through it, as in Unity.
`tests/mobile_render.sh` replays one frame of the Unity fixture's recording at its rest pose
(`avatar-core/fixtures/reference/mobile`, the frames up to it kept) and requires its Toon Standard and
Particles/Multiply records to cover 1,000 pixels or more each and to differ from Unity's render over their pixels by a
mean CIELAB distance of 2 or less (Python 3 with numpy and Pillow).
`tests/render.sh animated_material_render.gd` draws the synthetic fixture's body under each shader family and the glTF
fallback with its first clip binding `_Color.r` and swapping the drawn slot's material, and requires the pixels the
record saving that colour draws; a bound outline width reaches the outline, and a zero one draws none.
`tests/render.sh cubemap_render.gd` samples the cube texture `AvatarScene.pack` builds from
`avatar-core/fixtures/unity-cubemap.glb` at every texel of every mip level and requires Unity's own texels there.
`tests/render.sh mip_render.gd` samples the mip levels of textures built as `AvatarScene.pack` builds them: an sRGB
RGBA, an sRGB RGB and a linear box-filtered texture must hold the averages Unity's levels hold, in linear light for
an image the model lists in `srgbImages` and as stored for any other; Kaiser-filtered, bordered and faded ones must
hold Unity's own levels (`avatar-core/fixtures/unity-mip-levels`); and one whose import has no mip levels has none.
`tests/render.sh sampling_render.gd` packs the Unity fixture with a Bilinear and a Point texture under a forced
anisotropic setting, requires each texture's sampling and a toon material's filter and level defines to follow them,
and, drawing a texture whose every mip level is one colour in 3D, requires a one-level read to land on exactly the
level llvmpipe's nearest-level sampler takes under isotropic and anisotropic gradients, a blend to mix the two levels
llvmpipe's blending sampler mixes at the anisotropy asked, an anisotropic sampler to read a sharper level than an
isotropic one, and explicit gradients to read the isotropic level under either.
`tests/render.sh sample_positions.gd` requires the replay to draw two samples per pixel as four on lavapipe, draws a thin strip with four samples per pixel as the replay draws its colour
pass and requires it to face the camera and each edge pixel to cover the strip's share of OpenGL's sample positions,
and a dithered Poiyomi surface drawn that way to keep its Bayer cells counted from the image's bottom; it checks the
turned meshes' 16- and 32-bit, unindexed and level-of-detail indices, blend shapes and lines.
`tests/render.sh terms_render.gd` draws a Poiyomi 6 ramp-lit quad with its material recording terms and requires each
term the replay's `AW_TERMS` draws in linear light.
`tests/render.sh replay_lighting.gd` lights a scene as the replay (below) lights a recording from its `lighting` record,
refuses an ambient probe that varies with direction, and looks along six directions at the sky built from an
environment map laid out as the harness writes it.
`tests/sampling_probe.sh` draws the texture sampling probe's recording (`avatar-core/fixtures/reference/sampling`)
through `replay/render.sh` and holds each surface to the share of pixels showing the reference's mip level that
`tests/sampling_shares.tsv` names, so a change to the replay's sampling updates those shares (`reference/sampling.py`, Python 3 with numpy and Pillow).
`tests/render.sh replay_clock.gd` draws a hue shift turning with time through the replay's render drawing at the shader
times a synthetic `renders.tsv` records for two frames, apart from each frame over the rate, requires each to match the
hue it has turned to by its recorded time, and requires a `renders.tsv` without the time to be refused.
No asset downloads are needed.

## Reference harness

`reference/` is a Unity editor package that records how an avatar behaves under the VRChat SDK,
for comparing runtimes against it, as `docs/model.md` ("Measurement") describes. It needs
Unity 2022.3 with graphics (a display; Xvfb works), a Vulkan driver (lavapipe works), `cc` and the Vulkan headers,
`com.vrchat.avatars` 3.7 or later and [Av3Emulator](https://github.com/lyuma/Av3Emulator) 3.4 (MIT) in the avatar's project;
the SDK and the emulator are installed there, never copied here.

`reference/run.sh PROJECT OUT [SCENE] [AVATAR]` adds the package and the exporter to `PROJECT`, runs lilToon's
`Assets/lilToon/[Shader] Refresh shaders` where lilToon is installed (rewriting its generated shaders and
`ProjectSettings/lilToonSetting.json` in `PROJECT`; an avatar drawn with lilToon fails without it), opens `SCENE`,
converts legacy DynamicBones as the exporter does, enters play mode in batch mode (the emulator runs the SDK's
build preprocess, so build-tool output is what is recorded, and the exporter writes the model from that same
build) and, from the frame Av3Emulator attaches its runtime to the avatar, records it and drives it at a fixed
60 Hz step with one scripted input: rest, six seconds of
root and arm motion, settling, a quiet hold as long as the avatar's longest particle lifetime (so what the
motion emitted is gone), every expression-menu control swept from a rendered base (each toggle and button to its
non-default value, each radial at 0, 0.25, 0.5, 0.75 and 1, each puppet axis to its extremes, inside
its submenus), then the built-in parameters stepped (gestures, visemes, locomotion, tracking and
state flags). `UNITY` names the editor command. With no `SCENE`, it generates the fixture into
`PROJECT`'s `Assets/AWFixture` and records it, so point it at a scratch project. Every scene it generates sets
that project to draw in linear space, as VRChat's projects do. With `SCENE` `probe`, it generates and
records the probe there: the fixture's body with one three-bone chain per PhysBone field value, chains bent as the
fixture's tail with the fields their names say, and a row behind them of chains with stretch motion between none and full
under both integrations (`Fixture.Probes` lists them), so each field's effect has a reference trace of its own. The probe rests 15 s before its motion, so even its lightly damped chains start it settled. Two rows of chains on the avatar's root, which loading leaves where the file holds it, hang from parents the harness holds at the file's pose, 8 cm higher, 2 cm forward and tilted, until each jumps to its place: one on the step after the first recorded frame, as a body taking its first animated pose moves what hangs from it, the other on frame 300, once its chains have settled. Each row holds the same chains, which combine advanced and simplified integration, spring up to 1, gravity and falloff, immobile, limits, stretch, curves, bones shorter than the jump, roots with several branches, and a chain hanging from another chain's last bone (`Fixture.JumpChains`). Nine more rows, untilted, jump on frame 300 by 3, 8 or 20 cm along their chains, against them or across them; each holds chains without gravity or stiffness of one bone, one bone and an endpoint, and three two-bone branches on one root, at bone lengths from 2 to 20 cm, each also with an angle limit, at pull 0.1 and spring 0.3, hanging 10° off vertical (`Fixture.JumpCases`). Twenty-four more hold the one-bone and endpoint chains under the 8 and 20 cm jumps at pull 0 and 0.3 and spring 0 and 0.9. Sixty more hold them under the same jumps at pull 0.1, each varying one field from the rest: stiffness 0.1 or 0.3 or immobile 0.1 or 0.4, each at spring 0.3 and 0.7, or stretch 0.5 with stretch motion 0.15 or gravity 0.9 with falloff 0.8, each at spring 0.3 (`Fixture.JumpFields`). Six more hold, under the same jumps, chains whose short bones hang from a simulated bone: a 10 cm bone with one bone of 2, 4 or 6 cm after it, at pull 0.1 and spring 0.3 alone, with stretch 0.5 and stretch motion 0.15, with gravity 0.9 and falloff 0.8, or with a 30° angle limit, and five 6 cm bones at spring 0.7 and stiffness 0.1, alone, with a spring curve, a stiffness curve, a 40° angle limit, or that limit rotated 20° (`Fixture.JumpBehind`). Forty-eight more hold the one-bone and endpoint chains under the 8 and 20 cm jumps at pull 0.1 with stiffness 0.1 or 0.3 and immobile 0.1 or 0.4 together, each at spring 0.3 and 0.7 (`Fixture.JumpStiffImmobile`). Two more rows, tilted 8° and 4° or 20° and 10° from vertical, never jump: each holds one-bone and five-bone chains of 6 cm bones at spring 0.7 and gravity 0.5, with falloff 0.6 or none, alone, with stiffness 0.25, with immobile 0.4, or with both, at pull 0.05 and 0.1, so stiffness's hold against gravity across a chain's rest direction has a trace of its own, immobile, which only scales a parent's motion, as its control (`Fixture.Resting`). The checked-in `tips.tsv.gz` keeps every jump row's tips from the frame before its jump through the 150 after, and the resting rows' over the frames of those jumping on frame 300. With `SCENE` `human`, it generates and records the
composition probe (`reference/Editor/HumanProbe.cs`), with `SCENE` `blend` the blend duration probe (`reference/Editor/BlendProbe.cs`), with `SCENE` `layering` the write-defaults layering probe (`reference/Editor/LayeringProbe.cs`), with `SCENE` `sampletime` the clip sample-time probe (`reference/Editor/SampleTimeProbe.cs`), with `SCENE` `rotation` the rotation probe (`reference/Editor/RotationProbe.cs`), with `SCENE` `dense` the dense clip probe (`reference/Editor/DenseProbe.cs`), with `SCENE` `crossfade` the crossfade probe (`reference/Editor/CrossfadeProbe.cs`), with `SCENE` `generic` the generic probe (`reference/Editor/GenericProbe.cs`), with `SCENE` `gridhold` the frame grid, fill and hold probe (`reference/Editor/GridHoldProbe.cs`), with `SCENE` `gridrule` the frame-grid rule probe (`reference/Editor/RuleProbe.cs`), with `SCENE` `genericrig` the generic-rig playable probe (`reference/Editor/RigProbe.cs`), with `SCENE` `generichold` the generic-rig hold probe (`reference/Editor/HoldProbe.cs`), with `SCENE` `genericweight` the generic-rig playable-weight probe (also `reference/Editor/HoldProbe.cs`) with `SCENE` `loopdrift` the Loop Pose drift probe (`reference/Editor/LoopDriftProbe.cs`) and with `SCENE` `feet` the Feet height basis probe (`reference/Editor/FeetProbe.cs`), all described below, in place of the motion, menu and built-in steps. With `SCENE` `dynamics` it records the dynamics probe (`reference/Editor/DynamicsProbe.cs`), below, whose contact passes follow the motion in place of the menu and built-in steps. With `SCENE` `hands` it records the hand collider probe (`reference/Editor/HandsProbe.cs`), also below, whose hand sweeps replace the motion, menu and built-in steps. With `SCENE` `sampling` it records the texture sampling probe (`reference/Editor/SamplingProbe.cs`), also below, which renders its rest and stops. With `SCENE` `switch` it records the switch probe (`reference/Editor/SwitchProbe.cs`), also below, whose rest plays its clip. With `SCENE` `curves` it records the curve probe (`reference/Editor/CurveProbe.cs`), also below, which plays no avatar and refuses `AVATAR` and `AW_STEPS`. With `SCENE` `writedefaults`, it generates and records the write-defaults fixture: the fixture's body under animator controllers built from the environment variable `AW_WD`, which lists each layer's controller, weight, transition time and states, and for each state whether it writes defaults and what it animates (`reference/Editor/WriteDefaults.cs` gives the grammar; `AW_WD='T:de|dHat=1;K:fSmile=50'` is a write-defaults-on toggle of the hat beside a layer that keeps none). The environment variable `AW_STEPS` (`Name=value,...;...`, each step setting those animator parameters and held `AW_STEP_FRAMES` frames, 20 unless set, with a render on its last) replaces the motion, menu and built-in steps after the rest; the write-defaults fixture, which has no menu, requires it, and the composition, blend duration, layering, clip sample-time, rotation, dense clip, crossfade, generic, frame grid, fill and hold, frame-grid rule, generic-rig playable, generic-rig hold, generic-rig playable-weight, Loop Pose drift, Feet height basis, dynamics, hand collider, texture sampling and switch probes refuse it. It restores
`PROJECT`'s package manifest on exit and refuses an `OUT` that holds something other than an earlier recording.
Recordings started on one machine take turns in the order they were asked for, each waiting for those asked
before it, so callers need not coordinate; a waiting one prints how many are ahead and how long it has waited,
and one that dies frees its turn; a signal to the script stops its editor with it. `AW_TURNS` names the queue's directory (`/tmp/avatar-workshop-recordings` unless
set). The editor draws through Vulkan, which admits more texture parameters per shader than OpenGL's 32, as the Direct3D 11 VRChat
draws through on PC does: Unity refuses a CPU Vulkan device, so `run.sh` builds
`unity/vulkan-layer/`, a layer that reports one as an integrated GPU. Unity falls back to OpenGL when Vulkan fails,
and a recording whose `unity.log` names a shader over its device's texture limit fails, with that line in
`error.txt`, as such a shader is not drawn. `tests/recording_turns.sh` checks the order and that failure with a stand-in editor. `AW_UNTIL` names a step label after which the recording ends.
It must name one step; the recording's `meta.json` records it. `AW_TERMS=<n>` adds, to each render, `n` linear float
images `render/NNNN.termK.exr`, drawn again without MSAA, cleared to 0, with the global shader property `_AwTerm` at `K`.
A project whose shaders are instrumented to return a value of their own for it records that value per pixel, as the
passes there leave it (a Poiyomi pass's alpha reaches the image as at least 1, so values go in RGB); a shader that
reads no `_AwTerm` draws its colour there. The curve probe and `AW_CLIPS` refuse both.

With the environment variable `AW_CLIPS` naming a recording of `SCENE`'s avatar, it records no steps. It enters play mode
as a recording does, so the emulator builds the same avatar, then plays each clip that recording's playables played
alone, in a one-clip playable graph on that avatar (foot IK and playable IK off), at every normalized state time
`clocks.tsv` held it, with `states.tsv` naming the state. A blend tree's leaves each play at the tree's state time.
`OUT` receives `clips.tsv` (each clip: number, name, length, whether it loops, its own cycle offset and mirror, then
its curves: `muscle:<name>` for a humanoid curve, `animator:<name>` for another animator curve on the root,
`<path>|<component>|<property>` otherwise), `played.tsv` (each frame from the first `states.tsv` holds: layer, current
or next state, clip, normalized time, and the state's cycle offset and mirror, `parameter` where one drives it), `samples.tsv` (each clip at each of its normalized times: the clip time set,
then for each curve the value the graph produced and `AnimationCurve.Evaluate` at that time within the clip, joined
by a comma) and `done`. The graph's humanoid values are read from its output stream as `values.tsv` reads them
(`-` for a muscle of a bone the avatar does not map); other curves are read from the object they bind (`-` when it
holds no value). A run fails if a played clip lacks a sample or the stream held no humanoid values for a humanoid
clip. `cargo run --release --example clips -- OUT RECORDING/avatar.glb [--frames FIRST-LAST]` in `avatar-core/` compares
each muscle sample with the core's sampling of the same clip alone.

`OUT` receives:

| File | Contents |
|---|---|
| `steps.tsv` | each step: index, first frame, frames, menu control, label, parameters set |
| `inputs.tsv` | what the harness's script does to the avatar on each frame, except the grabs, which `grabs.tsv` holds. No header; one row for each frame from the first frame of the first step: `frame, root, arms`, then a `<name>=<value>` field for each parameter set on that frame, in the order set (the name ends at the last `=`, with a tab, line break or backslash in it written `\t`, `\n`, `\r` or `\\`). `root` is the avatar root's world pose (`px,py,pz,qx,qy,qz,qw`); `arms` is the swing added to the upper arms after animation, two values in degrees about the root's Y and Z axes, mirrored for the left arm. Each is on the first row and on a frame that sets it, `-` otherwise, and holds until set again. The first row also sets every built-in parameter; before it the script does nothing. A recording fails (`error.txt`, a non-zero exit, no `done`) if the script sets something on a frame after that frame's row is written, and at its end if the file lacks a frame's row or lacks, on a step's first frame, a parameter the step sets |
| `params.tsv` | every animator parameter on each change, values printed round-trip exact |
| `states.tsv` | every playable layer's state and transition on each change |
| `dynamics.tsv` | each parameter the avatar's contacts and PhysBones write, as each playable's animator holds it just before evaluating, every frame from the one the graph is created on, keyed `<i>:<name>` (numbered as in `states.tsv`) and written on change; `params.tsv` shows these as the dynamics left them later in the frame. A recording fails if they were not read on a frame |
| `values.tsv` | node active, renderer enabled, PhysBone enabled (`physbone:<path>#<k>`, the k-th on that object), material slots, blendshape weights, animated material properties and animated transforms, and what the behaviours set: each playable layer's weight (`playable:<i>`, numbered as in `states.tsv`), each animator layer's weight (`weight:<i>:<l>:<name>`, numbered as in `states.tsv`), each animator parameter a clip curve drives (`curve:<i>:<name>`), the tracking of each body part (`tracking:<part>`), `locomotion:disabled` and the view position in the root's scaled space (`view`); each on change; `muscle:<curve name>` for every humanoid muscle, the body (`RootT`, `RootQ`) and the four IK goals, read from the animator's output stream before the pose is applied (`-` where the avatar maps no bone for the muscle, and for a muscle curve or field the animator holds no value of); and `constraint:`, `sender:` and `receiver:<path>#<k>:<field>` for every constraint and contact field a curve binds, `<path>` and `<k>` being the node the model records and its place among that node's components of the kind. A recording fails if the output stream holds no humanoid values on a frame, if a field it could read at setup has no value on a frame, or if the avatar has translation DoF and curves that drive it, whose values the output stream does not hold |
| `tips.tsv`, `chains.tsv` | every PhysBone leaf (with its endpoint; for the probe, every bone below each root) each frame, in metres from the avatar root along its axes (its scale ignored), and its rest chain length |
| `track.tsv` | the avatar root in the world, and its head, hands and hips in metres from the root along its axes, each frame, for replaying the same input elsewhere |
| `poses.tsv`, `drivers.tsv` | the input the SDK's dynamics read, taken each frame after animation and before its constraints, PhysBones and contacts run: every transform they read besides the bones they simulate (each PhysBone root's parent and scene root, every collider and contact, each constraint's target, its parent, its sources and world-up transform) in metres from the root along its axes (`root` rows, scales world), each written when it changes, and each PhysBone bone's local pose (`local` rows) whenever it differs from the pose the SDK left it in the frame before, which is when animation set it. Every humanoid bone is recorded the same way as a `root` row, so a replay can stand the body in the recorded pose. A row is `frame, space, transform, px,py,pz,qx,qy,qz,qw,sx,sy,sz`; the root itself is the empty path. `drivers.tsv` lists each transform with its roles (`humanoid:<HumanBodyBones name>` for a humanoid bone; `outside-sender` for a dynamics probe sender outside the avatar, its path its name, its shape, offsets, tags and contact player id in `meta.json`'s `outside_senders`; `standard-sender:<collider>` for the root transform of a standard contact sender Av3Emulator places, standing for VRChat's, on an enabled descriptor collider whose bone is in the avatar (a finger's on the bone's parent) when the avatar loads, a sender the build did not hold, with its collider, shape, radius, height, local position and rotation offsets, collision tags and the number of identical copies the emulator placed in `meta.json`'s `standard_senders`; a recording fails if such a sender matches no collider, a collider has none, its copies differ or one is gone); `moved-by-dynamics` marks one at or under a simulated bone or under a constraint target, whose recorded pose is the one before the dynamics moved it. A recording fails if any of them is gone or unposed on a frame |
| `humanoid.tsv` | each humanoid bone's local pose as the animator left it, taken each frame after animation and before the scripted arm motion and the SDK's dynamics, as a `local` row in `poses.tsv`'s layout with the bone's HumanBodyBones name in place of its path, each written when it changes. A recording fails if a bone is gone, or a frame has no humanoid poses |
| `constrained.tsv` | the output of the SDK's dynamics: each VRChat constraint's effective target taken each frame directly after the SDK completes its dynamics (`VRCAvatarDynamicsComplete`), as a `root` row in `poses.tsv`'s layout and a `local` row with its local position, rotation and scale, each written when it changes. A recording fails if a target is gone, or a frame has no constrained poses or none of the driver poses taken before them |
| `moved.tsv` | the poses the SDK's dynamics left on what its constraints and contacts read from PhysBones: each transform at or under a PhysBone bone that is a constraint's source, world-up object or target's parent, or a contact sender or receiver, taken at `constrained.tsv`'s stage as a `root` row in `poses.tsv`'s layout, each written when it changes. A recording fails if one is gone, or a frame has no constrained poses |
| `clocks.tsv` | each layer's current state's normalized time as its animator holds it, every frame from the one the graph is created on, one column per `<playable>:<layer>`, with `>` and the next state's during a transition; a recording fails if a layer holds no state time on a frame, and the replay fails if a frame has no row |
| `grabs.tsv` | empty but for the fixture, which after the built-in steps has its tail, antenna and left ear grabbed through the SDK's own grab call (a ray at the bone, as its editor grab helper casts), the held point moved and let go, the tail once posed; each row is `frame, event, bone, x,y,z`, the event `grab` (at the point the SDK grabbed), `miss`, `hold` (the held point that frame), `release` or `pose` |
| `render/`, `renders.tsv`, `camera.json` | a render at the end of every swept step (`renders.tsv`: its image, frame, step, control, label and the shader time, `_Time.y`, Unity drew it at, read back from a shader drawn in that frame by `reference/Editor/ShaderTime.cs`) from a fixed camera and light, multisampled as the project's active quality level samples (`camera.json`'s `msaa`), lit by one white directional light and a flat ambient light of 0.35, with the scene's own lights, sky and reflection probes off, whose effect `camera.json`'s `lighting` records as Unity hands it to a shader drawn at the avatar's centre (`reference/Editor/Lighting.cs`): the light's colour (`light_color`, linear), the ambient probe's coefficients (`ambient_sh`, `unity_SHAr` to `unity_SHC`) and the reflection cubemap, decoded, as the equirectangular `environment.exr` (linear light; top row up, centre column +Z, longitude turning toward +X), with the texels across and down each of its faces (`reflection`'s `size`) and each of its mip levels drawn the same way (`reflection`'s `levels`, `environment.exr` first, then `environment.<level>.exr`): a Poiyomi material reflects this cube where it holds more than one texel and its own fallback cube otherwise, and what Poiyomi reads from a cube property a material leaves unassigned (`unassigned_cube`: its `size`, `mip_levels` and `hdr` decode vector; `sampled`, the texel along +Z as its cube map reads it; and `decoded`, as its reflection and clear coat read and decode their fallback, which a light fallback then multiplies by Poiyomi's own lighting), and of each control's `base` step, which comes before the control's first swept step and holds what its sweep holds with the swept parameters at rest |
| `menu.tsv` | every menu control: indexed path, name path (control names joined by `/`), type, parameter |
| `time.tsv` | the time of the emulator's playable graph after each frame's evaluation, every frame from the one the graph is created on, so the first evaluation's delta shows; a recording fails if the graph is gone on a frame |
| `avatar.glb`, `census.json`, `export.txt` | the exporter's model and census of the build this recording runs, written as the last step of its build preprocess, with the build tools' generated names and ids (and, as the emulator skips the SDK's material locking, unlocked shaders); `cargo run --release --example census -- avatar.glb census.json` in `avatar-core/` checks one; `export.txt` lists what the model does not represent |
| `coverage.json`, `meta.json` | the avatar's feature counts; versions and totals, and as `harness` the commit of the avatar-workshop checkout `run.sh` ran from (`git describe --always --dirty`) |
| `compositions.json` | the animator probes', and the dynamics and hand collider probes', which count the components with each setting `Coverage.DynamicsSettings` and `Fixture.HandSettings` list: for each composition the probe is authored to play on its own, how many clips (composition probe), states (clip sample-time, rotation, dense clip, frame grid, fill and hold, frame-grid rule, generic-rig playable and generic-rig hold probes), transitions and states (crossfade and generic probes) or states and transitions (the others) are authored to play it |

The fixture (`reference/Editor/Fixture.cs`, licensed as this repository) is a synthetic humanoid
authored for the harness: PhysBones covering both immobile types, every limit type, gravity with
falloff, stretch and squish, curves, the three multi-child types, an endpoint and both versions
and integrations, colliders of every shape including an inside-bounds sphere; a contact pair;
the six constraint kinds, one frozen to world; a menu with every control type; transitions with fixed and normalised
durations; every blend-tree algorithm; parameter drivers of each kind, one local-only; mixed write defaults. It
has its own controller for every playable layer (the SDK's default controllers are not in this repository), together
covering tracking, locomotion, playable-layer and animator-layer control and temporary pose space behaviours,
body-part and transform masks, additive and synced layers, sub-machine entry and exit transitions, exit-time
transitions with offsets, speed, time, cycle-offset and mirror parameters, a trigger, an animator-parameter curve,
stepped and weighted keys, Euler rotation curves and material swaps. A fixture recording fails if any of these is
missing from `coverage.json`. Every image its export embeds is one the harness generates.

The composition probe is the fixture's body with controllers that play one humanoid composition at a time, so a
replay can tell apart how Unity's humanoid output stream (`muscle:` in `values.tsv`) composes the body and the four IK goals. Its int parameter `Case`
picks the composition and 0 plays the rest pose; every state a case enters mirrors on `Mirror`. The harness plays each case for
150 frames, first unmirrored and then mirrored, with 20 frames at rest after each. Through each case it ramps
`BlendX` from 0 to 1, `BlendU` from -1 to 1 and `BlendY` up and back down; in the cases the Sitting playable plays it
toggles `Seated` every 8 frames, so that playable's 0.25 s blend never completes. The cases cover clips with and
without IK-goal curves, a clip binding `RootT.y` alone, and each root-motion setting changed alone from keeping the
original rotation, height and XZ on a walking body. They also play such clips in crossfades, in 1D, 2D and direct
blend trees, under masked override and additive layers, and in the Action, Additive and Sitting playables at partial
weight. The Base controller holds only one layer: an idle override layer holds the body parts its mask lets through
at a constant pose, so a clip under it would not play alone. Layered cases play in the Action controller at full
weight, whose override and additive layers stay at weight 0 until a case raises them; one case raises the override
layer and leaves it idle over a walking body, showing that effect. A recording also fails if a case never entered one
of its states, or if a playable it plays at partial weight held a weight strictly between 0 and 1 on fewer than 90% of
the case's frames. A recording fails if any composition `Coverage.Compositions` lists is missing from
`compositions.json`.

The blend duration probe is the fixture's body with an FX controller for measuring how long Unity takes a state
to last when its motion is a blend tree: `clocks.tsv` holds each state's normalized time, which advances each frame
by the frame's time over that duration. Its clips set blendshapes: zero-length ones hold a single key; three run
1 s, 2 s and 0.4 s; and an empty one has no curves, which Unity reports as one second long. An int expression
parameter `Case` picks a state, each playing one tree, and 0 picks a state without motion; the harness sets each
value for 150 frames with 20 frames of 0 after it, ramping `BlendX`, `BlendY` and `BlendU` as in the composition
probe. A 1D tree blends by `BlendX` and a 2D tree by `BlendU` and `BlendY`. A direct tree takes its weights from
controller parameters that are not expression parameters, so they keep their defaults of 0, 0.25, 0.5 and 1 (`W0`,
`W25`, `W50`, `W100`) and the asset fixes the tree's weight sum; two direct trees take `BlendX` and `BlendY`
instead, and two more with normalized blend values.

The cases:
- Direct trees of clips with length whose weights sum below, to and above one.
- Direct trees mixing zero-length clips with clips that have length: summing below, to and above one, either kind
  heavier, either kind at weight zero, and ten zero-length clips beside two with length.
- Direct trees of zero-length clips alone.
- Direct trees in direct trees: the inner or the outer weights summing below one, an inner tree of zero-length
  clips alone, and a tree nested twice.
- Direct trees with normalized blend values (the serialized `m_NormalizedBlendValues`, which build tools set on
  the trees they merge toggles into): the weight sums, the mixes, zero-length clips alone, and nested in and around
  direct trees without it.
- 1D and each kind of 2D tree over zero-length clips alone and mixed with clips that have length, and a 1D tree in
  a 1D tree.
- Direct trees of 1D trees and of a 2D tree, the form build tools give merged toggle layers, with three and eight
  1D trees of zero-length clips beside one clip with length.
- The empty clip: alone and beside zero-length clips in direct trees; beside clips with length in a direct tree,
  one with normalized blend values, a 1D tree and a direct tree of 1D trees.
- An empty clip and a zero-length clip, each as a state's whole motion.

A second layer plays four more trees in states without write defaults, with weights summing to at most one or
normalized: without write defaults a direct tree feeds each blendshape's value back scaled by its weight sum, and
at a sum of two the recorded values doubled every frame to infinity. Two more layers each play one tree as their
default state, so from the first frame and throughout: six zero-length clips at weight one beside a 0.4 s clip, one
with normalized blend values and one without, both with write defaults. A recording fails if a case never entered its state, or if
`compositions.json` counts no state for a composition `Coverage.BlendCompositions` lists.

The write-defaults layering probe is the fixture's body with one FX controller whose cases each isolate one way
write defaults act across layers or within one. Its clips hold blendshapes, each layer its own, and no tree feeds an
earlier case's value back into a shape it writes: Unity plays a shape's last value, from any earlier case, back into a
state without write defaults, even after its layer rested in one with write defaults.
Every layer rests in a state with write defaults and no motion. An int expression parameter `Case` picks the states a
case plays, and a bool `Pulse`, which the harness sets on frames 30 to 89 of each case's 150, starts and ends the part
of a case each item below names; the harness otherwise plays each case as the blend duration probe does (150 frames,
then 20 of `Case` 0, with the blend parameters ramped). The cases:
- A write-defaults toggle holding its shape while `Pulse` is set and returning to its state with no motion: alone; on
  a layer above or below one without write defaults, which through the case either holds a shape or sits in a state
  with no motion; and on the controller's first layer, below such a layer.
- A state without write defaults holding a shape until `Pulse` clears, then one without write defaults and with no
  motion.
- Zero-length transitions, when `Pulse` clears, into a state with no motion from a direct tree, a 1D tree, a direct
  tree of a 1D tree and a 2D tree, and from a direct tree into a state without write defaults.
- Direct trees without write defaults, playing while `Pulse` is set, whose leaves write some, all or none of the
  shapes the case's `Set` state, also without write defaults, sets before and after the tree; their weights sum to
  0.5, 1 and 1.25.
- Direct trees with normalized blend values whose weights sum below one, through the case, over clips with length,
  zero-length clips and both, and one such tree over clips with length in a state without write defaults.

A recording fails if a case never entered its states, or if `compositions.json` counts zero for a composition
`Coverage.LayeringCompositions` lists. The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/layering-animator`).

The clip sample-time probe is the fixture's body with one FX controller playing looping clips whose one curve is the
identity: keys at (0, 0) and (L, L) with unit tangents on an animator parameter, so the parameter's recorded value
(`curve:` in `values.tsv`) is the time Unity sampled the clip at, beside the state's normalized time in `clocks.tsv`.
Each clip is 1, 10, … or 10⁷ s long and plays at speed 1, 0.5 or 2, or under `SampleSpeed`, a speed parameter that
keeps its default of 0.75; as a state's whole motion, as both leaves of a 1D tree held at its first threshold, or as
the one leaf of a direct tree at weight one; and from the graph's first frame, as its layer's default state, or later,
entered when case 1 starts. Each of these 192 has a layer and parameter of its own, so all play at once without
touching one another, and every later one enters on the same frame. The harness plays case 1 as the blend duration
probe plays its cases, then holds 3,000 frames. A recording fails if case 1 never entered one of its states, or if
`compositions.json` counts zero for a composition `Coverage.SampleTimeCompositions` lists. The probe's recording is a
reference trace of the core (`avatar-core/fixtures/reference/sampletime-animator`).

The rotation probe is the fixture's body with Base and Action controllers whose humanoid clips turn the body
(`RootQ`) and the four IK goals about X and Z as well as Y, so a goal's pitch and roll meet a turned body. As in
the composition probe, `Case` picks the composition, 0 plays the rest pose, every state a case enters mirrors on
`Mirror`, and the harness plays each case for 150 frames unmirrored and then mirrored, with 20 frames at rest after
each. A moving clip walks for two seconds while its body and every goal turn from rest to a rotation of their own;
a zero-length pose holds one key per curve at time zero, its body pitched 93° (with 20° of yaw and 15° of roll).
Each turns about all three axes under every root-motion setting the composition probe changes alone, and under the
combination emote packs use (rotation baked and based upon body orientation, height baked with an offset of −0.02,
XZ baked, as the SDK's `proxy_die` sets them); under the original settings and that combination it also turns, in Base at full weight, about
X alone and Z alone. Both clips, under both of those settings, play in the Base playable at full weight (its first
layer) and at partial weight (a second layer at weight 0.5, which idles on an empty clip and so gives no human pose
until a case plays there; no layer control reaches Base's layers), and in the Action playable at full weight and at
0.5. A pose under that combination whose body and goal quaternions are 0.7 of unit length, about as long as
`proxy_die`'s, plays in Base and in Action at full weight. A recording fails if a case never entered its state, if the Action playable held a weight strictly
between 0 and 1 on fewer than 90% of a partial case's frames, or if `compositions.json` counts zero for a composition
`Coverage.RotationCompositions` lists. Each is keyed by where it plays, whether it moves, the axes it turns about and
how its root-motion settings depart from the original ones, with `.unnormalized` after the short pose and
`.mirrored` after a mirrored state (`rotation.action_full+pose.axes_xyz.root_rotation.bake+root_rotation.body+root_height.bake+root_height.offset+root_xz.bake`
is the emote pose in Action at full weight). The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/rotation-animator`).

The dense clip probe is the fixture's body with a Base controller playing humanoid clips and an FX controller playing
generic ones, one state per case, so `values.tsv` holds the value Unity samples each frame, on keys and between them,
beside the state's time in `clocks.tsv`. `Case` picks the state and 0 plays the rest pose (Base) or no motion (FX); the harness
plays each case for 150 frames with 20 frames at rest after each. Every clip is 3 s long, does not loop, and its
probed curves are keyed on its frame grid (its sample rate, 30 or 60) on every frame, on most frames (frames 3, 8, 13 and every fifth
after left out), on every other frame, or off the grid (its first and last frame and 0.37 of a frame
after each frame between); their keys take the same seeded values in the same order in every clip, with flat
tangents, legacy `Auto` tangents, `Clamped Auto` tangents, or broken
tangents set apart. Each clip keeps high-quality curves; those with `Auto` or broken tangents also play in a copy without
them (`m_UseHighQualityCurve` off, as some emote packs ship their clips). Only those two, so the 192 cases fit the
integer case parameter. A humanoid clip probes three muscles (`Spine Front-Back`,
`Left Upper Leg Front-Back`, `Right Arm Down-Up`) and holds every other muscle and the body at rest with keys at its
first and last frame; a generic clip probes the float parameter `Dense` and the `Smile` blendshape. Each clip plays at
speed 1 and at 0.5. A recording fails if a case never entered its state or if `compositions.json` counts zero for a
composition `Coverage.DenseCompositions` lists, keyed by kind, keying, sample rate, tangents, curve quality and speed
(`dense.humanoid.every_frame.rate_30.auto.quality_low.speed_1` is a humanoid clip keyed on every 1/30 s with `Auto`
tangents and without high-quality curves at speed 1). The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/dense-animator`).

The crossfade probe is the fixture's body with one Base controller: an override layer that holds the rest pose
until a case plays a humanoid clip there, and above it an additive layer, idle in a state with no motion, whose
cases crossfade between clips that each subtract a reference pose. `Case` picks the case; the harness plays each for
150 frames with 20 frames at rest after each, sets `Pulse` on frame 30 and clears it on frame 90. The walks below
play first, as an idle additive layer goes on holding what its last case played. In an additive
case the source plays from the case's first frame and fades to the destination when `Pulse` sets; when it clears, the
destination fades back to the source over 0.5 s. The source sways the spine and chest over a looping 2 s, its body
turned 20° about Y from a reference at rest. Each destination bends spine, arm and leg and turns the body well away,
against a reference pose; how its body rotation offset (its clip's `RootQ` less its reference's, plus the unit
quaternion) lies against the source's names the case: in the source's hemisphere (`same`), in the other one
(`other`: the same turn negated), or with clip and reference both of negative w, the reference the very same
rotation (`negative_alike`) or another (`negative_pair`). Each fades over a fixed 0.5 s and over 0.4 of the source's
length. Three fades run 2 s (fixed, or normalised over the whole source) and are interrupted at their midpoint: the
destination may interrupt them, and when `Pulse` clears it fades to a third state, the destination of the other
hemisphere. In two more fades a generic property (the `Smile` blendshape) is written by only one side: the source,
or the destination. The override layer's cases play an asymmetric 2 s walk, mirrored (looping and not) and
unmirrored (looping), its time driven by the state's own clock, by `BlendX` (ramped from 0 to 1 through the case) or
by a parameter held at a value: 0, 0.25, 0.6 or 1 for the mirrored walks, 0 or 0.25 for the unmirrored one. A
recording fails if a case never entered one of its states, or if `compositions.json` counts zero for a composition
`Coverage.CrossfadeCompositions` lists: `crossfade.<hemisphere>.<fixed|normalized>`, with `.interrupted` after an
interrupted fade, `crossfade.generic.<source|destination>_only`, each counted only from a fade `Pulse` starts, so a
fade back or on cannot stand in for a missing case, and `scrub.<mirrored|unmirrored>.<loop|once>.<time>`
(`scrub.mirrored.loop.time_25` is the looping walk mirrored with its time held at 0.25). The probe's recording is a reference trace of the core (`avatar-core/fixtures/reference/crossfade-animator`).

The generic probe is the fixture's body with its own controller in the Base, Additive and FX playables, each with an
additive layer idle in a state with no motion; Base's holds the rest pose in an override layer beneath. `Case` picks
the case; the harness plays each for 150 frames with 20 frames at rest after each, sets `Pulse` on frame 30 and clears
it on frame 90. Each case probes a blendshape (`Probe<case>`, 15 at rest) or the Y position of a node (`Marker<case>`)
that no other case animates, as an idle additive layer goes on holding what it last added. Every additive clip
subtracts a reference pose that holds a shared property (the Z position of `Common<playable>`) at rest, and either holds the probed property off its default (`reference_with`) or not
(`reference_without`). A case plays the property alone, looping over 2 s, or in a fade both of whose sides write the
shared property and only one side the probed one: the source fades to the destination over 0.5 s when `Pulse` sets and
back when it clears. The FX controller's override layer then plays, in states that write defaults, clips at 30 frames per second, each once without
high-quality curves and once with them, keyed every third frame with seeded values: three seconds of the `Sampled`
node's position, quaternion rotation, Euler rotation or scale, or of the `Pout` blendshape; a position curve with
every key stepped, or every other one; a position whose X curve lies on the frame grid beside a Y curve 0.37 of a frame
off it; a position whose inner keys lie 0.0001, 0.0005, 0.002, 0.01 or 0.1 of a frame after the grid; and a 1.5 s clip,
looping and not, whose position curve ends 0.4 s before the blendshape curve that sets its length, so
the case samples it at and past its end. A clip animating some of the node's position channels holds the others at
rest, as a state writing defaults has Unity write 0 to the ones left out. A recording fails if a case never entered one of its states, or if
`compositions.json` counts zero for a composition `Coverage.GenericCompositions` lists:
`additive.<base|additive|fx>.<blendshape|transform>.<reference_with|reference_without>.<alone|source_only|destination_only>`,
a one-sided fade counted only from a fade `Pulse` starts, and `curves.<kind>.quality_<low|high>`, the kind read from the
clip's curves (`curves.threshold.offset_5e-4.quality_low` is the clip whose inner keys lie 0.0005 of a frame off the
grid, without high-quality curves). The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/generic-animator`).

The frame grid, fill and hold probe is the fixture's body with its own controllers in the Base and FX playables; every
layer rests in a state with no motion that keeps what it last wrote, and Base's override layer holds the rest pose.
`Case` picks the case and `Pulse` is set and cleared as in the generic probe. The two body cases come first: in the Base
controller an additive layer adds a body offset (a turn of the body and a spine muscle against the rest pose) over an
override layer beneath that holds the body turned (`body.additive_over.turned`) or turns it over 2 s
(`body.additive_over.turning`). The FX cases follow in the order below, those without an additive motion first: while an FX
additive layer plays a motion it adds their rest value to generic properties no state writes (`GridOff` 50.04 to 65.04
when the first hold case starts), and a state without write defaults beneath it makes some of them grow each frame
(`GridOff` by 30 a frame in the last case), so that case comes last. An override layer plays, in states that write defaults, 3 s clips
without high-quality curves at 30 frames per second, keyed every third frame with seeded values, one per offset of
0.15, 0.2, 0.25, 0.3 and 0.37 of a frame and shape: the `GridOff` blendshape with every inner key that far after the
grid, alone (`alone`) or beside the on-grid `GridOn` (`beside_on_grid`); with only its 10th inner key (`one_key`) or its
10th and 20th (`two_keys`) off, beside `GridOn`; stepped, beside `GridOn` and `GridOnOther` (`stepped`); or a muscle
curve (Chest Left-Right) off the grid beside those two (`muscle`), which in the FX playable moves no muscle. A second
override layer plays a looping clip of a `Fill<case>` node's X position and Y scale, the node resting off zero and off
unit scale, in a state with and without write defaults. An additive layer then plays the `Hold<case>` blendshape and `Holder<case>` node's Y position against a
reference holding them: in `hold.idle.write_defaults_then_without` the motion leaves when `Pulse` sets for an empty state
that writes defaults, and that for one without when `Pulse` clears; in `hold.fade_out` the motion leaves when `Pulse`
sets for an empty state without write defaults, which fades over 0.5 s into a second motion when it clears. Last, the fill cases play again, with and then without
write defaults, under an additive layer above that plays a motion of a `Mover<case>` node in the same case
(`additive_above`). A recording fails if a case never entered one of its states, or if
`compositions.json` counts zero for a composition `Coverage.GridHoldCompositions` lists:
`grid.offset_<0_15|0_20|0_25|0_30|0_37>.<alone|beside_on_grid|one_key|two_keys|stepped|muscle>`, each read from the
clip's curves, `fill.<write_defaults|no_write_defaults>.<alone|additive_above>`, the two hold compositions and the two
body compositions. The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/gridhold-animator`).

The frame-grid rule probe is the fixture's body with its own FX controller: one override layer that rests in a state
with no motion and, for each case `Case` picks, plays a 3 s clip without high-quality curves at 30 frames per second in
a state that writes defaults. Each clip's one curve that lies off the grid has every inner key 0.37 of a frame after it
and ClampedAuto tangents, and its key values span a set range exactly. Each case varies one property of that curve:
- its range: 1, 100 and 0.01 at the same key times and shape (keyed every third frame, the frame grid, fill and hold
  probe's seeded `GridOff` values) (`amplitude_<1|100|0_01>`);
- its key spacing: every frame, every second and every third frame over a range of 10, each the bent ramp below at a
  frame-line error of 0.045 (`spacing_<1|2|3>`);
- its frame-line error: every third frame over a range of 2, a ramp whose alternate keys bend up and down by as much
  as makes the error 0.03, 0.04, 0.045, 0.05 or 0.06 (`error_<0_030|…|0_060>`).

The frame-line error (`Fixture.FrameLineError`) is the largest distance, over the curve's keys, between a key's value
and the straight line through the curve's values on the two frames around it, over the range of its key values. Each
of those cases binds the curve to the `RuleShape` blendshape, the X position of a `RuleMover` node, the Y scale of a
`RuleScaled` node or the animator parameter `Rule` (`rule.<blendshape|position|scale|parameter>.<variant>`). Two
more clips hold a blendshape curve and a position curve, keyed every third frame over a range of 1, one off the grid
and the other on it (`rule.mixed.<blendshape|position>_off`). Each state's name ends in its clip's frame-line error
(`err_0_0411`). At a range of 0.01 a curve's frame-grid differences fall under the core's 1e-3 value tolerance, so those cases show framing only in the recorded values themselves. A recording fails if a case never entered its state, or if `compositions.json` counts zero for a
composition `Coverage.GridRuleCompositions` lists, each read from the clip's curves. The probe's recording is a
reference trace of the core (`avatar-core/fixtures/reference/gridrule-animator`).

The generic-rig playable probe is the fixture's body and skeleton under a generic avatar (`AvatarBuilder.BuildGenericAvatar`),
so no playable carries a human pose. The Base, Additive, Gesture, Action and FX playables each get a controller of four
layers: `Full` (the first layer), `Partial` (an override layer at weight 0.5), `Override` (an override layer at 0.5) and
`Additive` (an additive layer at 1), each resting in a state with no motion and without write defaults. Each value of
`Case` plays, without write defaults, a looping 2 s clip that animates a blendshape, the Y position of a node and a float
animator parameter of its own (`Rig<n>`, `RigNode<n>`, `RigParam<n>`, the parameter defaulting to 0.25) at one weight:
in `Full` (`full`), in `Partial` (`partial_layer`), or in `Full` with its playable lowered to 0.5 by a playable-layer
control as it enters (`partial_playable`; VRChat's control reaches every playable but Base, and the harness fails a case
whose playable holds a partial weight on fewer than 90% of its frames). Each plays with nothing above it (`alone`), with the `Override` layer
holding the same three properties at other constants (`under_override`), or with the `Additive` layer adding a 1.5 s
looping offset to them (`under_additive`): `rig.<playable>.<blendshape|position|parameter>.<context>.<weight>`. The
`Full` layer's rest state returns its playable to its default weight (0 for Action, 1 for Additive, Gesture and FX; Base's has no control); each other Action
case raises the Action playable to 1 as it enters, and the `Partial` layer's rest state lowers it again. The
emulator mixes the whole Additive playable additively, so its cases measure the playable's output added at the mixer.
VRChat's avatar descriptor editor drops the Additive and Gesture playables from an avatar without a humanoid rig; the
probe sets the descriptor's layers directly, so these two record what the emulator plays, which an avatar built in the
editor would not carry. A recording fails if the avatar is humanoid (`Coverage.CountRigCompositions` then counts
nothing), if a case never entered its states, or if `compositions.json` counts zero for a composition
`Coverage.RigCompositions` lists. The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/genericrig-animator`).

The generic-rig hold probe is the same body under a generic avatar, with the Additive, Gesture, Action and FX playables
each given a controller whose first layer, `Full`, plays each case and whose every other layer rests at weight 0 until a
case raises it with an animator-layer control, so each case's layers are the only ones that compose (the Base playable
gets a controller with one empty layer). Every state is without write defaults. Each case plays in `Full` a looping 2 s
clip animating, of its own, a node's Y position, Euler rotation (`localEulerAnglesRaw`, Y moving) and Y scale, a
blendshape and a float animator parameter (`HeldNode<n>`, `Held<n>`, `HeldParam<n>`, the parameter defaulting to 0.25).
The hold cases, in the FX controller, each have a layer of their own that the case raises to 0.25, 0.5 or 0.75 as it
enters a state with no motion (`before`: the layer has never played a motion, but binds the five properties through a
0.5 s clip in a state nothing enters), or that 0.5 s clip, which then moves on to a state with no motion (`after`).
Each plays alone, or under an additive layer of its own that the case raises to 1 as it plays a 0.75 s offset of the
five properties and then moves on to a state with no motion (`under_additive`): `hold.<property>.<w25|w50|w75>.<before|after>.<alone|under_additive>`. The playable-weight cases
lower their playable to 0.25, 0.5 or 0.75 with a playable-layer control as their `Full` state enters, alone or under
a layer of its own the case raises to 0.5 while it holds the five properties at other constants (`under_partial`):
`playable.<playable>.<property>.<w25|w50|w75>.<alone|under_partial>`. `Full`'s rest state returns its playable to its
default weight (0 for Action, 1 for the others); every other layer's rest state returns that layer to 0. A recording
fails if the avatar is humanoid, if a case never entered its states, if a playable-weight case's playable held a
partial weight on fewer than 90% of its frames, if a layer a case raises held that weight on fewer than 90% of its
frames, or if `compositions.json` counts zero for a composition
`Coverage.HoldCompositions` lists. The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/generichold-animator`).

The generic-rig playable-weight probe is the hold probe's playable-weight cases of the Additive, Gesture and Action
playables alone: no hold case, no additive-blended layer, and an FX controller whose one layer rests in a state with no
motion, so FX never plays a motion: `playable.<additive|gesture|action>.<property>.<w25|w50|w75>.<alone|under_partial>`.
It fails as the hold probe does, if `compositions.json` counts zero for a composition `Coverage.WeightCompositions`
lists, or if a state in the FX controller or in an additive-blended layer of any controller has a motion. The probe's recording
is a reference trace of the core (`avatar-core/fixtures/reference/genericweight-animator`).

The Loop Pose drift probe is the rotation probe's body, with a Base and an Action controller of its own playing one
clip shape: a looping 1 s walk under
Loop Pose whose body ends turned from its start by 10, 45 or 120 degrees about X alone, Y alone, Z alone, the diagonal
of X and Y, or the diagonal of all three, higher and moved in XZ, its IK goals turned with it from rests of their own,
their positions ending where they started.
Each plays with its rotation baked or not and based upon body orientation or the original, height and XZ unbaked and based upon the original, in
Base at full weight and in Action at a playable weight of 0.5, each unmirrored and mirrored:
`loopdrift.<base_full|action_partial>+axes_<axes>.deg_<degrees>.<setting>[.mirrored]`, the turn read from the clip's
first and last body rotation. A recording fails as the rotation probe's does, or if `compositions.json` counts zero for
a composition `Coverage.DriftCompositions` lists. The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/loopdrift-animator`).

The Feet height basis probe is the drift probe's body and contexts with looping clips whose height is based upon Feet,
rotation and XZ unbaked and based upon the original: the drift probe's walk, shortened to a fifth of a 150-frame case so
a case plays five cycles, and a zero-length pose, each with its body and IK goals turned by 10, 45 or 120 degrees about
X alone, Y alone, Z alone or the diagonal of all three, with Loop Pose on and off, and its height left unbaked beside
the same clip with its height baked:
`feet.<base_full|action_partial>+<moving|pose>.axes_<axes>.deg_<degrees>.<setting>[.mirrored]`, the turn read from the
clip, a pose's from identity. A recording fails as the rotation probe's does, or if `compositions.json` counts zero for
a composition `Coverage.FeetCompositions` lists. The probe's recording is a reference trace of the core
(`avatar-core/fixtures/reference/feet-animator`).

The dynamics probe is the fixture's body with a constraint or contact for each setting value, each constraint on a
target of its own: each of the six constraint kinds with one source and with two weighted ones (the hands, or for
scale two transforms under them whose scales differ, one animated), each axis switched off alone, an at-rest value
under a partial weight, an offset, and local solving (under the chest); aim under each of its five world-up types
and with other aim and up axes; look-at with a roll and with an up object; position and parent constraints whose
freeze-to-world an FX clip toggles, each with and without rebaked offsets; a parent constraint following the tip
of a PhysBone chain on the head, another carrying a PhysBone chain, and three constraints chained one on another.
Its fourteen receivers stand in a row in front of the body, one per setting: each receiver type as a sphere and as a
capsule, allowing self only, others only and nobody, local only, one collision tag, a hand's tags, a tag no sender
carries, and a minimum velocity of 1 m/s. After the motion, the avatar's own sender (an FX clip, while the
`SelfPass` parameter is set) crosses the row and back twice, then two senders outside the avatar with another contact
player id, a sphere standing for another avatar's part and a capsule carrying a hand's tags, each cross it at 0.5
and at 3 m/s, their poses in `poses.tsv`. A recording fails if `compositions.json` counts zero for a setting
`Coverage.DynamicsSettings` lists.

Every recording stands in for the wearer's hand colliders. The SDK's editor simulation puts no PhysBone collider on
the descriptor's hands (the emulator extracts its senders only; a recording fails if it left any on those bones,
`placed_hand_colliders` in `meta.json`), while the client pushes every chain whose filter admits the wearer with the
wearer's hand and finger colliders. So when recording starts, a global PhysBone collider stands on each enabled hand
and finger collider where the core puts it (`reference/Editor/WearerHands.cs`), listed as `wearer_hands` in
`meta.json`. They join the SDK's simulation after its chains' first two steps, so the hand collider probe's chains
start the recording unpushed. An automatic collider is computed as the core computes it, from the skeleton in the humanoid's collider
pose (the muscle pose the exporter writes as each bone's `colliderPose`). That the client's PhysBone hand colliders
sit where the core puts them is assumed, not measured here. A global collider collides with every chain whose filter
admits its player, as the client's hand colliders do; the hand collider probe below measures that filtering.
`cargo test --test physbones` checks that the checked-in recordings' stand-ins sit where the core puts its hand
colliders.

The hand collider probe is the fixture's body with six chains of three 0.1 m segments hanging in a row in front of it, one per
collision filter setting: allow collision on, off (its filter allowing both), and filtered to self only, others only,
both and nobody. Its descriptor's enabled colliders are custom: the left hand's and the left index finger's, so two of
the wearer's stand-ins (above) are on the left hand, and the right hand's and the four right fingers', each standing on
the third bone of a straight run of four of its own behind the body, hanging from the avatar root
(`Fixture.Reaches`). Four level chains of three 0.04 m segments cross each of those five colliders' axes, hanging from
the bone it stands on, from that bone's parent, from a further ancestor or from its child, one per collider: one across
its middle 1 cm above the axis, and three leading out of it from a root 1 cm or 1.5 cm above the axis, inside the
collider, or 2.5 cm above it, outside the collider but within the chain's radius of it (`Fixture.ReachChains`). Around
the right index finger's and the right hand's colliders, each of the three that lead out from a root within reach is
repeated with one of its fixed settings or its direction varied: pull 0.05 and 0.6, spring 0 and 0.9, advanced
integration at stiffness 0.2 and 0.6, world immobile 1, radius 0.005 and 0.015, leading up, diagonally up, diagonally
down and along the collider's axis, and one combining low pull, high spring, advanced integration, world immobile
and a small radius (`Fixture.ReachVariants`). Chains of one 0.04 m bone with neither pull nor spring, which move only
by the push, map it: around the right index finger's collider from roots 0.5 to 2.9 cm above the axis at angles from
45° below level to 60° above (`Fixture.MapHeights`, `Fixture.MapAngles`), chains level over its axis at 0.5 to 2.9 cm
above it, turned 15° to 75° from square to it and crossing it 0.1, 0.3 or 0.7 of the way from the root
(`Fixture.CrossHeights`, `Fixture.CrossAngles`, `Fixture.CrossAts`), and around the right hand's along its axis,
forward, back and rising 20°, from roots 1 and 2.5 cm above it, 3 and 1 cm before its start and 1 cm either side of
its middle (`Fixture.AlongHeights`, `Fixture.AlongOffsets`, `Fixture.AlongWays`). The checked-in `tips.tsv.gz` keeps
the tips of the chains behind the body only for frames before the self sweep, the frames its tests read, and every
frame of the row's. One
global PhysBone collider outside the avatar stands with another player id, for another player's hand (`outside_hands`
in `meta.json`, its poses in `poses.tsv`). After a 300-frame rest the wearer's left hand, placed after animation,
sweeps along the row through the chains' third bones and back at 0.5 m/s, then the other player's hand does, then both
from opposite ends, each followed by 120 frames away.
A recording fails if `compositions.json` counts zero for a setting `Fixture.HandSettings` lists.

The switch probe is the fixture's body with chains one FX clip switches off and on again twice, at 4, 4.5, 7.5 and 8.1 s
of an 11.5 s recording (`Fixture.SwitchTimes`), half under a still parent and half under one that swings ±15° from 1 s
on. Each is switched five ways (`Fixture.SwitchWay`): its root's object, its component, both, a separate
object that holds the component, and the chain's object with its separate component left on. Each way has a chain with and
without a reset when disabled for each of `Fixture.SwitchFields`: gravity, its falloff, a limit, both integrations,
immobile, stretch, an endpoint, branches, a capsule, long chains, version 1.0, bones the clip poses, chains the clip
first switches on, chains it switches off on its second frame, and chains whose capsule the clip switches or keeps
off, by its own object or, where another transform places it, by the component's object or that transform's. The checked-in
`tips.tsv.gz` keeps the 151 frames from the one before each return, to 0.1 mm.

The texture sampling probe is the fixture's body behind 18 unlit quads (Unity's `Particles/Standard Unlit`, culling
off), one texture for each filter mode (Point, Bilinear, Trilinear) at each import anisotropy level (0, 1 and 16), each
drawn on a 0.24 m quad facing the camera and on one 0.9 m long turned 80° about the vertical, whose texture repeats 12
times along its length, under Unity's Forced On anisotropic filtering setting (`ForceEnable`). Each texture
is 256 texels of flat white, box-filtered and faded from its first level to its last, uncompressed, so its nine levels
hold the flat values 255, 239, 223 and so on down to 143 and 128 and a pixel's value names the level it shows, or the blend of two. The
recording adds `sampling.json`: the project's anisotropic setting and each surface's material, filter mode,
anisotropy level and levels as Unity holds them. It renders once, at the end of its rest.
`reference/sampling.py RECORDING RUNTIME [--expect SHARES]` reads, over each surface's pixels at least two pixels from
its edge (the runtime's id pass, `replay/render.sh`, finds them), the level each pixel shows in the reference and in the
runtime, in linear light between the two levels it lies between, and prints per surface the reference's and the
runtime's median level and the share of pixels on which the runtime shows the reference's level within 0.125 of one. It fails a surface with no
pixels or where more than 1% of the reference's pixels are not grey or lie over 3 values from every level and blend of
two levels; `--expect` also fails a surface whose share differs by more than 0.005 from the one a tab-separated file
names for it, and a file naming other surfaces. The shares depend on the camera, which the fixture's body frames: a recording made again after the
body changes needs its shares measured again.

The curve probe plays no avatar. It builds one clip per curve, its only curve on a transform's X position, and
samples it at seeded random times through an `AnimationClipPlayable`, beside `AnimationCurve.Evaluate` at the same
time: identity curves at the sample-time probe's eight lengths, looping, then 80 random curves of two to five keys
and lengths up to 10⁷ s, every other one looping, 400 samples each; a looping clip is sampled up to three
lengths in, one that does not loop up to half a length past its end. It writes `curves.tsv` (each curve's loop setting and keys as time, value, in and out tangent),
`samples.tsv` (curve, time, the clip's value, `Evaluate`'s) and `done`. Its recording is a reference trace of the
core (`avatar-core/fixtures/reference/curves`).

`reference/check.sh PROJECT OUT [SCENE] [AVATAR]` records the avatar (the fixture by default) twice and requires every output but the logs (`unity.log`, `export.txt`),
`tips.tsv`, `poses.tsv` and `constrained.tsv` to be byte-identical, PhysBone tips and every driver pose value within 1e-5, and
constrained positions and scales within 1e-6 and rotations within 1e-4 degrees (`reference/poses.py`, Python 3.10 or later).

A runtime replays the recording from `track.tsv`, `poses.tsv`, `values.tsv`, `grabs.tsv` and `steps.tsv` and writes `tips.tsv` and `render/`
in the same layout; `reference/compare.py REFERENCE RUNTIME` (Python 3 with numpy and Pillow) scores
it: PhysBone tip RMS error over chain length (a leaf or frame the runtime lacks counts as unmoving; tips compare with
VRCFury's per-build object numbers dropped, as the export and the recording may come from different builds), the
fraction of menu controls that match, mean image error, and rest overlap: the intersection over union of covered pixels
in the two rest renders, a pixel covered when it differs from `camera.json`'s background by more than 24/255 or lies in a
hole its render's silhouette encloses. A control matches when the runtime's
`menu.tsv` lists its name path in the first column, before a tab (names compare with whitespace
trimmed and collapsed in each control's name, so a name may be blank or span lines), and each of its swept renders changes the same region from the
control's base render as the reference's (intersection over union of changed pixels at least 0.5), or neither side's control
changes anything. What a control changes is told from the figure's idle sway: a side's swept render counts only where a
pixel leaves the range of colours it holds across that side's nearby base renders of the same parameters and pose, less thin
slivers beside a place that sways. Where only one side's control visibly changes something the step fails whatever the overlap.
A colour widens the range only where a base render further out is back at the control's own, so a change left on for good
after its control's reset is no sway; one a later control clears reads as sway. With too few base renders of the same
parameters and pose near it there is no range, and a control is scored on all it changes. A control the runtime does not offer fails. It writes every source control's result to `compare-controls.tsv` and each
swept step's to `compare-steps.tsv` in `RUNTIME`, with the pixels changed and the control's part of them as fractions of the image; `tests/compare.sh` checks the score on a figure whose hair sways. Where `RUNTIME/id` holds the runtime's material id renders and
`materials.json` (below), `image_error_by_family` is the mean image error over the pixels each material record's
`shader` family covers in the id renders, with their count, over every render.

`replay/render.sh RECORDING OUT` is that runtime for an export: it plays `RECORDING`'s script on `RECORDING/avatar.glb`
through `AvatarScene` and the core's `Replay` (`AvatarEvaluator.replay`, above) and, at each frame `renders.tsv` names,
draws it from `camera.json`'s camera, with its `msaa` samples per pixel, or the device's next count where it lacks that one, as the harness's Unity drew on lavapipe, which draws 1, 4 or 8 (a recording's 2 draws as 4), at OpenGL's sample positions (an avatar recorded through Vulkan and through OpenGL scores within 0.1 CIE76 per material record of the other), lit as its `lighting` records: the light at its recorded colour, the ambient probe's constant term as Godot's ambient light, given `RenderState.set_ambient` too, and `environment.exr` as the sky Godot reflects, which no background shows, its rougher levels filtered as Godot filters a sky rather than as Unity holds them (a recording without samples or lighting, or whose ambient probe varies with direction, is refused), into `OUT/render/`, under the same names,
then draws it again without multisampling, with each
glTF material unlit in a colour naming its index (red and green the index, blue 200; cut-out and blended materials keep
their texture's holes) into `OUT/id/render/`, with the model's material records in `OUT/id/materials.json`. The camera
and light stand where the harness set them, from the avatar root's pose on the recording's first frame; the avatar root
follows `track.tsv`. A project holding the addon draws a recording in its own renderer by the same camera and light through `addons/avatar_workshop/reference.gd`. Both passes draw the rows up from the bottom, as OpenGL draws into a render texture: through a
one-view XR interface whose projection negates its rows, so the view and every lookup a shader makes in it stay the
camera's while screen positions turn with the rows, with every triangle's corners reversed so it faces and culls as
authored, and the image turned upright; a node drawing geometry other than meshes and multimeshes is refused. It sets `avatar_workshop/rendering/square_root_scene_buffer` from a probe of how its engine mixes
blended layers, as `vrm-reference/mtoon/godot.gd` does. A render is the second frame after its pose, the first whose skinned meshes' culling bounds follow it (Godot moves
them a frame after their skeletons). Until thirty seconds have passed with no pipeline compilation asked for, a render
instead waits until the image holds still for two seconds with none asked for, since Godot draws with its ubershader
until a pipeline is built and a script sees only how many compilations it has asked for. The engine's clock is
held at 0, so the image holds still, and a material that changes with time (a hue shift's speed, a decal's spin, MToon's
UV animation) draws each render at the shader time `renders.tsv` records for it, reading the time `RenderState.set_clock`
gives in place of `TIME` when built after its first call (a later first call reports an error); a recording without
that time is refused. It needs the extension
built (`avatar-godot/install.sh`), Godot 4.6 (`GODOT`, default `godot4`) and Vulkan; a software driver
(`VK_ICD_FILENAMES` naming lavapipe) draws the same images on any host. Without a `DISPLAY` it starts a private Xvfb.
`replay/render.sh RECORDING OUT SEED` draws the particle systems' random values from SEED mixed into each system's
saved seed (0 keeps them). With `AW_TERMS=<n>` in the environment the colour pass also draws each render n more times
as the harness does, without multisampling, cleared to black, with the global `RenderState.TERM_UNIFORM` at K, into
linear float images `OUT/render/NNNN.termK.exr`. Materials built after `RenderState.record_terms` read it; `toon.gd`'s
draw for K 1 the lit colour over the base colour, ambient light included, 2 the base colour, 3 the toon band, half
Lambert and the directional light's attenuation, 4 the light's colour as capped and 5 the emission, and any other
material its colour. Then `reference/compare.py RECORDING OUT` scores it. Its `colour_rest` is, over the pixels both
settle silhouettes cover, the mean CIE76 distance (D65) and the runtime's mean CIELAB lightness and chroma less the
reference's; `records_rest` and `OUT/compare-records.tsv` hold the same over each material record's pixels in the id
pass of the settle render, with their count and how many of them lie where the reference's settle silhouette is
background. `reference/chroma.py RECORDING OUT [--within D] [--pixels N]` tables the chroma and lightness difference
over the pixels both settle silhouettes cover and over each material record's share of them of N pixels or more
(default 1000), and exits 1 when any chroma difference is past D (default 0.5), 2 when an input is missing or the silhouettes share no pixel. `reference/regions.py RECORDING OUT [--pixels N]` lists the regions of the settle render that one silhouette covers and the other does not, of N pixels or more (default 200) after a one-pixel opening, each named by the render that covers it and with the runtime's material record indices over it, and exits 1 when it lists any, 2 when an input is missing, 3 on any other failure (`tests/regions.sh` checks it). The renderer writes no `tips.tsv` or `menu.tsv`, so its tip and menu
scores read as unmatched. `--split FRACTION` adds `rest_overlap_split`, the rest overlap above and within the frame's bottom
FRACTION of rows, each silhouette taken whole. Where part of a frame is drawn by particles Unity lays out anew each play,
the reference is one layout of many: `reference/seeds.py RECORDING FRACTION OUT...`, over replays drawn under different
seeds, prints each one's split overlap with the reference, the overlaps within the bottom rows between each pair of
replays, and whether the reference's mean overlap there lies within the pairs' range.

`cache.sh` keeps recordings and replays in a store named by `AW_CACHE`, keyed on every input of each: for a recording,
the files under `reference/` and `unity/` it reads (dirty ones included), the project's file list with sizes and
modification times, the scene, avatar, `AW_UNTIL`, `AW_TERMS` and the editor; for a replay, the tree outside the
recording harness, the recording's content, the seed, `AW_TERMS`, Godot, the Rust toolchain and the Vulkan driver file `VK_ICD_FILENAMES`
names, which a cached replay requires; and
`AW_KEY_EXTRA` for inputs set up outside this checkout. `cache.sh replay RECORDING OUT [SEED]` prints `hit` or `miss`
with the key, and on a miss builds the extension, renders and stores the result; a hit returns the stored files,
byte for byte. For a recording, `cache.sh record-key PROJECT [SCENE] [AVATAR]`, `get KEY OUT` and `put KEY OUT` let a
driver skip preparing a project whose recording is stored. `AW_CACHE_FORCE=1` redoes the run and replaces the entry.
The store's lock is held only while an entry is copied in or out, so runs on other keys never wait on a long
recording or render, and two puts of one key leave one whole entry; `tests/cache_lock.sh` checks both.

## License

Original code is available under either [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option. Third-party code, if added later,
retains its original license notices. The MToon shader follows three-vrm's MToon 1.0 shader and
its v0 conversion, under the retained [MIT notice](addons/avatar_workshop/LICENSE-three-vrm), and its screen outline
UniVRM's MToon shaders, under [theirs](addons/avatar_workshop/LICENSE-UniVRM). `avatar_core::audio_link` ports
AudioLink's passes, under [its MIT notice](addons/avatar_workshop/LICENSE-AudioLink). The toon port (`toon.gd`,
`toon.gdshaderinc`, `liltoon.gdshaderinc`) follows Poiyomi Toon's and lilToon's shaders, under [Poiyomi's](addons/avatar_workshop/LICENSE-Poiyomi)
and [lilToon's](addons/avatar_workshop/LICENSE-lilToon) MIT notices; the 9.3 glitter draws its grain by David Hoskins' hash, under [its MIT notice](addons/avatar_workshop/LICENSE-hash-without-sine).

## Skin bindings

`skin_bindings.gd.compact(mesh, skin)` returns an `ArrayMesh` and `Skin` with
unreferenced bindings removed and identical bindings shared. Call it on the main
thread before instances use the resources: serialized mesh surfaces access the
renderer. Reuse the returned pair for instances sharing the same mesh and skin. Vertex weights and geometry, morphs, LODs,
materials, shadow geometry and bone bounds remain intact. The original resources
are unchanged; already compact resources are returned directly. This reduces the
transforms the renderer uploads without reducing mesh or skeleton detail.

Run `godot4 --headless --path . --script tests/skin_bindings.gd` for binding,
geometry, bounds and saved-resource checks with four and eight bone influences.
