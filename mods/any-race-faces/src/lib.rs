//! `any-race-faces`: every portrait for every race at character creation
//! (backlog.md section 10 `custom-portraits` part (a); research.md
//! "custom-portraits"; docs/plan/lanes/portraits.md).
//!
//! A data patch: each `hero_faces` entry of `def/def.txt` lists the races
//! that may use it (`race = "human elk"`; the first word is the face's own
//! race). The patch appends every missing race to each list, after the
//! existing ones, so a race's own faces stay first in the creator's list
//! (the game lists faces whose first race matches before the others). The
//! patch is built at start from the installed `def/def.txt`, so faces an
//! update adds are covered too; an `expect` on each old value turns it off if
//! anything else changed the list first.
//!
//! The creator's random face (a race change, a new hero) picks from the same
//! list, so with the wider lists it would mostly roll other races' faces. Two
//! optional detours keep it vanilla: while the random-face function runs,
//! the face list it asks for is cut down to the race's own faces (if any),
//! leaving out the player's own pictures from `custom-portraits` too.
//!
//! Saves keep the game's own face names, so they load the same without the
//! mod; a hero keeps whatever face was picked.

use std::path::Path;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

use dft::{Doc, Key, Value};
use uk_qol_runtime::game;
use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "any-race-faces";
/// The document holding `hero_faces` (`base/def_def.txt.rfile`).
const DEF_FILE: &str = "def/def.txt";
const DEF_RFILE: &str = "def_def.txt.rfile";

/// The game's races, in enum order (Constants.h; `horemount` is the
/// Stoneborn).
pub const RACES: [&str; 6] = ["human", "dwarf", "elk", "horemount", "raven", "slugman"];

/// `race` with every missing race appended in enum order, or `None` when it
/// already lists them all. Words are compared case-insensitively, like the
/// game's race parser; the existing words keep their order and spelling.
pub fn widened(race: &str) -> Option<String> {
    let have: Vec<String> = race
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    if have.is_empty() {
        // No race: the game allows the face for every race already.
        return None;
    }
    let missing: Vec<&str> = RACES
        .iter()
        .copied()
        .filter(|r| !have.iter().any(|h| h == r))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let mut out = race.trim_end().to_owned();
    for m in missing {
        out.push(' ');
        out.push_str(m);
    }
    Some(out)
}

/// A string field of a table entry.
fn str_field(doc: &Doc, fields: &[dft::Entry], name: &str) -> Option<String> {
    fields.iter().find_map(|e| match (e.key, &e.value) {
        (Key::Name(n), Value::Str(s)) if doc.str(n) == name => Some(doc.str(*s)),
        _ => None,
    })
}

/// The patch for `def/def.txt` as it is in `doc`: for every `hero_faces`
/// entry with a `sprite` and a `race` that lacks a race, an `expect` on the
/// old value and a `set` of the widened one. `None` if there's nothing to do
/// or the list isn't there.
pub fn patch_for(doc: &Doc) -> Option<PatchText> {
    let faces = doc.root.iter().find_map(|e| match (e.key, &e.value) {
        (Key::Name(n), Value::Table(t)) if doc.str(n) == "hero_faces" => Some(t),
        _ => None,
    })?;
    let mut p = PatchText::new(DEF_FILE);
    let mut seen = std::collections::BTreeSet::new();
    for face in faces {
        let Value::Table(fields) = &face.value else {
            continue;
        };
        let (Some(sprite), Some(race)) = (
            str_field(doc, fields, "sprite"),
            str_field(doc, fields, "race"),
        ) else {
            continue;
        };
        // A selector must match exactly one entry; skip duplicates and names
        // a selector can't hold.
        if !seen.insert(sprite.clone())
            || sprite.is_empty()
            || !sprite
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            continue;
        }
        let Some(wide) = widened(&race) else {
            continue;
        };
        let path = format!("hero_faces[sprite={sprite}].race");
        p.expect(&path, race.as_str()).set(&path, wide);
    }
    (!p.is_empty()).then_some(p)
}

/// The patch built from the install at `game_dir` (logged and empty if the
/// file can't be read).
fn patches_from(game_dir: &Path) -> Vec<(String, String)> {
    let path = game_dir.join("base").join(DEF_RFILE);
    let doc = std::fs::read(&path)
        .map_err(|e| e.to_string())
        .and_then(|b| Doc::parse(&b).map_err(|e| e.to_string()));
    match doc {
        Ok(doc) => match patch_for(&doc) {
            Some(p) => vec![("def_hero_faces.toml".into(), p.text())],
            None => Vec::new(),
        },
        Err(e) => {
            uk_qol_runtime::log(&format!("{ID}: can't read {}: {e}", path.display()));
            Vec::new()
        }
    }
}

// --- Random face: keep it within the race -----------------------------------

