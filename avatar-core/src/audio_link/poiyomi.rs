//! What a Poiyomi 9.2 material does with AudioLink, read from its record, and Poiyomi's arithmetic over the texture,
//! the reference every runtime's shader is checked against.

use serde::Serialize;

use super::{at, FILTERED, TEXELS, VU, WIDTH};
use crate::lerp;
use crate::model::{Material, MaterialProperty, ShaderFamily};

/// What a Poiyomi band selector picks, in the order of its values 0 to 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    Bass,
    LowMid,
    HighMid,
    Treble,
    Volume,
}

impl Band {
    const ALL: [Band; 5] = [Band::Bass, Band::LowMid, Band::HighMid, Band::Treble, Band::Volume];

    fn from_value(value: f32) -> Option<Band> {
        Band::ALL.into_iter().find(|b| *b as u8 as f32 == value)
    }
}

/// The bands and the VU as a material reads them through its smoothing, indexed by [`Band`].
pub type BandLevels = [f32; 5];

/// A value moved from `range[0]` at a silent band to `range[1]` at a full one.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Term {
    pub band: Band,
    pub range: [f32; 2],
}

/// Emission added where the band's recent history, laid across the surface by its angle to the view, passes a
/// threshold.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CenterOut {
    /// The texture row it reads: [`Band::Volume`] reads row 4, as Poiyomi's does.
    pub band: Band,
    pub range: [f32; 2],
    /// The history value below which it adds `range[0]`.
    pub size: f32,
    /// How much history spans the surface: from the centre outwards when positive, from the silhouette inwards
    /// when negative.
    pub duration: f32,
}

/// One emission slot's AudioLink terms.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Emission {
    pub add: Option<Term>,
    pub multiply: Option<Term>,
    pub center_out: Option<CenterOut>,
}

/// One matcap slot's AudioLink terms.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Matcap {
    pub alpha_add: Option<Term>,
    pub emission_add: Option<Term>,
    pub intensity_add: Option<Term>,
}

/// A Poiyomi material's AudioLink terms. A term that leaves its value as it is whatever the band (adding 0 to 0,
/// multiplying by 1 to 1) is absent, and so is a group left with none.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Terms {
    /// The anim toggle's value at rest; AudioLink acts only while it is non-zero.
    pub anim_toggle: f32,
    /// The property animation sets the anim toggle through, which a locked shader renames.
    pub anim_toggle_property: String,
    /// Per band, bass to treble.
    pub smoothing: [f32; 4],
    /// Where in the texture the material reads each band through its smoothing, indexed by [`Band`] (`texel`).
    pub texels: [usize; 5],
    /// The bands the material reads, bass to treble, in a world without AudioLink; without them it does nothing there.
    pub overrides: Option<[f32; 4]>,
    /// Slot 0 is the emission `_EmissionMap`, slot 1 `_EmissionMap1`, and so on.
    pub emissions: [Option<Emission>; 4],
    /// Slot 0 is the matcap `_Matcap`, slot 1 `_Matcap2`, and so on.
    pub matcaps: [Option<Matcap>; 4],
}

fn scalar(material: &Material, name: &str, default: f32) -> f32 {
    match material.resolve(name) {
        Some((_, MaterialProperty::Float(value))) => *value,
        Some((_, MaterialProperty::Int(value))) => *value as f32,
        _ => default,
    }
}

fn pair(material: &Material, name: &str, default: [f32; 2]) -> [f32; 2] {
    match material.resolve(name) {
        Some((_, MaterialProperty::Vector(value) | MaterialProperty::Color(value))) => [value[0], value[1]],
        _ => default,
    }
}

fn overrides(material: &Material) -> Option<[f32; 4]> {
    (scalar(material, "_AudioLinkBandOverridesEnabled", 0.0) != 0.0).then(|| match material.resolve("_AudioLinkBandOverrideSliders") {
        Some((_, MaterialProperty::Vector(value) | MaterialProperty::Color(value))) => *value,
        _ => [0.0; 4],
    })
}

fn band(material: &Material, name: &str) -> Option<Band> {
    Band::from_value(scalar(material, name, 0.0))
}

fn term(material: &Material, band_name: &str, range: &str, rest: [f32; 2]) -> Option<Term> {
    let range = pair(material, range, rest);
    (range != rest).then(|| band(material, band_name).map(|band| Term { band, range })).flatten()
}

