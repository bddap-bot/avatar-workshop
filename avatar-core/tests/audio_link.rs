use std::collections::BTreeMap;
use std::f64::consts::TAU;

use avatar_core::audio_link::poiyomi::{self, Band, CenterOut, Emission, Matcap, Term, Terms};
use avatar_core::audio_link::{AudioLink, AUTOGAIN, FILTERED, HISTORY_TIMING, SAMPLES, TEXELS, VU, WAVEFORM, WIDTH};
use avatar_core::model::{CompareFunction, Cull, Material, MaterialProperty, ShaderFamily};

const FRAME: f32 = 1.0 / 90.0;
const HOP: f64 = 48000.0 / 90.0;

fn texel(link: &AudioLink, (column, row): (usize, usize)) -> f32 {
    link.texture()[row * WIDTH + column]
}

fn window(signal: &[[f32; 2]], frame: usize) -> &[[f32; 2]; SAMPLES] {
    let end = (SAMPLES as f64 + frame as f64 * HOP) as usize;
    signal[end - SAMPLES..end].try_into().unwrap()
}

/// The texture after each of `frames` steps at 90 Hz, each hearing the window that ends there.
fn heard(signal: &[[f32; 2]], frames: usize, delta: f32) -> Vec<AudioLink> {
    let mut link = AudioLink::default();
    (0..frames)
        .map(|frame| {
            link.step(delta, window(signal, frame));
            link.clone()
        })
        .collect()
}

fn length(frames: usize) -> usize {
    SAMPLES + (frames as f64 * HOP) as usize + 1
}

/// Each `(amplitude, hertz, swell hertz)` tone in both channels.
fn tones(frames: usize, tones: &[(f64, f64, f64)]) -> Vec<[f32; 2]> {
    (0..length(frames))
        .map(|at| {
            let time = at as f64 / 48000.0;
            let sum: f64 = tones.iter().map(|&(amplitude, hertz, swell)| amplitude * libm::sin(TAU * hertz * time) * (0.5 + 0.5 * libm::sin(TAU * swell * time))).sum();
            [sum as f32; 2]
        })
        .collect()
}

#[test]
fn the_bands_match_a_numpy_port_of_audio_link_s_passes() {
    // Per band, sixteen tones spread over its frequencies, alternating between the channels, swelling together; the
    // same signal went through the numpy port for the expected values.
    let edges = [(63.0, 294.0), (294.0, 1328.0), (1328.0, 6000.0), (6000.0, 11000.0)];
    let swell = [2.0, 3.0, 5.0, 7.0];
    let amplitude = [0.3, 0.15, 0.08, 0.014];
    let signal: Vec<[f32; 2]> = (0..SAMPLES + 61 * 534)
        .map(|at| {
            let time = at as f64 / 48000.0;
            let mut channels = [0.0f64; 2];
            for (band, &(low, high)) in edges.iter().enumerate() {
                let swelling = 0.5 + 0.5 * libm::sin(TAU * swell[band] * time);
                for k in 0..16 {
                    let hertz = low * libm::pow(high / low, (k as f64 + 0.5) / 16.0);
                    channels[k % 2] += amplitude[band] * libm::sin(TAU * hertz * time + k as f64) * swelling;
                }
            }
            channels.map(|c| c as f32)
        })
        .collect();
    let frames = heard(&signal, 60, FRAME);
    let expected: [(usize, [f32; 4]); 14] = [
        (0, [0.0, 0.0, 0.0, 0.0]),
        (2, [0.106289, 1.0, 1.0, 1.0]),
        (3, [0.388610, 1.0, 1.0, 1.0]),
        (4, [0.663204, 1.0, 1.0, 1.0]),
        (5, [0.393535, 1.0, 1.0, 1.0]),
        (6, [0.024618, 1.0, 1.0, 0.207491]),
        (7, [0.0, 0.748966, 0.623209, 0.0]),
        (8, [0.0, 0.317783, 0.142111, 0.0]),
        (9, [0.0, 0.066258, 0.0, 0.0]),
        (10, [0.0, 0.0, 0.0, 0.0]),
        (20, [0.0, 0.0, 0.0, 0.0]),
        (30, [0.0, 0.0, 0.0, 0.0]),
        (40, [0.0, 0.0, 0.0, 0.0]),
        (50, [0.0, 0.0, 0.0, 0.0]),
    ];
    for (frame, expected) in expected {
        let bands: [f32; 4] = std::array::from_fn(|band| texel(&frames[frame], (0, band)));
        assert!(bands.iter().zip(expected).all(|(band, expected)| (band - expected).abs() < 1e-4), "frame {frame}: {bands:?}, not {expected:?}");
    }
}

