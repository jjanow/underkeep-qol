//! `custom-portraits`: the player's own portrait pictures for heroes
//! (backlog.md section 10 `custom-portraits` part (b); research.md
//! "custom-portraits"; docs/plan/lanes/portraits.md).
//!
//! - **Folder:** `uk_qol/portraits/*.png` in the game folder, read at start
//!   ([`files`]). Each picture becomes a face `qol_portrait_<name>` in the
//!   game's `hero_faces` list (a data patch, every race; first race human,
//!   so it sits among the human faces under Humans, at the end elsewhere), so the creator offers it like the game's own.
//! - **Pictures:** on the first frames, each picture is made into a game
//!   texture and a sprite (a copy of one of the game's face sprites, so it
//!   has the same size on screen) by `runtime::texture`, and put in the
//!   resource proxies the face list made for those names when it loaded.
//!   From then on the game draws them wherever it draws a face: creator,
//!   HUD, character sheet. `<name>_blink.png` is the blink; without one the
//!   face doesn't blink.
//! - **Saves stay vanilla:** the hero writer is detoured so `face_name` in a
//!   save is always one of the game's faces (the hero's earlier face, or the
//!   first plain face of the race); the picture's name goes in the mod's
//!   sidecar and is put back on load. Without the mod, or without the
//!   picture, the hero shows the game's face, never a blank one.
//! - **Random faces** (a race change, "Random Party") never pick a picture
//!   ([`random`]).
//! - **Existing heroes:** the menu lists the party; each hero can take any
//!   picture or go back to the game's face.

pub mod face;
pub mod files;
pub mod random;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use uk_qol_runtime::game;
use uk_qol_runtime::guard;
use uk_qol_runtime::host::{FrameCtx, LoadCtx, Mod, ModSaveState};
use uk_qol_runtime::savehook;
use uk_qol_runtime::texture::Resources;

use face::{Face, Table};
use files::{BLINK, Portrait, face_name, stem_of};

const ID: &str = "custom-portraits";
/// Folder in `uk_qol/`.
const FOLDER: &str = "portraits";

/// What the folder gave at start.
static FOLDER_STATE: Mutex<Option<files::Folder>> = Mutex::new(None);
/// The game's tables and functions (set in `on_load`).
static GAME: Mutex<Option<Game>> = Mutex::new(None);
/// Per hero key: the game face written to saves while the hero shows a
/// picture (`fallback`), and a picture the sidecar names that isn't there
/// now (`pending`), kept for the next save.
static HEROES: Mutex<BTreeMap<String, HeroState>> = Mutex::new(BTreeMap::new());
/// Stems of the pictures registered in the game.
static REGISTERED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static REGISTER_DONE: AtomicBool = AtomicBool::new(false);
/// Bytes of fallback names handed to the save writer as literals.
static LITERALS: Mutex<BTreeMap<String, &'static [u8]>> = Mutex::new(BTreeMap::new());

static ORIG_WRITE: AtomicUsize = AtomicUsize::new(0);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Copy, Debug, Default)]
struct Game {
    res: Resources,
    table: Table,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct HeroState {
    fallback: Option<String>,
    /// A picture from the sidecar that isn't available now.
    pending: Option<String>,
}

/// Sidecar keys.
const KEY_PORTRAIT: &str = "portrait";
const KEY_FALLBACK: &str = "fallback";

/// The game face to write for the hero at `hero` (key `key`) instead of a
/// picture: the remembered one if it's still in the table, else the default
/// of the hero's race.
///
/// # Safety
/// `hero` must be a hero struct; the game's thread.
unsafe fn fallback_for(faces: &[Face], hero: usize, key: Option<&str>) -> Option<String> {
    if let Some(k) = key
        && let Some(f) = lock(&HEROES).get(k).and_then(|s| s.fallback.clone())
        && faces
            .iter()
            .any(|x| x.name == f && stem_of(&x.name).is_none())
    {
        return Some(f);
    }
    // SAFETY: forwarded.
    let race = unsafe { face::hero_race(hero) }.unwrap_or(0);
    face::default_fallback(faces, race).map(|f| f.name.clone())
}

/// `bytes` of `name` that live for the rest of the process.
fn literal(name: &str) -> &'static [u8] {
    let mut all = lock(&LITERALS);
    let bytes: &&'static [u8] = all
        .entry(name.to_owned())
        .or_insert_with(|| Box::leak(name.as_bytes().to_vec().into_boxed_slice()));
    bytes
}

type HeroWriteFn = unsafe extern "system" fn(usize, usize);

