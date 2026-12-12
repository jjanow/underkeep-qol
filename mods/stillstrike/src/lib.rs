//! `stillstrike`: Stillstrike's paralyze, likelier and longer (backlog.md
//! section 9, research.md "stillstrike").
//!
//! A data patch of the skill's `status_effect` (paralyze, chance 25 +5 per
//! level, 1 round, no step; applied by the ranged shot on a hit that leaves
//! the target alive): set `chance`, `chance_step` and `duration`, add
//! `duration_step`. The English summary's "round." becomes "rounds." when
//! the paralyze can last longer than one.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "stillstrike";
const EFFECT: &str = "skills[name=skill_stillstrike].status_effect";
const SUMMARY: &str = "text_skills_en.skill_stillstrike_summary";

/// The patches for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let duration = int(settings, "duration", 2);
    let step = int(settings, "duration_per_level", 0);
    let mut p = PatchText::new("def/def_skill.txt");
    p.expect(&format!("{EFFECT}.type"), "paralyze")
        .expect(&format!("{EFFECT}.chance"), 25)
        .expect(&format!("{EFFECT}.chance_step"), 5)
        .expect(&format!("{EFFECT}.duration"), 1)
        .set(&format!("{EFFECT}.chance"), int(settings, "chance", 50))
        .set(
            &format!("{EFFECT}.chance_step"),
            int(settings, "chance_per_level", 10),
        )
        .set(&format!("{EFFECT}.duration"), duration)
        .add(&format!("{EFFECT}.duration_step"), step);
    let mut out = vec![("def_skill.toml".into(), p.text())];
    if duration > 1 || step > 0 {
        let mut text = PatchText::new("text/text_skills_en.txt");
        text.replace(
            SUMMARY,
            "{skill_status_duration} round.",
            "{skill_status_duration} rounds.",
        );
        out.push(("text_skills_en.toml".into(), text.text()));
    }
    out
}

pub struct Stillstrike;

impl Mod for Stillstrike {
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
    Box::new(Stillstrike)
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
        let Some(docs) = on_install(&patches(&defaults())) else {
            return;
        };
        let skills = doc(&docs, "def/def_skill.txt");
        assert_value(skills, &format!("{EFFECT}.chance"), Some(50.into()));
        assert_value(skills, &format!("{EFFECT}.chance_step"), Some(10.into()));
        assert_value(skills, &format!("{EFFECT}.duration"), Some(2.into()));
        assert_value(skills, &format!("{EFFECT}.duration_step"), Some(0.into()));
        // One round, as the game: the summary stays.
        let one = patches(&with("duration", 1));
        assert_eq!(one.len(), 1);
        on_install(&one);
    }
}
