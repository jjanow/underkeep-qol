//! Textures and sprites from image files, made by the game's own renderer
//! and registered in its resource table, so the game draws them like its own
//! art (backlog.md section 10 `custom-portraits`; docs/plan/lanes/portraits.md).
//!
//! The engine (1.0.7) keeps every resource in a proxy table: `Resource_Get
//! (type, name, must_be_loaded)` returns a proxy's index, making an empty
//! proxy for a name it doesn't know; the proxy's first field is the loaded
//! object, null until loaded. Code that uses a resource keeps the index
//! (a sprite holds its texture's index, a face def its sprite's), so filling
//! an empty proxy later makes everything that names it draw.
//!
//! - [`Resources::upload`] builds a `TextureImage` (RGBA8, one level) around
//!   the pixels and calls the game's `RenderDevice_CreateTexture`, which
//!   makes the GL texture and the game's `Texture` object and keeps the
//!   game's cached GL state right. It must run on the render thread with the
//!   game's GL context current and outside the overlay's state save: a mod's
//!   `on_frame`.
//! - [`Resources::sprite_from`] copies a loaded sprite of the game (size,
//!   pivot, colour, quad) and points it at another texture, with its UVs
//!   spread over the whole texture. A picture takes the size of the template
//!   sprite on screen whatever its own size.
//! - [`Resources::id`] / [`Resources::set_object`] find and fill proxies.
//!
//! Objects made here are never freed (the game doesn't unload these
//! resources while it runs). Which functions and table to use comes from
//! the calling mod's patterns; nothing here has fixed addresses.

use std::path::Path;

/// Resource types (the engine's `ResourceType`; names at 0x140307d28 in 1.0.7).
pub const TYPE_TEXTURE: u8 = 6;
pub const TYPE_SPRITE: u8 = 9;

/// Size of one proxy in the resource table; the loaded object is at +0.
pub const PROXY_SIZE: usize = 0x28;
/// Highest proxy index the engine allows ("Maximum number of resource
/// proxies reached" past it).
pub const MAX_PROXIES: i32 = 20_000;

/// Largest image accepted, in pixels per side.
pub const MAX_SIDE: u32 = 2048;

/// Size of the engine's `TextureImage`.
const TEXTURE_IMAGE_SIZE: usize = 0x918;
const TI_FORMAT: usize = 0x04;
const TI_LEVELS: usize = 0x08;
const TI_DEPTH: usize = 0x0c;
const TI_WIDTH: usize = 0x10;
const TI_HEIGHT: usize = 0x14;
const TI_BYTES: usize = 0x18;
const TI_PIXELS: usize = 0x20;
/// `TextureImage` format: 8-bit RGBA.
const FORMAT_RGBA8: i32 = 4;

/// Filtering and wrap values of the texture setup.
const FILTER_NEAREST: i32 = 1;
const WRAP_CLAMP: i32 = 1;

/// Bytes of a sprite copied from the template: everything before the
/// engine's pool links at +0x78.
const SPRITE_COPY: usize = 0x78;
/// Bytes allocated for a sprite made here.
const SPRITE_ALLOC: usize = 0x100;
const SPRITE_TEXTURE: usize = 0x00;
/// Four (u, v) pairs, one per corner.
const SPRITE_UVS: usize = 0x48;

/// An 8-bit RGBA picture, rows top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Reads a PNG file (any colour type and bit depth; converted to 8-bit
/// RGBA). Refuses pictures over [`MAX_SIDE`] per side.
pub fn load_png(path: &Path) -> Result<Image, String> {
    let (w, h, rgba) = crate::sprite::decode_png(path)?;
    let (Ok(width), Ok(height)) = (u32::try_from(w), u32::try_from(h)) else {
        return Err("bad size".into());
    };
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!(
            "{width}x{height}: the size must be 1 to {MAX_SIDE} pixels a side"
        ));
    }
    if rgba.len() != width as usize * height as usize * 4 {
        return Err("pixel data doesn't match the size".into());
    }
    Ok(Image {
        width,
        height,
        rgba,
    })
}

/// The UVs of a template sprite, spread over a whole texture: each u is
/// mapped from the template's u range to 0..1, each v likewise. `None` if a
/// range is empty or a value isn't finite.
pub fn spread_uvs(uvs: [f32; 8]) -> Option<[f32; 8]> {
    let us = [uvs[0], uvs[2], uvs[4], uvs[6]];
    let vs = [uvs[1], uvs[3], uvs[5], uvs[7]];
    if uvs.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let range = |a: [f32; 4]| {
        let lo = a.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = a.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        (hi > lo).then_some((lo, hi))
    };
    let (ulo, uhi) = range(us)?;
    let (vlo, vhi) = range(vs)?;
    let mut out = uvs;
    for i in 0..4 {
        out[2 * i] = (uvs[2 * i] - ulo) / (uhi - ulo);
        out[2 * i + 1] = (uvs[2 * i + 1] - vlo) / (vhi - vlo);
    }
    Some(out)
}

