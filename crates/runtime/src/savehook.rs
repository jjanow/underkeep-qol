//! Save hooks (PLAN section 2): mod state follows the game's saves through
//! sidecars ([`crate::save`]), one per save. The game's own save files are
//! never read or written.
//!
//! Detours (patterns in `patterns/core.toml`), each calling the original
//! first, unguarded, and then doing its own work inside
//! [`guard::call`] (id [`GUARD_ID`]), so a panic there only turns the save
//! hooks off and never changes what the game does:
//!
//! - **SaveGame_Write** (every save: menu, quick save, autosave): if it
//!   succeeded, asks every active mod for its state ([`Host::save`]) on top of
//!   the state of the game in play, and writes the sidecar for that file name.
//! - **Game_LoadFromSlot**: if it succeeded, reads the save's sidecar (none =
//!   empty) and hands it to the mods ([`Host::load_save`]); a mod with no
//!   entry gets an empty state, so it resets. A sidecar that exists but
//!   can't be read (newer format, broken) is never overwritten by a save to
//!   the same name. Hooked at its two calls ([`HookSet::call_site`]), not at
//!   its first bytes, because other mods hook it too and look for those
//!   bytes (Awakened Evil's save check, 2026-12-12); the function itself is
//!   detoured only when the calls aren't found.
//! - **Save_DeleteFile**: deletes that save's sidecar (cloud and local), if
//!   there is one.
//! - **Party_InitFromPartySetup** (a new game): mods get an empty state.
//!
//! "The state of the game in play" is the sidecar last loaded (or empty
//! after a new game). Saving starts from it, not from the target file's old
//! sidecar, so the state of a mod that is off now is carried into the new
//! save, and loading save_1 then saving as save_2 doesn't pick up save_2's
//! old state.
//!
//! # Where sidecars go
//! In Steam Cloud next to the game's saves, `qol_<save name>.toml`, through
//! `ISteamRemoteStorage` like the saves ([`crate::steam::cloud`]), so mod
//! state follows a save to other computers and the Steam Deck. Without Steam
//! (or when a cloud write fails): locally, `<game folder>/uk_qol/saves/
//! <account>/<save name>.qol.toml`. See [`crate::save::Store`]. At the first
//! hook of a session with Steam, local sidecars are moved into the cloud
//! ([`crate::save::Store::migrate`]: the newer copy wins, the local file is
//! kept in `migrated/`).
//!
//! `<account>` is the Steam account id (the number in Steam's
//! `userdata/<account>`, [`crate::steam::account_id`]) at the first save or
//! load, and `default` if that isn't available.
//!
//! # Heroes
//! A hero's `hero_id` in the save is only the party slot it was created in
//! (0..3), so it repeats when a hero is replaced. Mods key per-hero state by
//! [`hero_key`] (`"<hero_id>:<name>"`) and can check the class on load;
//! [`party_heroes`] lists the four heroes of the party.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::game;
use crate::guard;
use crate::hook::{HookError, HookSet};
use crate::host::{self, Host, ModSaveState};
use crate::save::{CloudFiles, Sidecar, Store, account_dir};
use crate::steam;

/// [`guard`] id of the save hooks' own code.
pub const GUARD_ID: &str = "core-save";

// --- Game structures (1.0.5; hero size 1.0.7) --------------------------------

/// `SaveInfo+0x08`: the save's file name (`String`), e.g. `save_1`.
pub const SAVEINFO_FILE_NAME: usize = 0x08;
/// `g_party+0x10`: the first of the party's heroes.
pub const PARTY_HEROES: usize = 0x10;
/// Heroes in the party.
pub const HERO_COUNT: usize = 4;
/// Size of a hero struct (the stride of the party's hero array): 0x2d0 since
/// game 1.0.7 (0x2b8 before; the fields up to `+0x108` didn't move).
pub const HERO_SIZE: usize = 0x2d0;
/// `Hero+0x00`: slot in use (byte, non-zero).
pub const HERO_VALID: usize = 0x00;
/// `Hero+0x08`: `hero_id` (`i32`), the creation slot (0..3).
pub const HERO_ID: usize = 0x08;
/// `Hero+0x10`: the hero's name (`String`).
pub const HERO_NAME: usize = 0x10;
/// `Hero+0x94`: class (`i32`, see [`class_name`]).
pub const HERO_CLASS: usize = 0x94;

