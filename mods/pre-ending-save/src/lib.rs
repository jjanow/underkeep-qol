//! `pre-ending-save`: extra saves the player can load to keep exploring
//! (backlog.md section 10 `post-game`; the user's decision: separate save
//! copies, no true post-game): one written just before an ending, and one
//! just before the Tower's point of no return.
//!
//! # Before the point of no return
//! Meeting the wizard on Tower Level 5 (and, on one path, defeating him)
//! runs `set_global_int open_underkeep_main_door 1`; from then on Tower
//! Level 1's door to the outside closes whenever that level loads (its
//! `on_spawn` checks the global). The script command (MazeObject::
//! ExecuteCommand case 0x7f, 0x1401ca5f0 in 1.0.7) stores the value with
//! DefTable_SetInt 0x1400fb250 on the global-variables table (save
//! manager + 8). The mod detours DefTable_SetInt; for that table and that
//! name, with a non-zero value while the global is still 0, it writes
//! [`PNR_FILE`] before the value is stored, so the copy still has the door
//! open. The copy is taken inside the wizard's dialogue: the meeting is
//! used up in it (it doesn't start again), so the copy is for exploring,
//! not for finishing the game.
//!
//! # Before the ending
//!
//! The endings are the encounter-script command `game_end <ending>`, which
//! calls GameEnd (`game_end` pattern). GameEnd first tears the game down,
//! so the detour saves before calling it, the way the game's own save paths
//! do: SaveState_Build fills the save table with the game in play, then
//! SaveGame_Write (the runtime's core pattern, through its detour, so the
//! mods' sidecar is written too) writes it to the file
//! [`SAVE_FILE`] with the custom name from the settings.
//!
//! The save list: the Load Game menu lists every Steam Cloud file named
//! `save_*` with no extension (0x1401c3970 in 1.0.7); `save_quick` and
//! `save_auto` get their own labels, the rest are player saves showing the
//! custom name. The "new save" slot counter reads the number after `save_`
//! of those, which is 0 for [`SAVE_FILE`], so it never takes a numbered
//! slot. The list is read once and cached (its "listed" flag at
//! save table + 0x20); the mod clears that flag after writing, so the next
//! menu that shows the list reads it again.
//!
//! Nothing writes into the game's own slots: the file name is fixed and
//! is none of `save_<number>`, `save_quick`, `save_auto`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::{corehooks, game, guard};

const ID: &str = "pre-ending-save";

/// The save's file name (NUL-terminated for the game's `String`).
const SAVE_FILE: &str = "save_before_ending\0";

/// Default of the `save_name` setting.
const DEFAULT_NAME: &str = "Before the ending";

/// The point-of-no-return copy's file name.
const PNR_FILE: &str = "save_before_point_of_no_return\0";

/// Default of the `pnr_name` setting.
const DEFAULT_PNR_NAME: &str = "Before the Tower";

/// The global the wizard meeting sets (Tower Level 1's door closes on it).
const PNR_GLOBAL: &str = "open_underkeep_main_door";

/// Offset of the global-variables table pointer in the save manager.
const GVARS: usize = 0x08;

/// Offset of the save list's "listed" flag (byte) in the save manager,
/// which starts with the save table pointer.
const LISTED_FLAG: usize = 0x20;

/// A DefTable key: the game's `String` plus its hash at +0x18.
#[repr(C)]
struct Key {
    buf: *mut i32,
    data: *const u8,
    len: i32,
    _pad: u32,
    hash: u32,
    _pad2: u32,
}

/// The game's `String`: a reference-counted buffer (null for literals), the
/// bytes and their length (the padding covers what callees may assume).
#[repr(C)]
struct GString {
    buf: *mut i32,
    data: *const u8,
    len: i32,
    _pad: [u32; 3],
}

