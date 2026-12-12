//! The sort order, independent of the game's memory (unit-tested).
//!
//! The game itself keeps the party inventory sorted: whenever the inventory
//! panel rebuilds its layout it sorts the entry array by (category, entry
//! sequence number), where the category comes from the item type (weapons,
//! armor, jewelry, potions, consumables, food, keys, other, recipes) and the
//! sequence number is an insertion counter. So the order inside a category
//! is "oldest first", and the mod changes that order by renumbering the
//! sequence numbers. It also moves the entries themselves into the new
//! order, so the array, the numbers and the panel agree even before the
//! panel next rebuilds (the save writes the array in its current order).

use std::cmp::Ordering;

/// One inventory entry as the sort sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The game's `ItemType` (item + 0x100).
    pub item_type: i32,
    /// Sell price (item params `price`).
    pub price: i32,
    /// Item definition name (internal id, not the translated name).
    pub name: String,
    /// Stack size.
    pub count: i32,
    /// The entry's current sequence number (keeps the sort stable).
    pub seq: i32,
}

/// The game's inventory category for an item type: the panel's section
/// order (0 weapons, 1 armor and shields, 2 jewelry, 3 potions,
/// 4 consumables, 5 food, 6 keys, 7 everything else, 8 recipes).
pub fn category(item_type: i32) -> i32 {
    match item_type {
        1 => 0,
        2 | 5 | 7 | 8 | 9 | 10 => 1,
        3 | 4 | 6 => 2,
        11 => 3,
        17 => 4,
        12 => 5,
        18 => 6,
        19 => 8,
        _ => 7,
    }
}

/// The game's item type names (its `ItemTypeFromString`, 1.0.7), for the
/// `pinned` setting.
pub const ITEM_TYPES: &[(&str, i32)] = &[
    ("weapon", 1),
    ("shield", 2),
    ("ring", 3),
    ("amulet", 4),
    ("armor", 5),
    ("belt", 6),
    ("helmet", 7),
    ("gloves", 8),
    ("boots", 9),
    ("cloak", 10),
    ("potion", 11),
    ("food", 12),
    ("coins", 13),
    ("book", 14),
    ("mortar", 15),
    ("bone", 16),
    ("consumable", 17),
    ("key", 18),
    ("recipe", 19),
];

/// One entry of the `pinned` setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pin {
    /// Every item of this type (`bone`, `mortar`, ...).
    Type(i32),
    /// Items whose definition name starts with this (`item_bones`).
    Name(String),
}

/// Where pinned items go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    /// First in their own section of the inventory (the game's category).
    #[default]
    Section,
    /// Ahead of every section, at the top of the inventory.
    Top,
}

impl Place {
    pub fn parse(s: &str) -> Place {
        match s {
            "top" => Place::Top,
            _ => Place::Section,
        }
    }
}

/// The `pinned` setting: items that go first, in list order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pins {
    pub pins: Vec<Pin>,
    pub place: Place,
}

impl Pins {
    /// Parses a comma- (or space-) separated list: an item type name from
    /// [`ITEM_TYPES`] (a plural `s` is accepted: `bones`), or else the
    /// start of an item definition name. Case is ignored. Unknown words
    /// are kept as name prefixes (they just match nothing).
    pub fn parse(list: &str, place: Place) -> Pins {
        let pins = list
            .split([',', ' ', ';'])
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .map(|t| {
                let ty = ITEM_TYPES
                    .iter()
                    .find(|(n, _)| *n == t || t.strip_suffix('s') == Some(n))
                    .map(|&(_, v)| v);
                match ty {
                    Some(v) => Pin::Type(v),
                    None => Pin::Name(t),
                }
            })
            .collect();
        Pins { pins, place }
    }

    pub fn is_empty(&self) -> bool {
        self.pins.is_empty()
    }

    /// The item's pin rank: the position of the first pin it matches, or
    /// the number of pins if none (unpinned items sort after pinned ones).
    pub fn rank(&self, item_type: i32, name: &str) -> usize {
        self.pins
            .iter()
            .position(|p| match p {
                Pin::Type(t) => *t == item_type,
                Pin::Name(n) => name.len() >= n.len() && name[..n.len()].eq_ignore_ascii_case(n),
            })
            .unwrap_or(self.pins.len())
    }
}

