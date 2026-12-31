# VRChat avatars: compatibility matrix

What the exporter, the VRM importer, the core and the Godot addon do with each thing an avatar can hold. Materials are
in [feature-matrix.md](feature-matrix.md); measured limits in detail are in [model.md](model.md).

**faithful**: follows Unity's or VRChat's own result, held by the test named. **approximate**: another model, measured
differing, or held by no test (**unmeasured**). **unsupported**: not done. **host**: the file or evaluator holds what
is needed; the application must act on it.

*Held by*: Rust tests are `avatar-core/tests/<file>.rs`, given as `file: test`; `core.gd` is `tests/core.gd`; *census*
is a line of `avatar-core/examples/census.rs`, which `unity/check.sh` runs on an export. *When lost*: "file" is a kind
in the file's `unsupported` list, which the export log also prints; "load" is the addon's load warning, which covers
materials only. **Not reported**: nothing names the loss. —: nothing is lost.

## Components

Every component on the avatar allowlist, one row or one group each. An unsupported component is left out and the
object it sat on stays.

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| Transform, hierarchy | **faithful** | Every node, posed each frame | census "nodes" (names and order); `animator: fixture_follows_the_reference` | — |
| VRCAvatarDescriptor | see [Descriptor](#descriptor) | | | |
| VRCPipelineManager | **unsupported** | Carries nothing a viewer sees | — | Not reported (intended) |
| SkinnedMeshRenderer, MeshRenderer, MeshFilter | see [Meshes and renderers](#meshes-and-renderers) | | | |
| Animator on the root | see [Animation](#animation) | | | |
| Animator on a child, Animation | **unsupported** | Its objects stay as authored | census "unsupported report" | file: `Animator`, `Animation` |
| VRCPhysBone | **approximate** | Own solver, within the bounds the tests state of the SDK's | `physbones: each_field_against_its_probe` and its other probes; census "physbones" | See [Dynamics](#dynamics) |
| VRCPhysBoneCollider | **approximate** | As above | `physbones: chains_starting_against_a_collider` and others | See [Dynamics](#dynamics) |
| DynamicBone, DynamicBoneCollider | **approximate**, **unmeasured** | The SDK's own conversion to PhysBones at export | — | Export log only: "DynamicBones migrated" |
| VRCContactSender, VRCContactReceiver | **faithful** for spheres and capsules | See [Dynamics](#dynamics) | `dynamics: each_receiver_setting_against_the_probe`; census "contacts" | See [Dynamics](#dynamics) |
| VRCConstraint: Aim, LookAt, Parent, Position, Rotation, Scale | **faithful** | Within 0.1 mm and 0.1° of the reference | `dynamics: each_constraint_setting_against_the_probe`; census "constraints" | See [Dynamics](#dynamics) |
| AimConstraint, LookAtConstraint, ParentConstraint, PositionConstraint, RotationConstraint, ScaleConstraint | **approximate**, **unmeasured** | Solved as the VRChat constraint of that kind | census "constraints" (count and enabled) | See [Dynamics](#dynamics) |
| ParticleSystem, ParticleSystemRenderer | **approximate** | See [Particle systems](#particle-systems) | `particles`, `core.gd` | Mostly not reported |
| VRCHeadChop | **unsupported** | No bone is scaled in first person; hiding the wearer's head is the host's | census "unsupported report" | file: type name |
| VRCStation, VRCRaycast, VRCIKFollower | **unsupported** | Nothing to sit in, no ray, no following | As above | file: type name |
| AudioSource, VRCSpatialAudioSource | **unsupported** | Silent | As above | file: type name |
| Light, FlareLayer | **unsupported** | No light, no flare | As above | file: type name |
| Camera | **unsupported** | Nothing rendered to its texture | As above | file: type name |
| TrailRenderer, LineRenderer | **unsupported** | Not drawn | As above | file: type name |
| Cloth | **unsupported** | The mesh is drawn, skinned only | As above | file: type name |
| Rigidbody, Collider (every shape), Joints (every kind) | **unsupported** | No physics: the object moves with its parent | As above | file: type name |
| FinalIK: Aim IK, Biped IK, CCDIK, FABRIK, Full Body Biped IK, Grounder, Limb IK, Rotation Limits, Shoulder Rotator, Twist Relaxer, VRIK | **unsupported** | The bones follow animation and the host's pose only | As above | file: type name |
| Any other component (impostor, LODGroup, custom script) | **unsupported** | Every LOD level is drawn as its renderer is enabled | As above | file: type name |
| Missing script | **unsupported** | The export fails and names the object | — | Export error |
| EditorOnly objects, build-time tools | as uploaded | The SDK's build steps run first, so the file holds what an upload would | — | — |
| A reference out of the avatar: a PhysBone's, collider's, contact's or constraint's root or target | **approximate** | The component's own object stands in | — | file: "… outside the avatar, taken as the component's own node" |
| Avatar root turned in the scene | **approximate** | World-up vectors stay the scene's | — | file: "avatar root rotated in the scene …" |
| A value that is not finite | **approximate** | Written as 0 or the largest finite value | — | file: "non-finite value in …" |

## Meshes and renderers

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| Vertices, normals, tangents, UV sets, colours, submeshes | **faithful** in the file | Exact streams; slots past the last submesh redraw it | census streams, "renderers and slot order"; `contract: renderers_match_their_meshes` | — |
| Quad submeshes | **approximate**, **unmeasured** | Drawn as triangles | — | file: "quad submesh drawn as triangles" |
| Skin weights, bind poses | **faithful** in the file | All weight sets are written; drawing past eight per vertex is Godot's, **unmeasured** | census streams | file: bones missing, repeated or without a bind pose |
| Blend shapes | **faithful** | Authored and animated weights | census "blendshapes"; `core.gd` `authored_weights`; `animator: each_semantic_follows_its_reference_trace` | — |
| Blend shapes of several frames | **approximate** | Only the last frame, scaled linearly | — | file: "blendshape frames beyond the last" |
| A blend shape whose last frame's weight is not positive | **approximate** | Taken as 100 | — | file: "blendshape whose last frame weight is not positive …" |
| Skinned renderer without a mesh | **unsupported** | Nothing to draw | — | file: "skinned mesh renderer without a mesh" |
| Slot with no material | **approximate** | Drawn by a plain opaque one | — | file: "empty material …" |
| Material whose shader is missing | **unsupported** | The export fails | — | Export error |
| Textures imported as linear | **approximate**, **unmeasured** | Marked in the file (`srgbImages`) and read as stored; named as lost all the same | — | file: "linear …" |
| HDR textures; mipmaps that keep alpha coverage, or that fade over no range | **approximate** | HDR held in 8 bits; coverage and that fade left out | — | file: "HDR texture stored as 8-bit PNG", "mipmap coverage preservation", "mipmap fade-out ending where it starts" |
| Cube texture with part of its mipmaps | **approximate** | Its first level alone | — | file: "cube texture with a partial mip chain …" |
| Textures neither flat nor cube | **unsupported** | Left out | — | file: "*Type* material texture" |
| Initial visibility | **faithful** | An object draws only while its renderer is enabled and every ancestor is active | census "initially inactive nodes"; `evaluate: a_renderer_draws_only_under_active_ancestors` | — |
| Cast Shadows: On | **approximate**, **unmeasured** | Casts, by Godot's default and the material's shader | — | — |
| Cast Shadows: Off, Two Sided | **unsupported** | Casts as On does | — | **Not reported** |
| Cast Shadows: Shadows Only | **unsupported** | **The mesh is drawn, visibly**, and casts | — | **Not reported** |
| Receive Shadows | **unsupported** | Receives as its material's shader does, whatever the setting | — | **Not reported** |
| Bounds, Update When Offscreen | **unsupported** | Godot's own bounds decide culling | — | **Not reported** |
| Skin quality | **unsupported** | Every written weight is offered to Godot | — | **Not reported** |
| Light probes, reflection probes, anchor override | **unsupported** | Lit by the host's scene | — | **Not reported** |
| Sorting layer and order, rendering layers, motion vectors, dynamic occlusion | **unsupported** | Order follows the material's render queue | — | **Not reported** |
| Clips that animate a setting in the rows from Cast Shadows down | **unsupported** | The setting stays as its row says; a clip that turns the renderer on or off works | — | file: "animated *Type*.*property*" |

## Particle systems

The exporter writes every property of the system. What the core does not read is lost without a report, unless the
row says otherwise.

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| Lifetime, speed, size, rotation, colour, gravity, delay, looping, maximum | **approximate** | Simulated; the same seed draws another set of particles than Unity's | `particles: a_burst_lives_its_lifetime_and_its_birth_sub_emitter_follows_each_particle`; census "particle systems" | — |
| Local and world space, scaling modes | **approximate** | Simulated; under an uneven scale, size and speed follow the largest axis alone | `particles: particles_simulate_in_the_world_under_a_scaled_and_mirrored_root`, `scaling_modes_read_the_root_scale_as_unity_does` | — |
| Custom simulation space | **unsupported** | Simulated in world space | — | **Not reported** |
| Prewarm | **unsupported** | Starts empty | — | **Not reported** |
| Emission over time and distance, bursts | **approximate** | Simulated; distance **unmeasured** | `particles: a_clip_enabling_emission_starts_births_at_a_system_silent_at_rest`; `core.gd` | — |
| Shapes: sphere, hemisphere, cone, circle, donut, box, edge, rectangle | **approximate** | Simulated; shell thickness and a scaled shape's directions as Unity's | `particles: shell_thickness_places_particles_as_unity_does`, `particles: a_scaled_shape_scales_its_emission_directions` | — |
| Box shell and box edge; arc modes; shape texture | **unsupported** | The box's volume; random over the arc; no texture | — | **Not reported** |
| Shapes: mesh, skinned mesh, mesh renderer, sprite | **unsupported** | **Every particle leaves from one point**, the shape's centre | — | **Not reported** |
| Velocity over lifetime | **approximate** | Linear and speed modifier; orbital, radial and offset ignored; **unmeasured** | — | **Not reported** |
| Force over lifetime | **approximate**, **unmeasured** | Simulated | — | — |
| Limit velocity over lifetime | **approximate** | Drag as Unity's, by size and speed; magnitude and dampen **unmeasured**; separate axes ignored | `particles: drag_slows_particles_as_unity_does` | **Not reported** |
| Inherit velocity | **approximate** | Initial and Current | `particles: particles_inherit_their_share_of_a_moving_emitter_velocity` | — |
| Noise | **approximate** | Another noise field at the same mean speed and scale; remap, quality, rotation and size amounts ignored | `particles: noise_moves_particles_smoothly_bounded_and_deterministically` | **Not reported** |
| Size, rotation, colour over lifetime | **approximate**, **unmeasured** | Simulated | — | — |
| Size, colour by speed | **approximate** | Simulated | `particles: a_particle_takes_the_size_and_colour_of_its_speed` | — |
| Rotation by speed | **unsupported** | Ignored | — | **Not reported** |
| Sub-emitters: birth, death | **approximate** | Simulated; inherited properties ignored | `particles: a_burst_lives_its_lifetime_and_its_birth_sub_emitter_follows_each_particle` | **Not reported** (inherited properties) |
| Sub-emitters: collision, trigger, manual | **unsupported** | Never emit | — | **Not reported** |
| Collision, triggers, external forces | **unsupported** | Particles pass through everything | — | **Not reported** |
| Lights module | **unsupported** | No lights | — | **Not reported** |
| Trails module | **unsupported** | No trails; the particles are still drawn | — | **Not reported** |
| Texture sheet animation | **unsupported** | **Each particle shows the whole sheet** | — | **Not reported** |
| Custom data | **unsupported** | Ignored | — | **Not reported** |
| Billboards: camera-facing, horizontal, vertical | **approximate** | Drawn; pivot ignored | `particles: a_quad_turns_by_its_angles_as_unity_bakes_it`, `a_velocity_aligned_quad_keeps_the_simulation_spaces_forward_up`, `a_horizontal_or_vertical_billboards_size_is_its_diagonal`; `core.gd` `particle_billboards`; `tests/render.sh particle_billboard.gd` | **Not reported** (pivot) |
| Stretched billboards | **approximate** | Drawn as plain camera-facing ones | — | **Not reported** |
| Mesh particles | **approximate** | Alignment and pivot kept; only the first of several meshes; no mesh, nothing drawn | `particles: a_mesh_pivot_is_scaled_by_the_mesh_bounds`, `a_velocity_aligned_particle_turns_as_look_rotation_then_its_own` | **Not reported** (further or missing meshes) |
| Minimum and maximum screen size, sort mode, flip, stop action | **unsupported** | Ignored, but a renderer in the Billboard render mode whose maximum is zero is not drawn | — | **Not reported** |
| Cast Shadows, Receive Shadows, probes, sorting | **unsupported** | Godot's default: casting is on for every system, whatever it was set to | — | **Not reported** |
| Clip-driven properties | **approximate** | The system is read again with the new value; one listed above as ignored stays ignored | `particles: a_clip_setting_a_start_colour_colours_new_particles` | **Not reported** (ignored ones) |
| References out of the avatar or to other assets | **unsupported** | Left out | — | file: "particle system reference …", "particle system serialized …" |

## Dynamics

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| PhysBone forces, limits, curves, stretch, squish, multi-child, ignored transforms | **approximate** | Within the stated bounds of the SDK's | `physbones: each_field_against_its_probe`, `fixture_median_and_multi_child_types`; census "physbones" | file: "physbone ignored transform outside the avatar", "physbone collider outside the avatar" |
| PhysBone parameters (`_IsGrabbed`, `_IsPosed`, `_Angle`, `_Stretch`, `_Squish`) | **approximate** | Written into the animator | `physbones: angle_stretch_and_squish_parameters`, `grabs_poses_and_their_filters` | — |
| PhysBone grabbing and posing | **host** | Filters and motion are the core's; the host says who grabs where | `physbones: grabs_poses_and_their_filters`, `filters_decide_by_toucher` | — |
| PhysBone static freeze axis | **unsupported** | Ignored | — | file: "physbone staticFreezeAxis" |
| Clips that animate a PhysBone | **approximate** | Turning it on or off works; every other field keeps the authored value | `physbones: a_chain_started_again_rests_where_it_was_held`, `chains_switched_off_and_on_again` | **Not reported** |
| PhysBone colliders: sphere, capsule, plane, inside bounds, bones as spheres | **approximate** | Push within the stated bounds | `physbones: chains_starting_against_a_collider`, `sibling_chains_inside_a_sphere`, `a_collider_placed_on_another_object_pushes_while_its_own_is_active` | — |
| PhysBone collider disabled in the editor | **unsupported** | **Pushes as if enabled** | — | **Not reported** |
| PhysBone collider, global collision | **unsupported** | Pushes only the chains that list it | — | file: "physbone collider global collision" |
| PhysBone collider fields animated by a clip | **unsupported** | Keeps the authored value | — | file: "animated VRCPhysBoneCollider.*field*" |
| Contacts: sphere, capsule; constant, on enter, proximity; tags; self, others, local only | **faithful** | | `dynamics: each_receiver_setting_against_the_probe`, `fixture_constraints_and_receivers` | — |
| Contacts: box shape | **unsupported** | Left out | census "contacts" | file: "box contact" |
| Contacts: content type filter, local-only sender, face proximity | **unsupported** | Ignored; the contact stays | — | file: one kind each |
| Contact fields animated by a clip | **approximate** | Sender: enabled. Receiver: enabled, allow self, allow others, local only, minimum velocity. Others keep the authored value | `animator: each_semantic_follows_its_reference_trace` | **Not reported** |
| Standard body and finger senders | **faithful** | Placed from the descriptor's colliders and the hands | `dynamics: standard_senders_as_the_reference_placed_them`, `automatic_senders_lie_where_the_client_put_them` | — |
| Constraints: weights, offsets, rest, axes, sources, world-up, local solve, freeze to world | **faithful** | | `dynamics: each_constraint_setting_against_the_probe` | — |
| Constraint source left empty | **unsupported** | The source is left out | — | file: "constraint source with no transform" |
| Constraint source outside the avatar | **approximate** | Fixed where it was at export | — | file: "constraint source outside the avatar, kept as a fixed world matrix" |
| Aim constraint's world-up object outside the avatar | **unsupported** | The scene's up is used | — | file: "constraint world-up object outside the avatar" |
| Look-at constraint's up object outside the avatar | **unsupported** | The scene's up is used, with the roll | — | **Not reported** |
| VRChat constraint fields animated by a clip | **approximate** | Active, weights, source weights and offsets, offsets, rests, axis switches, roll, freeze, local solve; aim, up and world-up axes keep the authored value | `animator: each_semantic_follows_its_reference_trace` | **Not reported** |
| Clips that animate a Unity constraint | **approximate**, **unmeasured** | Turning the component on or off works; weight, active, offsets and source weights keep the authored value | — | **Not reported** |
| VRCFury SPS plugs and sockets | **approximate** | The core finds the sockets and the curve, the vertex shader bends the plug along it; other avatars' sockets come from the host | `sps`; `core.gd` `plugs` | — |

## Descriptor

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| View position | **faithful** | In metres from the root | census "view position in metres from the root"; `dynamics: an_automatic_head_reads_the_view_position_in_metres` | — |
| Lip sync: viseme blend shapes | **approximate** | The current viseme's shape at full weight, not scaled by loudness; the host supplies the viseme | `animator: lip_sync_handed_to_animation_leaves_its_last_shape` | file: "lip sync … without its mesh or bone" |
| Lip sync: jaw flap bone, jaw flap blend shape | **approximate**, **unmeasured** | Open for any viseme but silence | — | file: "lip sync … without its mesh or bone" |
| Lip sync: viseme parameter only | **faithful** | `Viseme` reaches the animator; `Voice` too, **unmeasured** | `animator: fixture_follows_the_reference` | — |
| Eye look: bone rotations | **host** | **The core moves no eye bone for gaze**; clips still move them; the host reads `descriptor.eyes.look` and poses them | `vrm: faces_map_to_the_descriptor_and_clips` (present only) | **Not reported** |
| Gaze confidence and excitement | **host** | Written, read by nothing | — | **Not reported** |
| Eyelids: blend shapes | **approximate**, **unmeasured** | Blink and the lids for a raised or lowered gaze, from the host's `set_eyes`; the host times blinks | `vrm: eye_inputs_mix_authored_weights_and_release`, `tests/eye_render.gd` (VRM files only) | — |
| Eyelids: bones | **approximate**, **unmeasured** | As above | — | — |
| Eye or eyelid bone, or eyelid mesh, missing or outside the avatar | **unsupported** | Left out | — | **Not reported** |
| Body colliders (14 slots) | **faithful** | Contact senders on every slot; the hands and fingers also push PhysBones | census "descriptor colliders"; `dynamics: standard_senders_as_the_reference_placed_them`, `automatic_senders_lie_where_the_client_put_them` | file: "avatar descriptor collider bone outside the avatar" |
| Auto footsteps, force locomotion, scale IPD, portrait camera | **unsupported** | Left out | — | **Not reported** |
| Expression parameters: int, bool, float; defaults | **faithful** | | census "parameters"; `animator: fixture_follows_the_reference` | — |
| Saved parameters | **host** | The core lists and restores them; the host stores them. The addon lists them (`saved`) and has no restore: a Godot host sets each with `set_parameter` | `animator: saved_parameters_survive_a_reload` | — |
| Synced parameters | **host** | Range kept; the host sends them | `animator: each_semantic_follows_its_reference_trace` | — |
| Menu: button, toggle, sub-menu, two-axis, four-axis, radial | **host** | Names, icons, labels, values and parameters are in the file; the host draws the menu | census "menu controls"; `animator: fixture_follows_the_reference` | file: "menu that contains itself" |
| Menu control style | **unsupported** | Left out | — | **Not reported** |

## Built-in parameters

The host sets each through `set_builtin`. One it never sets keeps the default, and nothing reports it.

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| Viseme, Voice, GestureLeft, GestureRight, GestureLeftWeight, GestureRightWeight | **host** | Default 0 | `animator: fixture_follows_the_reference` sets Viseme, GestureLeft and GestureRight | **Not reported** |
| AngularY, VelocityX, VelocityY, VelocityZ, Upright, Grounded, Seated, AFK, InStation | **host** | Default 0; Upright and Grounded 1 | As above: all nine | **Not reported** |
| TrackingType, VRMode, MuteSelf, Earmuffs, IsLocal, IsAnimatorEnabled, PreviewMode | **host** | Default 0; TrackingType 3, IsLocal and IsAnimatorEnabled 1 | As above: TrackingType and VRMode; `animator: local_only_drivers_run_for_the_wearer_alone` | **Not reported** |
| ScaleModified, ScaleFactor, ScaleFactorInverse, EyeHeightAsMeters, EyeHeightAsPercent | **host** | Default 0; scale factors 1; eye height starts from the view position | — | **Not reported** |
| VelocityMagnitude | **approximate**, **unmeasured** | Derived from the three velocities | — | — |
| IsOnFriendsList | **unsupported** | Always false, whatever the host sets | — | **Not reported** |
| AvatarVersion | **approximate**, **unmeasured** | A controller that declares it reads 3 | — | — |

## Animation

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| Playable layers: base, additive, gesture, action, FX | **faithful** | VRChat's order and masks; the SDK's controllers where none is set | `animator: fixture_follows_the_reference`, `each_semantic_follows_its_reference_trace`; census layers | — |
| Playable layer: sitting | **faithful** | Raised while `Seated` | `animator: each_semantic_follows_its_reference_trace` | — |
| Playable layers: T-pose, IK pose | **unsupported** | Kept at weight 0 | — | **Not reported** |
| States, transitions, conditions, exit time, interruption, sub-state machines, triggers | **faithful** | | `animator: each_semantic_follows_its_reference_trace` | file: "transition to another layer's state", "transition with no destination" |
| Blend trees: 1D, 2D simple, freeform directional and Cartesian, direct | **faithful** | Some direct trees summing above one are unclaimed (model.md) | `animator: each_blend_tree…`, `each_semantic_follows_its_reference_trace` | — |
| Write defaults on, off, mixed | **faithful** | | `animator: each_write_defaults_layering…` | — |
| Additive layers | **approximate** | Matches the recorded cases; some generic rigs are unclaimed (model.md) | `animator: each_additive_crossfade…` | file: "clip additive reference pose with no clip" |
| Synced layers | **faithful** | | `contract: a_synced_layer_follows_another_state_machine_layer`; `animator: each_semantic_follows_its_reference_trace` | — |
| Avatar masks: humanoid parts, transforms | **faithful** | | `animator: each_semantic_follows_its_reference_trace` | file: "avatar mask path with no node" |
| Humanoid muscle clips | **faithful** | On the bones the probes hold; model.md lists the unmeasured ones | `humanoid: bones_follow_unity_s_human_pose`; census "humanoid clips", "humanoid rest" | — |
| Humanoid translation DoF | **unsupported** | Bones turn and do not move | — | **Not reported** |
| Humanoid skeleton entry naming no object or several; a rest, collider pose or muscle frame Unity does not give | **approximate** | That entry or pose left out | — | file: "humanoid skeleton bone …", "humanoid rest pose …", "humanoid collider pose …", "humanoid muscle frames …" |
| Controller or motion of another type; missing state behaviour | **unsupported** | An empty controller; no motion; left out | — | file: "animator controller of type …", "motion of type …", "missing state machine behaviour" |
| Mirrored clips and states | **faithful** | Pose and foot goals while the clip plays | `animator: each_humanoid_composition_follows_its_reference_trace` | — |
| Foot goals of a mirrored clip, blending back to rest | **approximate** | A foot goal can turn the other way round for some frames; 16 reset frames differ in the probe. Goals move no bone, so nothing visible changes | As above: exactly 64 differing samples | **Not reported** |
| Foot and hand goals; IK Pass; Foot IK on a state | **unsupported** | Goals are evaluated and move no bone: planted feet may slide | Values: `animator: each_humanoid_rotation…`; effect: — | **Not reported** |
| Root motion | **host** | The clip's settings shape the body; the avatar's root stays where the host puts it | census "clip setting …"; `animator: each_semantic_follows_its_reference_trace` | — |
| Generic (non-humanoid) avatar | **approximate** | Plays its transform curves | `animator: each_generic_rig_…` | file: "non-humanoid avatar" |
| Curves on transforms, active, enabled, blend shapes, animator parameters | **faithful** | | `animator: each_semantic_follows_its_reference_trace`; census "curves by binding" | file: "animation curve on a missing object" or "… component" |
| Curves on materials and slots | see [feature-matrix.md](feature-matrix.md) | | | file: "animated material slot past the renderer's slots", "animated object reference …" |
| Curves on any component not represented | **unsupported** | Ignored | census "curves by binding" | file: "animated *Type*.*property*" |
| Animation events | **unsupported** | Never fired | — | **Not reported** |
| Parameter driver: set, add, random, copy, local only | **faithful** | Random draws use Unity's generator from one fixed seed, so every load draws the same | `animator: each_semantic_follows_its_reference_trace`, `local_only_drivers_run_for_the_wearer_alone` | file: "parameter driver preventRepeats" |
| Animator tracking control | **host** | The core says which parts animation holds, and applies it to lips and eyelids; the addon does not expose it, so a Godot host cannot act on the rest | `animator: each_semantic_follows_its_reference_trace` | **Not reported** |
| Animator locomotion control | **host** | As above: known in the core, not exposed by the addon | As above | **Not reported** |
| Animator temporary pose space | **host** | As above: the core moves the view, the addon does not expose it | As above; `animator: a_fixed_pose_space_delay…` | **Not reported** |
| Playable layer control, animator layer control | **faithful** | | As above; `contract: an_animator_layer_control_reaches_an_existing_layer` | — |
| Animator play audio, any other behaviour | **unsupported** | Ignored | — | file: type name |

## VRM import

VRM 0.x and 1.0 unless the row says otherwise. *When lost* names the kind in the imported avatar's
`unsupported` list. **faithful** here: follows the source file, held by the test named.

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| Meshes, skins, morph targets | **faithful** | Unchanged | `vrm: skinning_and_blendshapes_survive` | — |
| Morph targets without names; two expressions of one name; a primitive without a material | **approximate** | Named by number; the later left out; glTF's default material | — | "vrm mesh without morph target names …", "vrm expression whose name another already has …", "glTF primitive without a material …" |
| Orientation | **faithful** | A 0.x scene is turned to face as 1.0 does | `vrm: a_0x_scene_turns_whole`, `every_fixture_faces_forward` | — |
| Humanoid bones | **approximate** | Mapped to Unity's names; no muscle frames, so a muscle clip poses nothing. A file without hips or head is refused | `vrm: bones_slots_and_target_names_follow_the_file` | **Not reported** (muscle frames) |
| Spring bones and colliders | **approximate** | PhysBones within 5 % of three-vrm | `vrm: springs_follow_three_vrm` | "vrm spring …", "vrm 0.x …" for each shape a PhysBone cannot hold |
| MToon and other materials | see [feature-matrix.md](feature-matrix.md) | | `vrm: every_mtoon_property_survives`, `a_0x_mtoon_material_declares_what_mtoon_10_draws_the_same_from` | "vrm shader …", "vrm texture transform rotation", "vrm material texture on a second UV set" |
| Expressions and 0.x blend shape groups | **host** | Clips of constant value; `faces` names those of the moods and the file's own; the host plays them | `vrm: moods_come_from_presets_then_from_names_and_the_rest_are_the_files_own` | "vrm expression material …", "vrm expression bound to a mesh no node draws", "vrm material value on a missing material" |
| Binary expressions, overrides of blink, look and mouth | **unsupported** | Imported as plain expressions | — | "vrm binary expression", "vrm expression override…" |
| Vowel expressions | **approximate** | Each viseme draws the vowel nearest it; material changes left out | `vrm: faces_map_to_the_descriptor_and_clips`, `a_viseme_draws_its_expression_whole_and_lets_the_last_go` | **Not reported** |
| Blink and look expressions | **faithful** | Through `set_eyes`; material changes left out | `vrm: eye_inputs_mix_authored_weights_and_release` | "vrm eye expression material binding" |
| Look-at by bones | **host** | The outer angles are kept as eye look rotations, with the gaze each is reached at; the range map's curve is not | `vrm: a_bone_look_at_keeps_the_gaze_its_turns_are_reached_at` | **Not reported** (curve) |
| First-person mesh flags | **unsupported** | Every mesh is drawn in every view | — | "vrm third-person-only mesh", "vrm first-person-only mesh" |
| Node constraints (1.0): aim, roll, rotation | **unsupported** | Left out: twist bones stay still | `vrm: unsupported_vrm_features_are_reported` | "vrm node constraint: …" |
| Metadata | **approximate** | Kept in part | — | **Not reported** |
| Other extensions | **unsupported** | Left out | — | "vrm extension …" |
| Menu, parameters, contacts, animator layers, particles | none in VRM | Empty; head, hand and finger senders are added | — | — |

## Platform limits

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| Components, shaders or counts VRChat bars on Android and iOS | none applied | One file and one reading of it on every platform; nothing is chosen, left out or capped by platform | — | — |
| Performance rank, polygon, bone, PhysBone and material limits | none applied | Neither measured nor enforced | — | — |
| Texture size | as built | Textures are exported at the import size of Unity's active build target | `contract: unity_export_writes_textures_at_their_import_size` | — |

## The host's part

Not done here; an avatar looks or acts wrong until the host does it.

| Feature | Status | What the runtime does | Held by | When lost |
|---|---|---|---|---|
| Choosing by budget between the file, a plainer form and the creator's fallback file | **host** | Loads the file it is given, whole | — | — |
| Showing what an avatar lost | **host** | The `unsupported` list is in the model; loading prints only the material report | — | — |
| Networking of parameters, pose and grabs | **host** | Evaluates one avatar from the inputs it is given | — | — |
| Tracked head, hands, fingers and full body | **host** | Takes poses through `pose*`, `set_head*` and `track_hand`; solves no IK | `core.gd`; `physbones: tracked_capsules_replace_only_their_side_until_tracking_stops` | — |
| Locomotion, sitting, scaling | **host** | Follows the root and built-in parameters | — | — |
| Touch and grabs between avatars | **host** | Takes other avatars' hands and sockets; `grab`, `hold`, `release` | `physbones: hands_push_each_chain_their_filter_admits` | — |
| AudioLink | **host** | Turns the host's audio samples into the texture; the host publishes it as `audio_link` | `core.gd` `audio_link`; `cargo test --test audio_link` | — |
| Voice, visemes, blinking, gaze | **host** | Takes the viseme, `Voice` and `set_eyes`; eye bones are the host's to turn | See [Descriptor](#descriptor) | — |
| Menu, saved parameters | **host** | See [Descriptor](#descriptor) | | — |
| Hiding the wearer's head in first person | **host** | Draws the whole avatar | — | — |
