//! `invisibility-cooldown`: a cooldown on Invisibility (backlog.md
//! section 9, research.md "invisibility-cooldown").
//!
//! A data patch: every skill's cooldown is the def field `cooldown`
//! (SkillDef+0x4c), which the cast copies into the skill's turns-left and
//! CanCastSkill checks; `skill_invisibility` has none. The `add` fails if a
//! game update gives it one, which turns the patch off.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "invisibility-cooldown";
const SKILL: &str = "skills[name=skill_invisibility]";

/// The patch for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let mut p = PatchText::new("def/def_skill.txt");
    p.expect(&format!("{SKILL}.status_effect.type"), "invisibility")
        .add(&format!("{SKILL}.cooldown"), int(settings, "cooldown", 3));
    vec![("def_skill.toml".into(), p.text())]
}

pub struct InvisibilityCooldown;

impl Mod for InvisibilityCooldown {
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
    Box::new(InvisibilityCooldown)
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
        for c in [3, 5] {
            let Some(docs) = on_install(&patches(&with("cooldown", c))) else {
                return;
            };
            let skills = doc(&docs, "def/def_skill.txt");
            assert_value(skills, &format!("{SKILL}.cooldown"), Some(c.into()));
        }
    }
}