/// Offsets (1.0.7).
const HERO_RACE: usize = 0x90;
const LIST_COUNT: usize = 0x00;
const LIST_DATA: usize = 0x08;
const FACE_SIZE: usize = 0x40;
const FACE_PRIMARY_RACE: usize = 0x2c;
/// Faces of `custom-portraits` (`qol_portrait_<name>`): never a random pick.
const CUSTOM_PORTRAIT_PREFIX: &str = "qol_portrait_";
/// Sanity limit on the face list (95 faces in 1.0.7).
const MAX_FACES: i32 = 4096;

type FaceListFn = unsafe extern "system" fn(usize, i32) -> usize;
type RandomFaceFn = unsafe extern "system" fn(usize);

static ORIG_FACE_LIST: AtomicUsize = AtomicUsize::new(0);
static ORIG_RANDOM_FACE: AtomicUsize = AtomicUsize::new(0);
/// The race whose random face is being picked, or -1 outside the random
/// face function (the game's thread only).
static RANDOM_RACE: AtomicI32 = AtomicI32::new(-1);

/// Keeps only the entries of the face list at `list` whose primary race is
/// `race` (and that aren't `custom-portraits` pictures), if there is at
/// least one; the others are dropped from the count
/// (their strings keep one reference, a few bytes). Returns the new count.
///
/// # Safety
/// `list` must be the game's face list (count, capacity, entry pointer) on
/// the game's thread; every read is checked first.
unsafe fn keep_own_race(list: usize, race: i32) -> Option<i32> {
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
        let own: Vec<usize> = (0..n)
            .filter(|&i| {
                let e = data + i * FACE_SIZE;
                game::read::<i32>(e + FACE_PRIMARY_RACE) == Some(race)
                    && !game::read_string(e)
                        .is_some_and(|name| name.starts_with(CUSTOM_PORTRAIT_PREFIX))
            })
            .collect();
        if own.is_empty() || own.len() == n {
            return Some(n as i32);
        }
        for (k, &i) in own.iter().enumerate() {
            if k != i {
                std::ptr::copy(
                    (data + i * FACE_SIZE) as *const u8,
                    (data + k * FACE_SIZE) as *mut u8,
                    FACE_SIZE,
                );
            }
        }
        let k = own.len() as i32;
        std::ptr::write_volatile((list + LIST_COUNT) as *mut i32, k);
        Some(k)
    }
}

unsafe extern "system" fn face_list(list: usize, race: i32) -> usize {
    // SAFETY: set before the hook was enabled; the game's arguments.
    let orig: FaceListFn = unsafe { std::mem::transmute(ORIG_FACE_LIST.load(Ordering::Relaxed)) };
    let out = unsafe { orig(list, race) };
    if RANDOM_RACE.load(Ordering::Relaxed) == race && race >= 0 {
        guard::call(ID, || {
            // SAFETY: the list the game just built, on its thread.
            unsafe { keep_own_race(list, race) };
        });
    }
    out
}

unsafe extern "system" fn random_face(hero: usize) {
    let race = guard::call(ID, || {
        // SAFETY: the game's hero argument; a checked read.
        unsafe { game::read::<i32>(hero + HERO_RACE) }
    })
    .flatten()
    .filter(|r| (0..RACES.len() as i32).contains(r))
    .unwrap_or(-1);
    RANDOM_RACE.store(race, Ordering::Relaxed);
    // SAFETY: set before the hook was enabled; the game's argument.
    let orig: RandomFaceFn =
        unsafe { std::mem::transmute(ORIG_RANDOM_FACE.load(Ordering::Relaxed)) };
    unsafe { orig(hero) };
    RANDOM_RACE.store(-1, Ordering::Relaxed);
}

// --- Mod --------------------------------------------------------------------

pub struct AnyRaceFaces;

impl Mod for AnyRaceFaces {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn settings_patches(&self, _settings: &toml::Table) -> Vec<(String, String)> {
        match std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
        {
            Some(dir) => patches_from(&dir),
            None => Vec::new(),
        }
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let at = |name: &str| cx.patterns.get(name).map(|&rva| cx.base + rva as usize);
        let (Some(list), Some(random)) = (at("face_list"), at("random_face")) else {
            uk_qol_runtime::log(&format!(
                "{ID}: random-face patterns not found; a random face may be another race's"
            ));
            return Ok(());
        };
        // SAFETY: both targets are function starts (verified patterns); the
        // detours have their signatures and ABI. The trampolines are stored
        // before the host enables the hooks.
        unsafe {
            ORIG_FACE_LIST.store(
                cx.hooks
                    .detour(list, face_list as FaceListFn as usize)
                    .map_err(|e| e.to_string())?,
                Ordering::Relaxed,
            );
            ORIG_RANDOM_FACE.store(
                cx.hooks
                    .detour(random, random_face as RandomFaceFn as usize)
                    .map_err(|e| e.to_string())?,
                Ordering::Relaxed,
            );
        }
        Ok(())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(AnyRaceFaces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(manifest.enabled, "looks only: on by default");
        assert!(manifest.defaults().is_empty());
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 2);
    }