#[test]
fn a_300_hz_tone_fills_the_low_mids_alone() {
    let frames = heard(&tones(90, &[(0.5, 300.0, 0.25)]), 90, FRAME);
    let bands: [f32; 4] = std::array::from_fn(|band| texel(frames.last().unwrap(), (0, band)));
    assert!(bands[1] > 0.9 && [bands[0], bands[2], bands[3]] == [0.0; 3], "{bands:?}");
}

#[test]
fn silence_leaves_every_texel_but_the_history_timing_at_zero() {
    let timing = HISTORY_TIMING.1 * WIDTH + HISTORY_TIMING.0;
    for link in heard(&vec![[0.0; 2]; length(30)], 30, FRAME) {
        assert!(link.texture().iter().enumerate().all(|(at, &texel)| at == timing || texel == 0.0));
    }
}

#[test]
fn fewer_samples_are_preceded_by_silence_and_non_finite_input_is_silence_and_no_time() {
    let signal = tones(12, &[(0.4, 300.0, 3.0)]);
    let [mut padded, mut short, mut still, mut poisoned] = std::array::from_fn(|_| AudioLink::default());
    for frame in 0..12 {
        let mut padded_window = *window(&signal, frame);
        padded_window[..1000].fill([0.0; 2]);
        padded.step(FRAME, &padded_window);
        short.step(FRAME, &padded_window[1000..]);
        still.step(0.0, &padded_window);
        let mut bad = padded_window;
        bad[500] = [f32::NAN, f32::INFINITY];
        poisoned.step(f32::NAN, &bad);
    }
    assert_eq!(short.texture(), padded.texture());
    assert_eq!(poisoned.texture(), still.texture());
}

#[test]
fn the_history_rolls_a_column_each_ninetieth_of_a_second_and_fills_a_longer_step_from_its_two_newest() {
    let signal = tones(20, &[(0.4, 300.0, 3.0)]);
    let mut link = heard(&signal, 12, FRAME).pop().unwrap();
    let rows = |link: &AudioLink| -> [Vec<f32>; 4] { std::array::from_fn(|band| link.texture()[band * WIDTH..][..WIDTH].to_vec()) };
    let window = window(&signal, 13);
    let last = rows(&link);
    link.step(FRAME / 2.0, window);
    let now = rows(&link);
    assert!((0..4).all(|band| now[band][1..] == last[band][1..]), "half a column holds");
    let last = now;
    link.step(FRAME / 2.0, window);
    let now = rows(&link);
    assert!((0..4).all(|band| now[band][1..] == last[band][..WIDTH - 1]), "the second half rolls one");
    let last = now;
    link.step(3.0 * FRAME, window);
    let row = &rows(&link)[1];
    assert_eq!(row[4..], last[1][1..WIDTH - 3]);
    let lerp = |at: f32| last[1][0] + (last[1][1] - last[1][0]) * at;
    assert_eq!(row[1..4], [lerp(0.0), lerp(1.0 / 3.0), lerp(2.0 / 3.0)]);
    assert!(last[1][0] != last[1][1]);
}

