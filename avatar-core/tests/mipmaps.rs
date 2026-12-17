//! Every mip level `avatar_core::mipmaps::chain` builds against the levels Unity holds for the same import:
//! `fixtures/unity-mip-levels/<image>-<setting>.bin` (`reference/Editor/MipLevels.cs`), each a texture of every value
//! and one of thin strands on a clear ground, imported under each filter, colour space, border and fade setting, and as
//! a normal map under each filter.

use avatar_core::mipmaps::chain;
use avatar_core::model::{ImageMipmaps, MipSettings};

struct Levels {
    width: usize,
    height: usize,
    texels: Vec<u8>,
}

/// Unity's `TextureFormat.RGBA32`.
const RGBA32: usize = 4;

fn levels(name: &str) -> Levels {
    let bytes = std::fs::read(format!("{}/fixtures/unity-mip-levels/{name}.bin", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let word = |i: usize| i32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
    let (width, height, count) = (word(0), word(1), word(2));
    assert_eq!(word(3), RGBA32, "{name}: texture format");
    assert_eq!(count, width.max(height).ilog2() as usize + 1, "{name}: level count");
    Levels { width, height, texels: bytes[16..].to_vec() }
}

/// The setting a fixture's name holds: its filter, its colour space, a border, and a fade's start and end.
fn setting(name: &str) -> (bool, ImageMipmaps) {
    let parts: Vec<&str> = name.split('-').collect();
    let fade = parts.iter().position(|p| *p == "fade").map(|i| [parts[i + 1].parse().unwrap(), parts[i + 2].parse().unwrap()]);
    let settings = MipSettings { border: parts.contains(&"border"), fade, preserve_coverage: None };
    (parts.contains(&"srgb"), if parts.contains(&"kaiser") { ImageMipmaps::Kaiser(settings) } else { ImageMipmaps::Box(settings) })
}

const IMAGES: [&str; 2] = ["noise", "strands"];

const NORMAL_SETTINGS: [&str; 2] = ["box-normal", "kaiser-normal"];

const SETTINGS: [&str; 7] =
    ["kaiser-srgb", "kaiser-linear", "box-srgb", "kaiser-srgb-border", "box-linear-border", "kaiser-srgb-fade-1-3", "box-srgb-fade-2-4"];

/// Unity's own levels round some values a step the other way, never more than two values of a fixture.
fn assert_within_one_step(name: &str, pairs: impl Iterator<Item = (u8, u8)>) {
    let (worst, apart) = pairs.fold((0, 0), |(w, n), (a, b)| (w.max(a.abs_diff(b)), n + (a != b) as usize));
    assert!(worst <= 1 && apart <= 2, "{name}: {apart} values differ from Unity's, one by {worst} steps");
}

#[test]
fn every_level_matches_unitys_within_one_step() {
    for image in IMAGES {
        for s in SETTINGS {
            let name = format!("{image}-{s}");
            let unity = levels(&name);
            let (srgb, mipmaps) = setting(s);
            let base = &unity.texels[..unity.width * unity.height * 4];
            let built = chain(unity.width, unity.height, 4, base, srgb, Some(&mipmaps));
            assert_eq!(built.len(), unity.texels.len(), "{name}: level sizes");
            assert_within_one_step(&name, built.into_iter().zip(unity.texels.iter().copied()));
        }
    }
}

/// Each setting changes what the levels hold: built with the setting's neighbour (the other filter, colour space, no
/// border or no fade) the strands or the noise fall more than one step from Unity's somewhere.
#[test]
fn every_setting_moves_the_levels() {
    for s in SETTINGS {
        let (srgb, mipmaps) = setting(s);
        let (ImageMipmaps::Box(settings) | ImageMipmaps::Kaiser(settings)) = &mipmaps else { unreachable!() };
        let filtered = |s: MipSettings| if matches!(mipmaps, ImageMipmaps::Kaiser(_)) { ImageMipmaps::Kaiser(s) } else { ImageMipmaps::Box(s) };
        let other_filter = if matches!(mipmaps, ImageMipmaps::Kaiser(_)) { ImageMipmaps::Box(settings.clone()) } else { ImageMipmaps::Kaiser(settings.clone()) };
        let mut others = vec![(srgb, other_filter), (!srgb, mipmaps.clone())];
        if settings.border {
            others.push((srgb, filtered(MipSettings { border: false, ..settings.clone() })));
        }
        if settings.fade.is_some() {
            others.push((srgb, filtered(MipSettings { fade: None, ..settings.clone() })));
        }
        for (other_srgb, other) in others {
            let worst = IMAGES.iter().map(|image| {
                let unity = levels(&format!("{image}-{s}"));
                let built = chain(unity.width, unity.height, 4, &unity.texels[..unity.width * unity.height * 4], other_srgb, Some(&other));
                built.iter().zip(&unity.texels).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
            }).max().unwrap();
            assert!(worst > 1, "{s} built as {other:?} (sRGB {other_srgb}) stays within one step");
        }
    }
}

/// A normal map's levels, built from the image the exporter writes (x and y in red and green), held to Unity's. Unity
/// packs x in alpha and y in green and blue, red full, and `UnpackNormal` rebuilds z from x and y, so x and y are what
/// its levels hold; the chain filters each channel alone, so blue and alpha, held to nothing here, are left zero.
#[test]
fn normal_map_levels_match_unitys_within_one_step() {
    for image in IMAGES {
        for s in NORMAL_SETTINGS {
            let name = format!("{image}-{s}");
            let unity = levels(&name);
            assert!(unity.texels.chunks(4).all(|t| t[0] == 255 && t[1] == t[2]), "{name}: Unity's packing");
            let exported: Vec<u8> = unity.texels[..unity.width * unity.height * 4].chunks(4).flat_map(|t| [t[3], t[1], 0, 0]).collect();
            let (srgb, mipmaps) = setting(s);
            let built = chain(unity.width, unity.height, 4, &exported, srgb, Some(&mipmaps));
            assert_eq!(built.len(), unity.texels.len(), "{name}: level sizes");
            assert_within_one_step(&name, built.chunks(4).zip(unity.texels.chunks(4)).flat_map(|(b, u)| [(b[0], u[3]), (b[1], u[1])]));
        }
    }
}

/// A record names its filter, and only a filter that builds levels takes settings.
#[test]
fn records_parse_by_filter() {
    let parse = |json: &str| serde_json::from_str::<ImageMipmaps>(json);
    assert_eq!(parse(r#"{"filter":"none"}"#).unwrap(), ImageMipmaps::None {});
    let kaiser = parse(r#"{"filter":"kaiser","border":true,"fade":[1,3]}"#).unwrap();
    assert_eq!(kaiser, ImageMipmaps::Kaiser(MipSettings { border: true, fade: Some([1, 3]), preserve_coverage: None }));
    assert_eq!(parse(r#"{"filter":"box","preserveCoverage":0.5}"#).unwrap(), ImageMipmaps::Box(MipSettings { preserve_coverage: Some(0.5), ..MipSettings::default() }));
    for refused in [r#"{"filter":"none","border":true}"#, r#"{"filter":"box","sharpen":1}"#, r#"{"filter":"lanczos"}"#] {
        assert!(parse(refused).is_err(), "{refused} parses");
    }
}
