//! Pinned items on top of the whole inventory (`pin_place = "top"`).
//!
//! Every item grid sorts its inventory's entries before laying them out
//! (both grid layouts call the game's `std::sort` with the comparator
//! 0x14019a230 in 1.0.7: category of the item type, then entry seq). The
//! panel draws a section header wherever the category changes, so the
//! sections follow whatever order the sort leaves.
//!
//! The mod detours that comparator. For the party inventory only, an entry
//! that matches a pin sorts before every unpinned one (pins in list order);
//! entries with the same pin rank, and every other grid (shops, chests),
//! keep the game's order. The game's sort compares a stack copy of one
//! element against array elements (its insertion sort), so a call counts as
//! "party inventory" when either argument lies in the party inventory's
//! entry array.
//!
//! With no pins, or pins kept inside their section, the detour calls the
//! original right away: the game's order is untouched.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use uk_qol_runtime::guard;

use crate::sort::{Entry, Pins, Place, game_less};

/// Inventory: entry count, entry array (0x18 bytes per entry).
const INV_COUNT: usize = 0x08;
const INV_ENTRIES: usize = 0x10;
const ENTRY_SIZE: usize = 0x18;
const ENTRY_SEQ: usize = 0x0c;
/// Item: definition, item type. ItemDef: its name (String data, length).
const ITEM_DEF: usize = 0x08;
const ITEM_TYPE: usize = 0x100;
const DEF_NAME_DATA: usize = 0x80;
const DEF_NAME_LEN: usize = 0x88;
/// Sanity limit, as in `game.rs`.
const MAX_ENTRIES: i32 = 4096;

pub type CompareFn = unsafe extern "win64" fn(usize, usize) -> u8;

pub static ORIG_COMPARE: AtomicUsize = AtomicUsize::new(0);
/// The party inventory (absolute), set before the hook is enabled.
pub static PARTY_INVENTORY: AtomicUsize = AtomicUsize::new(0);
/// The current pins (from the settings).
pub static PINS: Mutex<Pins> = Mutex::new(Pins {
    pins: Vec::new(),
    place: Place::Section,
});

pub fn set_pins(p: Pins) {
    *PINS.lock().unwrap_or_else(|e| e.into_inner()) = p;
}

/// The comparator detour: `bool (const Entry* a, const Entry* b)`, "a
/// sorts before b".
pub unsafe extern "win64" fn compare_entries(a: usize, b: usize) -> u8 {
    // SAFETY: the game's two entries, on the game thread.
    let pinned = guard::call(crate::ID, || unsafe { pinned_less(a, b) }).flatten();
    match pinned {
        Some(less) => less as u8,
        None => {
            // SAFETY: the trampoline, stored before the hook was enabled;
            // the game's own arguments.
            unsafe {
                let orig: CompareFn = std::mem::transmute(ORIG_COMPARE.load(Ordering::Relaxed));
                orig(a, b)
            }
        }
    }
}

/// The pinned order for two party inventory entries, or None to leave the
/// call to the game.
///
/// # Safety
/// `a` and `b` must be the entries the game's sort passes, on its thread.
unsafe fn pinned_less(a: usize, b: usize) -> Option<bool> {
    let pins = PINS.lock().unwrap_or_else(|e| e.into_inner());
    if pins.place != Place::Top || pins.is_empty() {
        return None;
    }
    let inv = PARTY_INVENTORY.load(Ordering::Relaxed);
    // SAFETY: the party inventory is a static object; a and b are entries
    // of a live inventory whose items and defs stay alive during the sort.
    unsafe {
        if inv == 0 || !(in_array(inv, a) || in_array(inv, b)) {
            return None;
        }
        let (ea, eb) = (entry(a)?, entry(b)?);
        Some(game_less(&ea, &eb, &pins))
    }
}

/// Whether `e` points into the party inventory's entry array.
unsafe fn in_array(inv: usize, e: usize) -> bool {
    // SAFETY: fields of the static party inventory.
    let (n, base) = unsafe {
        (
            std::ptr::read_volatile((inv + INV_COUNT) as *const i32),
            std::ptr::read_volatile((inv + INV_ENTRIES) as *const usize),
        )
    };
    if base == 0 || !(1..=MAX_ENTRIES).contains(&n) {
        return false;
    }
    e >= base && e < base + n as usize * ENTRY_SIZE
}

