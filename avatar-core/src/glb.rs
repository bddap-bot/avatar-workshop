use std::fmt;

use serde_json::{Map, Value};

use crate::model::AwAvatar;
use crate::validate::{validate, Invalid};

pub const EXTENSION: &str = "AW_avatar";

const MAGIC: &[u8; 4] = b"glTF";
const VERSION: u32 = 2;
const CHUNK_JSON: &[u8; 4] = b"JSON";
const CHUNK_BIN: &[u8; 4] = b"BIN\0";

/// The largest JSON chunk the reader parses. Parsed JSON takes several times its size in
/// memory, so this bounds the reader's memory; JSON nesting is bounded by `serde_json`'s
/// recursion limit of 128.
pub const MAX_JSON_BYTES: usize = 64 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct CubeTexture {
    pub width: u32,
    /// Whether each face holds every level to one texel after its base, or its base alone.
    pub mipmaps: bool,
    pub faces: [Vec<u8>; 6],
}

/// An avatar file: the glTF document without `AW_avatar`, its binary chunk, and the model.
/// The writer pads `bin` to four bytes, so it reads back padded.
#[derive(Clone, Debug, PartialEq)]
pub struct Avatar {
    pub gltf: Map<String, Value>,
    pub bin: Vec<u8>,
    pub model: AwAvatar,
}

/// How a runtime samples a glTF texture, as Unity samples it under its filter mode: nearest texels (Point) or a blend of
/// four, one mip level (Point, Bilinear) or a blend of two (Trilinear), at an anisotropy, 1 for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampling {
    pub nearest: bool,
    pub one_level: bool,
    pub anisotropy: u8,
}

const NEAREST: u64 = 9728;
const NEAREST_MIPMAP_NEAREST: u64 = 9984;
const LINEAR_MIPMAP_NEAREST: u64 = 9985;

impl Avatar {
    /// Texture `texture`'s sampling: its glTF sampler's filters (the exporter writes Unity's filter mode there), at
    /// the anisotropy its `anisoLevel` takes under the project's setting. A texture without a sampler blends.
    /// Unity samples a Point texture without anisotropy whatever its level and the setting, as its probe shows.
    pub fn texture_sampling(&self, texture: usize) -> Sampling {
        let sampler = (|| self.gltf.get("textures")?.get(texture)?.get("sampler")?.as_u64())()
            .and_then(|s| self.gltf.get("samplers")?.get(s as usize));
        let filter = |name: &str| sampler.and_then(|s| s.get(name)?.as_u64());
        let level = self.model.texture_aniso_levels.get(texture).copied().unwrap_or(0);
        let nearest = filter("magFilter") == Some(NEAREST);
        Sampling {
            nearest,
            one_level: matches!(filter("minFilter"), Some(NEAREST_MIPMAP_NEAREST | LINEAR_MIPMAP_NEAREST)),
            anisotropy: if nearest { 1 } else { self.model.anisotropic_textures.anisotropy(level) },
        }
    }

    /// A glTF image's encoded bytes, from its buffer view in the binary chunk.
    pub fn image(&self, image: usize) -> Option<&[u8]> {
        let view = self.gltf.get("images")?.get(image)?.get("bufferView")?;
        let view = self.gltf.get("bufferViews")?.get(view.as_u64()? as usize)?;
        let start = view.get("byteOffset").and_then(|o| o.as_u64()).unwrap_or(0) as usize;
        self.bin.get(start..start.checked_add(view.get("byteLength")?.as_u64()? as usize)?)
    }