#[test]
fn a_filtered_band_closes_all_but_0_55_of_its_gap_in_a_second() {
    let signal = tones(200, &[(0.5, 300.0, 0.0)]);
    let filtered = (0, FILTERED.1 + 1);
    let mut link = AudioLink::default();
    // Steps of no time leave the filtered bands where they started while the band rises.
    for frame in 0..30 {
        link.step(0.0, window(&signal, frame));
    }
    assert_eq!((texel(&link, (0, 1)), texel(&link, filtered)), (1.0, 0.0));
    let mut whole = link.clone();
    whole.step(1.0, window(&signal, 30));
    assert!((texel(&whole, filtered) - (1.0 - 0.55)).abs() < 1e-6, "{}", texel(&whole, filtered));
    for frame in 30..120 {
        assert_eq!(texel(&link, (0, 1)), 1.0);
        link.step(FRAME, window(&signal, frame));
    }
    assert!((texel(&link, filtered) - (1.0 - 0.55)).abs() < 1e-5, "{}", texel(&link, filtered));
    let slower = texel(&link, (15, FILTERED.1 + 1));
    assert!((slower - (1.0 - 0.55f32.powi(16))).abs() < 1e-5, "{slower}");
}

#[test]
fn the_vu_and_autogain_follow_the_last_frame_s_waveform() {
    let signal = tones(20, &[(0.4, 300.0, 3.0)]);
    let mut link = heard(&signal, 12, FRAME).pop().unwrap();
    let last = link.clone();
    link.step(FRAME, window(&signal, 12));
    let recent = &last.texture()[WAVEFORM.1 * WIDTH..][..1024];
    let rms = (recent.iter().map(|s| s * s).sum::<f32>() / 1024.0).sqrt();
    assert!(rms > 0.1 && (texel(&link, VU) - rms).abs() < 1e-6, "{} vs {rms}", texel(&link, VU));
    let peak = recent.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    let autogain = texel(&last, AUTOGAIN);
    let derated = peak * (autogain + 0.1);
    let keep = if derated > autogain { 0.5 } else { 0.995 };
    assert_eq!(texel(&link, AUTOGAIN), derated + (autogain - derated) * keep);
}

fn material(shader: ShaderFamily, declared: &[(&str, MaterialProperty)], saved: &[(&str, MaterialProperty)]) -> Material {
    let map = |entries: &[(&str, MaterialProperty)]| entries.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<BTreeMap<_, _>>();
    Material {
        shader,
        shader_name: "a shader".into(),
        version: Some("9.2.0".into()),
        properties: map(saved),
        declared: map(declared),
        live: None,
        keywords: vec![],
        render_queue: 2000,
        cull: Cull::Back,
        blend: None,
        depth_write: true,
        depth_test: CompareFunction::LessEqual,
    }
}

fn f(value: f32) -> MaterialProperty {
    MaterialProperty::Float(value)
}

fn v(x: f32, y: f32) -> MaterialProperty {
    MaterialProperty::Vector([x, y, 0.0, 0.0])
}