/// The mod's order: category (the game's, so the panel's sections stay as
/// they are), then item type inside the category (all helmets together,
/// all rings together), then price high to low, then name, then the
/// bigger stack first, then the old order. Pinned items come first in
/// their section, or ([`Place::Top`]) before every section, in pin order.
pub fn compare(a: &Entry, b: &Entry, pins: &Pins) -> Ordering {
    let ra = pins.rank(a.item_type, &a.name);
    let rb = pins.rank(b.item_type, &b.name);
    let (ca, cb) = (category(a.item_type), category(b.item_type));
    let head = match pins.place {
        Place::Top => ra.cmp(&rb).then(ca.cmp(&cb)),
        Place::Section => ca.cmp(&cb).then(ra.cmp(&rb)),
    };
    head.then(a.item_type.cmp(&b.item_type))
        .then(b.price.cmp(&a.price))
        .then_with(|| a.name.cmp(&b.name))
        .then(b.count.cmp(&a.count))
        .then(a.seq.cmp(&b.seq))
}

/// The game's own order with pins on top ([`Place::Top`]), as the
/// comparator detour applies it: pin rank, then the game's (category,
/// seq). Without pins on top, the game's order alone.
pub fn game_less(a: &Entry, b: &Entry, pins: &Pins) -> bool {
    if pins.place == Place::Top && !pins.is_empty() {
        let ra = pins.rank(a.item_type, &a.name);
        let rb = pins.rank(b.item_type, &b.name);
        if ra != rb {
            return ra < rb;
        }
    }
    (category(a.item_type), a.seq) < (category(b.item_type), b.seq)
}

/// Indices of `entries` in the sorted order.
pub fn order(entries: &[Entry], pins: &Pins) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..entries.len()).collect();
    idx.sort_by(|&i, &j| compare(&entries[i], &entries[j], pins));
    idx
}

/// Whether `order` (from [`order`]) changes anything: entries already in
/// that order with sequence numbers already rising.
pub fn is_sorted(entries: &[Entry], order: &[usize]) -> bool {
    order.iter().enumerate().all(|(i, &j)| i == j)
        && entries.windows(2).all(|w| w[0].seq < w[1].seq)
}