    /// A glTF image's PNG samples as stored, its first row first, with its width and height; None unless it is an
    /// RGBA PNG of `depth` bits per sample.
    pub(crate) fn png_rgba(&self, image: usize, depth: png::BitDepth) -> Option<(u32, u32, Vec<u8>)> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(self.image(image)?)).read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != depth {
            return None;
        }
        buf.truncate(info.buffer_size());
        Some((info.width, info.height, buf))
    }

    /// Cubemap `cubemap` decoded: each face its levels one after another as linear RGBA half floats, little-endian,
    /// each level's rows in `Cubemap.GetPixels` order (the order a cube texture's rows take on the GPU, the first
    /// nearest +Y on a side face); None unless it holds one level or every level to one texel, each face of each a
    /// square 16-bit RGBA PNG of its level's width (`Cubemap::levels`).
    pub fn cube_texture(&self, cubemap: usize) -> Option<CubeTexture> {
        let levels = &self.model.cubemaps.get(cubemap)?.levels;
        let width = self.image_size(levels.first()?[0].0 as usize)?[0];
        let mipmaps = levels.len() > 1;
        if mipmaps && levels.len() != (u32::BITS - width.leading_zeros()) as usize {
            return None;
        }
        let mut faces: [Vec<u8>; 6] = Default::default();
        for (k, level) in levels.iter().enumerate() {
            let side = (width >> k).max(1);
            for (image, bytes) in level.iter().zip(faces.iter_mut()) {
                let (w, h, buf) = self.png_rgba(image.0 as usize, png::BitDepth::Sixteen)?;
                if (w, h) != (side, side) {
                    return None;
                }
                bytes.extend(buf.rchunks_exact(side as usize * 8).flat_map(|r| r.chunks_exact(2).flat_map(|s| [s[1], s[0]])));
            }
        }
        Some(CubeTexture { width, mipmaps, faces })
    }

    /// A glTF image's width and height, read from its PNG or JPEG header; None for any other or a malformed one.
    pub fn image_size(&self, image: usize) -> Option<[u32; 2]> {
        let b = self.image(image)?;
        let be = |at: usize, n: usize| b.get(at..at + n).map(|s| s.iter().fold(0u32, |a, &x| a << 8 | x as u32));
        if b.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Some([be(16, 4)?, be(20, 4)?]);
        }
        if !b.starts_with(&[0xFF, 0xD8]) {
            return None;
        }
        let mut at = 2;
        while *b.get(at)? == 0xFF {
            let marker = *b.get(at + 1)?;
            if marker == 0xFF {
                at += 1;
            } else if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                return Some([be(at + 7, 2)?, be(at + 5, 2)?]);
            } else {
                at += 2 + be(at + 2, 2)? as usize;
            }
        }
        None
    }
}

#[derive(Debug)]
pub enum Error {
    Header(&'static str),
    Json(serde_json::Error),
    Model(serde_json::Error),
    TooLarge(usize),
    NotAnObject,
    MissingExtension,
    Invalid(Invalid),
    Unrepresentable,
    Root(&'static str),
    Unwritable(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Header(what) => write!(f, "not a glTF binary: {what}"),
            Error::Json(e) => write!(f, "glTF JSON chunk: {e}"),
            Error::Model(e) => write!(f, "{EXTENSION}: {e}"),
            Error::TooLarge(len) => write!(
                f,
                "glTF JSON chunk of {len} bytes is over the reader's {MAX_JSON_BYTES} bytes"
            ),
            Error::NotAnObject => write!(f, "glTF JSON chunk is not an object"),
            Error::MissingExtension => write!(f, "no {EXTENSION} extension on the glTF root"),
            Error::Invalid(Invalid { at, reason }) => write!(f, "{EXTENSION}{at}: {reason}"),
            Error::Unrepresentable => write!(
                f,
                "{EXTENSION} holds a value JSON cannot carry, such as NaN or a number past f32"
            ),
            Error::Root(what) => write!(f, "glTF root: {what}"),
            Error::Unwritable(what) => write!(f, "cannot write: {what}"),
        }
    }
}

impl std::error::Error for Error {}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, Error> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or(Error::Header("truncated"))
}

/// The chunk at `at`: its type, its data and where the next chunk starts.
fn chunk(bytes: &[u8], at: usize) -> Result<(&[u8], &[u8], usize), Error> {
    let len = u32_at(bytes, at)? as usize;
    let kind = bytes
        .get(at + 4..at + 8)
        .ok_or(Error::Header("truncated"))?;
    let end = (at + 8)
        .checked_add(len)
        .filter(|end| *end <= bytes.len())
        .ok_or(Error::Header("chunk overruns the file"))?;
    Ok((kind, &bytes[at + 8..end], end))
}

pub fn read(bytes: &[u8]) -> Result<Avatar, Error> {
    let (mut gltf, bin) = parts(bytes)?;
    let model = take_extension(&mut gltf)?;
    let model = serde_json::from_value(model).map_err(Error::Model)?;
    validate(&gltf, &model).map_err(Error::Invalid)?;
    carried(&model)?;
    Ok(Avatar { gltf, bin, model })
}