/// The material's AudioLink terms, for a Poiyomi material with AudioLink enabled; none for any other. A property
/// the record lacks takes Poiyomi's default; a band selector outside Poiyomi's values leaves its term out.
pub fn terms(material: &Material) -> Option<Terms> {
    if material.shader != ShaderFamily::Poiyomi || scalar(material, "_EnableAudioLink", 0.0) == 0.0 {
        return None;
    }
    let toggle = "_AudioLinkAnimToggle";
    let emissions = std::array::from_fn(|slot| {
        (scalar(material, &format!("_EmissionAL{slot}Enabled"), 0.0) != 0.0)
            .then(|| {
                let own = |what: &str| format!("_EmissionAL{slot}{what}");
                let center_out = |what: &str| format!("_AudioLinkEmission{slot}CenterOut{what}");
                let range = pair(material, &center_out(""), [0.0; 2]);
                Emission {
                    add: term(material, &own("StrengthBand"), &own("StrengthMod"), [0.0; 2]),
                    multiply: term(material, &own("MultipliersBand"), &own("Multipliers"), [1.0; 2]),
                    center_out: (range != [0.0; 2]).then(|| band(material, &center_out("Band"))).flatten().map(|band| CenterOut {
                        band,
                        range,
                        size: scalar(material, &center_out("Size"), 0.0),
                        duration: scalar(material, &center_out("Duration"), 1.0),
                    }),
                }
            })
            .filter(|e| e.add.is_some() || e.multiply.is_some() || e.center_out.is_some())
    });
    let matcaps = std::array::from_fn(|slot| {
        (scalar(material, &format!("_Matcap{slot}ALEnabled"), 0.0) != 0.0)
            .then(|| {
                let add = |what: &str| term(material, &format!("_Matcap{slot}AL{what}Band"), &format!("_Matcap{slot}AL{what}"), [0.0; 2]);
                Matcap { alpha_add: add("AlphaAdd"), emission_add: add("EmissionAdd"), intensity_add: add("IntensityAdd") }
            })
            .filter(|m| m.alpha_add.is_some() || m.emission_add.is_some() || m.intensity_add.is_some())
    });
    let smoothing = ["Bass", "LowMid", "HighMid", "Treble"].map(|band| scalar(material, &format!("_AudioLinkSmoothing{band}"), 0.0));
    Some(Terms {
        anim_toggle: scalar(material, toggle, 1.0),
        anim_toggle_property: material.resolve(toggle).map_or(toggle, |(key, _)| key).to_string(),
        smoothing,
        texels: Band::ALL.map(|band| texel(band, smoothing.get(band as usize).copied().unwrap_or(0.0))),
        overrides: overrides(material),
        emissions,
        matcaps,
    })
}

/// A band as Poiyomi reads it: unsmoothed its newest value, smoothed the filtered value whose filter is slower the
/// more smoothing; the VU takes no smoothing.
pub fn level(texture: &[f32; TEXELS], band: Band, smoothing: f32) -> f32 {
    texture[texel(band, smoothing)]
}

pub fn texel(band: Band, smoothing: f32) -> usize {
    let row = band as usize;
    match band {
        Band::Volume => at(VU),
        _ if smoothing == 0.0 => at((0, row)),
        _ => at(((((1.0 - smoothing) * 15.95) as usize).min(15), FILTERED.1 + row)),
    }
}

impl Term {
    pub fn value(&self, levels: &BandLevels) -> f32 {
        lerp(self.range[0], self.range[1], levels[self.band as usize])
    }
}

impl CenterOut {
    /// What it adds where the surface's normal and the view direction have the dot product `n_dot_v`.
    pub fn value(&self, texture: Option<&[f32; TEXELS]>, n_dot_v: f32) -> f32 {
        let d = self.duration;
        let time = if d >= 0.0 { (1.0 - n_dot_v) * d } else { n_dot_v * n_dot_v * -d / (1.0 - d) }.clamp(0.0, 1.0);
        let history = texture.map_or(0.0, |t| t[at((((time * WIDTH as f32) as usize).min(WIDTH - 1), self.band as usize))]);
        let threshold = self.size.min(0.9999);
        lerp(self.range[0], self.range[1], ((history - threshold) / (1.0 - threshold)).clamp(0.0, 1.0))
    }
}

impl Terms {
    /// The levels the material reads this frame while its anim toggle, as animation leaves the property
    /// `anim_toggle_property`, is `anim_toggle`: the texture's, or in a world without one the material's overrides;
    /// none while the toggle holds AudioLink off or there is neither.
    pub fn levels(&self, texture: Option<&[f32; TEXELS]>, anim_toggle: f32) -> Option<BandLevels> {
        if anim_toggle == 0.0 {
            return None;
        }
        match texture {
            Some(texture) => Some(Band::ALL.map(|band| level(texture, band, self.smoothing.get(band as usize).copied().unwrap_or(0.0)))),
            None => self.overrides.map(|[bass, low_mid, high_mid, treble]| [bass, low_mid, high_mid, treble, 0.0]),
        }
    }

    /// Emission `slot`'s strength from the material's own `strength`, where the surface's normal and the view
    /// direction have the dot product `n_dot_v`, with the anim toggle at `anim_toggle`.
    pub fn emission_strength(&self, slot: usize, texture: Option<&[f32; TEXELS]>, anim_toggle: f32, strength: f32, n_dot_v: f32) -> f32 {
        let (Some(emission), Some(levels)) = (&self.emissions[slot], self.levels(texture, anim_toggle)) else { return strength };
        let added = strength + emission.add.as_ref().map_or(0.0, |t| t.value(&levels));
        let multiplied = added * emission.multiply.as_ref().map_or(1.0, |t| t.value(&levels));
        multiplied + emission.center_out.as_ref().map_or(0.0, |c| c.value(texture, n_dot_v))
    }
}
