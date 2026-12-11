//! Every mip level `avatar_core::mipmaps::chain` builds against the levels Unity holds for the same import:
//! `fixtures/unity-mip-levels/<image>-<setting>.bin` (`reference/Editor/MipLevels.cs`), each a texture of every value
//! and one of thin strands on a clear ground, imported under each filter, colour space, border and fade setting.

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

const SETTINGS: [&str; 7] =
    ["kaiser-srgb", "kaiser-linear", "box-srgb", "kaiser-srgb-border", "box-linear-border", "kaiser-srgb-fade-1-3", "box-srgb-fade-2-4"];

/// Unity's own levels round some values a step the other way, never more than two values of a fixture.
#[test]
fn every_level_matches_unitys_within_one_step() {
    for image in ["noise", "strands"] {
        for s in SETTINGS {
            let name = format!("{image}-{s}");
            let unity = levels(&name);
            let (srgb, mipmaps) = setting(s);
            let base = &unity.texels[..unity.width * unity.height * 4];
            let built = chain(unity.width, unity.height, 4, base, srgb, Some(&mipmaps));
            assert_eq!(built.len(), unity.texels.len(), "{name}: level sizes");
            let worst = built.iter().zip(&unity.texels).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            let apart = built.iter().zip(&unity.texels).filter(|(a, b)| a != b).count();
            assert!(worst <= 1 && apart <= 2, "{name}: {apart} values differ from Unity's, one by {worst} steps");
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
            let worst = ["noise", "strands"].iter().map(|image| {
                let unity = levels(&format!("{image}-{s}"));
                let built = chain(unity.width, unity.height, 4, &unity.texels[..unity.width * unity.height * 4], other_srgb, Some(&other));
                built.iter().zip(&unity.texels).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
            }).max().unwrap();
            assert!(worst > 1, "{s} built as {other:?} (sRGB {other_srgb}) stays within one step");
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