#[test]
fn a_poiyomi_material_s_terms_come_from_its_resolved_properties() {
    let m = material(
        ShaderFamily::Poiyomi,
        &[
            ("_EnableAudioLink", f(1.0)),
            ("_AudioLinkAnimToggle_Locked", f(0.5)),
            ("_AudioLinkSmoothingLowMid", f(0.25)),
            ("_EmissionAL0Enabled", f(1.0)),
            ("_EmissionAL0StrengthBand", MaterialProperty::Int(2)),
            ("_EmissionAL0StrengthMod", v(0.0, 3.0)),
            ("_EmissionAL0Multipliers", v(1.0, 1.0)),
            ("_AudioLinkEmission0CenterOutBand", f(3.0)),
            ("_AudioLinkEmission0CenterOut", v(0.5, 2.0)),
            ("_AudioLinkEmission0CenterOutSize", f(0.25)),
            ("_AudioLinkEmission0CenterOutDuration", f(-0.5)),
            ("_EmissionAL1StrengthMod", v(0.0, 1.0)),
            ("_EmissionAL2Enabled", f(1.0)),
            ("_EmissionAL2MultipliersBand", f(1.0)),
            ("_EmissionAL2Multipliers", v(0.0, 0.0)),
            ("_Matcap0ALEnabled", f(1.0)),
            ("_Matcap0ALAlphaAdd", v(0.0, 0.0)),
            ("_Matcap1ALEnabled", f(1.0)),
            ("_Matcap1ALIntensityAddBand", f(4.0)),
            ("_Matcap1ALIntensityAdd", MaterialProperty::Color([-1.0, 1.0, 0.0, 0.0])),
            ("_Matcap2ALEnabled", f(0.0)),
            ("_Matcap2ALAlphaAdd", v(0.0, 1.0)),
            ("_AudioLinkBandOverridesEnabled", f(1.0)),
            ("_AudioLinkBandOverrideSliders", MaterialProperty::Vector([0.1, 0.2, 0.3, 0.4])),
        ],
        &[
            ("_AudioLinkAnimToggle", f(1.0)),
            ("_AudioLinkSmoothingBass", f(0.75)),
            ("_AudioLinkSmoothingLowMid", f(0.9)),
        ],
    );
    assert_eq!(
        poiyomi::terms(&m),
        Some(Terms {
            anim_toggle: 0.5,
            anim_toggle_property: "_AudioLinkAnimToggle_Locked".into(),
            smoothing: [0.75, 0.25, 0.0, 0.0],
            texels: [28 * WIDTH + 3, 29 * WIDTH + 11, 2 * WIDTH, 3 * WIDTH, VU.1 * WIDTH + VU.0],
            overrides: Some([0.1, 0.2, 0.3, 0.4]),
            emissions: [
                Some(Emission {
                    add: Some(Term { band: Band::HighMid, range: [0.0, 3.0] }),
                    multiply: None,
                    center_out: Some(CenterOut { band: Band::Treble, range: [0.5, 2.0], size: 0.25, duration: -0.5 }),
                }),
                None,
                Some(Emission { add: None, multiply: Some(Term { band: Band::LowMid, range: [0.0, 0.0] }), center_out: None }),
                None,
            ],
            matcaps: [None, Some(Matcap { alpha_add: None, emission_add: None, intensity_add: Some(Term { band: Band::Volume, range: [-1.0, 1.0] }) }), None, None],
        })
    );
}

#[test]
fn a_material_reads_each_property_under_the_one_name_its_shader_renamed_it_to() {
    let m = material(
        ShaderFamily::Poiyomi,
        &[("_Alpha_Locked", f(1.0)), ("_Hue_Locked", f(0.5)), ("_Hue_Other", f(0.25)), ("_Gamma", f(2.0)), ("_Gamma_Locked", f(3.0))],
        &[("_Alpha", f(0.0)), ("_Hue", f(0.75)), ("_Tint", f(0.5))],
    );
    assert_eq!(m.property("_Alpha"), Some(&f(1.0)));
    assert_eq!(m.property("_Gamma"), Some(&f(2.0)), "a declared name is read as declared");
    assert_eq!(m.property("_Hue"), Some(&f(0.75)), "two renamed names name neither: the saved value");
    assert_eq!(m.property("_Tint"), Some(&f(0.5)));
    let renamed: Vec<(String, String)> = m.renamed().into_iter().collect();
    assert_eq!(renamed, vec![("_Alpha".to_string(), "_Alpha_Locked".to_string())]);

    let locked = Material { live: Some(["_Alpha_Locked", "_Hue_Other", "_Gamma_Locked"].map(String::from).into()), ..m };
    assert_eq!(locked.resolve("_Gamma"), Some(("_Gamma_Locked", &f(3.0))), "a declared constant gives way to the one name read in its place");
    assert_eq!(locked.resolve("_Hue"), Some(("_Hue_Other", &f(0.25))), "of two renamed names, the one the shader reads");
    assert_eq!(locked.renamed().len(), 3);
    let held = Material { live: Some(Default::default()), ..locked };
    assert_eq!(held.resolve("_Gamma"), Some(("_Gamma", &f(2.0))), "a constant with none in its place is read as declared");
    assert!(held.renamed().is_empty() && !held.reads("_Gamma"));
}

