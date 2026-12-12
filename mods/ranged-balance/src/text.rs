//! The character sheet's Dexterity description (`stats_dex_desc` in
//! `text/text_common_<lang>.txt`, 7 languages) states the ranged rule,
//! "Ranged Hit Chance = Dexterity x 9 - enemy evasion" (Czech writes `×`).
//! With a rule other than the game's the mod replaces that part:
//! - `dex_x10`: `" x 9 - "` -> `" x 10 - "`;
//! - a custom formula: `"<Dexterity> x 9"` -> the formula as typed.
//!
//! Built from the settings at startup, so a change shows from the next game
//! start. The game's rule (or a custom formula with an error) gets no patch.

use uk_qol_runtime::patchtext::PatchText;

use crate::HitRule;

/// The game's languages, each one's word for Dexterity and its times sign,
/// as they stand before the 9.
pub const LANGS: [(&str, &str, &str); 7] = [
    ("en", "Dexterity", "x"),
    ("de", "Geschicklichkeit", "x"),
    ("fr", "Dextérité", "x"),
    ("es", "Destreza", "x"),
    ("pl", "Zręczność", "x"),
    ("cs", "Obratnost", "×"),
    ("ru", "Ловкость", "x"),
];

pub const KEY: &str = "stats_dex_desc";

/// The patches for `rule`, one per language, as (name, TOML text).
pub fn patches(rule: &HitRule) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (lang, word, times) in LANGS {
        let table = format!("text_common_{lang}");
        let path = format!("{table}.{KEY}");
        let mut p = PatchText::new(&format!("text/{table}.txt"));
        match rule {
            HitRule::Game => continue,
            HitRule::Times(n) => {
                p.replace(
                    &path,
                    &format!(" {times} 9 - "),
                    &format!(" {times} {n} - "),
                );
            }
            HitRule::Custom(text, _) => {
                p.replace(&path, &format!("{word} {times} 9"), text);
            }
        }
        out.push((format!("ranged_balance_{table}.toml"), p.text()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::patchtext::on_install;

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

    #[test]
    fn no_patch_for_the_game_rule() {
        assert!(patches(&HitRule::Game).is_empty());
        assert_eq!(patches(&HitRule::Times(10)).len(), 7);
    }

    /// The patches apply to the installed game's texts (skipped without
    /// UNDERKEEP_DIR) and put the rule in every language.
    #[test]
    fn patches_fit_the_game() {
        let custom = crate::hit_rule(&crate::tests::with(
            &crate::tests::defaults(),
            "hit_formula",
            "custom",
        ))
        .0;
        for (rule, want) in [(HitRule::Times(10), None), (custom, Some("DEX * 10"))] {
            let Some(docs) = on_install(&patches(&rule)) else {
                eprintln!("UNDERKEEP_DIR not set; skipped");
                return;
            };
            assert_eq!(docs.len(), 7);
            for (lang, word, times) in LANGS {
                let table = format!("text_common_{lang}");
                let doc = &docs
                    .iter()
                    .find(|(f, _)| *f == format!("text/{table}.txt"))
                    .unwrap()
                    .1;
                let v = value(doc, &table, KEY);
                match want {
                    None => assert!(v.contains(&format!("{word} {times} 10 - ")), "{lang}: {v}"),
                    Some(f) => assert!(v.contains(&format!("= {f} - ")), "{lang}: {v}"),
                }
                assert!(!v.contains(&format!(" {times} 9 - ")), "{lang}");
            }
        }
    }
}
