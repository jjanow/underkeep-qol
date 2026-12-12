//! `forgetfulness-potion`: the last Potion of Forgetfulness moves out of the
//! Tower (backlog.md section 9, research.md "forgetfulness-potion").
//!
//! Three level data patches (`patches/`): a floor potion in Soulforge's
//! Outer Halls (`level_West_Dungeon_1`) and one in The Furnace
//! (`level_West_Dungeon_3`), each a new static entity with an id above the
//! level's `last_static_entity_id` (raised with it), and the potion taken
//! out of the Tower Level 4 chest's loot. Levels go through the same parser
//! as the definitions, each time one loads, so the runtime's data-patch hook
//! applies them.
//!
//! Saves: the game merges a level with the save's snapshot of it by entity
//! id (MergeLevelEntitiesWithSavedEntities, 0x14014d0e0 in 1.0.7): a level
//! entity the save lacks is spawned when its id is above the save's last
//! static id (`if (save_last_static < entity_id)`), otherwise deleted as
//! picked up. So a visited level gets the potion once; after the next save
//! the save's id is the raised one and it never comes back.
//!
//! The guard: the patches only work together (the Tower copy must not go
//! unless both new copies come), but a patch's `expect` guards only its own
//! file, and levels are parsed one at a time as the player enters them. So
//! [`Mod::on_load`] applies all three to the install's level files first
//! and fails (the mod is then off, its patches with it) unless all of them
//! apply: after an update that changes one of the levels, nothing changes.

use std::path::{Path, PathBuf};

use uk_qol_runtime::host::{LoadCtx, Mod};

const ID: &str = "forgetfulness-potion";

/// The mod's data patches: (file name, TOML text).
static PATCHES: &[(&str, &str)] = &[
    (
        "west_dungeon_1.toml",
        include_str!("../patches/west_dungeon_1.toml"),
    ),
    (
        "west_dungeon_3.toml",
        include_str!("../patches/west_dungeon_3.toml"),
    ),
    (
        "tower_level4.toml",
        include_str!("../patches/tower_level4.toml"),
    ),
];

/// The `base/` file of a patched document: `level/X.level` is
/// `level_X.level.rfile`.
fn rfile_name(file: &str) -> String {
    format!("{}.rfile", file.replace('/', "_"))
}

/// Applies every patch to its level file in `base` (the install's `base/`
/// folder), in memory. `Err` names the first file that can't be read or
/// whose patch fails.
fn check(base: &Path) -> Result<(), String> {
    for (name, text) in PATCHES {
        let patch = dft::patch::Patch::parse(text).map_err(|e| format!("{name}: {e}"))?;
        let path = base.join(rfile_name(&patch.file));
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut doc = dft::Doc::parse(&bytes).map_err(|e| format!("{}: {e}", patch.file))?;
        patch
            .apply(&mut doc)
            .map_err(|e| format!("{} doesn't match the mod ({e})", patch.file))?;
    }
    Ok(())
}

/// The game's `base/` folder (next to the exe).
fn base_dir() -> Option<PathBuf> {
    Some(uk_qol_runtime::data_dir()?.parent()?.join("base"))
}

pub struct ForgetfulnessPotion;