/// The hero writer: writes a game face's name in place of a picture's.
unsafe extern "system" fn hero_write(hero: usize, writer: usize) {
    // The String to put at hero+0x30 for the write, if any.
    let swap = guard::call(ID, || {
        // SAFETY: the game's hero argument, on its thread; checked reads.
        unsafe {
            let name = face::hero_face_name(hero)?;
            stem_of(&name)?;
            let game = (*lock(&GAME))?;
            let faces = game.table.faces();
            let key = savehook::hero_key(hero);
            let fb = fallback_for(&faces, hero, key.as_deref())?;
            Some(uk_qol_runtime::texture::static_string(literal(&fb)))
        }
    })
    .flatten();
    // SAFETY: set before the hook was enabled; the game's arguments.
    let orig: HeroWriteFn = unsafe { std::mem::transmute(ORIG_WRITE.load(Ordering::Relaxed)) };
    let Some(s) = swap else {
        unsafe { orig(hero, writer) };
        return;
    };
    let at = (hero + face::HERO_FACE_NAME) as *mut [u64; 3];
    // SAFETY: the hero's face_name String (read above); swapped for a
    // literal for the call and put back right after, on the game's thread.
    unsafe {
        let saved = std::ptr::read_unaligned(at);
        std::ptr::write_unaligned(at, s);
        orig(hero, writer);
        std::ptr::write_unaligned(at, saved);
    }
}

/// Makes the textures and sprites of the folder's pictures, once a face
/// sprite of the game (the template) is loaded. Returns true when done.
///
/// # Safety
/// Render thread with the game's GL context current (`on_frame`).
unsafe fn register(game: &Game, portraits: &[Portrait]) -> bool {
    // SAFETY: the game's tables and functions, on its thread.
    unsafe {
        let faces = game.table.faces();
        let Some(template) = faces
            .iter()
            .filter(|f| stem_of(&f.name).is_none())
            .find(|f| game.res.object(f.sprite).is_some_and(|o| o != 0))
        else {
            return false;
        };
        let mut done = lock(&REGISTERED);
        for p in portraits {
            if done.contains(&p.stem) {
                continue;
            }
            let name = p.face();
            let made = (|| {
                let tex = game
                    .res
                    .register_texture(&format!("{name}.qol_texture"), &p.image)?;
                let sprite = game.res.sprite_from(template.sprite, tex)?;
                game.res.register_sprite(&name, sprite)?;
                let blink = match &p.blink {
                    Some(img) => {
                        let t = game
                            .res
                            .register_texture(&format!("{name}{BLINK}.qol_texture"), img)?;
                        game.res.sprite_from(template.sprite, t)?
                    }
                    None => sprite,
                };
                game.res.register_sprite(&format!("{name}{BLINK}"), blink)?;
                Some(())
            })();
            match made {
                Some(()) => uk_qol_runtime::log(&format!(
                    "{ID}: {}.png ({}x{}) is face {name}",
                    p.stem, p.image.width, p.image.height
                )),
                None => uk_qol_runtime::log(&format!(
                    "{ID}: {}.png: couldn't make its texture or sprite",
                    p.stem
                )),
            }
            done.push(p.stem.clone());
        }
        true
    }
}

/// Whether picture `stem` is in the game (registered and in the table).
fn available(stem: &str) -> bool {
    lock(&REGISTERED).iter().any(|s| s == stem)
}

/// Gives the hero at `hero` the face named `name` from the table.
///
/// # Safety
/// The game's thread; `hero` a hero struct.
unsafe fn give_face(game: &Game, hero: usize, name: &str) -> bool {
    // SAFETY: forwarded.
    unsafe {
        game.table
            .faces()
            .iter()
            .find(|f| f.name == name)
            .is_some_and(|f| face::set_hero_face(hero, f.addr))
    }
}

pub struct CustomPortraits;

