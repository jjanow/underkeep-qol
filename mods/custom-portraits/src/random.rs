//! Random faces stay the game's own: the creator's random face (a race
//! change, "Random Party") picks from the face list of the hero's race,
//! which holds the player's pictures too (they allow every race). While the
//! random-face function runs, the list it asks for is cut down to the
//! game's faces (if any are left).
//!
//! - Face list for a race 0x140171890 `(FaceList* out, int race) -> out`:
//!   out +0x00 count (i32), +0x08 the 0x40-byte HeroFaceDef entries (name
//!   String at +0x00). Callers: the creator's face grid 0x1401c12d0 and the
//!   random face below.
//! - Random face 0x140187730 `(Hero*)`.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use uk_qol_runtime::game;
use uk_qol_runtime::guard;

use crate::files::PREFIX;

const LIST_COUNT: usize = 0x00;
const LIST_DATA: usize = 0x08;
const FACE_SIZE: usize = 0x40;
/// Sanity limit on the face list.
const MAX_FACES: i32 = 4096;

pub type FaceListFn = unsafe extern "system" fn(usize, i32) -> usize;
pub type RandomFaceFn = unsafe extern "system" fn(usize);

pub static ORIG_FACE_LIST: AtomicUsize = AtomicUsize::new(0);
pub static ORIG_RANDOM_FACE: AtomicUsize = AtomicUsize::new(0);
/// Set while the random-face function runs (the game's thread only).
static IN_RANDOM: AtomicBool = AtomicBool::new(false);

/// Drops the player's pictures from the face list at `list`, keeping the
/// order of the rest, unless nothing would be left. The dropped entries'
/// strings keep one reference (a few bytes). Returns the new count.
///
/// # Safety
/// `list` must be the game's face list on the game's thread; reads are
/// checked first.
pub unsafe fn drop_pictures(list: usize) -> Option<i32> {
    // SAFETY: checked reads and writes of the list the game just filled.
    unsafe {
        let n = game::read::<i32>(list + LIST_COUNT)?;
        if !(1..=MAX_FACES).contains(&n) {
            return None;
        }
        let data = game::read::<usize>(list + LIST_DATA)?;
        let n = n as usize;
        if data == 0 || !game::readable(data, n * FACE_SIZE) {
            return None;
        }
        let keep: Vec<usize> = (0..n)
            .filter(|&i| {
                !game::read_string(data + i * FACE_SIZE).is_some_and(|s| s.starts_with(PREFIX))
            })
            .collect();
        if keep.is_empty() || keep.len() == n {
            return Some(n as i32);
        }
        for (k, &i) in keep.iter().enumerate() {
            if k != i {
                std::ptr::copy(
                    (data + i * FACE_SIZE) as *const u8,
                    (data + k * FACE_SIZE) as *mut u8,
                    FACE_SIZE,
                );
            }
        }
        let k = keep.len() as i32;
        std::ptr::write_volatile((list + LIST_COUNT) as *mut i32, k);
        Some(k)
    }
}

/// Detour of the face list for a race.
///
/// # Safety
/// Called by the game in place of the original, with its arguments.
pub unsafe extern "system" fn face_list(list: usize, race: i32) -> usize {
    // SAFETY: set before the hook was enabled; the game's arguments.
    let orig: FaceListFn = unsafe { std::mem::transmute(ORIG_FACE_LIST.load(Ordering::Relaxed)) };
    let out = unsafe { orig(list, race) };
    if IN_RANDOM.load(Ordering::Relaxed) {
        guard::call(crate::ID, || {
            // SAFETY: the list the game just built, on its thread.
            unsafe { drop_pictures(list) };
        });
    }
    out
}

/// Detour of the random face.
///
/// # Safety
/// Called by the game in place of the original, with its argument.
pub unsafe extern "system" fn random_face(hero: usize) {
    IN_RANDOM.store(true, Ordering::Relaxed);
    // SAFETY: set before the hook was enabled; the game's argument.
    let orig: RandomFaceFn =
        unsafe { std::mem::transmute(ORIG_RANDOM_FACE.load(Ordering::Relaxed)) };
    unsafe { orig(hero) };
    IN_RANDOM.store(false, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_only_the_pictures() {
        let names: [&[u8]; 4] = [b"face_a", b"qol_portrait_x", b"face_b", b"qol_portrait_y"];
        let mut faces = vec![0u8; names.len() * FACE_SIZE];
        for (i, n) in names.iter().enumerate() {
            let e = i * FACE_SIZE;
            faces[e + 8..e + 16].copy_from_slice(&(n.as_ptr() as u64).to_le_bytes());
            faces[e + 16..e + 20].copy_from_slice(&(n.len() as i32).to_le_bytes());
        }
        let mut list = vec![0u8; 0x10];
        list[0..4].copy_from_slice(&4i32.to_le_bytes());
        list[8..16].copy_from_slice(&(faces.as_ptr() as u64).to_le_bytes());
        let l = list.as_mut_ptr() as usize;
        // SAFETY: the fake list is laid out like the game's.
        assert_eq!(unsafe { drop_pictures(l) }, Some(2));
        // SAFETY: as above.
        let second = unsafe { game::read_string(faces.as_ptr() as usize + FACE_SIZE) };
        assert_eq!(second.as_deref(), Some("face_b"));
        // Only pictures: the list stays whole.
        list[0..4].copy_from_slice(&1i32.to_le_bytes());
        list[8..16].copy_from_slice(&(faces.as_ptr() as u64 + FACE_SIZE as u64 * 3).to_le_bytes());
        // SAFETY: as above.
        assert_eq!(unsafe { drop_pictures(l) }, Some(1));
    }
}