impl Mod for ForgetfulnessPotion {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn patches(&self) -> &'static [(&'static str, &'static str)] {
        PATCHES
    }

    fn on_load(&mut self, _cx: &mut LoadCtx) -> Result<(), String> {
        let base = base_dir().ok_or("can't find the game's base folder")?;
        match check(&base) {
            Ok(()) => {
                uk_qol_runtime::log(&format!(
                    "{ID}: the three levels match; potions in the Outer Halls and The Furnace, none in the Tower chest"
                ));
                Ok(())
            }
            Err(e) => {
                let msg = format!(
                    "a game update changed the levels this mod patches, so it changes nothing until it is updated: {e}"
                );
                uk_qol_runtime::log(&format!("{ID}: {msg}"));
                Err(msg)
            }
        }
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(ForgetfulnessPotion)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    fn owned() -> Vec<(String, String)> {
        PATCHES
            .iter()
            .map(|(n, t)| ((*n).to_owned(), (*t).to_owned()))
            .collect()
    }

    #[test]
    fn manifest_and_patches_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "adds a potion: off by default");
        assert!(manifest.settings.is_empty());
        let files: Vec<String> = PATCHES
            .iter()
            .map(|(n, t)| {
                dft::patch::Patch::parse(t)
                    .unwrap_or_else(|e| panic!("{n}: {e}"))
                    .file
            })
            .collect();
        assert_eq!(
            files,
            [
                "level/West_Dungeon_1.level",
                "level/West_Dungeon_3.level",
                "level/Tower_Level4.level"
            ]
        );
        assert_eq!(
            rfile_name("level/Tower_Level4.level"),
            "level_Tower_Level4.level.rfile"
        );
    }

    /// A level-like document: `last_static_entity_id` and one chest.
    fn tiny_level(last: i64, loot: &str) -> dft::Doc {
        let mut doc = dft::Doc::parse(b"\xFFDfT\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00")
            .expect("an empty document");
        let text = format!(
            "file = \"x\"\n[[op]]\nadd = \"last_static_entity_id\"\nvalue = {last}\n\
             [[op]]\nadd = \"entities\"\nvalue = [{{ id = 34, def = \"chest_mausoleum1\", props = {{ loot = \"{loot}\" }} }}]\n"
        );
        dft::patch::Patch::parse(&text)
            .unwrap()
            .apply(&mut doc)
            .unwrap();
        doc
    }

    fn apply(name: &str, doc: &mut dft::Doc) -> Result<(), String> {
        let (_, text) = PATCHES.iter().find(|(n, _)| *n == name).unwrap();
        dft::patch::Patch::parse(text)
            .unwrap()
            .apply(doc)
            .map_err(|e| e.to_string())
    }

    #[test]
    fn guard_refuses_a_changed_level() {
        // The game's last id: the potion goes in above it.
        let mut ok = tiny_level(208, "a");
        apply("west_dungeon_3.toml", &mut ok).unwrap();
        assert_value(&ok, "last_static_entity_id", Some(209.into()));
        assert_value(
            &ok,
            "entities[id=209].def",
            Some("item_respec_potion".into()),
        );
        // An update raised it: the patch fails rather than lowering it.
        let mut newer = tiny_level(210, "a");
        assert!(apply("west_dungeon_3.toml", &mut newer).is_err());
        // The Tower chest without the potion fails too (nothing to take out).
        let mut tower = tiny_level(47, "item_a item_b");
        assert!(apply("tower_level4.toml", &mut tower).is_err());
        let mut tower = tiny_level(47, "item_a item_respec_potion item_b");
        apply("tower_level4.toml", &mut tower).unwrap();
        assert_value(
            &tower,
            "entities[id=34].props.loot",
            Some("item_a item_b".into()),
        );
    }

    #[test]
    fn check_reads_the_install() {
        // With UNDERKEEP_DIR set, the load check passes on the current game.
        if let Some(dir) = std::env::var_os("UNDERKEEP_DIR") {
            check(&Path::new(&dir).join("base")).unwrap();
        }
        // A folder without the levels fails, naming the file.
        let e = check(Path::new("/nonexistent-uk-base")).unwrap_err();
        assert!(e.contains("level_West_Dungeon_1.level.rfile"), "{e}");
    }

    #[test]
    fn applies_to_the_install() {
        let Some(docs) = on_install(&owned()) else {
            return;
        };
        let doc = |f: &str| &docs.iter().find(|(n, _)| n == f).unwrap().1;
        let halls = doc("level/West_Dungeon_1.level");
        assert_value(halls, "last_static_entity_id", Some(358.into()));
        assert_value(
            halls,
            "entities[id=358].def",
            Some("item_respec_potion".into()),
        );
        assert_value(halls, "entities[id=358].x", Some((-23).into()));
        assert_value(halls, "entities[id=358].y", Some((-72).into()));
        assert_value(halls, "entities[id=358].props", None);
        // The tile's other items are untouched.
        assert_value(halls, "entities[id=85].def", Some("item_coins".into()));
        let furnace = doc("level/West_Dungeon_3.level");
        assert_value(furnace, "last_static_entity_id", Some(209.into()));
        assert_value(
            furnace,
            "entities[id=209].def",
            Some("item_respec_potion".into()),
        );
        assert_value(furnace, "entities[id=72].x", Some((-14).into()));
        let tower = doc("level/Tower_Level4.level");
        assert_value(
            tower,
            "entities[id=34].props.loot",
            Some("item_generic_balduran_medail item_mega_heal_potion item_feather_of_mercy".into()),
        );
    }
}
