//! `ranger-unarmed`: Cloak of Swiftness also raises melee crit (backlog.md
//! section 9, research.md "ranger-unarmed").
//!
//! A data patch: the passive's `passive_bonus` (applied once) and
//! `passive_bonus_step` (per level above 1) get a `critical_chance` entry,
//! the stat the Thief's Cloak of Shadows uses (melee crit, `Hero+0x180`),
//! which unarmed hits roll on. A second patch updates the English summary.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "ranger-unarmed";
const SKILL: &str = "skills[name=skill_cloak_of_swiftness]";
const SUMMARY: &str = "text_skills_en.skill_cloak_of_swiftness_summary";

/// The patches for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let n = int(settings, "melee_crit_per_level", 2);
    let mut p = PatchText::new("def/def_skill.txt");
    p.expect(&format!("{SKILL}.passive_bonus.ranged_critical_chance"), 2);
    for table in ["passive_bonus", "passive_bonus_step"] {
        p.add(&format!("{SKILL}.{table}.critical_chance"), n);
    }
    let mut text = PatchText::new("text/text_skills_en.txt");
    text.replace(
        SUMMARY,
        "unarmed damage and ranged critical hit chance",
        "unarmed damage, and melee and ranged critical hit chance",
    );
    vec![
        ("def_skill.toml".into(), p.text()),
        ("text_skills_en.toml".into(), text.text()),
    ]
}

pub struct RangerUnarmed;

impl Mod for RangerUnarmed {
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
    Box::new(RangerUnarmed)
}

fn int(settings: &toml::Table, key: &str, default: i64) -> i64 {
    settings
        .get(key)
        .and_then(toml::Value::as_integer)
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    fn with(k: &str, v: i64) -> toml::Table {
        let mut t = defaults();
        t.insert(k.into(), v.into());
        t
    }

    fn doc<'a>(docs: &'a [(String, dft::Doc)], file: &str) -> &'a dft::Doc {
        &docs.iter().find(|(f, _)| f == file).unwrap().1
    }

    #[test]
    fn manifest_parses_and_is_off() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change: off by default");
        for (name, text) in patches(&defaults()) {
            dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn applies_to_the_install() {
        for n in [2, 4] {
            let Some(docs) = on_install(&patches(&with("melee_crit_per_level", n))) else {
                return;
            };
            let skills = doc(&docs, "def/def_skill.txt");
            for table in ["passive_bonus", "passive_bonus_step"] {
                assert_value(
                    skills,
                    &format!("{SKILL}.{table}.critical_chance"),
                    Some(n.into()),
                );
            }
            assert_value(doc(&docs, "text/text_skills_en.txt"), SUMMARY, None);
        }
    }
}