#[test]
fn other_materials_give_no_terms() {
    let on = [("_EnableAudioLink", f(1.0)), ("_EmissionAL0Enabled", f(1.0)), ("_EmissionAL0StrengthMod", v(0.0, 1.0))];
    assert_eq!(poiyomi::terms(&material(ShaderFamily::Liltoon, &on, &[])), None);
    assert_eq!(poiyomi::terms(&material(ShaderFamily::Poiyomi, &on[1..], &[])), None);
    let unset = poiyomi::terms(&material(ShaderFamily::Poiyomi, &on[..1], &[])).unwrap();
    assert_eq!((unset.anim_toggle, unset.anim_toggle_property.as_str(), unset.overrides, unset.emissions, unset.matcaps), (1.0, "_AudioLinkAnimToggle", None, [None, None, None, None], [None, None, None, None]));
    let ambiguous = material(
        ShaderFamily::Poiyomi,
        &[("_EnableAudioLink", f(1.0)), ("_AudioLinkAnimToggle_A", f(0.5)), ("_AudioLinkAnimToggle_B", f(0.25))],
        &[("_AudioLinkAnimToggle", f(0.75))],
    );
    let ambiguous = poiyomi::terms(&ambiguous).unwrap();
    assert_eq!((ambiguous.anim_toggle, ambiguous.anim_toggle_property.as_str()), (0.75, "_AudioLinkAnimToggle"), "two renamed candidates name neither");
    let at_rest = [("_EnableAudioLink", f(1.0)), ("_EmissionAL0Enabled", f(1.0)), ("_EmissionAL0Multipliers", v(1.0, 1.0)), ("_AudioLinkEmission0CenterOutSize", f(0.5))];
    assert_eq!(poiyomi::terms(&material(ShaderFamily::Poiyomi, &at_rest, &[])).unwrap().emissions, [None, None, None, None]);
    let unknown_band = [("_EnableAudioLink", f(1.0)), ("_EmissionAL0Enabled", f(1.0)), ("_EmissionAL0StrengthBand", f(5.0)), ("_EmissionAL0StrengthMod", v(0.0, 1.0))];
    assert_eq!(poiyomi::terms(&material(ShaderFamily::Poiyomi, &unknown_band, &[])).unwrap().emissions, [None, None, None, None], "a band selector outside Poiyomi's values");
}

fn texture(texels: &[((usize, usize), f32)]) -> Box<[f32; TEXELS]> {
    let mut texture = Box::new([0.0; TEXELS]);
    for &((column, row), value) in texels {
        texture[row * WIDTH + column] = value;
    }
    texture
}

#[test]
fn poiyomi_reads_a_level_unsmoothed_smoothed_or_as_the_vu() {
    let t = texture(&[((0, 2), 0.3), ((11, 30), 0.6), ((15, 30), 0.7), ((0, 30), 0.1), (VU, 0.8)]);
    assert_eq!(poiyomi::level(&t, Band::HighMid, 0.0), 0.3);
    assert_eq!(poiyomi::level(&t, Band::HighMid, 0.25), 0.6, "(1 - 0.25) * 15.95 truncates to 11");
    assert_eq!(poiyomi::level(&t, Band::HighMid, 0.0001), 0.7);
    assert_eq!(poiyomi::level(&t, Band::HighMid, 1.0), 0.1);
    assert_eq!(poiyomi::level(&t, Band::Volume, 0.5), 0.8);
    assert_eq!(poiyomi::level(&t, Band::HighMid, -1.0), 0.7, "smoothing below 0 stays on the filtered values");
    assert_eq!(poiyomi::texel(Band::HighMid, 0.25), 30 * WIDTH + 11, "the texel a level reads");
}