/// The game's class ids, in order.
pub const CLASSES: [&str; 7] = [
    "warrior",
    "paladin",
    "thief",
    "archer",
    "voidcaller",
    "wizard",
    "bloodmage",
];

/// The class name of a class id, `None` if unknown.
pub fn class_name(class: i32) -> Option<&'static str> {
    usize::try_from(class)
        .ok()
        .and_then(|c| CLASSES.get(c).copied())
}

/// The key of a hero's per-hero state in a sidecar: `"<hero_id>:<name>"`.
pub fn format_hero_key(hero_id: i32, name: &str) -> String {
    format!("{hero_id}:{name}")
}

/// [`format_hero_key`] of the hero struct at `hero`, read from game memory.
/// `None` if the struct or its name can't be read.
///
/// # Safety
/// `hero` should be a hero struct (from [`party_heroes`]); reads are checked
/// against unmapped memory but not against a wrong type. Off Windows (tests)
/// it must point to valid memory.
pub unsafe fn hero_key(hero: usize) -> Option<String> {
    // SAFETY: forwarded; each read is checked.
    unsafe {
        let id = game::read::<i32>(hero.checked_add(HERO_ID)?)?;
        let name = game::read_string(hero + HERO_NAME)?;
        Some(format_hero_key(id, &name))
    }
}

/// One hero of the party.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyHero {
    /// Position in the party (0..3).
    pub index: usize,
    /// Address of the hero struct.
    pub ptr: usize,
    /// [`hero_key`].
    pub key: String,
    /// Class id (`Hero+0x94`; [`class_name`]).
    pub class: i32,
}

/// Address of `g_party`, resolved at startup; 0 until then or if the
/// pattern missed.
static G_PARTY: AtomicUsize = AtomicUsize::new(0);

/// Address of the game's party struct (`g_party`), or `None` before the core
/// patterns are published (mods may call it from `on_load`) or when the
/// pattern missed. Read its fields from the
/// game's thread.
pub fn party() -> Option<usize> {
    match G_PARTY.load(Ordering::Acquire) {
        0 => crate::corehooks::address("g_party"),
        p => Some(p),
    }
}

/// Offset of the item count (`i32`) in the game's `Inventory`.
pub const INVENTORY_COUNT: usize = 0x08;
/// Offset of the entry array pointer in the game's `Inventory`.
pub const INVENTORY_ENTRIES: usize = 0x10;
/// Size of one inventory entry; the `Item*` is at +0.
pub const INVENTORY_ENTRY_SIZE: usize = 0x18;

/// Address of the party inventory (core pattern `g_party_inventory`): one
/// for the whole party, heroes only have their equipment. Layout:
/// [`INVENTORY_COUNT`], [`INVENTORY_ENTRIES`], [`INVENTORY_ENTRY_SIZE`].
/// Available from mod load on (`None` in safe mode or if the pattern
/// missed). Read it from the game's thread.
pub fn party_inventory() -> Option<usize> {
    crate::corehooks::address("g_party_inventory")
}

/// The `Item*`s of the inventory at `inventory`, in order (empty slots
/// skipped). Empty if the inventory can't be read.
///
/// # Safety
/// `inventory` must be the game's `Inventory` (reads are checked, but
/// another thread may change it meanwhile).
pub unsafe fn inventory_items(inventory: usize) -> Vec<usize> {
    // SAFETY: forwarded; every read is checked.
    unsafe {
        let Some(n) = game::read::<i32>(inventory + INVENTORY_COUNT) else {
            return Vec::new();
        };
        let Some(entries) = game::read::<usize>(inventory + INVENTORY_ENTRIES) else {
            return Vec::new();
        };
        (0..n.clamp(0, 10_000) as usize)
            .filter_map(|i| game::read::<usize>(entries + i * INVENTORY_ENTRY_SIZE))
            .filter(|&item| item != 0)
            .collect()
    }
}