impl GString {
    /// A literal over `s`, which must end in a NUL and outlive the String.
    fn literal(s: &[u8]) -> GString {
        let text = s.strip_suffix(b"\0").unwrap_or(s);
        GString {
            buf: std::ptr::null_mut(),
            data: s.as_ptr(),
            len: text.len() as i32,
            _pad: [0; 3],
        }
    }
}

type GameEndFn = unsafe extern "system" fn(usize);
type SetIntFn = unsafe extern "system" fn(usize, usize, i32);
type GetIntFn = unsafe extern "system" fn(usize, *mut Key, *mut i32) -> u8;
type BuildFn = unsafe extern "system" fn();
type WriteFn = unsafe extern "system" fn(usize, *const GString, *const GString) -> u8;

static ORIG_GAME_END: AtomicUsize = AtomicUsize::new(0);
static BUILD: AtomicUsize = AtomicUsize::new(0);
static WRITE: AtomicUsize = AtomicUsize::new(0);
static TABLE: AtomicUsize = AtomicUsize::new(0);
static ORIG_SET_INT: AtomicUsize = AtomicUsize::new(0);
static GET_INT: AtomicUsize = AtomicUsize::new(0);
/// The point-of-no-return copy is on (setting `pnr_save`).
static PNR_ON: AtomicBool = AtomicBool::new(true);
/// Set while the mod saves: the save's own DefTable writes pass through.
static BUSY: AtomicBool = AtomicBool::new(false);

/// The custom names, NUL-terminated (from the settings).
static NAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static PNR_NAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// `name` as the bytes the game gets: trimmed, at most 60 bytes (cut on a
/// character boundary), no NULs, the default when empty; NUL-terminated.
fn name_bytes(name: &str, default: &str) -> Vec<u8> {
    let mut s: String = name.trim().chars().filter(|&c| c != '\0').collect();
    if s.is_empty() {
        s = default.to_owned();
    }
    let mut end = s.len().min(60);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut v = s.as_bytes()[..end].to_vec();
    v.push(0);
    v
}

fn set_names(settings: &toml::Table) {
    let get = |k: &str, d: &str| {
        name_bytes(
            settings.get(k).and_then(toml::Value::as_str).unwrap_or(d),
            d,
        )
    };
    *NAME.lock().unwrap_or_else(|e| e.into_inner()) = get("save_name", DEFAULT_NAME);
    *PNR_NAME.lock().unwrap_or_else(|e| e.into_inner()) = get("pnr_name", DEFAULT_PNR_NAME);
    PNR_ON.store(
        settings
            .get("pnr_save")
            .and_then(toml::Value::as_bool)
            .unwrap_or(true),
        Ordering::Relaxed,
    );
}

/// Writes the game in play to `file` (NUL-terminated) with the custom name
/// `name` (NUL-terminated), the way the game's own save paths do. `why`
/// goes into the log line. Runs on the game thread.
fn write_copy(file: &str, name: &[u8], why: &str) {
    let table = TABLE.load(Ordering::Acquire);
    // SAFETY: the resolved global; read is checked.
    if table == 0 || unsafe { game::read::<usize>(table) }.unwrap_or(0) == 0 {
        uk_qol_runtime::log(&format!(
            "{ID}: {why}: no game in play to save; nothing written"
        ));
        return;
    }
    let file_s = GString::literal(file.as_bytes());
    let custom = GString::literal(name);
    BUSY.store(true, Ordering::Relaxed);
    // SAFETY: both resolved from patterns at load; the game's own save
    // paths make exactly these calls on this thread (build, then write the
    // table at `table` to a file name with a custom name).
    let ok = unsafe {
        let build: BuildFn = std::mem::transmute(BUILD.load(Ordering::Acquire));
        let write: WriteFn = std::mem::transmute(WRITE.load(Ordering::Acquire));
        build();
        write(table, &file_s, &custom)
    };
    BUSY.store(false, Ordering::Relaxed);
    let file = file.trim_end_matches('\0');
    if ok != 0 {
        // SAFETY: a byte of the save manager global (the resolved address
        // plus a fixed offset); the game rebuilds the list when it's 0.
        unsafe { *((table + LISTED_FLAG) as *mut u8) = 0 };
        uk_qol_runtime::log(&format!(
            "{ID}: {why}: saved \"{}\" as {file}",
            String::from_utf8_lossy(name.strip_suffix(b"\0").unwrap_or(name))
        ));
    } else {
        uk_qol_runtime::log(&format!("{ID}: {why}: the game couldn't write {file}"));
    }
}

