//! The stats page descriptions: the game's `stats_critical_desc` and
//! `stats_ranged_critical_desc` (in `text/text_common_<lang>.txt`, 7
//! languages) end with the formula, "<Dexterity> / 10 + <Bonuses>" and
//! "<Dexterity> / 7 + <Bonuses>". The mod replaces only that part:
//! - a preset (`DEX / n`): the divisor, `" / 10 + "` -> `" / 3 + "`, the
//!   same in every language;
//! - a custom formula: the localized stat name and divisor,
//!   `"Dexterity / 10"` -> the formula as typed.
//!
//! The patches are built from the settings at startup
//! ([`uk_qol_runtime::host::Mod::settings_patches`]), so a change shows from
//! the next game start. A rule left to the game (vanilla, or a custom
//! formula with an error) gets no patch.

use uk_qol_runtime::patchtext::PatchText;

use crate::{GAME_MELEE, GAME_RANGED, Rule, Rules};

/// The game's languages, and each one's word for Dexterity as it stands
/// before the formula's divisor.
pub const LANGS: [(&str, &str); 7] = [
    ("en", "Dexterity"),
    ("de", "Geschicklichkeit"),
    ("fr", "Dextérité"),
    ("es", "Destreza"),
    ("pl", "Zręczność"),
    ("cs", "Obratnost"),
    ("ru", "Ловкость"),
];

const MELEE_KEY: &str = "stats_critical_desc";
const RANGED_KEY: &str = "stats_ranged_critical_desc";

/// One description's replace op for `rule` (game divisor `game`), if any.
fn op(p: &mut PatchText, path: &str, word: &str, game: i32, rule: &Option<Rule>) {
    match rule {
        None => {}
        Some(Rule::Div(n)) => {
            p.replace(path, &format!(" / {game} + "), &format!(" / {n} + "));
        }
        Some(Rule::Custom(text, _)) => {
            p.replace(path, &format!("{word} / {game}"), text);
        }
    }
}

/// The patches for `rules`, one per language, as (name, TOML text).
pub fn patches(rules: &Rules) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (lang, word) in LANGS {
        let table = format!("text_common_{lang}");
        let mut p = PatchText::new(&format!("text/{table}.txt"));
        op(
            &mut p,
            &format!("{table}.{MELEE_KEY}"),
            word,
            GAME_MELEE,
            &rules.melee,
        );
        op(
            &mut p,
            &format!("{table}.{RANGED_KEY}"),
            word,
            GAME_RANGED,
            &rules.ranged,
        );
        if !p.is_empty() {
            out.push((format!("dex_crit_{table}.toml"), p.text()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::formula::Formula;
    use uk_qol_runtime::patchtext::on_install;

    fn custom(t: &str) -> Option<Rule> {
        Some(Rule::Custom(
            t.into(),
            Formula::parse(t, &crate::VAR_NAMES).unwrap(),
        ))
    }

    /// The value at `table.key` of a text document.
    fn value(doc: &dft::Doc, table: &str, key: &str) -> String {
        let t = doc
            .root
            .iter()
            .find(|e| doc.key_name(e.key) == table)
            .unwrap_or_else(|| panic!("{table}"));
        let dft::Value::Table(entries) = &t.value else {
            panic!("{table} is not a table");
        };
        let e = entries
            .iter()
            .find(|e| doc.key_name(e.key) == key)
            .unwrap_or_else(|| panic!("{table}.{key}"));
        match &e.value {
            dft::Value::Str(i) => doc.str(*i),
            v => panic!("{table}.{key}: {v:?}"),
        }
    }

    /// Applies `rules`' patches to the installed game's texts (skipped
    /// without UNDERKEEP_DIR) and checks each description's formula part.
    fn check(rules: &Rules, melee: Option<&str>, ranged: Option<&str>) {
        let patches = patches(rules);
        let Some(docs) = on_install(&patches) else {
            return;
        };
        assert_eq!(docs.len(), LANGS.len());
        for (lang, word) in LANGS {
            let table = format!("text_common_{lang}");
            let (_, doc) = docs
                .iter()
                .find(|(f, _)| *f == format!("text/{table}.txt"))
                .unwrap_or_else(|| panic!("{lang}"));
            for (key, want, game) in [
                (MELEE_KEY, melee, GAME_MELEE),
                (RANGED_KEY, ranged, GAME_RANGED),
            ] {
                let v = value(doc, &table, key);
                match want {
                    Some(w) => {
                        assert!(v.contains(w), "{lang} {key}: no {w:?}");
                        assert!(!v.contains(&format!(" / {game} ")), "{lang} {key}");
                    }
                    None => assert!(v.contains(&format!("{word} / {game} + ")), "{lang} {key}"),
                }
            }
        }
    }

    #[test]
    fn vanilla_has_no_patches() {
        assert!(patches(&Rules::default()).is_empty());
    }

    #[test]
    fn presets_on_install() {
        let r = Rules {
            melee: Some(Rule::Div(3)),
            ranged: Some(Rule::Div(3)),
        };
        assert_eq!(patches(&r).len(), LANGS.len());
        check(&r, Some(" / 3 + "), Some(" / 3 + "));
        let r = Rules {
            melee: Some(Rule::Div(2)),
            ranged: Some(Rule::Div(2)),
        };
        check(&r, Some(" / 2 + "), Some(" / 2 + "));
    }

    #[test]
    fn custom_on_install() {
        let r = Rules {
            melee: custom("floor(DEX / 2) + 2"),
            ranged: custom("min(50, DEX)"),
        };
        check(
            &r,
            Some("= floor(DEX / 2) + 2 + "),
            Some("= min(50, DEX) + "),
        );
        // One formula left to the game: only the other description changes.
        let r = Rules {
            melee: None,
            ranged: custom("DEX x 2"),
        };
        check(&r, None, Some("= DEX x 2 + "));
    }

    #[test]
    fn patches_parse() {
        let r = Rules {
            melee: custom("floor(DEX / 2)"),
            ranged: Some(Rule::Div(3)),
        };
        for (name, text) in patches(&r) {
            let p = dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(p.ops.len(), 2, "{name}");
        }
    }
}
