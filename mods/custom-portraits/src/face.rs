//! The game's faces in memory (1.0.7): the `hero_faces` table and a hero's
//! face, read and changed the way the game's own code does it.
//!
//! - `HeroFaceDef` (0x40 bytes): +0x00 String name (= sprite name), +0x18
//!   sprite proxy id, +0x1c blink sprite proxy id, +0x25 special, +0x2c
//!   primary race, +0x30 DLC (0 none).
//! - Hero: +0x30 String `face_name`, +0x48 a copy of its HeroFaceDef,
//!   +0x90 race.
//!
//! The game's `String` points at a reference-counted buffer (+0, count at
//! the buffer's start) or at a literal (+0 null). Copies here add a
//! reference like the game's copy does; a reference that would be the last
//! one is never dropped (the strings belong to the face table, which lives
//! for the whole run), so nothing is freed here.

use std::sync::atomic::{AtomicI32, Ordering};

use uk_qol_runtime::game;

pub const FACE_SIZE: usize = 0x40;
pub const FACE_SPRITE: usize = 0x18;
pub const FACE_BLINK: usize = 0x1c;
pub const FACE_SPECIAL: usize = 0x25;
pub const FACE_PRIMARY_RACE: usize = 0x2c;
pub const FACE_DLC: usize = 0x30;
pub const HERO_FACE_NAME: usize = 0x30;
pub const HERO_FACE: usize = 0x48;
pub const HERO_RACE: usize = 0x90;
/// Size of the game's `String`.
pub const STRING_SIZE: usize = 0x18;
/// Sanity limit on the table (95 faces in 1.0.7).
const MAX_FACES: i32 = 4096;

/// The face table: where its pointer and count live.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub ptr_global: usize,
    pub count_global: usize,
}

/// One face of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    pub addr: usize,
    pub name: String,
    pub sprite: i32,
    pub blink: i32,
    pub special: bool,
    pub primary_race: i32,
    pub dlc: i32,
}

impl Table {
    /// Every face, in table order. Empty if the table can't be read.
    ///
    /// # Safety
    /// The globals must be the game's; the game's thread.
    pub unsafe fn faces(&self) -> Vec<Face> {
        // SAFETY: checked reads.
        unsafe {
            let (Some(base), Some(n)) = (
                game::read::<usize>(self.ptr_global),
                game::read::<i32>(self.count_global),
            ) else {
                return Vec::new();
            };
            if base == 0 || !(0..=MAX_FACES).contains(&n) {
                return Vec::new();
            }
            (0..n as usize)
                .filter_map(|i| {
                    let a = base + i * FACE_SIZE;
                    Some(Face {
                        addr: a,
                        name: game::read_string(a)?,
                        sprite: game::read::<i32>(a + FACE_SPRITE)?,
                        blink: game::read::<i32>(a + FACE_BLINK)?,
                        special: game::read::<u8>(a + FACE_SPECIAL)? != 0,
                        primary_race: game::read::<i32>(a + FACE_PRIMARY_RACE)?,
                        dlc: game::read::<i32>(a + FACE_DLC)?,
                    })
                })
                .collect()
        }
    }
}

/// The face the game would write for a hero of `race` instead of one of the
/// mod's: the first plain face of that race (not special, no DLC, not the
/// mod's), else the first plain face at all.
pub fn default_fallback(faces: &[Face], race: i32) -> Option<&Face> {
    let plain = |f: &&Face| !f.special && f.dlc == 0 && crate::files::stem_of(&f.name).is_none();
    faces
        .iter()
        .filter(plain)
        .find(|f| f.primary_race == race)
        .or_else(|| faces.iter().find(plain))
}

