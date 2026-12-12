//! The few game functions the retired mod still calls (Underkeep 1.0.7
//! layouts; addresses from `patterns.toml`): create an item from its def and
//! add it to the party inventory, as `Item::RestoreState` and
//! `Hero::Unequip` do. Runs on the game's main thread (the mod's
//! `on_frame`), between frames.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::state::{StoredItem, valid_def};

// Item (1.0.7: count and cooldown as `Item::RestoreState` 0x140178c80 sets
// them).
const ITEM_COUNT: usize = 0xd0;
const ITEM_COOLDOWN: usize = 0xe8;

// Party inventory: +8 count, +0x10 entries of 0x18 bytes, item first
// (1.0.7, as the stack split 0x140143ca0 walks it).
const INV_COUNT: usize = 0x08;
const INV_ENTRIES: usize = 0x10;
const INV_ENTRY_SIZE: usize = 0x18;
/// Inventory sizes above this are taken as a misread.
const INV_MAX: i32 = 100_000;

type CreateFn = unsafe extern "C" fn(*const EngineString) -> *mut u8;
type TakeFn = unsafe extern "C" fn(*mut u8, u8, i32) -> u64;
type AddFn = unsafe extern "C" fn(*mut u8, *mut u8, u8) -> *mut u8;

/// An engine `String` as passed by value-pointer. A null buffer marks a
/// literal (the game passes its own string constants like this), so the
/// data must outlive every object that keeps it: see [`intern`].
#[repr(C)]
struct EngineString {
    buf: *mut i32,
    data: *const u8,
    len: i32,
    _pad: [u32; 3],
}

static INTERNED: Mutex<BTreeMap<String, &'static [u8]>> = Mutex::new(BTreeMap::new());

/// A NUL-terminated copy of `s` that lives for the rest of the process
/// (one per distinct def name: a handful at most).
fn intern(s: &str) -> &'static [u8] {
    let mut m = INTERNED.lock().unwrap_or_else(|e| e.into_inner());
    m.entry(s.to_owned()).or_insert_with(|| {
        let mut v = s.as_bytes().to_vec();
        v.push(0);
        Box::leak(v.into_boxed_slice())
    })
}

/// What the mod needs from the game, resolved at load.
#[derive(Clone, Copy)]
pub struct Game {
    item_create: CreateFn,
    item_take: TakeFn,
    inventory_add: AddFn,
    inventory: usize,
}

unsafe fn rd<T: Copy>(addr: usize) -> T {
    // SAFETY: the caller passes an address inside a live game object.
    unsafe { std::ptr::read_unaligned(addr as *const T) }
}

unsafe fn wr<T: Copy>(addr: usize, v: T) {
    // SAFETY: as for `rd`.
    unsafe { std::ptr::write_unaligned(addr as *mut T, v) }
}

impl Game {
    /// Builds from resolved addresses (`base` + RVA from the patterns).
    ///
    /// # Safety
    /// Each address must be what its pattern names in the running game.
    pub unsafe fn new(addr: impl Fn(&str) -> Result<usize, String>) -> Result<Game, String> {
        // SAFETY: function addresses from verified patterns, with the
        // signatures documented in patterns.toml.
        unsafe {
            Ok(Game {
                item_create: std::mem::transmute::<usize, CreateFn>(addr("item_create")?),
                item_take: std::mem::transmute::<usize, TakeFn>(addr("item_take")?),
                inventory_add: std::mem::transmute::<usize, AddFn>(addr("inventory_add")?),
                inventory: uk_qol_runtime::savehook::party_inventory()
                    .ok_or("the party inventory was not found (core pattern g_party_inventory)")?,
            })
        }
    }

    /// Whether `it` is in the party inventory.
    fn in_inventory(&self, it: *mut u8) -> bool {
        // SAFETY: the inventory global and its entry array.
        unsafe {
            let n: i32 = rd(self.inventory + INV_COUNT);
            let entries: usize = rd(self.inventory + INV_ENTRIES);
            if entries == 0 || !(0..=INV_MAX).contains(&n) {
                return false;
            }
            (0..n as usize).any(|k| rd::<usize>(entries + k * INV_ENTRY_SIZE) == it as usize)
        }
    }

    /// Creates `s` (as `Item::RestoreState` does: def, then count and
    /// cooldown) and adds it to the party inventory. Ok only once the item
    /// is seen in the inventory. If the game returns no item, the one
    /// created is deleted again and nothing changed.
    pub fn put_in_inventory(&self, s: &StoredItem) -> Result<(), String> {
        if !valid_def(&s.def) {
            return Err(format!("bad item name {:?}", s.def));
        }
        let data = intern(&s.def);
        let name = EngineString {
            buf: std::ptr::null_mut(),
            data: data.as_ptr(),
            len: s.def.len() as i32,
            _pad: [0; 3],
        };
        // SAFETY: the game's item factory with a literal-style String whose
        // data lives forever.
        let it = unsafe { (self.item_create)(&name) };
        if it.is_null() {
            return Err(format!("the game has no item {:?}", s.def));
        }
        // SAFETY: a fresh item.
        unsafe {
            wr::<i32>(it as usize + ITEM_COUNT, s.count);
            wr::<i32>(it as usize + ITEM_COOLDOWN, s.cooldown);
        }
        // SAFETY: a fresh item handed to the inventory ("newly picked": the
        // game marks it new, as for a pick-up).
        let got = unsafe { (self.inventory_add)(self.inventory as *mut u8, it, 1) };
        if got.is_null() {
            // SAFETY: ours, not handed over (the game's own "used up" path
            // queues it for deletion).
            unsafe { (self.item_take)(it, 1, 0) };
            return Err("the inventory didn't take it".into());
        }
        if !self.in_inventory(got) {
            return Err("added, but not found in the inventory".into());
        }
        Ok(())
    }
}
