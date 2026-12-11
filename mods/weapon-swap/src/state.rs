//! The return of slot II weapons, independent of the game: which weapons a
//! save's sidecar still holds, which of them went back into the party
//! inventory since the save was loaded, and how the sidecar is cleaned up
//! once a save holds them.
//!
//! The sidecar entries this reads are the ones the mod wrote before game
//! 1.0.7 (`heroes."<hero key>".ranged`, `global.parked`, `global.party_items`):
//!
//! ```toml
//! [mods.weapon-swap.global]
//! party_items = "ca6406ee1637c0a1"
//! parked = [{ def = "item_bow", count = 1, cooldown = 0, hero = "1:Bo" }]
//!
//! [mods.weapon-swap.heroes."3:Ingwam".ranged]
//! def = "item_sling"
//! count = 1
//! cooldown = 0
//! ```
//!
//! Rules (never lose a weapon, never add one twice):
//! - Every readable entry is returned, whatever the party looks like now
//!   (a hero who left, a sidecar out of step with its save: saves made on
//!   1.0.7 while the mod was off carry the old entries unchanged).
//! - A weapon is returned at most once per load of a save
//!   ([`Migration::loaded`] starts a new round; [`Migration::take_pending`]
//!   hands each entry out once).
//! - An entry leaves the sidecar only when the game writes a save after the
//!   weapon went into the inventory ([`Migration::on_save`]): that save holds
//!   the weapon. Quitting without saving keeps the entry, and the next load
//!   returns it again (into a game that doesn't have it).
//! - Entries that can't be read, and weapons the game didn't take, stay in
//!   the sidecar untouched.

use uk_qol_runtime::host::ModSaveState;

/// An item as the game saves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredItem {
    pub def: String,
    pub count: i32,
    pub cooldown: i32,
}

impl StoredItem {
    fn from_toml(v: &toml::Value) -> Result<StoredItem, String> {
        let t = v.as_table().ok_or("not a table")?;
        let def = t
            .get("def")
            .and_then(toml::Value::as_str)
            .filter(|s| valid_def(s))
            .ok_or("missing or bad `def`")?
            .to_owned();
        let int = |k: &str, default: i64| -> Result<i32, String> {
            let v = t.get(k).map_or(Some(default), toml::Value::as_integer);
            v.and_then(|v| i32::try_from(v).ok())
                .ok_or_else(|| format!("bad `{k}`"))
        };
        let count = int("count", 1)?;
        if count < 1 {
            return Err("`count` below 1".into());
        }
        let cooldown = int("cooldown", 0)?.max(0);
        Ok(StoredItem {
            def,
            count,
            cooldown,
        })
    }
}

/// A def name as the game writes them: ASCII letters, digits, `_`.
pub fn valid_def(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Sidecar keys of the retired slot (`ranged`: named when the slot took only
/// ranged weapons).
const RANGED: &str = "ranged";
const SHIELD: &str = "shield";
const PARTY_ITEMS: &str = "party_items";
const PARKED: &str = "parked";

/// Where in the sidecar a weapon is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// `heroes."<key>".ranged`.
    Hero(String),
    /// An entry of `global.parked`, with its `hero` field.
    Parked(String),
}

/// A weapon the sidecar holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub source: Source,
    pub item: StoredItem,
}

impl Entry {
    /// The hero's name for messages: the key is `"<hero_id>:<name>"`.
    pub fn hero_name(&self) -> &str {
        let key = match &self.source {
            Source::Hero(k) | Source::Parked(k) => k.as_str(),
        };
        key.split_once(':').map_or(key, |(_, n)| n)
    }
}

