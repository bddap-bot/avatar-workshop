# MToon creator references

`render.sh VRM_FILE OUT_DIR` draws a VRM as UniVRM draws it in Unity, at the cameras and lights
[`views.json`](views.json) defines, so a Godot MToon implementation can be compared with it pixel for
pixel.

It needs Unity 2022.3 (2022.3.22f1 made the recorded references), licensed for the user, and
`git`, `jq`, `flock` and, without a `DISPLAY`, `Xvfb`. Set `UNITY` to the command that runs your own
Unity 2022.3 editor (default: `Unity` on `PATH`); `MTR_WORK` names a scratch directory
(default `~/.cache/avatar-workshop/mtoon-reference`) where the script keeps a Unity project on the
built-in render pipeline in linear colour space with MSAA off; `MTR_UNIVRM_DIR` names a UniVRM checkout
(default: cloned into the scratch directory). UniVRM is
[vrm-c/UniVRM](https://github.com/vrm-c/UniVRM) (MIT) at tag `v0.131.4`, commit
`efd20f62f1bf0ac3fcc34de1e497324c5197d146`; the script refuses any other commit. From that release on
the MToon shaders ship inside `com.vrmc.gltf`, `com.vrmc.univrm` and `com.vrmc.vrm`, which the project
takes as local packages from the checkout, so there is no `com.vrmc.vrmshaders`.

```sh
UNITY=/path/to/your/Unity-2022.3/Editor/Unity \
  vrm-reference/mtoon/render.sh avatar.vrm out/avatar
```

The editor runs in batch mode and loads the file at edit time, without play mode: a VRM 1.0 file through
`Vrm10.LoadPathAsync`, so its materials are `VRM10/MToon10`, and a VRM 0.x file through
`VRM.VrmUtility.LoadAsync`, so they stay on the 0.x `VRM/MToon` shader its creator authored. The avatar
stands as loaded: rest pose, neutral expressions, spring bones still. The renderer checks that the
avatar faces +Z in Unity from its humanoid shoulders and fails otherwise. Each view is lit by flat
ambient and one directional light without shadows, drawn by a forward-rendering camera without HDR into
an sRGB 8-bit target without MSAA, and written as `OUT_DIR/<view>.png`.

`OUT_DIR/<view>.mask.png` is white where the avatar covers a pixel. The view is drawn twice more with
the avatar's own materials, over black and over white; a pixel's coverage is one minus the largest
channel difference between the two in linear light, and the mask is white where the coverage is at
least one half. Outlines and cutout or blended parts count as the avatar where they hide the
background.

`OUT_DIR/views.json` records, in avatar space, each view's camera position, target and up, its
distance and the light's direction, with the avatar's height, bounds and head bone, the shader of each
material, the ambient probe's constant term, the UniVRM tag and commit, the Unity version and the
graphics device. `OUT_DIR/unity.log` is the editor's log.

## The Godot side

`godot.sh VRM_FILE OUT_DIR REFERENCE_DIR` draws the same file through `AvatarScene` at the cameras and lights the
reference resolved, under the same flat ambient and light, on Godot's mobile renderer into `OUT_DIR/mtoon`, and each
material slot unlit in a colour naming its index into `OUT_DIR/id` with the model's material records. It needs the
extension built (`avatar-godot/install.sh`), Godot 4.6 (`GODOT`, default `godot4`) and Vulkan; a software driver
(`VK_ICD_FILENAMES` naming lavapipe) draws the same images on any host.

Before drawing, `godot.gd` draws white at alpha 0.5 over black and reads it back: an engine whose scene buffer mixes
square roots reads sRGB 137 where linear light reads 188, and the script prints which it found and sets
`avatar_workshop/rendering/square_root_scene_buffer` to match, so blended materials are drawn as a project on that
engine draws them.

`compare.py REFERENCE_ROOT OUT_ROOT DEST` scores every avatar with both: per view the silhouette's intersection over
union and the mean CIELAB distance (CIE76) over the pixels both cover and over those only the reference covers, an
outline's ring; per MToon feature the mean distance over its materials' pixels in the views that show it (the ramp
side-lit and in the face view, shade colours back-lit, outlines on the ring), passing at 5 or less, in
`DEST/features.tsv`; and each view's distance times eight in `DEST/diff`.

`alpha_probe.py SOURCE.vrm OUT.vrm` makes the probe for blending and cut-out from the VRM 1.0 twist sample (VRM
Public License 1.0, modified redistribution allowed): its top blended at half alpha, its front hair cut out in
stripes.