/// The game's `String` around bytes that live for the rest of the process:
/// a literal (no reference-counted buffer), as the game builds for its own
/// constants. The 0x18 bytes as three words.
pub fn static_string(bytes: &'static [u8]) -> [u64; 3] {
    [0, bytes.as_ptr() as u64, bytes.len() as u64]
}

/// The game's resource functions and table, from a mod's patterns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Resources {
    /// `int Resource_Get(ResourceType, const String&, bool must_be_loaded)`.
    pub resource_get: usize,
    /// The proxy table (address of proxy 0).
    pub proxies: usize,
    /// `Texture* RenderDevice_CreateTexture(_, _, const TextureSetup*)`.
    pub create_texture: usize,
}

type ResourceGetFn = unsafe extern "system" fn(u32, *const [u64; 3], u32) -> i32;
type CreateTextureFn = unsafe extern "system" fn(usize, usize, *const TextureSetup) -> usize;

/// The engine's texture setup (0x20 bytes).
#[repr(C)]
struct TextureSetup {
    image: usize,
    srgb: u8,
    _pad: [u8; 15],
    filter: i32,
    wrap: i32,
}

impl Resources {
    /// The proxy index of resource `name` of type `kind`, making an empty
    /// proxy if the game doesn't know the name (never logs or loads).
    ///
    /// # Safety
    /// `resource_get` must be the game's function; the game's thread.
    pub unsafe fn id(&self, kind: u8, name: &str) -> Option<i32> {
        if self.resource_get == 0 || name.is_empty() {
            return None;
        }
        // The engine may keep a literal's pointer (proxy name, map key):
        // give it bytes that are never freed.
        let bytes: &'static [u8] = Box::leak(name.as_bytes().to_vec().into_boxed_slice());
        let s = static_string(bytes);
        // SAFETY: the game's function (caller), a valid String.
        let f: ResourceGetFn = unsafe { std::mem::transmute(self.resource_get) };
        let id = unsafe { f(u32::from(kind), &s, 0) };
        (1..MAX_PROXIES).contains(&id).then_some(id)
    }

    /// The loaded object of proxy `id` (null while it isn't loaded).
    ///
    /// # Safety
    /// `proxies` must be the game's table.
    pub unsafe fn object(&self, id: i32) -> Option<usize> {
        if self.proxies == 0 || !(1..MAX_PROXIES).contains(&id) {
            return None;
        }
        // SAFETY: a checked read of the table.
        unsafe { crate::game::read::<usize>(self.proxies + id as usize * PROXY_SIZE) }
    }

    /// Sets the loaded object of proxy `id`.
    ///
    /// # Safety
    /// `proxies` must be the game's table and `obj` an object of the proxy's
    /// type that lives for the rest of the process; the game's thread.
    pub unsafe fn set_object(&self, id: i32, obj: usize) -> bool {
        if self.proxies == 0 || !(1..MAX_PROXIES).contains(&id) {
            return false;
        }
        let at = self.proxies + id as usize * PROXY_SIZE;
        if !crate::game::readable(at, 8) {
            return false;
        }
        // SAFETY: the proxy's object slot (checked readable; the table is
        // writable data).
        unsafe { std::ptr::write_volatile(at as *mut usize, obj) };
        true
    }

    /// Makes a game texture of `img` (nearest filtering, clamped edges).
    /// Returns the game's `Texture*`.
    ///
    /// # Safety
    /// `create_texture` must be the game's function. Render thread, the
    /// game's GL context current, outside the overlay's GL state save
    /// (`on_frame`).
    pub unsafe fn upload(&self, img: &Image) -> Option<usize> {
        if self.create_texture == 0
            || img.rgba.len() != img.width as usize * img.height as usize * 4
        {
            return None;
        }
        let mut ti = vec![0u8; TEXTURE_IMAGE_SIZE];
        let put_i32 =
            |b: &mut [u8], at: usize, v: i32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put_i32(&mut ti, TI_FORMAT, FORMAT_RGBA8);
        put_i32(&mut ti, TI_LEVELS, 1);
        put_i32(&mut ti, TI_DEPTH, 1);
        put_i32(&mut ti, TI_WIDTH, img.width as i32);
        put_i32(&mut ti, TI_HEIGHT, img.height as i32);
        put_i32(&mut ti, TI_BYTES, img.rgba.len() as i32);
        ti[TI_PIXELS..TI_PIXELS + 8].copy_from_slice(&(img.rgba.as_ptr() as u64).to_le_bytes());
        let setup = TextureSetup {
            image: ti.as_ptr() as usize,
            srgb: 1,
            _pad: [0; 15],
            filter: FILTER_NEAREST,
            wrap: WRAP_CLAMP,
        };
        // SAFETY: the game's function (caller) with a setup and image laid
        // out like its own; it copies the pixels to the GPU before returning.
        let f: CreateTextureFn = unsafe { std::mem::transmute(self.create_texture) };
        let tex = unsafe { f(0, 0, &setup) };
        (tex != 0).then_some(tex)
    }

