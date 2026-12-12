//! `scarlet-shackles`: a longer paralyze from Scarlet Shackles (backlog.md
//! section 9, research.md "scarlet-shackles").
//!
//! The paralyze is not a skill field: the skill's script adds the generic
//! `paralyze` status with `skill_add_status_effect_to_enemy "all"
//! "paralyze"`, whose command takes an optional power and duration
//! (`Hero::SkillAddStatusEffectToEnemy`, 0x140183d40 in 1.0.7; a non-zero 4th
//! argument overrides the def's duration). The patch appends ` 0 N` to that
//! one line with the `replace` op, which fails unless the line occurs once,
//! so a changed script turns the patch off. Patching the global `paralyze`
//! def would change every paralyze in the game.
//!
//! The skill's third stat line hardcodes the duration ("…{color_value}1")
//! in each language: one text patch per language changes the number.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "scarlet-shackles";
const SKILL: &str = "skills[name=skill_scarlet_shackles]";
/// The script line, up to its end.
const LINE: &str = "\"all\" \"paralyze\"\r\n";
/// The game's languages (`text_skills_<lang>` tables).
const LANGS: [&str; 7] = ["en", "de", "fr", "es", "pl", "cs", "ru"];
const VALUE: &str = "{color_value}";

fn duration(settings: &toml::Table) -> i64 {
    settings
        .get("duration")
        .and_then(toml::Value::as_integer)
        .unwrap_or(2)
}

/// The patches for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let n = duration(settings);
    let mut p = PatchText::new("def/def_skill.txt");
    p.expect(&format!("{SKILL}.status_effect.type"), "bleed")
        .replace(
            &format!("{SKILL}.script"),
            LINE,
            &format!("\"all\" \"paralyze\" 0 {n}\r\n"),
        );
    let mut out = vec![("def_skill.toml".to_owned(), p.text())];
    for lang in LANGS {
        let mut t = PatchText::new(&format!("text/text_skills_{lang}.txt"));
        t.replace(
            &format!("text_skills_{lang}.skill_scarlet_shackles_stat_3"),
            &format!("{VALUE}1"),
            &format!("{VALUE}{n}"),
        );
        out.push((format!("text_skills_{lang}.toml"), t.text()));
    }
    out
}

pub struct ScarletShackles;

impl Mod for ScarletShackles {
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
    Box::new(ScarletShackles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::on_install;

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
        assert_eq!(all.len(), 1 + LANGS.len());
        for (name, text) in all {
            dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    /// With `UNDERKEEP_DIR`: every patch applies, and the script line and
    /// each language's stat line now carry the duration.
    #[test]
    fn applies_to_the_install() {
        let mut s = defaults();
        s.insert("duration".into(), 3.into());
        let Some(docs) = on_install(&patches(&s)) else {
            return;
        };
        assert_eq!(docs.len(), 1 + LANGS.len());
        // A replace of the new text by itself applies only if it is there once.
        let holds = |doc: &dft::Doc, path: &str, text: &str| {
            let mut t = PatchText::new("x");
            t.replace(path, text, text);
            dft::patch::Patch::parse(&t.text())
                .unwrap()
                .apply(&mut doc.clone())
                .unwrap_or_else(|e| panic!("{path}: {e}"));
        };
        for (file, doc) in &docs {
            if file == "def/def_skill.txt" {
                holds(doc, &format!("{SKILL}.script"), "\"paralyze\" 0 3\r\n");
            } else {
                let lang = &file["text/text_skills_".len()..file.len() - 4];
                holds(
                    doc,
                    &format!("text_skills_{lang}.skill_scarlet_shackles_stat_3"),
                    "{color_value}3",
                );
            }
        }
    }
}