#[test]
fn poiyomi_s_emission_strength_adds_multiplies_then_adds_the_center_out() {
    let mut t = texture(&[((0, 0), 0.5), ((0, 1), 0.25)]);
    let mut terms = Terms {
        anim_toggle: 1.0,
        anim_toggle_property: "_AudioLinkAnimToggle".into(),
        smoothing: [0.0; 4],
        texels: [0, WIDTH, 2 * WIDTH, 3 * WIDTH, VU.1 * WIDTH + VU.0],
        overrides: None,
        emissions: [None, None, None, Some(Emission { add: Some(Term { band: Band::Bass, range: [1.0, 3.0] }), multiply: Some(Term { band: Band::LowMid, range: [2.0, 6.0] }), center_out: None })],
        matcaps: [None, None, None, None],
    };
    assert_eq!(terms.emission_strength(3, Some(&t), 1.0, 1.0, 0.5), (1.0 + 2.0) * 3.0);

    let center_out = CenterOut { band: Band::Treble, range: [1.0, 5.0], size: 0.2, duration: 0.5 };
    // nDotV 0.2 with duration 0.5 reads 0.4 of the history: column 51.
    t[3 * WIDTH + 51] = 0.6;
    assert_eq!(center_out.value(Some(&t), 0.2), 1.0 + 4.0 * ((0.6 - 0.2) / 0.8));
    // A negative duration lays it from the silhouette: nDotV 0.5 with -1 reads 0.125, column 16.
    let inward = CenterOut { duration: -1.0, ..center_out.clone() };
    t[3 * WIDTH + 16] = 1.0;
    assert_eq!(inward.value(Some(&t), 0.5), 5.0);
    assert_eq!(CenterOut { size: 1.0, ..center_out.clone() }.value(Some(&t), 0.2), 1.0, "a size of 1 counts as 0.9999");
    assert_eq!(CenterOut { size: 1.0, duration: -1.0, ..center_out.clone() }.value(Some(&t), 0.5), 5.0, "full history passes a size of 1");
    t[3 * WIDTH + 127] = 1.0;
    assert_eq!(CenterOut { duration: 2.0, ..center_out.clone() }.value(Some(&t), -1.0), 5.0, "past the end reads column 127");

    terms.emissions[3].as_mut().unwrap().center_out = Some(center_out);
    assert_eq!(terms.emission_strength(3, Some(&t), 1.0, 1.0, 0.2), (1.0 + 2.0) * 3.0 + 1.0 + 4.0 * 0.5);
    assert_eq!(terms.emission_strength(3, Some(&t), 0.0, 1.0, 0.2), 1.0, "an animated anim toggle of 0 holds AudioLink off");
    assert_eq!(terms.emission_strength(3, None, 1.0, 1.0, 0.2), 1.0, "a world without AudioLink");
    terms.overrides = Some([1.0, 0.5, 0.0, 0.0]);
    assert_eq!(terms.emission_strength(3, None, 1.0, 1.0, 0.2), (1.0 + 3.0) * 4.0 + 1.0, "the overrides stand in for the bands, not for the history");
    assert_eq!(terms.emission_strength(3, None, 0.0, 1.0, 0.2), 1.0, "the anim toggle holds the overrides off too");
    assert_eq!(terms.emission_strength(3, Some(&t), 1.0, 1.0, 0.2), (1.0 + 2.0) * 3.0 + 1.0 + 4.0 * 0.5, "a world's AudioLink wins over the overrides");
}