/// Offset of an item's stack size (`i32`) in the game's `Item`.
pub const ITEM_STACK_COUNT: usize = 0xd0;
/// Offset of an item's type (`i32`, the game's `ItemType`) in `Item`.
pub const ITEM_TYPE: usize = 0x100;
/// [`ITEM_TYPE`] of bones (what a Blood Mage's spells cost).
pub const ITEM_TYPE_BONE: i32 = 16;

/// The stacks of item type `ty` in the inventory at `inventory`, in order,
/// as (item, stack size). Empty if the inventory can't be read.
///
/// # Safety
/// As for [`inventory_items`].
pub unsafe fn inventory_stacks_of_type(inventory: usize, ty: i32) -> Vec<(usize, i32)> {
    // SAFETY: forwarded; every read is checked.
    unsafe {
        inventory_items(inventory)
            .into_iter()
            .filter(|&it| game::read::<i32>(it + ITEM_TYPE) == Some(ty))
            .filter_map(|it| Some((it, game::read::<i32>(it + ITEM_STACK_COUNT)?)))
            .collect()
    }
}

/// How many items of type `ty` the inventory at `inventory` holds: the sum
/// of their stack sizes (a stack below 0 counts as 0).
///
/// # Safety
/// As for [`inventory_items`].
pub unsafe fn inventory_count_of_type(inventory: usize, ty: i32) -> i32 {
    // SAFETY: forwarded.
    unsafe {
        inventory_stacks_of_type(inventory, ty)
            .into_iter()
            .map(|(_, n)| n.max(0))
            .fold(0i32, i32::saturating_add)
    }
}

/// How many bones the party has (all [`ITEM_TYPE_BONE`] stacks of the party
/// inventory); 0 when the inventory isn't available. Call from the game's
/// thread.
pub fn party_bones() -> i32 {
    match party_inventory() {
        // SAFETY: the resolved party inventory global; reads are checked.
        Some(inv) => unsafe { inventory_count_of_type(inv, ITEM_TYPE_BONE) },
        None => 0,
    }
}

/// The party's heroes that are in use, in party order. Empty before the save
/// hooks are installed, when the party pattern missed, or before a game is
/// started or loaded. Call from the game's thread (`on_save`,
/// `on_load_save`, a detour).
pub fn party_heroes() -> Vec<PartyHero> {
    let Some(party) = party() else {
        return Vec::new();
    };
    // SAFETY: the resolved g_party global; reads are checked.
    unsafe { party_heroes_at(party) }
}

/// [`party_heroes`] of the party struct at `party`.
///
/// # Safety
/// As for [`hero_key`].
pub unsafe fn party_heroes_at(party: usize) -> Vec<PartyHero> {
    let mut out = Vec::new();
    for index in 0..HERO_COUNT {
        let ptr = party + PARTY_HEROES + index * HERO_SIZE;
        // SAFETY: forwarded; each read is checked.
        let hero = unsafe {
            match game::read::<u8>(ptr + HERO_VALID) {
                Some(v) if v != 0 => {}
                _ => continue,
            }
            (hero_key(ptr), game::read::<i32>(ptr + HERO_CLASS))
        };
        if let (Some(key), Some(class)) = hero {
            out.push(PartyHero {
                index,
                ptr,
                key,
                class,
            });
        }
    }
    out
}

// --- Hooks ------------------------------------------------------------------

static ORIG_WRITE: AtomicUsize = AtomicUsize::new(0);
static ORIG_LOAD: AtomicUsize = AtomicUsize::new(0);
static ORIG_DELETE: AtomicUsize = AtomicUsize::new(0);
static ORIG_NEW_GAME: AtomicUsize = AtomicUsize::new(0);