/// A glTF binary's JSON document and binary chunk, bounded as [`read`] bounds them.
pub fn parts(bytes: &[u8]) -> Result<(Map<String, Value>, Vec<u8>), Error> {
    if bytes.get(0..4) != Some(MAGIC) {
        return Err(Error::Header("bad magic"));
    }
    if u32_at(bytes, 4)? != VERSION {
        return Err(Error::Header("not version 2"));
    }
    if u32_at(bytes, 8)? as usize != bytes.len() {
        return Err(Error::Header("length does not match the file"));
    }
    let (kind, json, mut next) = chunk(bytes, 12)?;
    if kind != CHUNK_JSON {
        return Err(Error::Header("the first chunk is not JSON"));
    }
    if json.len() > MAX_JSON_BYTES {
        return Err(Error::TooLarge(json.len()));
    }
    let mut bin = Vec::new();
    let mut second = true;
    while next < bytes.len() {
        let (kind, data, end) = chunk(bytes, next)?;
        if kind == CHUNK_BIN {
            if !second {
                return Err(Error::Header("a binary chunk that is not the second chunk"));
            }
            bin = data.to_vec();
        }
        second = false;
        next = end;
    }
    let Value::Object(gltf) = serde_json::from_slice(json).map_err(Error::Json)? else {
        return Err(Error::NotAnObject);
    };
    Ok((gltf, bin))
}

fn take_extension(gltf: &mut Map<String, Value>) -> Result<Value, Error> {
    let Some(Value::Object(extensions)) = gltf.get_mut("extensions") else {
        return Err(Error::MissingExtension);
    };
    let model = extensions
        .shift_remove(EXTENSION)
        .ok_or(Error::MissingExtension)?;
    if extensions.is_empty() {
        gltf.shift_remove("extensions");
    }
    match gltf.get_mut("extensionsUsed") {
        None => {}
        Some(Value::Array(used)) => {
            used.retain(|name| name != EXTENSION);
            if used.is_empty() {
                gltf.shift_remove("extensionsUsed");
            }
        }
        Some(_) => return Err(Error::Root("extensionsUsed is not an array")),
    }
    Ok(model)
}

/// The model as JSON, refused when JSON would not read back the same model: a NaN, or an
/// out-of-range number that parsed as infinity, which JSON writes as `null`.
pub(crate) fn carried(model: &AwAvatar) -> Result<Value, Error> {
    let value = serde_json::to_value(model).map_err(Error::Model)?;
    match serde_json::from_value::<AwAvatar>(value.clone()) {
        Ok(again) if again == *model => Ok(value),
        _ => Err(Error::Unrepresentable),
    }
}

pub fn write(avatar: &Avatar) -> Result<Vec<u8>, Error> {
    validate(&avatar.gltf, &avatar.model).map_err(Error::Invalid)?;
    let model = carried(&avatar.model)?;
    let mut gltf = avatar.gltf.clone();
    let Value::Array(used) = gltf
        .entry("extensionsUsed")
        .or_insert_with(|| Value::Array(Vec::new()))
    else {
        return Err(Error::Root("extensionsUsed is not an array"));
    };
    if !used.iter().any(|name| name == EXTENSION) {
        used.push(Value::from(EXTENSION));
    }
    let Value::Object(extensions) = gltf
        .entry("extensions")
        .or_insert_with(|| Value::Object(Map::new()))
    else {
        return Err(Error::Root("extensions is not an object"));
    };
    extensions.insert(EXTENSION.to_owned(), model);
    let mut json = serde_json::to_vec(&gltf).map_err(Error::Json)?;
    json.resize(json.len().next_multiple_of(4), b' ');
    if json.len() > MAX_JSON_BYTES {
        return Err(Error::TooLarge(json.len()));
    }
    let mut bin = avatar.bin.clone();
    bin.resize(bin.len().next_multiple_of(4), 0);

    let bin_chunk = if bin.is_empty() { 0 } else { 8 + bin.len() };
    let too_large = Error::Unwritable("larger than a glTF binary can hold");
    let total = u32::try_from(12 + 8 + json.len() + bin_chunk).map_err(|_| too_large)?;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(CHUNK_JSON);
    out.extend_from_slice(&json);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(CHUNK_BIN);
        out.extend_from_slice(&bin);
    }
    Ok(out)
}