/// Reads every weapon the mod's sidecar state holds. Entries that can't be
/// read are reported through `warn` and left out (and so stay in the
/// sidecar).
pub fn entries(st: &ModSaveState, warn: &mut dyn FnMut(String)) -> Vec<Entry> {
    let mut out = Vec::new();
    for (key, t) in &st.heroes {
        if let Some(v) = t.get(RANGED) {
            match StoredItem::from_toml(v) {
                Ok(item) => out.push(Entry {
                    source: Source::Hero(key.clone()),
                    item,
                }),
                Err(e) => warn(format!(
                    "hero {key}: slot II entry unreadable ({e}); left in the sidecar"
                )),
            }
        }
    }
    if let Some(v) = st.global.get(PARKED) {
        match v.as_array() {
            Some(list) => {
                for v in list {
                    match StoredItem::from_toml(v) {
                        Ok(item) => out.push(Entry {
                            source: Source::Parked(parked_hero(v)),
                            item,
                        }),
                        Err(e) => warn(format!(
                            "parked weapon unreadable ({e}); left in the sidecar"
                        )),
                    }
                }
            }
            None => warn("`parked` isn't a list; left in the sidecar".into()),
        }
    }
    out
}

fn parked_hero(v: &toml::Value) -> String {
    v.get("hero")
        .and_then(toml::Value::as_str)
        .unwrap_or("?")
        .to_owned()
}

/// Removes `e` from the sidecar state, if it's still there. Returns whether
/// it was.
fn remove(st: &mut ModSaveState, e: &Entry) -> bool {
    match &e.source {
        Source::Hero(key) => {
            let Some(t) = st.heroes.get_mut(key) else {
                return false;
            };
            let same = t
                .get(RANGED)
                .is_some_and(|v| StoredItem::from_toml(v).as_ref() == Ok(&e.item));
            if same {
                t.remove(RANGED);
            }
            same
        }
        Source::Parked(hero) => {
            let Some(list) = st
                .global
                .get_mut(PARKED)
                .and_then(toml::Value::as_array_mut)
            else {
                return false;
            };
            let at = list.iter().position(|v| {
                StoredItem::from_toml(v).as_ref() == Ok(&e.item) && parked_hero(v) == *hero
            });
            if let Some(i) = at {
                list.remove(i);
            }
            at.is_some()
        }
    }
}

/// Drops what is left once no weapon remains: hero tables holding only the
/// old shield note (a def name, not an item), an empty `parked` list and
/// the party fingerprint.
fn tidy(st: &mut ModSaveState) {
    for t in st.heroes.values_mut() {
        if !t.contains_key(RANGED) {
            t.remove(SHIELD);
        }
    }
    st.heroes.retain(|_, t| !t.is_empty());
    if st
        .global
        .get(PARKED)
        .and_then(toml::Value::as_array)
        .is_some_and(Vec::is_empty)
    {
        st.global.remove(PARKED);
    }
    let weapons_left =
        st.heroes.values().any(|t| t.contains_key(RANGED)) || st.global.contains_key(PARKED);
    if !weapons_left {
        st.global.remove(PARTY_ITEMS);
    }
}

/// The mod's state between a load and the saves after it.
#[derive(Debug, Default)]
pub struct Migration {
    /// Whether a save was loaded (or a game started) since the mod was
    /// turned on. Until then it knows nothing about the game in play and
    /// leaves the sidecar as it is.
    active: bool,
    /// Weapons still to return to the inventory.
    pending: Vec<Entry>,
    /// Weapons returned since the load and not yet in a save.
    moved: Vec<Entry>,
    /// Weapons the game didn't take; they stay in the sidecar.
    failed: Vec<Entry>,
}

impl Migration {
    /// A save was loaded (or a new game started, with an empty state):
    /// forgets the game state being replaced and queues every weapon of
    /// this one.
    pub fn loaded(&mut self, st: &ModSaveState, warn: &mut dyn FnMut(String)) {
        *self = Migration {
            active: true,
            pending: entries(st, warn),
            ..Migration::default()
        };
    }

