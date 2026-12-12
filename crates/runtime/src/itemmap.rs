//! Unknown items fall back to a vanilla item (PLAN section 10
//! `new-equipment`; `docs/plan/lanes/combat-data.md`).
//!
//! A mod that adds item defs (`new-equipment`) leaves their names in saves:
//! bag and equipped items, shop balances, and items lying in a visited
//! level. When those defs are missing (the mod turned off, or an item
//! dropped from a later version of it), `GetDef(name, 3)` (0x140104150 in
//! 1.0.7) logs "Unknown object def" and returns null: the game then drops a
//! bag or equipped item silently, and a level entity with an unknown def is
//! a fatal error on load (`SpawnSavedEntity`, research.md "Save research").
//!
//! The runtime detours `GetDef` (core pattern `get_def`). When the game's
//! lookup of an object def (type 3) fails and the name is in the fallback
//! table, it looks up the fallback instead and returns that def. The
//! entity keeps the name it was asked for (the item factory passes the
//! name on to the entity), so the next save still writes the mod's name and
//! the item is whole again when the mod comes back.
//!
//! The table comes from every built-in mod's `Mod::item_fallbacks` at
//! startup, on or off ([`register`]), plus `uk_qol/item_fallbacks.toml`
//! (`[items] name = "fallback"`), which mods add to with [`remember`] from
//! `on_load` and which is never pruned, so an item a later version of a mod
//! no longer adds keeps its fallback. Nothing
//! changes for names the game knows: the detour only acts when the game's
//! own lookup returned null.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::guard;
use crate::hook::HookSet;

/// The file in `uk_qol/`.
pub const FILE: &str = "item_fallbacks.toml";
/// `GetDef`'s type for objects (items, enemies, level objects).
const DEF_OBJECT: i32 = 3;
const GUARD_ID: &str = "core-itemmap";

static MAP: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
/// Names already logged as mapped (one line per name and session).
static LOGGED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Whether the table has any entry (skips the lock on every failed lookup).
static ANY: AtomicBool = AtomicBool::new(false);
static ORIG: AtomicUsize = AtomicUsize::new(0);

type GetDefFn = unsafe extern "system" fn(usize, i32) -> usize;

/// The game's literal `String`.
#[repr(C)]
struct GString {
    buf: usize,
    data: *const u8,
    len: i32,
}

fn map() -> std::sync::MutexGuard<'static, BTreeMap<String, String>> {
    MAP.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads the table text: `[items] name = "fallback"`. Bad entries are
/// skipped.
pub fn parse(text: &str) -> BTreeMap<String, String> {
    let Ok(t) = text.parse::<toml::Table>() else {
        return BTreeMap::new();
    };
    t.get("items")
        .and_then(toml::Value::as_table)
        .map(|items| {
            items
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .filter(|(k, v)| valid(k) && valid(v) && k != v)
                .collect()
        })
        .unwrap_or_default()
}

/// The table's text.
pub fn render(m: &BTreeMap<String, String>) -> String {
    let mut items = toml::Table::new();
    for (k, v) in m {
        items.insert(k.clone(), v.clone().into());
    }
    let mut root = toml::Table::new();
    root.insert("items".into(), items.into());
    format!(
        "# Written by uk-qol: items added by mods and the vanilla item each one\n\
         # becomes when its mod is off (so saves keep them). Safe to keep.\n{}",
        toml::to_string(&root).unwrap_or_default()
    )
}

/// A def name: lowercase letters, digits and `_`.
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 128
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn path() -> Option<PathBuf> {
    Some(crate::data_dir()?.join(FILE))
}

fn load(file: &Path) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    let read = parse(&text);
    let n = read.len();
    let mut m = map();
    for (k, v) in read {
        m.entry(k).or_insert(v);
    }
    ANY.store(!m.is_empty(), Ordering::Release);
    crate::log(&format!("item fallbacks: {n} from {}", file.display()));
}

/// Adds `pairs` to the table in memory only. The runtime calls it at
/// startup with every built-in mod's [`crate::host::Mod::item_fallbacks`],
/// on or off, so the fallbacks work on a machine where the mod was never
/// turned on (saves travel through Steam Cloud).
pub fn register(pairs: &[(&str, &str)]) {
    let mut m = map();
    merge(&mut m, pairs);
    ANY.store(!m.is_empty(), Ordering::Release);
}