/// The mod state of the game in play (see the module docs). `None` until a
/// game is loaded or started.
static CURRENT: Mutex<Option<Sidecar>> = Mutex::new(None);

type WriteFn = extern "system" fn(usize, usize, usize) -> u8;
type LoadFn = extern "system" fn(usize, u8) -> u8;
type DeleteFn = extern "system" fn(usize) -> u64;
type NewGameFn = extern "system" fn(usize);

/// Registers the save detours on `hooks` (`patterns` = the resolved core
/// patterns, `base` = the exe's base address). Each missing pattern is
/// logged and its hook skipped; the others still go in.
pub fn install(hooks: &mut HookSet, patterns: &BTreeMap<String, u32>, base: usize) {
    if let Some(&rva) = patterns.get("g_party") {
        G_PARTY.store(base + rva as usize, Ordering::Release);
    }
    let mut done = Vec::new();
    if install_load_calls(hooks, patterns, base) {
        done.push("game_load_from_slot (at its calls)");
    }
    let load_head = (
        "game_load_from_slot",
        &ORIG_LOAD,
        load_from_slot as LoadFn as usize,
    );
    let detours: [(&str, &AtomicUsize, usize); 4] = [
        (
            "savegame_write",
            &ORIG_WRITE,
            save_write as WriteFn as usize,
        ),
        load_head,
        (
            "save_delete_file",
            &ORIG_DELETE,
            delete_file as DeleteFn as usize,
        ),
        (
            "party_init_from_setup",
            &ORIG_NEW_GAME,
            new_game as NewGameFn as usize,
        ),
    ];
    for (name, orig, detour) in detours {
        if name == load_head.0 && ORIG_LOAD.load(Ordering::Acquire) != 0 {
            continue;
        }
        let Some(&rva) = patterns.get(name) else {
            crate::log(&format!("save hooks: {name} not found; that hook is off"));
            continue;
        };
        // SAFETY: the pattern locates the start of that function, and each
        // detour has its signature (module docs, core.toml).
        match unsafe { hooks.detour(base + rva as usize, detour) } {
            Ok(tramp) => {
                orig.store(tramp, Ordering::Release);
                done.push(name);
            }
            Err(e) => log_hook_error(name, &e),
        }
    }
    crate::log(&format!("save hooks registered: {}", done.join(", ")));
}

/// Names of the patterns of Game_LoadFromSlot's two calls (core.toml).
const LOAD_CALLS: [&str; 2] = ["game_load_call_1", "game_load_call_2"];

/// Hooks Game_LoadFromSlot at its two calls. Returns false, with nothing
/// registered and a log line, if they can't both be hooked; the caller then
/// detours the function itself.
fn install_load_calls(hooks: &mut HookSet, patterns: &BTreeMap<String, u32>, base: usize) -> bool {
    let head = patterns
        .get("game_load_from_slot")
        .map(|&r| base + r as usize);
    // SAFETY: reads of the exe's own code, checked by `read_bytes`.
    let read = |a: usize| unsafe { game::read_bytes(a, crate::hook::x64::CALL_REL32_LEN) };
    let sites = match load_call_sites(patterns, base, head, read) {
        Ok(s) => s,
        Err(e) => {
            crate::log(&format!(
                "save hooks: {e}; hooking game_load_from_slot itself instead"
            ));
            return false;
        }
    };
    let detour = load_from_slot as LoadFn as usize;
    // SAFETY (both): checked above to be `call rel32` to Game_LoadFromSlot,
    // whose signature the detour has.
    let first = match unsafe { hooks.call_site(sites[0], detour) } {
        Ok(t) => t,
        Err(e) => {
            log_hook_error(LOAD_CALLS[0], &e);
            return false;
        }
    };
    ORIG_LOAD.store(first, Ordering::Release);
    if let Err(e) = unsafe { hooks.call_site(sites[1], detour) } {
        // The first call stays hooked (a set can't drop one registration).
        // Detouring the function too would run the load hook twice on that
        // path, so the other path goes without. Both sites share one relay
        // slab, so this is all but impossible.
        log_hook_error(LOAD_CALLS[1], &e);
        crate::log(
            "save hooks: only one call of game_load_from_slot is hooked; loads through \
             the other don't bring mod state back",
        );
    }
    true
}