    #[test]
    fn widens_after_the_existing_races() {
        assert_eq!(
            widened("human elk").as_deref(),
            Some("human elk dwarf horemount raven slugman")
        );
        assert_eq!(
            widened("slugman").as_deref(),
            Some("slugman human dwarf elk horemount raven")
        );
        assert_eq!(widened("human dwarf elk horemount raven slugman"), None);
        assert_eq!(widened("Raven human dwarf elk horemount slugman"), None);
        assert_eq!(widened(""), None);
    }

    /// A tiny `def/def.txt` with a `hero_faces` list.
    fn doc(faces: &[(&str, Option<&str>)]) -> Doc {
        let mut d = Doc {
            version: 1,
            strings: Vec::new(),
            len_widths: Vec::new(),
            root: Vec::new(),
        };
        let mut list = Vec::new();
        for (i, (sprite, race)) in faces.iter().enumerate() {
            let mut t = vec![dft::Entry::new(
                Key::Name(d.intern("sprite")),
                Value::Str(d.intern(sprite)),
            )];
            if let Some(r) = race {
                t.push(dft::Entry::new(
                    Key::Name(d.intern("race")),
                    Value::Str(d.intern(r)),
                ));
            }
            list.push(dft::Entry::new(Key::Index(i as u32), Value::Table(t)));
        }
        let k = d.intern("hero_faces");
        d.root
            .push(dft::Entry::new(Key::Name(k), Value::Table(list)));
        d
    }

    #[test]
    fn patches_each_face_that_lacks_a_race() {
        let mut d = doc(&[
            ("face_a", Some("human")),
            ("face_b", Some("human dwarf elk horemount raven slugman")),
            ("face_c", None),
            ("face_d", Some("raven slugman")),
        ]);
        let p = patch_for(&d).unwrap();
        let patch = dft::patch::Patch::parse(&p.text()).unwrap();
        // Two faces, an expect and a set each.
        assert_eq!(patch.ops.len(), 4);
        patch.apply(&mut d).unwrap();
        assert_value(
            &d,
            "hero_faces[sprite=face_a].race",
            Some("human dwarf elk horemount raven slugman".into()),
        );
        assert_value(
            &d,
            "hero_faces[sprite=face_d].race",
            Some("raven slugman human dwarf elk horemount".into()),
        );
        assert!(
            patch_for(&doc(&[(
                "face_b",
                Some("slugman raven horemount elk dwarf human")
            )]))
            .is_none()
        );
    }

    /// With `UNDERKEEP_DIR` set: the patch built from the install applies to
    /// it, and every face then allows every race with its own race first.
    #[test]
    fn applies_to_the_install() {
        let Some(dir) = std::env::var_os("UNDERKEEP_DIR") else {
            return;
        };
        let patches = patches_from(Path::new(&dir));
        assert_eq!(patches.len(), 1, "the 1.0.7 faces need widening");
        let docs = on_install(&patches).unwrap();
        let d = &docs[0].1;
        assert_value(
            d,
            "hero_faces[sprite=face_300].race",
            Some("human dwarf elk horemount raven slugman".into()),
        );
        assert!(patch_for(d).is_none(), "nothing left to widen");
    }

    fn put<T: Copy>(buf: &mut [u8], at: usize, v: T) {
        // SAFETY: in bounds (the test's own buffer).
        unsafe { std::ptr::write_unaligned(buf.as_mut_ptr().add(at).cast::<T>(), v) };
    }

    #[test]
    fn keeps_the_races_own_faces_in_order() {
        let races: [i32; 5] = [1, 0, 1, 3, 1];
        let mut faces = vec![0u8; races.len() * FACE_SIZE];
        for (i, &r) in races.iter().enumerate() {
            put(&mut faces, i * FACE_SIZE, i as u64 + 100);
            put(&mut faces, i * FACE_SIZE + FACE_PRIMARY_RACE, r);
        }
        let mut list = vec![0u8; 0x10];
        put(&mut list, LIST_COUNT, races.len() as i32);
        put(&mut list, LIST_DATA, faces.as_ptr() as usize);
        let l = list.as_mut_ptr() as usize;
        // SAFETY: the fake list is laid out like the game's.
        assert_eq!(unsafe { keep_own_race(l, 1) }, Some(3));
        let tag = |i: usize| u64::from_le_bytes(faces[i * FACE_SIZE..][..8].try_into().unwrap());
        assert_eq!([tag(0), tag(1), tag(2)], [100, 102, 104]);
        // No face of the race: the list stays whole.
        put(&mut list, LIST_COUNT, 3i32);
        // SAFETY: as above.
        assert_eq!(unsafe { keep_own_race(l, 5) }, Some(3));
    }
}
