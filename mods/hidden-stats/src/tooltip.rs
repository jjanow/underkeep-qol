//! The item tooltip's protection lines, renamed to say what they are:
//! "Melee protection" and "Ranged protection" (text keys
//! `item_info_part_blunt_protection` / `item_info_part_ranged_protection`)
//! are Armor that counts only against that kind of attack (the enemy hit
//! adds `Hero+0x140` or `+0x144` to the hero's Armor `+0x134`). The new
//! names use each language's own word for the stats page's Armor
//! (`stats_armor`).
//!
//! One data patch per language, separate from the rows' texts ([`crate::text`]):
//! each starts with an `expect` of the game's current line, so if an update
//! changes a line, only that language's rename is skipped (logged), never
//! the rows' texts. Built from the `armor_tooltips` setting
//! ([`uk_qol_runtime::host::Mod::settings_patches`]), so turning it off
//! takes effect at the next launch.

use uk_qol_runtime::patchtext::PatchText;

/// The setting that turns the rename on.
pub const SETTING: &str = "armor_tooltips";

const MELEE_KEY: &str = "item_info_part_blunt_protection";
const RANGED_KEY: &str = "item_info_part_ranged_protection";

/// One language's lines: the game's (1.0.7) and ours, for melee and ranged.
pub struct Lines {
    pub lang: &'static str,
    pub melee: (&'static str, &'static str),
    pub ranged: (&'static str, &'static str),
}

/// The tooltip lines' markup around the name, as the game writes them.
fn line(name: &str) -> String {
    format!("{{color_text}}{{a:left}}{name}{{a:right}}%1")
}

/// Every language: (game's name, new name), the markup added by [`line`].
/// The French melee line has a space before `{a:right}` in the game's text.
pub const LINES: [Lines; 7] = [
    Lines {
        lang: "en",
        melee: ("Melee protection", "Armor vs melee"),
        ranged: ("Ranged protection", "Armor vs ranged"),
    },
    Lines {
        lang: "de",
        melee: ("Nahkampf-Schadensreduktion", "Rüstung gegen Nahkampf"),
        ranged: ("Fernkampf-Schadensreduktion", "Rüstung gegen Fernkampf"),
    },
    Lines {
        lang: "fr",
        melee: ("Protection contre les dégâts de mêlée ", "Armure en mêlée"),
        ranged: ("Protection à distance", "Armure à distance"),
    },
    Lines {
        lang: "es",
        melee: ("Protección cuerpo a cuerpo", "Armadura cuerpo a cuerpo"),
        ranged: ("Protección a distancia", "Armadura a distancia"),
    },
    Lines {
        lang: "pl",
        melee: ("Ochrona przed bronią białą", "Obrona przed bronią białą"),
        ranged: (
            "Ochrona przed atakami dystansowymi",
            "Obrona przed atakami dystansowymi",
        ),
    },
    Lines {
        lang: "cs",
        melee: ("Ochrana proti útokům zblízka", "Zbroj proti útokům zblízka"),
        ranged: (
            "Ochrana proti útokům na dálku",
            "Zbroj proti útokům na dálku",
        ),
    },
    Lines {
        lang: "ru",
        melee: ("Защита в ближнем бою", "Броня в ближнем бою"),
        ranged: ("Защита от дальних атак", "Броня от дальних атак"),
    },
];

/// The rename patches for the settings: (file name, TOML), none when the
/// setting is off.
pub fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let on = settings
        .get(SETTING)
        .and_then(toml::Value::as_bool)
        .unwrap_or(true);
    if !on {
        return Vec::new();
    }
    LINES
        .iter()
        .map(|l| {
            let table = format!("text_common_{}", l.lang);
            let mut p = PatchText::new(&format!("text/{table}.txt"));
            for (key, (old, new)) in [(MELEE_KEY, l.melee), (RANGED_KEY, l.ranged)] {
                let path = format!("{table}.{key}");
                p.expect(&path, line(old)).set(&path, line(new));
            }
            (format!("armor_tooltips_{}.toml", l.lang), p.text())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    #[test]
    fn one_patch_per_language_unless_off() {
        let p = patches(&toml::Table::new());
        assert_eq!(p.len(), crate::text::LANGS.len());
        for (l, (name, text)) in crate::text::LANGS.iter().zip(&p) {
            assert_eq!(name, &format!("armor_tooltips_{l}.toml"));
            dft::patch::Patch::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        let mut off = toml::Table::new();
        off.insert(SETTING.into(), toml::Value::Boolean(false));
        assert!(patches(&off).is_empty());
    }

    #[test]
    fn renames_on_a_game_like_table() {
        for l in &LINES {
            let table = format!("text_common_{}", l.lang);
            let mut doc = dft::Doc {
                version: 1,
                strings: Vec::new(),
                len_widths: Vec::new(),
                root: Vec::new(),
            };
            let t = doc.intern(&table);
            let mut entries = Vec::new();
            for (key, (old, _)) in [(MELEE_KEY, l.melee), (RANGED_KEY, l.ranged)] {
                let k = doc.intern(key);
                let v = doc.intern(&line(old));
                entries.push(dft::Entry::new(dft::Key::Name(k), dft::Value::Str(v)));
            }
            doc.root.push(dft::Entry::new(
                dft::Key::Name(t),
                dft::Value::Table(entries),
            ));
            let all = patches(&toml::Table::new());
            let (_, text) = all
                .iter()
                .find(|(n, _)| n.ends_with(&format!("_{}.toml", l.lang)))
                .unwrap();
            dft::patch::Patch::parse(text)
                .unwrap()
                .apply(&mut doc)
                .unwrap();
            assert_value(
                &doc,
                &format!("{table}.{MELEE_KEY}"),
                Some(line(l.melee.1).into()),
            );
            assert_value(
                &doc,
                &format!("{table}.{RANGED_KEY}"),
                Some(line(l.ranged.1).into()),
            );
        }
    }

    /// With `UNDERKEEP_DIR` set: every language's patch fits the game's
    /// text (the `expect`s hold) and renames both lines.
    #[test]
    fn fits_the_installed_game() {
        let Some(docs) = on_install(&patches(&toml::Table::new())) else {
            return;
        };
        assert_eq!(docs.len(), LINES.len());
        for l in &LINES {
            let table = format!("text_common_{}", l.lang);
            let (_, doc) = docs
                .iter()
                .find(|(f, _)| f.ends_with(&format!("{table}.txt")))
                .unwrap();
            assert_value(
                doc,
                &format!("{table}.{MELEE_KEY}"),
                Some(line(l.melee.1).into()),
            );
        }
    }
}
