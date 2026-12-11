//! `weapon-swap`, retired: game 1.0.7 has its own weapon sets (README,
//! `weapon-swap`). Before that the mod kept a second weapon per hero
//! ("slot II") in the save's sidecar, outside the game's save. It now only
//! gives those weapons back:
//!
//! - When a save is loaded, every weapon its sidecar holds in slot II (or
//!   parked) is created and added to the party inventory on the next
//!   frame, with a message naming the weapon and the hero, and a log line.
//! - The sidecar entry goes only when the game next writes a save (which
//!   then holds the weapon). Quit without saving and the next load returns
//!   it again; each load returns it once. A weapon the game doesn't take
//!   stays in the sidecar, with a message. See `state` for the rules.
//!
//! Once every save that had a weapon in slot II was loaded and saved, the
//! mod can be turned off or uninstalled.

mod game;
mod state;

use uk_qol_runtime::egui;
use uk_qol_runtime::host::{FrameCtx, LoadCtx, Mod, ModSaveState};

use game::Game;
use state::{Entry, Migration, Source};

const ID: &str = "weapon-swap";

/// Lines kept for the mod's section of the overlay menu.
const MAX_MESSAGES: usize = 12;

#[derive(Default)]
pub struct WeaponSwap {
    game: Option<Game>,
    migration: Migration,
    messages: Vec<String>,
}

fn log(msg: &str) {
    uk_qol_runtime::log(&format!("{ID}: {msg}"));
}

/// A def name as words: `item_short_bow` -> `short bow`.
fn item_words(def: &str) -> String {
    def.strip_prefix("item_").unwrap_or(def).replace('_', " ")
}

fn describe(e: &Entry) -> String {
    let what = item_words(&e.item.def);
    if e.item.count > 1 {
        format!("{what} x{}", e.item.count)
    } else {
        what
    }
}

/// The weapon and where it was, for messages: "Ingwam's slot II weapon
/// (sling)", or for one the old mod had parked (its hero had left, or its
/// sidecar didn't match the save, so it may be in the party already) "a
/// parked slot II weapon (bow, from Bo)".
fn whose(e: &Entry) -> String {
    let what = describe(e);
    match &e.source {
        Source::Hero(_) => format!("{}'s slot II weapon ({what})", e.hero_name()),
        Source::Parked(_) => match e.hero_name() {
            "?" | "" => format!("a parked slot II weapon ({what})"),
            hero => format!("a parked slot II weapon ({what}, from {hero})"),
        },
    }
}

impl WeaponSwap {
    /// Logs `msg`, shows it over the game and keeps it for the menu.
    fn tell(&mut self, msg: String) {
        log(&msg);
        uk_qol_runtime::toast::show(format!("Weapon swap: {msg}"));
        self.messages.push(msg);
        if self.messages.len() > MAX_MESSAGES {
            self.messages.remove(0);
        }
    }

    fn return_weapons(&mut self, game: Game) {
        for e in self.migration.take_pending() {
            let whose = whose(&e);
            match game.put_in_inventory(&e.item) {
                Ok(()) => {
                    self.tell(format!(
                        "{whose} is back in the party inventory. Save the game to keep it \
                         there."
                    ));
                    self.migration.returned(e);
                }
                Err(err) => {
                    self.tell(format!(
                        "couldn't return {whose}: {err}. It stays in the mod's save data; \
                         check the inventory, then load the save again."
                    ));
                    self.migration.refused(e);
                }
            }
        }
    }
}