/// What the order needs of an entry: item type, definition name, seq.
unsafe fn entry(e: usize) -> Option<Entry> {
    // SAFETY: the caller's live entry; the item and def it points at.
    unsafe {
        let item = std::ptr::read_unaligned(e as *const usize);
        if item == 0 {
            return None;
        }
        let def = std::ptr::read_unaligned((item + ITEM_DEF) as *const usize);
        let name = if def == 0 {
            String::new()
        } else {
            let p = std::ptr::read_unaligned((def + DEF_NAME_DATA) as *const usize);
            let len = std::ptr::read_unaligned((def + DEF_NAME_LEN) as *const i32);
            if p == 0 || !(0..=256).contains(&len) {
                String::new()
            } else {
                String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, len as usize))
                    .into_owned()
            }
        };
        Some(Entry {
            item_type: std::ptr::read_unaligned((item + ITEM_TYPE) as *const i32),
            price: 0,
            name,
            count: 0,
            seq: std::ptr::read_unaligned((e + ENTRY_SEQ) as *const i32),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake party inventory with entries, items and defs laid out like
    /// the game's.
    struct Fake {
        inv: Vec<u8>,
        entries: Vec<u8>,
        _items: Vec<Vec<u8>>,
        _defs: Vec<Vec<u8>>,
        _names: Vec<Vec<u8>>,
    }

    fn put<T: Copy>(buf: &mut [u8], at: usize, v: T) {
        // SAFETY: in bounds (the test's own buffers).
        unsafe { std::ptr::write_unaligned(buf.as_mut_ptr().add(at).cast::<T>(), v) };
    }

    fn fake(items: &[(i32, &str)]) -> Fake {
        let mut f = Fake {
            inv: vec![0; 0x28],
            entries: vec![0; items.len() * ENTRY_SIZE],
            _items: Vec::new(),
            _defs: Vec::new(),
            _names: Vec::new(),
        };
        for (i, &(ty, name)) in items.iter().enumerate() {
            let n = name.as_bytes().to_vec();
            let mut d = vec![0u8; 0x100];
            put(&mut d, DEF_NAME_DATA, n.as_ptr() as usize);
            put(&mut d, DEF_NAME_LEN, n.len() as i32);
            let mut it = vec![0u8; 0x200];
            put(&mut it, ITEM_DEF, d.as_ptr() as usize);
            put(&mut it, ITEM_TYPE, ty);
            put(&mut f.entries, i * ENTRY_SIZE, it.as_ptr() as usize);
            put(&mut f.entries, i * ENTRY_SIZE + ENTRY_SEQ, i as i32);
            f._names.push(n);
            f._defs.push(d);
            f._items.push(it);
        }
        put(&mut f.inv, INV_COUNT, items.len() as i32);
        let base = f.entries.as_ptr() as usize;
        put(&mut f.inv, INV_ENTRIES, base);
        f
    }

    #[test]
    fn reads_entries_and_checks_the_array() {
        let f = fake(&[(1, "item_sword"), (16, "item_bones01")]);
        let inv = f.inv.as_ptr() as usize;
        let base = f.entries.as_ptr() as usize;
        // SAFETY: the fake is laid out like the game's.
        unsafe {
            assert!(in_array(inv, base));
            assert!(in_array(inv, base + ENTRY_SIZE));
            assert!(!in_array(inv, base + 2 * ENTRY_SIZE));
            let e = entry(base + ENTRY_SIZE).unwrap();
            assert_eq!(
                (e.item_type, e.name.as_str(), e.seq),
                (16, "item_bones01", 1)
            );
        }
    }

    /// The detour's decision (without the hook): pinned first for the party
    /// inventory, the game's order for anything else or without pins.
    #[test]
    fn pins_only_the_party_inventory() {
        let party = fake(&[(1, "item_sword"), (16, "item_bones01")]);
        let other = fake(&[(1, "item_sword"), (16, "item_bones01")]);
        PARTY_INVENTORY.store(party.inv.as_ptr() as usize, Ordering::Relaxed);
        let pb = party.entries.as_ptr() as usize;
        let ob = other.entries.as_ptr() as usize;
        set_pins(Pins::parse("bone", Place::Top));
        // SAFETY: the fakes are laid out like the game's.
        unsafe {
            assert_eq!(pinned_less(pb + ENTRY_SIZE, pb), Some(true));
            assert_eq!(pinned_less(pb, pb + ENTRY_SIZE), Some(false));
            // A stack copy against an array element still counts.
            let copy = party.entries[ENTRY_SIZE..].to_vec();
            assert_eq!(pinned_less(copy.as_ptr() as usize, pb), Some(true));
            // Another grid's inventory: the game decides.
            assert_eq!(pinned_less(ob + ENTRY_SIZE, ob), None);
        }
        set_pins(Pins::parse("bone", Place::Section));
        // SAFETY: as above.
        assert_eq!(unsafe { pinned_less(pb + ENTRY_SIZE, pb) }, None);
        set_pins(Pins::parse("", Place::Top));
        // SAFETY: as above.
        assert_eq!(unsafe { pinned_less(pb + ENTRY_SIZE, pb) }, None);
        PARTY_INVENTORY.store(0, Ordering::Relaxed);
        set_pins(Pins::default());
    }
}