    /// The weapons to return now, each handed out once per load.
    pub fn take_pending(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.pending)
    }

    /// `e` (from [`Migration::take_pending`]) is in the party inventory.
    pub fn returned(&mut self, e: Entry) {
        self.moved.push(e);
    }

    /// The game didn't take `e`; it stays in the sidecar.
    pub fn refused(&mut self, e: Entry) {
        self.failed.push(e);
    }

    /// Whether some weapon still waits for the next frame.
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn failed(&self) -> &[Entry] {
        &self.failed
    }

    /// The game wrote a save (called only after it succeeded). The state
    /// passed in is the sidecar of the game in play; the weapons returned
    /// since the load are in that save now, so their entries go. Returns
    /// the entries removed.
    pub fn on_save(&mut self, st: &mut ModSaveState) -> Vec<Entry> {
        if !self.active {
            return Vec::new();
        }
        let done = std::mem::take(&mut self.moved);
        let mut removed = Vec::new();
        for e in done {
            if remove(st, &e) {
                removed.push(e);
            }
        }
        tidy(st);
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(def: &str) -> StoredItem {
        StoredItem {
            def: def.into(),
            count: 1,
            cooldown: 2,
        }
    }

    fn sidecar(text: &str) -> ModSaveState {
        let mut root: toml::Table = text.parse().unwrap();
        let mut st = ModSaveState::default();
        if let Some(toml::Value::Table(h)) = root.remove("heroes") {
            for (k, v) in h {
                st.heroes.insert(k, v.as_table().unwrap().clone());
            }
        }
        if let Some(toml::Value::Table(g)) = root.remove("global") {
            st.global = g;
        }
        st
    }

    /// The shape the old mod wrote: two heroes, one with a shield note, a
    /// parked weapon, the fingerprint and a key of another kind.
    const OLD: &str = r#"
        [global]
        party_items = "abc"
        seen_warning = true
        parked = [{ def = "item_bow", count = 1, cooldown = 2, hero = "1:Bo" }]

        [heroes."0:Ann".ranged]
        def = "item_sling"
        count = 1
        cooldown = 2

        [heroes."3:Di"]
        shield = "item_wooden_shield"
        ranged = { def = "item_greatsword", count = 1, cooldown = 2 }
    "#;

    fn no_warn(s: String) {
        panic!("unexpected warning: {s}");
    }

    #[test]
    fn reads_every_entry() {
        let e = entries(&sidecar(OLD), &mut no_warn);
        assert_eq!(
            e,
            vec![
                Entry {
                    source: Source::Hero("0:Ann".into()),
                    item: item("item_sling"),
                },
                Entry {
                    source: Source::Hero("3:Di".into()),
                    item: item("item_greatsword"),
                },
                Entry {
                    source: Source::Parked("1:Bo".into()),
                    item: item("item_bow"),
                },
            ]
        );
        assert_eq!(e[0].hero_name(), "Ann");
        assert_eq!(e[2].hero_name(), "Bo");
        assert!(entries(&ModSaveState::default(), &mut no_warn).is_empty());
    }

    #[test]
    fn unreadable_entries_stay() {
        let mut st = sidecar(
            r#"
            [heroes."0:Ann".ranged]
            def = "bad name!"
            [heroes."1:Bo".ranged]
            def = "item_dagger"
            count = 0
            [heroes."2:Cy".ranged]
            def = "item_mace"
            "#,
        );
        let mut warns = Vec::new();
        let mut m = Migration::default();
        m.loaded(&st, &mut |w| warns.push(w));
        assert_eq!(warns.len(), 2);
        let p = m.take_pending();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].item.count, 1); // defaults
        assert_eq!(p[0].item.cooldown, 0);
        m.returned(p[0].clone());
        m.on_save(&mut st);
        assert_eq!(st.heroes.len(), 2);
        assert!(st.heroes["0:Ann"].contains_key("ranged"));
        assert!(st.heroes["1:Bo"].contains_key("ranged"));
    }

    #[test]
    fn cleared_only_after_a_save() {
        let mut st = sidecar(OLD);
        let mut m = Migration::default();
        m.loaded(&st, &mut no_warn);
        // A save before the weapons went back clears nothing.
        assert!(m.on_save(&mut st).is_empty());
        assert_eq!(st, sidecar(OLD));
        for e in m.take_pending() {
            m.returned(e);
        }
        let removed = m.on_save(&mut st);
        assert_eq!(removed.len(), 3);
        // Only the unrelated key is left.
        assert!(st.heroes.is_empty());
        assert_eq!(st.global.len(), 1);
        assert_eq!(st.global["seen_warning"].as_bool(), Some(true));
        // A second save changes nothing.
        let before = st.clone();
        assert!(m.on_save(&mut st).is_empty());
        assert_eq!(st, before);
    }

    #[test]
    fn quitting_without_saving_returns_them_again() {
        let st = sidecar(OLD);
        let mut m = Migration::default();
        m.loaded(&st, &mut no_warn);
        for e in m.take_pending() {
            m.returned(e);
        }
        // No save; the same save is loaded again: same three weapons.
        m.loaded(&st, &mut no_warn);
        assert_eq!(m.take_pending().len(), 3);
    }

    #[test]
    fn returned_once_per_load() {
        let st = sidecar(OLD);
        let mut m = Migration::default();
        m.loaded(&st, &mut no_warn);
        assert!(m.has_pending());
        assert_eq!(m.take_pending().len(), 3);
        assert!(!m.has_pending());
        assert!(m.take_pending().is_empty());
    }

    #[test]
    fn refused_weapons_stay() {
        let mut st = sidecar(OLD);
        let mut m = Migration::default();
        m.loaded(&st, &mut no_warn);
        for e in m.take_pending() {
            if e.item.def == "item_bow" {
                m.refused(e);
            } else {
                m.returned(e);
            }
        }
        assert_eq!(m.failed().len(), 1);
        m.on_save(&mut st);
        assert!(st.heroes.is_empty());
        let parked = st.global["parked"].as_array().unwrap();
        assert_eq!(parked.len(), 1);
        // A weapon is left, so the fingerprint stays with it.
        assert_eq!(st.global["party_items"].as_str(), Some("abc"));
    }

    #[test]
    fn untouched_before_a_load() {
        // Turned on mid-game: it doesn't know the game in play.
        let mut st = sidecar(OLD);
        let mut m = Migration::default();
        assert!(m.on_save(&mut st).is_empty());
        assert_eq!(st, sidecar(OLD));
    }

    #[test]
    fn only_the_returned_copy_goes() {
        // Two identical parked weapons, one returned: one stays.
        let mut st = sidecar(
            r#"
            [global]
            parked = [
                { def = "item_bow", count = 1, cooldown = 0, hero = "1:Bo" },
                { def = "item_bow", count = 1, cooldown = 0, hero = "1:Bo" },
            ]
            "#,
        );
        let mut m = Migration::default();
        m.loaded(&st, &mut no_warn);
        let mut p = m.take_pending();
        assert_eq!(p.len(), 2);
        m.returned(p.remove(0));
        m.refused(p.remove(0));
        m.on_save(&mut st);
        assert_eq!(st.global["parked"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn changed_entry_is_not_removed() {
        // The carried state no longer holds that weapon (another one is
        // there): nothing is removed.
        let mut st = sidecar(OLD);
        let mut m = Migration::default();
        m.loaded(&st, &mut no_warn);
        for e in m.take_pending() {
            m.returned(e);
        }
        st.heroes.get_mut("0:Ann").unwrap().insert(
            "ranged".into(),
            toml::Value::Table(
                [("def".to_owned(), toml::Value::from("item_axe"))]
                    .into_iter()
                    .collect(),
            ),
        );
        let removed = m.on_save(&mut st);
        assert_eq!(removed.len(), 2);
        assert!(st.heroes["0:Ann"].contains_key("ranged"));
    }

    #[test]
    fn another_load_forgets_the_returned_weapons() {
        // Returned from save A, then save B is loaded (A's game state is
        // gone): saving B must not remove B's own entry for the same weapon.
        let a = sidecar(OLD);
        let mut m = Migration::default();
        m.loaded(&a, &mut no_warn);
        for e in m.take_pending() {
            m.returned(e);
        }
        let mut b = sidecar(OLD);
        m.loaded(&b, &mut no_warn);
        assert!(m.on_save(&mut b).is_empty());
        assert_eq!(b, sidecar(OLD));
    }

    #[test]
    fn new_game_is_empty() {
        let mut m = Migration::default();
        m.loaded(&ModSaveState::default(), &mut no_warn);
        assert!(!m.has_pending());
        let mut st = ModSaveState::default();
        assert!(m.on_save(&mut st).is_empty());
        assert_eq!(st, ModSaveState::default());
    }
}