/// The addresses of Game_LoadFromSlot's two calls: both patterns resolved,
/// both `call rel32` to the same function, and that function is `head`
/// when its own pattern resolved. `read` gives the 5 bytes at an address.
fn load_call_sites(
    patterns: &BTreeMap<String, u32>,
    base: usize,
    head: Option<usize>,
    read: impl Fn(usize) -> Option<Vec<u8>>,
) -> Result<[usize; 2], String> {
    let mut sites = [0; 2];
    let mut target = None;
    for (i, name) in LOAD_CALLS.iter().enumerate() {
        let rva = patterns
            .get(*name)
            .ok_or_else(|| format!("{name} not found"))?;
        let site = base + *rva as usize;
        let to = read(site)
            .and_then(|b| crate::hook::x64::call_rel32_target(&b, site as u64))
            .ok_or_else(|| format!("{name}: no call at {site:#x}"))? as usize;
        if target.is_some_and(|t| t != to) {
            return Err(format!("{name} calls {to:#x}, the other call doesn't"));
        }
        target = Some(to);
        sites[i] = site;
    }
    if let (Some(h), Some(t)) = (head, target)
        && h != t
    {
        return Err(format!(
            "the calls go to {t:#x}, not to game_load_from_slot at {h:#x}"
        ));
    }
    Ok(sites)
}

fn log_hook_error(name: &str, e: &HookError) {
    crate::log(&format!("save hooks: can't hook {name}: {e}"));
}

fn current() -> std::sync::MutexGuard<'static, Option<Sidecar>> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The save name of the game in play, if its sidecar existed but couldn't be
/// read (a newer format, a broken file). Saving to that name doesn't write a
/// sidecar at all, so the player's file (cloud or local) survives until they
/// fix or remove it. Cleared by the next load or new game.
static UNREADABLE: Mutex<Option<String>> = Mutex::new(None);

fn set_unreadable(name: Option<String>) {
    *UNREADABLE.lock().unwrap_or_else(|e| e.into_inner()) = name;
}

/// Runs `f` with the sidecar store of this account (Steam Cloud if
/// available, else the local folder); `None` without a data folder. The
/// first call of a session with Steam Cloud migrates local sidecars first.
fn with_store<R>(f: impl FnOnce(&Store) -> R) -> Option<R> {
    static MIGRATED: AtomicBool = AtomicBool::new(false);
    let dir = account_dir(&crate::data_dir()?, account().as_deref());
    let cloud = steam::cloud();
    let store = Store {
        dir,
        cloud: cloud.as_ref().map(|c| c as &dyn CloudFiles),
    };
    if store.cloud.is_some() && !MIGRATED.swap(true, Ordering::Relaxed) {
        for line in store.migrate() {
            crate::log(&format!("sidecars: {line}"));
        }
    }
    Some(f(&store))
}

extern "system" fn save_write(state: usize, file: usize, custom: usize) -> u8 {
    // SAFETY: the game's `const String*` argument; reads are checked.
    let name = unsafe { game::read_string(file) };
    // SAFETY: the trampoline of SaveGame_Write, set before the hook went in.
    let orig: WriteFn = unsafe { std::mem::transmute(ORIG_WRITE.load(Ordering::Acquire)) };
    let ok = orig(state, file, custom);
    if ok != 0 {
        guard::call(GUARD_ID, || match name {
            Some(name) => after_save(&name),
            None => crate::log("save hook: can't read the save's file name; no sidecar written"),
        });
    }
    ok
}