fn current_name(names: &Mutex<Vec<u8>>, default: &str) -> Vec<u8> {
    let n = names.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if n.is_empty() {
        name_bytes(default, default)
    } else {
        n
    }
}

/// The ending copy. Runs inside GameEnd's detour, before the game is torn
/// down.
fn save_copy(ending: usize) {
    // SAFETY: the game's `const String*` argument; reads are checked.
    let ending = unsafe { game::read_string(ending) }.unwrap_or_default();
    write_copy(
        SAVE_FILE,
        &current_name(&NAME, DEFAULT_NAME),
        &format!("ending {ending}"),
    );
}

/// Whether a DefTable_SetInt call is the point of no return: the global
/// table, [`PNR_GLOBAL`], a non-zero value, the global not yet set.
///
/// # Safety
/// `table` and `key` are DefTable_SetInt's arguments.
unsafe fn is_pnr(table: usize, key: usize, value: i32) -> bool {
    if value == 0 || BUSY.load(Ordering::Relaxed) || !PNR_ON.load(Ordering::Relaxed) {
        return false;
    }
    let manager = TABLE.load(Ordering::Acquire);
    // SAFETY: the resolved global; reads are checked.
    unsafe {
        if manager == 0 || game::read::<usize>(manager + GVARS) != Some(table) || table == 0 {
            return false;
        }
        if game::read_string(key).as_deref() != Some(PNR_GLOBAL) {
            return false;
        }
        // The current value: a key of our own over the same bytes and hash
        // (DefTable_GetInt clears the key it's given).
        let Some(data) = game::read::<usize>(key + 8) else {
            return false;
        };
        let Some(hash) = game::read::<u32>(key + 0x18) else {
            return false;
        };
        let mut k = Key {
            buf: std::ptr::null_mut(),
            data: data as *const u8,
            len: PNR_GLOBAL.len() as i32,
            _pad: 0,
            hash,
            _pad2: 0,
        };
        let mut cur = 0i32;
        let get: GetIntFn = std::mem::transmute(GET_INT.load(Ordering::Acquire));
        let found = get(table, &mut k, &mut cur) != 0;
        !found || cur == 0
    }
}

extern "system" fn set_int(table: usize, key: usize, value: i32) {
    // SAFETY: the trampoline of DefTable_SetInt, set before the hook went in.
    let orig: SetIntFn = unsafe { std::mem::transmute(ORIG_SET_INT.load(Ordering::Acquire)) };
    // Cheap check first: this function is called for every int the game
    // stores in any table.
    let manager = TABLE.load(Ordering::Relaxed);
    if manager != 0 && !BUSY.load(Ordering::Relaxed) {
        let _ = guard::call(ID, || {
            // SAFETY: forwarded arguments of DefTable_SetInt.
            if unsafe { is_pnr(table, key, value) } {
                write_copy(
                    PNR_FILE,
                    &current_name(&PNR_NAME, DEFAULT_PNR_NAME),
                    "point of no return",
                );
            }
        });
    }
    // SAFETY: the game's own call, with its arguments.
    unsafe { orig(table, key, value) }
}

extern "system" fn game_end(ending: usize) {
    // SAFETY: the trampoline of GameEnd, set before the hook went in.
    let orig: GameEndFn = unsafe { std::mem::transmute(ORIG_GAME_END.load(Ordering::Acquire)) };
    let _ = guard::call(ID, || save_copy(ending));
    // SAFETY: the game's own call, with its argument.
    unsafe { orig(ending) }
}

