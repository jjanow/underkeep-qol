//! `pre-ending-save`: one extra save written just before an ending, so the
//! player can load it and keep exploring (backlog.md section 10 `post-game`;
//! the user's decision: the pre-ending save only, no true post-game).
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
use std::sync::atomic::{AtomicUsize, Ordering};

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::{corehooks, game, guard};

const ID: &str = "pre-ending-save";

/// The save's file name (NUL-terminated for the game's `String`).
const SAVE_FILE: &str = "save_before_ending\0";

/// Default of the `save_name` setting.
const DEFAULT_NAME: &str = "Before the ending";

/// Offset of the save list's "listed" flag (byte) in the save manager,
/// which starts with the save table pointer.
const LISTED_FLAG: usize = 0x20;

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
type BuildFn = unsafe extern "system" fn();
type WriteFn = unsafe extern "system" fn(usize, *const GString, *const GString) -> u8;

static ORIG_GAME_END: AtomicUsize = AtomicUsize::new(0);
static BUILD: AtomicUsize = AtomicUsize::new(0);
static WRITE: AtomicUsize = AtomicUsize::new(0);
static TABLE: AtomicUsize = AtomicUsize::new(0);

/// The custom name, NUL-terminated (from the settings).
static NAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// `name` as the bytes the game gets: trimmed, at most 60 bytes (cut on a
/// character boundary), no NULs, the default when empty; NUL-terminated.
fn name_bytes(name: &str) -> Vec<u8> {
    let mut s: String = name.trim().chars().filter(|&c| c != '\0').collect();
    if s.is_empty() {
        s = DEFAULT_NAME.to_owned();
    }
    let mut end = s.len().min(60);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut v = s.as_bytes()[..end].to_vec();
    v.push(0);
    v
}

fn set_name(settings: &toml::Table) {
    let name = settings
        .get("save_name")
        .and_then(toml::Value::as_str)
        .unwrap_or(DEFAULT_NAME);
    *NAME.lock().unwrap_or_else(|e| e.into_inner()) = name_bytes(name);
}

/// Writes the extra save. Runs on the game thread, inside GameEnd's
/// detour, before the game is torn down.
fn save_copy(ending: usize) {
    // SAFETY: the game's `const String*` argument; reads are checked.
    let ending = unsafe { game::read_string(ending) }.unwrap_or_default();
    let table = TABLE.load(Ordering::Acquire);
    // SAFETY: the resolved global; read is checked.
    if table == 0 || unsafe { game::read::<usize>(table) }.unwrap_or(0) == 0 {
        uk_qol_runtime::log(&format!(
            "{ID}: ending {ending}: no game in play to save; nothing written"
        ));
        return;
    }
    let name = NAME.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let name = if name.is_empty() {
        name_bytes(DEFAULT_NAME)
    } else {
        name
    };
    let file = GString::literal(SAVE_FILE.as_bytes());
    let custom = GString::literal(&name);
    // SAFETY: both resolved from patterns at load; the game's own save
    // paths make exactly these calls on this thread (build, then write the
    // table at `table` to a file name with a custom name).
    let ok = unsafe {
        let build: BuildFn = std::mem::transmute(BUILD.load(Ordering::Acquire));
        let write: WriteFn = std::mem::transmute(WRITE.load(Ordering::Acquire));
        build();
        write(table, &file, &custom)
    };
    if ok != 0 {
        // SAFETY: a byte of the save manager global (the resolved address
        // plus a fixed offset); the game rebuilds the list when it's 0.
        unsafe { *((table + LISTED_FLAG) as *mut u8) = 0 };
        uk_qol_runtime::log(&format!(
            "{ID}: ending {ending}: saved \"{}\" as {}",
            String::from_utf8_lossy(&name[..name.len() - 1]),
            SAVE_FILE.trim_end_matches('\0')
        ));
    } else {
        uk_qol_runtime::log(&format!(
            "{ID}: ending {ending}: the game couldn't write {}",
            SAVE_FILE.trim_end_matches('\0')
        ));
    }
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
        set_name(settings);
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
        set_name(cx.settings);
        // SAFETY: the pattern locates GameEnd; `game_end` has its signature.
        let tramp = unsafe { cx.hooks.detour(game_end_at, game_end as GameEndFn as usize) }
            .map_err(|e| e.to_string())?;
        ORIG_GAME_END.store(tramp, Ordering::Release);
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
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 3);
    }

    #[test]
    fn file_name_is_listed_but_no_game_slot() {
        let f = SAVE_FILE.trim_end_matches('\0');
        // Listed: `save_*`, no extension.
        assert!(f.starts_with("save_") && !f.contains('.'));
        // Not a game slot: not quick, auto, or a number.
        assert!(f != "save_quick" && f != "save_auto");
        assert!(f["save_".len()..].parse::<u32>().is_err());
        assert!(!f["save_".len()..].starts_with(|c: char| c.is_ascii_digit()));
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(name_bytes("  Last stand "), b"Last stand\0");
        assert_eq!(name_bytes(""), b"Before the ending\0");
        assert_eq!(name_bytes("a\0b"), b"ab\0");
        let long = "\u{e9}".repeat(40); // 80 bytes
        let b = name_bytes(&long);
        assert_eq!(b.len(), 61);
        assert!(std::str::from_utf8(&b[..60]).is_ok());
        let s = GString::literal(&b);
        assert_eq!(s.len, 60);
    }
}