fn after_save(name: &str) {
    with_store(|store| {
        if UNREADABLE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_deref()
            == Some(name)
        {
            crate::log(&format!(
                "save hook: {name} saved; its sidecar couldn't be read when loading, so it \
                 is left as it is"
            ));
            return;
        }
        let mut cur = current();
        let sc = cur.get_or_insert_with(Sidecar::default);
        if host::with(|h: &mut Host| h.save(&mut sc.mods)).is_none() {
            crate::log("save hook: mod host busy or missing; saving the carried state only");
        }
        // A mod with nothing to keep has no table (it reads back as empty).
        sc.mods.retain(|_, s| *s != ModSaveState::default());
        match store.write(name, sc.to_toml().as_bytes()) {
            Ok((to, notes)) => {
                for n in notes {
                    crate::log(&format!("save hook: {n}"));
                }
                crate::log(&format!(
                    "save hook: {name} saved; wrote {to} ({} mod states)",
                    sc.mods.len()
                ));
            }
            Err(e) => crate::log(&format!(
                "save hook: {name} saved, but writing its sidecar failed: {e}"
            )),
        }
    });
}

extern "system" fn load_from_slot(info: usize, silent: u8) -> u8 {
    // SAFETY: `SaveInfo*` argument; reads are checked.
    let name = info
        .checked_add(SAVEINFO_FILE_NAME)
        .and_then(|s| unsafe { game::read_string(s) });
    // SAFETY: the trampoline of Game_LoadFromSlot.
    let orig: LoadFn = unsafe { std::mem::transmute(ORIG_LOAD.load(Ordering::Acquire)) };
    let ok = orig(info, silent);
    if ok != 0 {
        guard::call(GUARD_ID, || after_load(name.as_deref()));
    }
    ok
}

fn after_load(name: Option<&str>) {
    set_unreadable(None);
    let read = name.and_then(|n| {
        with_store(|store| {
            let r = store.read(n).and_then(|found| match found {
                None => Ok((
                    Sidecar::default(),
                    format!("no sidecar at {}", store.describe(n)),
                )),
                Some((bytes, from)) => String::from_utf8(bytes)
                    .map_err(|_| format!("{from}: not UTF-8"))
                    .and_then(|text| Sidecar::parse(&text).map_err(|e| format!("{from}: {e}")))
                    .map(|sc| (sc, format!("read {from}"))),
            });
            (n, r)
        })
    });
    let sc = match read {
        None => {
            crate::log("load hook: can't read the save's file name; mods start empty");
            Sidecar::default()
        }
        Some((name, Ok((sc, how)))) => {
            crate::log(&format!(
                "load hook: {name} loaded; {how} ({} mod states)",
                sc.mods.len()
            ));
            sc
        }
        Some((name, Err(e))) => {
            crate::log(&format!(
                "load hook: {name} loaded, but {e}; mods start empty, and saving to {name} \
                 won't overwrite that file"
            ));
            set_unreadable(Some(name.to_owned()));
            Sidecar::default()
        }
    };
    let party: Vec<String> = party_heroes()
        .iter()
        .map(|h| format!("{} ({})", h.key, class_name(h.class).unwrap_or("?")))
        .collect();
    crate::log(&format!("load hook: party: {}", party.join(", ")));
    let mut cur = current();
    let sc = cur.insert(sc);
    if host::with(|h: &mut Host| h.load_save(&sc.mods)).is_none() {
        crate::log("load hook: mod host busy or missing; mods weren't told");
    }
}

extern "system" fn delete_file(file: usize) -> u64 {
    // SAFETY: `const String*` argument; reads are checked.
    let name = unsafe { game::read_string(file) };
    // SAFETY: the trampoline of Save_DeleteFile.
    let orig: DeleteFn = unsafe { std::mem::transmute(ORIG_DELETE.load(Ordering::Acquire)) };
    let r = orig(file);
    if let Some(name) = name {
        guard::call(GUARD_ID, || after_delete(&name));
    }
    r
}

