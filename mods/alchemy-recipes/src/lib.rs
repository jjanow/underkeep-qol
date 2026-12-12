//! `alchemy-recipes`: upgrade recipes that don't lose value (backlog.md
//! section 9, research.md "alchemy-recipes").
//!
//! Data patches of `alchemy_recipes` in `def/def.txt`, the list the game
//! builds its recipe table from (`RecipeDef::LoadRecipeDefs`, 0x140220130 in
//! 1.0.7). Crafting takes the first recipe whose ingredients match the
//! mortar exactly (a multiset, in any order), and the party's learned list,
//! the save and `learned-recipes` key on the recipe id only, so changing a
//! recipe's ingredients keeps every learned state. Recipes are selected by
//! id and their old ingredients checked first, so a game update that
//! changes them turns the patch off.
//!
//! - Potions: the three `_dvojka` twins (two lesser potions + flask) take
//!   flask + one lesser potion + Crimsonspire Berries.
//! - Stew: the Hearty Mushroom Stew (four mushrooms) takes the Minor
//!   Mushroom Stew + a mushroom + Crimsonspire Berries.
//!
//! Each change is its own patch file, so one failing leaves the other.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "alchemy-recipes";
const FLASK: &str = "item_empty_flask";
const BERRIES: &str = "item_flower_crimsonspire_berries";
const MUSHROOM: &str = "item_mushroom1";

/// The potion twins: (recipe id, lesser potion, result).
const POTIONS: [(&str, &str, &str); 3] = [
    (
        "item_heal_potion_dvojka",
        "item_minor_heal_potion",
        "item_heal_potion",
    ),
    (
        "item_endurance_potion_dvojka",
        "item_minor_endurance_potion",
        "item_endurance_potion",
    ),
    (
        "item_mana_potion_dvojka",
        "item_minor_mana_potion",
        "item_mana_potion",
    ),
];
const STEW: &str = "item_food_major_mushroom_stew";
const SMALL_STEW: &str = "item_food_minor_mushroom_stew";

fn recipe(id: &str) -> String {
    format!("alchemy_recipes[recipe={id}]")
}

fn list(items: &[&str]) -> toml::Value {
    toml::Value::Array(items.iter().map(|&s| s.into()).collect())
}

fn on(settings: &toml::Table, key: &str) -> bool {
    settings
        .get(key)
        .and_then(toml::Value::as_bool)
        .unwrap_or(true)
}

/// The patches for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if on(settings, "potions") {
        let mut p = PatchText::new("def/def.txt");
        for (id, lesser, result) in POTIONS {
            let r = recipe(id);
            p.expect(&format!("{r}.item"), result)
                .expect(&format!("{r}.ingredients[0]"), FLASK)
                .expect(&format!("{r}.ingredients[1]"), lesser)
                .expect(&format!("{r}.ingredients[2]"), lesser)
                .set(&format!("{r}.ingredients"), list(&[FLASK, lesser, BERRIES]));
        }
        out.push(("potions.toml".into(), p.text()));
    }
    if on(settings, "stew") {
        let r = recipe(STEW);
        let mut p = PatchText::new("def/def.txt");
        p.expect(&format!("{r}.item"), STEW);
        for i in 0..4 {
            p.expect(&format!("{r}.ingredients[{i}]"), MUSHROOM);
        }
        p.set(
            &format!("{r}.ingredients"),
            list(&[SMALL_STEW, MUSHROOM, BERRIES]),
        );
        out.push(("stew.toml".into(), p.text()));
    }
    out
}

pub struct AlchemyRecipes;

impl Mod for AlchemyRecipes {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn settings_patches(&self, settings: &toml::Table) -> Vec<(String, String)> {
        patches(settings)
    }

    fn on_load(&mut self, _cx: &mut LoadCtx) -> Result<(), String> {
        Ok(())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(AlchemyRecipes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dft::{Doc, Key, Value};
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    #[test]
    fn manifest_parses_and_is_off() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change: off by default");
        let all = patches(&defaults());
        assert_eq!(all.len(), 2);
        for (name, text) in all {
            dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        let mut s = defaults();
        s.insert("stew".into(), false.into());
        assert_eq!(patches(&s).len(), 1);
    }

    /// Every recipe as (id, sorted ingredients).
    fn recipes(doc: &Doc) -> Vec<(String, Vec<String>)> {
        let table = |v: &Value| match v {
            Value::Table(t) => t.clone(),
            _ => panic!("not a table"),
        };
        let root = doc
            .root
            .iter()
            .find(|e| matches!(e.key, Key::Name(k) if doc.str(k) == "alchemy_recipes"))
            .unwrap();
        table(&root.value)
            .iter()
            .map(|r| {
                let r = table(&r.value);
                let get = |name: &str| {
                    r.iter()
                        .find(|e| matches!(e.key, Key::Name(k) if doc.str(k) == name))
                        .unwrap()
                        .value
                        .clone()
                };
                let Value::Str(id) = get("recipe") else {
                    panic!()
                };
                let mut ing: Vec<String> = table(&get("ingredients"))
                    .iter()
                    .map(|e| match e.value {
                        Value::Str(s) => doc.str(s),
                        _ => panic!(),
                    })
                    .collect();
                ing.sort();
                (doc.str(id), ing)
            })
            .collect()
    }

    /// With `UNDERKEEP_DIR`: the patches apply, and no two recipes need the
    /// same ingredients (the first match would hide the other).
    #[test]
    fn applies_to_the_install() {
        let Some(docs) = on_install(&patches(&defaults())) else {
            return;
        };
        let def = &docs[0].1;
        let r = recipe("item_mana_potion_dvojka");
        assert_value(
            def,
            &format!("{r}.ingredients[1]"),
            Some("item_minor_mana_potion".into()),
        );
        assert_value(def, &format!("{r}.ingredients[2]"), Some(BERRIES.into()));
        assert_value(
            def,
            &format!("{}.ingredients[0]", recipe(STEW)),
            Some(SMALL_STEW.into()),
        );
        let all = recipes(def);
        assert_eq!(all.len(), 25);
        for (i, (a, ia)) in all.iter().enumerate() {
            for (b, ib) in &all[i + 1..] {
                assert_ne!(ia, ib, "{a} and {b} need the same ingredients");
            }
        }
    }
}