/// Pairs (keep, merge) of stackable entries with the same definition name:
/// the second of each pair is to be merged into the first. `stackable[i]`
/// says whether entry `i` stacks.
pub fn duplicate_stacks(entries: &[Entry], stackable: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for j in 0..entries.len() {
        if !stackable[j] {
            continue;
        }
        if let Some(i) = (0..j).find(|&i| stackable[i] && entries[i].name == entries[j].name) {
            out.push((i, j));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(item_type: i32, price: i32, name: &str, seq: i32) -> Entry {
        Entry {
            item_type,
            price,
            name: name.into(),
            count: 1,
            seq,
        }
    }

    #[test]
    fn categories_follow_the_game() {
        assert_eq!(category(1), 0); // weapon
        for t in [2, 5, 7, 8, 9, 10] {
            assert_eq!(category(t), 1);
        }
        for t in [3, 4, 6] {
            assert_eq!(category(t), 2);
        }
        assert_eq!(category(11), 3);
        assert_eq!(category(17), 4);
        assert_eq!(category(12), 5);
        assert_eq!(category(18), 6);
        assert_eq!(category(19), 8);
        for t in [0, 13, 14, 15, 16, 99, -1] {
            assert_eq!(category(t), 7);
        }
    }

    #[test]
    fn sorts_by_category_type_price_name() {
        let v = vec![
            e(12, 5, "bread", 0),     // food
            e(9, 10, "boots_b", 1),   // armor: boots
            e(1, 3, "dagger", 2),     // weapon
            e(7, 10, "helmet", 3),    // armor: helmet
            e(1, 30, "sword", 4),     // weapon, pricier
            e(9, 10, "boots_a", 5),   // armor: boots, same price
            e(5, 50, "chainmail", 6), // armor: body
        ];
        let o = order(&v, &Pins::default());
        let names: Vec<&str> = o.iter().map(|&i| v[i].name.as_str()).collect();
        assert_eq!(
            names,
            [
                "sword",
                "dagger",
                "chainmail",
                "helmet",
                "boots_a",
                "boots_b",
                "bread"
            ]
        );
        assert!(!is_sorted(&v, &o));
    }

    #[test]
    fn stable_for_equal_items() {
        let v = vec![e(11, 5, "potion", 7), e(11, 5, "potion", 3)];
        assert_eq!(order(&v, &Pins::default()), [1, 0]);
        let sorted = vec![e(11, 5, "potion", 0), e(11, 5, "potion", 1)];
        assert!(is_sorted(&sorted, &order(&sorted, &Pins::default())));
    }

    #[test]
    fn already_sorted_needs_rising_seq() {
        let v = vec![e(1, 30, "sword", 5), e(1, 3, "dagger", 5)];
        assert_eq!(order(&v, &Pins::default()), [0, 1]);
        assert!(!is_sorted(&v, &[0, 1]));
    }

    #[test]
    fn finds_duplicate_stacks() {
        let v = vec![
            e(16, 1, "bone", 0),
            e(1, 3, "dagger", 1),
            e(16, 1, "bone", 2),
            e(1, 3, "dagger", 3),
            e(16, 1, "bone", 4),
        ];
        let stack = [true, false, true, false, true];
        assert_eq!(duplicate_stacks(&v, &stack), [(0, 2), (0, 4)]);
    }

    fn named(item_type: i32, name: &str, seq: i32) -> Entry {
        e(item_type, 1, name, seq)
    }

    fn names(v: &[Entry], o: &[usize]) -> Vec<String> {
        o.iter().map(|&i| v[i].name.clone()).collect()
    }

    #[test]
    fn parses_pins() {
        let p = Pins::parse("bones, Mortar ,item_gem_ ; potion", Place::Top);
        assert_eq!(
            p.pins,
            [
                Pin::Type(16),
                Pin::Type(15),
                Pin::Name("item_gem_".into()),
                Pin::Type(11)
            ]
        );
        assert_eq!(p.place, Place::Top);
        assert!(Pins::parse(" , ", Place::Section).is_empty());
        assert_eq!(Place::parse("top"), Place::Top);
        assert_eq!(Place::parse("section"), Place::Section);
        assert_eq!(Place::parse("junk"), Place::Section);
        // Mortar and bones are in "everything else", where the pins matter.
        assert_eq!(category(15), 7);
        assert_eq!(category(16), 7);
    }

    #[test]
    fn rank_by_type_or_name_prefix() {
        let p = Pins::parse("item_mortar, bone", Place::Section);
        assert_eq!(p.rank(15, "item_mortar"), 0);
        assert_eq!(p.rank(16, "item_bones03"), 1);
        assert_eq!(p.rank(1, "ITEM_MORTAR_X"), 0);
        assert_eq!(p.rank(1, "item_sword"), 2);
        assert_eq!(p.rank(1, "item"), 2);
    }

    fn inventory() -> Vec<Entry> {
        vec![
            named(1, "item_sword", 0),    // weapon
            named(0, "item_gem", 1),      // other
            named(16, "item_bones02", 2), // other, pinned
            named(11, "item_potion", 3),  // potion
            named(15, "item_mortar", 4),  // other, pinned
            named(16, "item_bones01", 5), // other, pinned
            named(19, "item_recipe", 6),  // recipe
        ]
    }

    #[test]
    fn pins_within_the_section() {
        let v = inventory();
        let p = Pins::parse("bone, mortar", Place::Section);
        assert_eq!(
            names(&v, &order(&v, &p)),
            [
                "item_sword",
                "item_potion",
                "item_bones01",
                "item_bones02",
                "item_mortar",
                "item_gem",
                "item_recipe"
            ]
        );
    }

    #[test]
    fn pins_on_top() {
        let v = inventory();
        let p = Pins::parse("mortar, bone", Place::Top);
        assert_eq!(
            names(&v, &order(&v, &p)),
            [
                "item_mortar",
                "item_bones01",
                "item_bones02",
                "item_sword",
                "item_potion",
                "item_gem",
                "item_recipe"
            ]
        );
    }

    #[test]
    fn no_pins_is_the_old_order() {
        let v = inventory();
        let o = order(&v, &Pins::default());
        assert_eq!(
            names(&v, &o),
            [
                "item_sword",
                "item_potion",
                "item_gem",
                "item_mortar",
                "item_bones01",
                "item_bones02",
                "item_recipe"
            ]
        );
        // The game's comparator without pins is plain (category, seq).
        let p = Pins::parse("", Place::Top);
        assert!(game_less(&v[0], &v[1], &p));
        assert!(!game_less(&v[2], &v[0], &p));
    }

    /// After a sort renumbers the seqs, the game's own sort (with the
    /// detour's pins) keeps exactly the mod's order, in both places.
    #[test]
    fn game_sort_agrees_after_renumbering() {
        for place in [Place::Section, Place::Top] {
            for list in ["", "bone, mortar", "mortar", "item_gem, potion"] {
                let p = Pins::parse(list, place);
                let v = inventory();
                let o = order(&v, &p);
                let renumbered: Vec<Entry> = o
                    .iter()
                    .enumerate()
                    .map(|(slot, &i)| Entry {
                        seq: slot as i32,
                        ..v[i].clone()
                    })
                    .collect();
                // Shuffle it, then let the "game" sort it back.
                let mut g: Vec<Entry> = renumbered.iter().rev().cloned().collect();
                g.sort_by(|a, b| {
                    if game_less(a, b, &p) {
                        Ordering::Less
                    } else if game_less(b, a, &p) {
                        Ordering::Greater
                    } else {
                        Ordering::Equal
                    }
                });
                assert_eq!(g, renumbered, "{place:?} {list:?}");
                assert!(is_sorted(&renumbered, &order(&renumbered, &p)));
            }
        }
    }
}