impl Mod for WeaponSwap {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let base = cx.base;
        let pats = cx.patterns;
        // SAFETY: addresses from this mod's verified patterns.
        let game = unsafe {
            Game::new(|n| {
                pats.get(n)
                    .map(|&rva| base + rva as usize)
                    .ok_or_else(|| format!("pattern {n} not resolved"))
            })
        }?;
        self.game = Some(game);
        // Turned on (again) mid-game: it wasn't told which save is in play,
        // so it waits for the next load and leaves sidecars alone until then.
        self.migration = Migration::default();
        Ok(())
    }

    fn on_unload(&mut self) {
        // While off it isn't told about loads; what it knew may belong to
        // another save by the time it's back on.
        self.migration = Migration::default();
    }

    fn on_frame(&mut self, _cx: &mut FrameCtx) {
        if let Some(game) = self.game
            && self.migration.has_pending()
        {
            self.return_weapons(game);
        }
    }

    fn on_save(&mut self, st: &mut ModSaveState) {
        for e in self.migration.on_save(st) {
            log(&format!(
                "saved with {}'s {} in the inventory; its slot II entry is cleared",
                e.hero_name(),
                e.item.def
            ));
        }
    }

    fn on_load_save(&mut self, st: &ModSaveState) {
        let mut warns = Vec::new();
        self.migration.loaded(st, &mut |w| warns.push(w));
        for w in warns {
            self.tell(w);
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.label(
            "Retired: the game has its own weapon sets since 1.0.7. This mod only returns \
             weapons left in its old slot II to the party inventory when a save is loaded; \
             save the game afterwards.",
        );
        let failed = self.migration.failed();
        if !failed.is_empty() {
            ui.label(format!(
                "Kept in the mod's save data (not returned): {}",
                failed.iter().map(describe).collect::<Vec<_>>().join(", ")
            ));
        }
        for m in &self.messages {
            ui.label(m);
        }
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(WeaponSwap::default())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};

    #[test]
    fn words() {
        assert_eq!(item_words("item_short_bow"), "short bow");
        assert_eq!(item_words("sling"), "sling");
        let e = |source| Entry {
            source,
            item: state::StoredItem {
                def: "item_sling".into(),
                count: 1,
                cooldown: 0,
            },
        };
        assert_eq!(
            whose(&e(Source::Hero("3:Ingwam".into()))),
            "Ingwam's slot II weapon (sling)"
        );
        assert_eq!(
            whose(&e(Source::Parked("slot 2".into()))),
            "a parked slot II weapon (sling, from slot 2)"
        );
        assert_eq!(
            whose(&e(Source::Parked("?".into()))),
            "a parked slot II weapon (sling)"
        );
    }

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(manifest.settings.is_empty());
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 4);
    }

    /// Resolves every pattern against the game's exe when it's installed
    /// (skipped otherwise) and checks the addresses found in 1.0.7.
    #[test]
    fn patterns_resolve_on_installed_game() {
        use uk_qol_runtime::host::resolve_pattern;
        use uk_qol_runtime::pattern::Image;
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let exe = std::path::PathBuf::from(home)
            .join(".local/share/Steam/steamapps/common/Underkeep/underkeep.exe");
        let Ok(file) = std::fs::read(&exe) else {
            return;
        };
        let build = uk_qol_runtime::build::detect_from_file(&exe)
            .unwrap()
            .sha256_hex();
        if build != "97d0124cdc079fc206d439935941a959c75ae29fcad4482abe759ca7f1ddbc15" {
            return; // another game version
        }
        let mapped = uk_qol_runtime::pe::map_file(&file).unwrap();
        let img = Image::new(&mapped).unwrap();
        let expected: BTreeMap<&str, u32> = [
            ("item_create", 0x142450),
            ("item_take", 0x143420),
            ("inventory_add", 0x199d80),
            ("party_inventory", 0x442450),
        ]
        .into_iter()
        .collect();
        let pats = PatternFile::parse(include_str!("../patterns.toml")).unwrap();
        for p in &pats.patterns {
            let r = resolve_pattern(&img, p, Some(&build))
                .unwrap_or_else(|e| panic!("{}: {e}", p.name));
            assert_eq!(Some(&r.rva), expected.get(p.name.as_str()), "{}", p.name);
        }
    }
}
