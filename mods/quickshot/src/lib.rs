//! `quickshot`: Quickshot's second shot, certain or likelier (backlog.md
//! section 9, research.md "quickshot").
//!
//! A data patch: the Quickshot driver (0x140133ce0 in 1.0.7) fires the
//! second shot when `rand(1..100) <= chance + chance_step x (level - 1)`, both
//! def fields (20 and 5 in the game), so `chance = 100` makes it certain.
//! The `expect`s on the game's values turn the patch off if an update
//! retunes the skill.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "quickshot";
const SKILL: &str = "skills[name=skill_quickshot]";

/// The patch for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let mut p = PatchText::new("def/def_skill.txt");
    p.expect(&format!("{SKILL}.chance"), 20)
        .expect(&format!("{SKILL}.chance_step"), 5)
        .set(&format!("{SKILL}.chance"), int(settings, "chance", 100))
        .set(
            &format!("{SKILL}.chance_step"),
            int(settings, "chance_per_level", 0),
        );
    vec![("def_skill.toml".into(), p.text())]
}

pub struct Quickshot;

impl Mod for Quickshot {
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
    Box::new(Quickshot)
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
        for (c, step) in [(100, 0), (30, 10)] {
            let mut s = with("chance", c);
            s.insert("chance_per_level".into(), step.into());
            let Some(docs) = on_install(&patches(&s)) else {
                return;
            };
            let skills = doc(&docs, "def/def_skill.txt");
            assert_value(skills, &format!("{SKILL}.chance"), Some(c.into()));
            assert_value(skills, &format!("{SKILL}.chance_step"), Some(step.into()));
        }
    }
}