/// Adds a reference to the String at `s` (if it has a buffer).
///
/// # Safety
/// `s` must be a game String.
unsafe fn add_ref(s: usize) {
    // SAFETY: a checked read; the count is the buffer's first i32, changed
    // atomically like the game does.
    unsafe {
        if let Some(buf) = game::read::<usize>(s)
            && buf != 0
            && game::readable(buf, 4)
        {
            AtomicI32::from_ptr(buf as *mut i32).fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Drops a reference to the String at `s` unless it's the last one (then
/// it's kept: nothing is freed here).
///
/// # Safety
/// `s` must be a game String.
unsafe fn release(s: usize) {
    // SAFETY: as in add_ref.
    unsafe {
        if let Some(buf) = game::read::<usize>(s)
            && buf != 0
            && game::readable(buf, 4)
        {
            let c = AtomicI32::from_ptr(buf as *mut i32);
            let _ = c.try_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                (v > 1).then_some(v - 1)
            });
        }
    }
}

/// Gives the hero at `hero` the face at `face` (a table entry): its name
/// and its def, as the creator does when a face is picked.
///
/// # Safety
/// `hero` must be a hero struct and `face` a face of the table; the game's
/// thread.
pub unsafe fn set_hero_face(hero: usize, face: usize) -> bool {
    if !game::readable(hero + HERO_FACE_NAME, STRING_SIZE)
        || !game::readable(hero + HERO_FACE, FACE_SIZE)
        || !game::readable(face, FACE_SIZE)
    {
        return false;
    }
    // SAFETY: both ranges checked; the hero's face fields are plain data
    // owned by the game's thread.
    unsafe {
        // The name, then the def (its name is the same String).
        add_ref(face);
        release(hero + HERO_FACE_NAME);
        std::ptr::copy_nonoverlapping(
            face as *const u8,
            (hero + HERO_FACE_NAME) as *mut u8,
            STRING_SIZE,
        );
        add_ref(face);
        release(hero + HERO_FACE);
        std::ptr::copy_nonoverlapping(face as *const u8, (hero + HERO_FACE) as *mut u8, FACE_SIZE);
    }
    true
}

/// The hero's `face_name`.
///
/// # Safety
/// `hero` must be a hero struct.
pub unsafe fn hero_face_name(hero: usize) -> Option<String> {
    // SAFETY: a checked read.
    unsafe { game::read_string(hero + HERO_FACE_NAME) }
}

/// The hero's race.
///
/// # Safety
/// `hero` must be a hero struct.
pub unsafe fn hero_race(hero: usize) -> Option<i32> {
    // SAFETY: a checked read.
    unsafe { game::read::<i32>(hero + HERO_RACE) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(name: &str, race: i32, special: bool, dlc: i32) -> Face {
        Face {
            addr: 0,
            name: name.into(),
            sprite: 1,
            blink: 2,
            special,
            primary_race: race,
            dlc,
        }
    }

    #[test]
    fn fallback_is_a_plain_face_of_the_race() {
        let faces = [
            face("qol_portrait_a", 1, false, 0),
            face("face_gold", 1, false, 1),
            face("face_special", 1, true, 0),
            face("face_h", 0, false, 0),
            face("face_d", 1, false, 0),
        ];
        assert_eq!(default_fallback(&faces, 1).unwrap().name, "face_d");
        assert_eq!(default_fallback(&faces, 5).unwrap().name, "face_h");
        assert!(default_fallback(&faces[..3], 1).is_none());
    }

    /// A fake String with a counted buffer, and a fake face/hero.
    #[test]
    fn sets_a_face_with_references() {
        let mut buf = vec![0u8; 16];
        buf[..4].copy_from_slice(&1i32.to_le_bytes());
        let name = b"face_x";
        let mut f = [0u8; FACE_SIZE];
        f[0..8].copy_from_slice(&(buf.as_mut_ptr() as u64).to_le_bytes());
        f[8..16].copy_from_slice(&(name.as_ptr() as u64).to_le_bytes());
        f[16..20].copy_from_slice(&6i32.to_le_bytes());
        f[FACE_SPRITE..FACE_SPRITE + 4].copy_from_slice(&77i32.to_le_bytes());
        let mut hero = vec![0u8; 0x100];
        let h = hero.as_mut_ptr() as usize;
        // SAFETY: the fakes are laid out like the game's.
        assert!(unsafe { set_hero_face(h, f.as_ptr() as usize) });
        assert_eq!(unsafe { hero_face_name(h) }.as_deref(), Some("face_x"));
        assert_eq!(
            i32::from_le_bytes(hero[HERO_FACE + FACE_SPRITE..][..4].try_into().unwrap()),
            77
        );
        assert_eq!(i32::from_le_bytes(buf[..4].try_into().unwrap()), 3);
        // Again: the old references (2) are dropped, two new ones added.
        // SAFETY: as above.
        assert!(unsafe { set_hero_face(h, f.as_ptr() as usize) });
        assert_eq!(i32::from_le_bytes(buf[..4].try_into().unwrap()), 3);
    }
}
