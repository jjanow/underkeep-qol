//! `divine-guard`: Divine Guard's Armor lasts longer with skill level
//! (backlog.md section 9, research.md "divine-guard").
//!
//! A data patch: Divine Guard is a passive whose `status_effect`
//! (`paladin_divine_guard`, +level Armor) PaySkillCost adds on every Zeal
//! spend, with the duration rolled from the skill's own `duration` plus
//! `duration_step` per level above 1 (0x140195080 in 1.0.7). The game has
//! `duration = 1` and no step; the patch sets the first and adds the
//! second. The status combines by "replace", so a new spend refreshes it.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "divine-guard";
const EFFECT: &str = "skills[name=skill_divine_guard].status_effect";

/// The patch for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let mut p = PatchText::new("def/def_skill.txt");
    p.expect(&format!("{EFFECT}.type"), "paladin_divine_guard")
        .expect(&format!("{EFFECT}.duration"), 1)
        .set(&format!("{EFFECT}.duration"), int(settings, "duration", 1))
        .add(
            &format!("{EFFECT}.duration_step"),
            int(settings, "duration_per_level", 1),
        );
    vec![("def_skill.toml".into(), p.text())]
}

pub struct DivineGuard;

impl Mod for DivineGuard {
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
    Box::new(DivineGuard)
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
        for (d, step) in [(1, 1), (2, 0)] {
            let mut s = with("duration", d);
            s.insert("duration_per_level".into(), step.into());
            let Some(docs) = on_install(&patches(&s)) else {
                return;
            };
            let skills = doc(&docs, "def/def_skill.txt");
            assert_value(skills, &format!("{EFFECT}.duration"), Some(d.into()));
            assert_value(
                skills,
                &format!("{EFFECT}.duration_step"),
                Some(step.into()),
            );
        }
    }
}