/// Adds `pairs` (item def name, vanilla item it falls back to) to the
/// table and saves it if anything changed. For a mod's `on_load`.
pub fn remember(pairs: &[(&str, &str)]) {
    let changed = merge(&mut map(), pairs);
    ANY.store(!map().is_empty(), Ordering::Release);
    if !changed {
        return;
    }
    let Some(file) = path() else { return };
    let text = render(&map());
    if let Err(e) = std::fs::write(&file, text) {
        crate::log(&format!(
            "item fallbacks: can't write {}: {e}",
            file.display()
        ));
    }
}

/// Merges `pairs` into `m`; whether anything changed. Invalid names are
/// skipped.
fn merge(m: &mut BTreeMap<String, String>, pairs: &[(&str, &str)]) -> bool {
    let mut changed = false;
    for &(k, v) in pairs {
        if !valid(k) || !valid(v) || k == v {
            continue;
        }
        if m.get(k).map(String::as_str) != Some(v) {
            m.insert(k.to_owned(), v.to_owned());
            changed = true;
        }
    }
    changed
}

/// The fallback of `name`, if it has one.
pub fn fallback(name: &str) -> Option<String> {
    map().get(name).cloned()
}

/// Reads the table and hooks `GetDef`.
pub fn install(hooks: &mut HookSet, patterns: &BTreeMap<String, u32>, base: usize) {
    if let Some(file) = path() {
        load(&file);
    }
    let Some(&rva) = patterns.get("get_def") else {
        crate::log("item fallbacks: get_def not found; unknown items are dropped as in the game");
        return;
    };
    // SAFETY: the pattern locates GetDef; `get_def` has its signature.
    match unsafe { hooks.detour(base + rva as usize, get_def as GetDefFn as usize) } {
        Ok(tramp) => ORIG.store(tramp, Ordering::Release),
        Err(e) => crate::log(&format!("item fallbacks: can't hook GetDef: {e}")),
    }
}

/// The fallback for the String at `name`, when it has one.
fn lookup(name: usize) -> Option<String> {
    // SAFETY: the String the game passes; checked read.
    let n = unsafe { crate::game::read_string(name) }?;
    let f = fallback(&n)?;
    let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    if !logged.contains(&n) {
        crate::log(&format!(
            "item fallbacks: unknown def {n}: using {f} (its mod is off or no longer adds it)"
        ));
        logged.push(n);
    }
    Some(f)
}

/// `GetDef(const String& name, DefType type) -> DefTable*`.
unsafe extern "system" fn get_def(name: usize, ty: i32) -> usize {
    // SAFETY: the trampoline, set before the hook went in.
    let orig: GetDefFn = unsafe { std::mem::transmute(ORIG.load(Ordering::Acquire)) };
    // SAFETY: the game's arguments.
    let r = unsafe { orig(name, ty) };
    if r != 0 || ty != DEF_OBJECT || name == 0 || !ANY.load(Ordering::Acquire) {
        return r;
    }
    let Some(f) = guard::call(GUARD_ID, || lookup(name)).flatten() else {
        return r;
    };
    let s = GString {
        buf: 0,
        data: f.as_ptr(),
        len: f.len() as i32,
    };
    // SAFETY: GetDef with a literal String that lives through the call.
    unsafe { orig(&s as *const GString as usize, ty) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_render() {
        let mut m = BTreeMap::new();
        assert!(merge(
            &mut m,
            &[
                ("item_qol_a", "item_sword"),
                ("Bad Name", "item_x"),
                ("item_b", "item_b")
            ]
        ));
        assert_eq!(m.len(), 1);
        assert!(!merge(&mut m, &[("item_qol_a", "item_sword")]));
        assert!(merge(&mut m, &[("item_qol_a", "item_spear")]));
        let text = render(&m);
        assert_eq!(parse(&text), m);
        assert!(parse("items = 3").is_empty());
        assert!(parse("[items]\nitem_x = 4\nitem_y = \"item_z\"").contains_key("item_y"));
    }
}