/// Deletes the sidecar of `name`: only the cloud file `qol_<sanitized
/// name>.toml` and `uk_qol/saves/<account>/<sanitized name>.qol.toml`, names
/// built here, so nothing else.
fn after_delete(name: &str) {
    for line in with_store(|store| store.delete(name)).unwrap_or_default() {
        crate::log(&format!("delete hook: {name} deleted; {line}"));
    }
}

extern "system" fn new_game(setup: usize) {
    // SAFETY: the trampoline of Party_InitFromPartySetup.
    let orig: NewGameFn = unsafe { std::mem::transmute(ORIG_NEW_GAME.load(Ordering::Acquire)) };
    orig(setup);
    guard::call(GUARD_ID, || {
        set_unreadable(None);
        let mut cur = current();
        let sc = cur.insert(Sidecar::default());
        if host::with(|h: &mut Host| h.load_save(&sc.mods)).is_none() {
            crate::log("new-game hook: mod host busy or missing; mods weren't told");
        }
        crate::log("new-game hook: new party; mod state reset");
    });
}

// --- Steam account ------------------------------------------------------------

static ACCOUNT: Mutex<Option<String>> = Mutex::new(None);

/// The Steam account id, cached after the first success; `None` (folder
/// `default`) if the Steam API isn't loaded or returns no user.
pub fn account() -> Option<String> {
    let mut a = ACCOUNT.lock().unwrap_or_else(|e| e.into_inner());
    if a.is_none() {
        *a = steam::account_id().map(|id| id.to_string());
        let shown = a
            .as_deref()
            .unwrap_or("default (Steam account not available)");
        crate::log(&format!("sidecar account folder: {shown}"));
    }
    a.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::fake_string;

    /// A fake item: type at +0x100, stack size at +0xd0.
    fn fake_item(ty: i32, count: i32) -> Vec<u8> {
        let mut it = vec![0u8; ITEM_TYPE + 4];
        it[ITEM_TYPE..ITEM_TYPE + 4].copy_from_slice(&ty.to_le_bytes());
        it[ITEM_STACK_COUNT..ITEM_STACK_COUNT + 4].copy_from_slice(&count.to_le_bytes());
        it
    }

    #[test]
    fn load_call_sites_checks_both_calls() {
        use crate::hook::x64::call_rel32;
        let base = 0x1_4000_0000usize;
        let head = base + 0x16_0bb0;
        let (a, b) = (base + 0xd_8b36, base + 0xd_8af4);
        let pats = |list: &[(&str, usize)]| -> BTreeMap<String, u32> {
            list.iter()
                .map(|(n, at)| (n.to_string(), (at - base) as u32))
                .collect()
        };
        let both = pats(&[("game_load_call_1", a), ("game_load_call_2", b)]);
        let calls_to =
            |to: usize| move |at: usize| Some(call_rel32(at as u64, to as u64).unwrap().to_vec());
        assert_eq!(
            load_call_sites(&both, base, Some(head), calls_to(head)),
            Ok([a, b])
        );
        // The head's own pattern missing (hooked by other software) is fine.
        assert_eq!(
            load_call_sites(&both, base, None, calls_to(head)),
            Ok([a, b])
        );
        // Calls to another function than the head pattern found.
        assert!(load_call_sites(&both, base, Some(head), calls_to(head + 16)).is_err());
        // The two calls disagree.
        let split = |at: usize| {
            let to = if at == a { head } else { head + 16 };
            Some(call_rel32(at as u64, to as u64).unwrap().to_vec())
        };
        assert!(load_call_sites(&both, base, None, split).is_err());
        // Not a call there, or unreadable.
        assert!(load_call_sites(&both, base, None, |_| Some(vec![0x90; 5])).is_err());
        assert!(load_call_sites(&both, base, None, |_| None).is_err());
        // A pattern missing.
        let one = pats(&[("game_load_call_1", a)]);
        assert!(load_call_sites(&one, base, Some(head), calls_to(head)).is_err());
    }

    #[test]
    fn counts_items_of_a_type() {
        let potion = fake_item(3, 5);
        let a = fake_item(ITEM_TYPE_BONE, 2);
        let b = fake_item(ITEM_TYPE_BONE, 7);
        let broken = fake_item(ITEM_TYPE_BONE, -4);
        let items = [&potion, &a, &b, &broken];
        let mut entries = vec![0u8; (items.len() + 1) * INVENTORY_ENTRY_SIZE];
        for (i, it) in items.iter().enumerate() {
            let o = i * INVENTORY_ENTRY_SIZE;
            entries[o..o + 8].copy_from_slice(&(it.as_ptr() as usize).to_le_bytes());
        }
        // An empty entry (null item) in the middle of the count is skipped.
        let mut inv = [0u8; 0x18];
        inv[INVENTORY_COUNT..INVENTORY_COUNT + 4].copy_from_slice(&5i32.to_le_bytes());
        inv[INVENTORY_ENTRIES..INVENTORY_ENTRIES + 8]
            .copy_from_slice(&(entries.as_ptr() as usize).to_le_bytes());
        let at = inv.as_ptr() as usize;
        // SAFETY: fake buffers big enough for every read.
        unsafe {
            assert_eq!(inventory_count_of_type(at, ITEM_TYPE_BONE), 9);
            assert_eq!(inventory_count_of_type(at, 3), 5);
            assert_eq!(inventory_count_of_type(at, 99), 0);
            assert_eq!(
                inventory_stacks_of_type(at, ITEM_TYPE_BONE),
                vec![
                    (a.as_ptr() as usize, 2),
                    (b.as_ptr() as usize, 7),
                    (broken.as_ptr() as usize, -4)
                ]
            );
        }
    }

    fn put(buf: &mut [u8], at: usize, bytes: &[u8]) {
        buf[at..at + bytes.len()].copy_from_slice(bytes);
    }

    /// A fake hero struct named `name` (which must outlive it).
    fn fake_hero(buf: &mut [u8], id: i32, name: &[u8], class: i32) {
        put(buf, HERO_VALID, &[1]);
        put(buf, HERO_ID, &id.to_le_bytes());
        put(buf, HERO_NAME, &fake_string(name));
        put(buf, HERO_CLASS, &class.to_le_bytes());
    }

    #[test]
    fn keys() {
        assert_eq!(format_hero_key(2, "Žofie"), "2:Žofie");
        assert_eq!(class_name(6), Some("bloodmage"));
        assert_eq!(class_name(7), None);
        assert_eq!(class_name(-1), None);

        let name = b"Aldric".to_vec();
        let mut hero = vec![0u8; HERO_SIZE];
        fake_hero(&mut hero, 3, &name, 0);
        assert_eq!(
            unsafe { hero_key(hero.as_ptr() as usize) }.as_deref(),
            Some("3:Aldric")
        );
    }

    #[test]
    fn party() {
        let names: [&[u8]; 3] = [b"A", b"Bea", b"Cy"];
        let mut party = vec![0u8; PARTY_HEROES + HERO_COUNT * HERO_SIZE];
        for (i, (slot, class)) in [(0usize, 0), (1, 6), (3, 5)].into_iter().enumerate() {
            let at = PARTY_HEROES + slot * HERO_SIZE;
            fake_hero(&mut party[at..at + HERO_SIZE], slot as i32, names[i], class);
        }
        let heroes = unsafe { party_heroes_at(party.as_ptr() as usize) };
        let base = party.as_ptr() as usize + PARTY_HEROES;
        assert_eq!(
            heroes,
            vec![
                PartyHero {
                    index: 0,
                    ptr: base,
                    key: "0:A".into(),
                    class: 0
                },
                PartyHero {
                    index: 1,
                    ptr: base + HERO_SIZE,
                    key: "1:Bea".into(),
                    class: 6
                },
                PartyHero {
                    index: 3,
                    ptr: base + 3 * HERO_SIZE,
                    key: "3:Cy".into(),
                    class: 5
                },
            ]
        );
        // Not installed: no party.
        assert!(party_heroes().is_empty());
    }
}