impl Mod for CustomPortraits {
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
        let Some(dir) = uk_qol_runtime::data_dir().map(|d| d.join(FOLDER)) else {
            return Vec::new();
        };
        let folder = files::read_folder(&dir);
        uk_qol_runtime::log(&format!(
            "{ID}: {} picture(s) in {}",
            folder.portraits.len(),
            dir.display()
        ));
        for p in &folder.problems {
            uk_qol_runtime::log(&format!("{ID}: {p}"));
        }
        let patch = files::patch(&folder.portraits);
        *lock(&FOLDER_STATE) = Some(folder);
        patch.into_iter().collect()
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let at = |name: &str| {
            cx.patterns
                .get(name)
                .map(|&rva| cx.base + rva as usize)
                .ok_or_else(|| format!("pattern {name} not resolved"))
        };
        let table_ref = at("proxy_table_rva")?;
        // SAFETY: the matched instruction's 32-bit displacement in the
        // mapped exe (a checked read).
        let table_rva = unsafe { game::read::<u32>(table_ref) }.ok_or("proxy table unreadable")?;
        let game = Game {
            res: Resources {
                resource_get: at("resource_get")?,
                proxies: cx.base + table_rva as usize,
                create_texture: at("create_texture")?,
            },
            table: Table {
                ptr_global: at("face_table")?,
                count_global: at("face_count")?,
            },
        };
        let write = at("hero_write")?;
        let rnd = (
            cx.patterns.get("face_list").map(|&r| cx.base + r as usize),
            cx.patterns
                .get("random_face")
                .map(|&r| cx.base + r as usize),
        );
        *lock(&GAME) = Some(game);
        // SAFETY: the target is the function start (verified pattern); the
        // detour has its signature and ABI. The trampoline is stored before
        // the host enables the hook.
        unsafe {
            ORIG_WRITE.store(
                cx.hooks
                    .detour(write, hero_write as HeroWriteFn as usize)
                    .map_err(|e| e.to_string())?,
                Ordering::Relaxed,
            );
        }
        match rnd {
            // SAFETY: function starts (verified patterns) with these
            // signatures; trampolines stored before the hooks go live.
            (Some(list), Some(pick)) => unsafe {
                random::ORIG_FACE_LIST.store(
                    cx.hooks
                        .detour(list, random::face_list as random::FaceListFn as usize)
                        .map_err(|e| e.to_string())?,
                    Ordering::Relaxed,
                );
                random::ORIG_RANDOM_FACE.store(
                    cx.hooks
                        .detour(pick, random::random_face as random::RandomFaceFn as usize)
                        .map_err(|e| e.to_string())?,
                    Ordering::Relaxed,
                );
            },
            _ => uk_qol_runtime::log(&format!(
                "{ID}: random-face patterns not found; a random face may be a picture"
            )),
        }
        Ok(())
    }

    fn on_unload(&mut self) {
        // Without the writer detour a picture's name would reach the next
        // save: give those heroes their game face now.
        let Some(game) = *lock(&GAME) else { return };
        for h in savehook::party_heroes() {
            // SAFETY: the party's heroes, on the game's thread.
            unsafe {
                if face::hero_face_name(h.ptr).is_some_and(|n| stem_of(&n).is_some()) {
                    let faces = game.table.faces();
                    if let Some(fb) = fallback_for(&faces, h.ptr, Some(&h.key)) {
                        give_face(&game, h.ptr, &fb);
                    }
                }
            }
        }
    }

    fn on_frame(&mut self, _cx: &mut FrameCtx) {
        if REGISTER_DONE.load(Ordering::Relaxed) {
            return;
        }
        let Some(game) = *lock(&GAME) else { return };
        let folder = lock(&FOLDER_STATE);
        let Some(folder) = folder.as_ref() else {
            REGISTER_DONE.store(true, Ordering::Relaxed);
            return;
        };
        if folder.portraits.is_empty() {
            REGISTER_DONE.store(true, Ordering::Relaxed);
            return;
        }
        // SAFETY: on_frame runs on the render thread, GL context current,
        // outside the overlay's state save.
        if unsafe { register(&game, &folder.portraits) } {
            REGISTER_DONE.store(true, Ordering::Relaxed);
        }
    }

    fn on_save(&mut self, state: &mut ModSaveState) {
        state.heroes.clear();
        let Some(game) = *lock(&GAME) else { return };
        // SAFETY: on the game's thread right after the save.
        let faces = unsafe { game.table.faces() };
        let mut heroes = lock(&HEROES);
        for h in savehook::party_heroes() {
            // SAFETY: as above.
            let name = unsafe { face::hero_face_name(h.ptr) };
            let entry = heroes.entry(h.key.clone()).or_default();
            let portrait = match name.as_deref().and_then(stem_of) {
                Some(stem) => {
                    entry.pending = None;
                    Some(stem.to_owned())
                }
                None => entry.pending.clone(),
            };
            let Some(portrait) = portrait else { continue };
            if entry.fallback.is_none() {
                // SAFETY: as above.
                entry.fallback = unsafe { fallback_for_default(&faces, h.ptr) };
            }
            let mut t = toml::Table::new();
            t.insert(KEY_PORTRAIT.into(), portrait.into());
            if let Some(fb) = &entry.fallback {
                t.insert(KEY_FALLBACK.into(), fb.clone().into());
            }
            state.heroes.insert(h.key, t);
        }
    }

    fn on_load_save(&mut self, state: &ModSaveState) {
        let mut heroes = lock(&HEROES);
        heroes.clear();
        let Some(game) = *lock(&GAME) else { return };
        for h in savehook::party_heroes() {
            let Some(t) = state.heroes.get(&h.key) else {
                continue;
            };
            let Some(stem) = t.get(KEY_PORTRAIT).and_then(toml::Value::as_str) else {
                continue;
            };
            let fallback = t
                .get(KEY_FALLBACK)
                .and_then(toml::Value::as_str)
                .map(str::to_owned);
            let in_table = {
                // SAFETY: on the game's thread right after the load.
                let faces = unsafe { game.table.faces() };
                faces.iter().any(|f| f.name == face_name(stem))
            };
            // SAFETY: as above.
            let given = in_table && unsafe { give_face(&game, h.ptr, &face_name(stem)) };
            if !given {
                uk_qol_runtime::log(&format!(
                    "{ID}: {}: picture {stem}.png isn't there; the game's face stays",
                    h.key
                ));
            }
            heroes.insert(
                h.key.clone(),
                HeroState {
                    fallback,
                    pending: (!given).then(|| stem.to_owned()),
                },
            );
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let folder = lock(&FOLDER_STATE).clone().unwrap_or_default();
        let dir = uk_qol_runtime::data_dir()
            .map(|d| d.join(FOLDER).display().to_string())
            .unwrap_or_default();
        ui.label(format!(
            "Pictures: {} from {dir} (PNG, 60x70 pixels; read when the game starts).",
            folder.portraits.len()
        ));
        for p in &folder.problems {
            ui.label(p);
        }
        let Some(game) = *lock(&GAME) else { return };
        let heroes = savehook::party_heroes();
        if heroes.is_empty() || folder.portraits.is_empty() {
            return;
        }
        ui.separator();
        for h in heroes {
            // SAFETY: the party's heroes, read on the game's thread (the
            // overlay draws there).
            let current = unsafe { face::hero_face_name(h.ptr) }.unwrap_or_default();
            let shown = stem_of(&current).unwrap_or("(game face)").to_owned();
            let mut pick: Option<Option<String>> = None;
            ui.horizontal(|ui| {
                ui.label(h.key.split_once(':').map_or(h.key.as_str(), |(_, n)| n));
                egui::ComboBox::from_id_salt(("qol_portrait", h.index))
                    .selected_text(&shown)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(stem_of(&current).is_none(), "(game face)")
                            .clicked()
                        {
                            pick = Some(None);
                        }
                        for p in &folder.portraits {
                            if available(&p.stem)
                                && ui.selectable_label(shown == p.stem, &p.stem).clicked()
                            {
                                pick = Some(Some(p.stem.clone()));
                            }
                        }
                    });
            });
            match pick {
                Some(Some(stem)) => {
                    let mut all = lock(&HEROES);
                    let st = all.entry(h.key.clone()).or_default();
                    if stem_of(&current).is_none() && !current.is_empty() {
                        // Its own face is what saves keep.
                        st.fallback = Some(current.clone());
                    }
                    st.pending = None;
                    drop(all);
                    // SAFETY: as above.
                    unsafe { give_face(&game, h.ptr, &face_name(&stem)) };
                }
                Some(None) => {
                    // SAFETY: as above.
                    let faces = unsafe { game.table.faces() };
                    if let Some(fb) = unsafe { fallback_for(&faces, h.ptr, Some(&h.key)) } {
                        unsafe { give_face(&game, h.ptr, &fb) };
                    }
                    lock(&HEROES).remove(&h.key);
                }
                None => {}
            }
        }
    }
}

/// [`fallback_for`] without a remembered face.
///
/// # Safety
/// As for [`fallback_for`].
unsafe fn fallback_for_default(faces: &[Face], hero: usize) -> Option<String> {
    // SAFETY: forwarded.
    let race = unsafe { face::hero_race(hero) }.unwrap_or(0);
    face::default_fallback(faces, race).map(|f| f.name.clone())
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(CustomPortraits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(manifest.enabled, "looks only, nothing without pictures: on");
        assert!(manifest.defaults().is_empty());
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 8);
    }

    #[test]
    fn literals_are_kept() {
        let a = literal("face_300");
        let b = literal("face_300");
        assert_eq!(a.as_ptr(), b.as_ptr());
        assert_eq!(a, b"face_300");
    }
}