pub struct PreEndingSave;

impl Mod for PreEndingSave {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        set_names(settings);
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let rva = |n: &str| {
            cx.patterns
                .get(n)
                .map(|&r| cx.base + r as usize)
                .ok_or(format!("pattern {n} not resolved"))
        };
        let game_end_at = rva("game_end")?;
        BUILD.store(rva("save_state_build")?, Ordering::Release);
        TABLE.store(rva("g_save_table")?, Ordering::Release);
        let write = corehooks::address("savegame_write")
            .ok_or("the runtime's save hook (savegame_write) isn't available")?;
        WRITE.store(write, Ordering::Release);
        set_names(cx.settings);
        // SAFETY: the pattern locates GameEnd; `game_end` has its signature.
        let tramp = unsafe { cx.hooks.detour(game_end_at, game_end as GameEndFn as usize) }
            .map_err(|e| e.to_string())?;
        ORIG_GAME_END.store(tramp, Ordering::Release);
        // The point-of-no-return copy is optional: without its patterns the
        // ending copy still works.
        match (rva("deftable_set_int"), rva("deftable_get_int")) {
            (Ok(set_at), Ok(get_at)) => {
                GET_INT.store(get_at, Ordering::Release);
                // SAFETY: the pattern locates DefTable_SetInt; `set_int` has
                // its signature.
                match unsafe { cx.hooks.detour(set_at, set_int as SetIntFn as usize) } {
                    Ok(t) => ORIG_SET_INT.store(t, Ordering::Release),
                    Err(e) => {
                        uk_qol_runtime::log(&format!("{ID}: no point-of-no-return copy: {e}"))
                    }
                }
            }
            (a, b) => uk_qol_runtime::log(&format!(
                "{ID}: no point-of-no-return copy: {}",
                a.err().or(b.err()).unwrap_or_default()
            )),
        }
        Ok(())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(PreEndingSave)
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
        assert!(manifest.enabled, "QoL: on by default");
        assert_eq!(
            manifest
                .defaults()
                .get("save_name")
                .and_then(|v| v.as_str()),
            Some(DEFAULT_NAME)
        );
        assert_eq!(
            manifest.defaults().get("pnr_name").and_then(|v| v.as_str()),
            Some(DEFAULT_PNR_NAME)
        );
        assert_eq!(
            manifest
                .defaults()
                .get("pnr_save")
                .and_then(|v| v.as_bool()),
            Some(true)
        );
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 5);
    }

    #[test]
    fn file_names_are_listed_but_no_game_slot() {
        for f in [SAVE_FILE, PNR_FILE] {
            check_file(f.trim_end_matches('\0'));
        }
        assert_ne!(SAVE_FILE, PNR_FILE);
        assert_eq!(std::mem::size_of::<Key>(), 0x20);
    }

    fn check_file(f: &str) {
        // Listed: `save_*`, no extension.
        assert!(f.starts_with("save_") && !f.contains('.'));
        // Not a game slot: not quick, auto, or a number.
        assert!(f != "save_quick" && f != "save_auto");
        assert!(f["save_".len()..].parse::<u32>().is_err());
        assert!(!f["save_".len()..].starts_with(|c: char| c.is_ascii_digit()));
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(name_bytes("  Last stand ", DEFAULT_NAME), b"Last stand\0");
        assert_eq!(name_bytes("", DEFAULT_NAME), b"Before the ending\0");
        assert_eq!(name_bytes(" ", DEFAULT_PNR_NAME), b"Before the Tower\0");
        assert_eq!(name_bytes("a\0b", DEFAULT_NAME), b"ab\0");
        let long = "\u{e9}".repeat(40); // 80 bytes
        let b = name_bytes(&long, DEFAULT_NAME);
        assert_eq!(b.len(), 61);
        assert!(std::str::from_utf8(&b[..60]).is_ok());
        let s = GString::literal(&b);
        assert_eq!(s.len, 60);
    }
}