    /// Uploads `img` and puts it in the texture proxy `name`. Returns the
    /// proxy index. A proxy that already holds an object is left alone
    /// (`None`).
    ///
    /// # Safety
    /// As for [`Self::id`] and [`Self::upload`].
    pub unsafe fn register_texture(&self, name: &str, img: &Image) -> Option<i32> {
        // SAFETY: forwarded.
        unsafe {
            let id = self.id(TYPE_TEXTURE, name)?;
            if self.object(id)? != 0 {
                return None;
            }
            let tex = self.upload(img)?;
            self.set_object(id, tex).then_some(id)
        }
    }

    /// A new sprite object: a copy of the loaded sprite in proxy
    /// `template` drawing the whole texture of proxy `texture`.
    ///
    /// # Safety
    /// `template` must be a sprite proxy; the game's thread.
    pub unsafe fn sprite_from(&self, template: i32, texture: i32) -> Option<usize> {
        // SAFETY: checked reads of the game's sprite.
        unsafe {
            let src = self.object(template)?;
            if src == 0 {
                return None;
            }
            let bytes = crate::game::read_bytes(src, SPRITE_COPY)?;
            let mut uvs = [0f32; 8];
            for (i, uv) in uvs.iter_mut().enumerate() {
                let at = SPRITE_UVS + i * 4;
                *uv = f32::from_le_bytes(bytes[at..at + 4].try_into().ok()?);
            }
            let uvs = spread_uvs(uvs)?;
            // 16-byte aligned, zeroed, never freed.
            let mem: &'static mut [u128] =
                Box::leak(vec![0u128; SPRITE_ALLOC / 16].into_boxed_slice());
            let dst = mem.as_mut_ptr() as *mut u8;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, SPRITE_COPY);
            std::ptr::write_unaligned(dst.add(SPRITE_TEXTURE) as *mut i32, texture);
            for (i, uv) in uvs.iter().enumerate() {
                std::ptr::write_unaligned(dst.add(SPRITE_UVS + i * 4) as *mut f32, *uv);
            }
            Some(dst as usize)
        }
    }

    /// Puts `sprite` (from [`Self::sprite_from`]) in the sprite proxy
    /// `name` unless it already holds one. Returns the proxy index.
    ///
    /// # Safety
    /// As for [`Self::id`] and [`Self::set_object`].
    pub unsafe fn register_sprite(&self, name: &str, sprite: usize) -> Option<i32> {
        // SAFETY: forwarded.
        unsafe {
            let id = self.id(TYPE_SPRITE, name)?;
            if self.object(id)? != 0 {
                return None;
            }
            self.set_object(id, sprite).then_some(id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spreads_a_sub_rect_over_the_texture() {
        // Corners as the loader writes them: (u1,v0) (u0,v0) (u1,v1) (u0,v1).
        let uvs = [0.6, 0.25, 0.5, 0.25, 0.6, 0.5, 0.5, 0.5];
        let s = spread_uvs(uvs).unwrap();
        assert_eq!(s, [1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0]);
        assert!(spread_uvs([0.5; 8]).is_none());
        assert!(spread_uvs([f32::NAN, 0., 1., 0., 0., 1., 1., 1.]).is_none());
    }

    #[test]
    fn static_string_points_at_the_bytes() {
        static B: &[u8] = b"qol_x";
        let s = static_string(B);
        assert_eq!(s[0], 0);
        assert_eq!(s[1], B.as_ptr() as u64);
        assert_eq!(s[2], 5);
    }

    #[test]
    fn setup_matches_the_engine_layout() {
        assert_eq!(std::mem::size_of::<TextureSetup>(), 0x20);
        assert_eq!(std::mem::offset_of!(TextureSetup, srgb), 0x08);
        assert_eq!(std::mem::offset_of!(TextureSetup, filter), 0x18);
        assert_eq!(std::mem::offset_of!(TextureSetup, wrap), 0x1c);
    }

    #[test]
    fn loads_a_png_and_refuses_a_bad_file() {
        let dir = std::env::temp_dir().join(format!("ukqol-texture-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.png");
        {
            let f = std::fs::File::create(&path).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), 2, 3);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            let mut w = e.write_header().unwrap();
            w.write_image_data(&[9u8; 2 * 3 * 3]).unwrap();
        }
        let img = load_png(&path).unwrap();
        assert_eq!((img.width, img.height), (2, 3));
        assert_eq!(&img.rgba[..4], &[9, 9, 9, 255]);
        std::fs::write(&path, b"not a png").unwrap();
        assert!(load_png(&path).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
