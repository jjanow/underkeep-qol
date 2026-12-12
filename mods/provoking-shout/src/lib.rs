//! `provoking-shout`: Provoking Shout also makes the Warrior immune to
//! critical hits while it lasts (backlog.md section 9, research.md
//! "provoking-shout").
//!
//! A data patch, no code: the `provoking_shout` status effect in
//! `def/def.txt` gets `bonus: { immunity_to_critical = 1 }`. Status effects'
//! `bonus` tables go through the same stat parser as items, and
//! `Hero::RecalcStats` ORs every active effect's block into the hero, so
//! the flag (`Hero+0x205`, the one Cloak of Ironveil sets) is on exactly
//! while the effect is; the enemy hit (0x14012f700 in 1.0.7) then skips the
//! crit multiplier and prints the game's own "immune to critical" line.
//! Champion's Grip feeds `immunity_to_stun` the same way. The `add` fails if
//! a game update gives the status a `bonus` of its own, which turns the
//! patch off instead of overwriting it.
//!
//! A second patch adds a clause to the English skill summary; it is a
//! separate file, so a changed text only loses the clause.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "provoking-shout";
const STATUS: &str = "status_effects.provoking_shout";
const SUMMARY: &str = "text_skills_en.skill_provoking_shout_summary";

/// The patches: (file name, TOML text).
fn patches() -> Vec<(String, String)> {
    let mut bonus = toml::Table::new();
    bonus.insert("immunity_to_critical".into(), 1.into());
    let mut def = PatchText::new("def/def.txt");
    def.expect(&format!("{STATUS}.combine"), "replace")
        .add(&format!("{STATUS}.bonus"), toml::Value::Table(bonus));
    let mut text = PatchText::new("text/text_skills_en.txt");
    text.replace(
        SUMMARY,
        " rounds.",
        " rounds. While it lasts, the warrior is immune to critical hits.",
    );
    vec![
        ("def.toml".into(), def.text()),
        ("text_skills_en.toml".into(), text.text()),
    ]
}

pub struct ProvokingShout;

impl Mod for ProvokingShout {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn settings_patches(&self, _settings: &toml::Table) -> Vec<(String, String)> {
        patches()
    }

    fn on_load(&mut self, _cx: &mut LoadCtx) -> Result<(), String> {
        Ok(())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(ProvokingShout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    #[test]
    fn manifest_parses_and_is_off() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change: off by default");
        for (name, text) in patches() {
            dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    /// With `UNDERKEEP_DIR`: the patches apply to the game's files.
    #[test]
    fn applies_to_the_install() {
        let Some(docs) = on_install(&patches()) else {
            return;
        };
        let def = &docs.iter().find(|(f, _)| f == "def/def.txt").unwrap().1;
        assert_value(
            def,
            &format!("{STATUS}.bonus.immunity_to_critical"),
            Some(1.into()),
        );
        let text = &docs
            .iter()
            .find(|(f, _)| f.contains("skills_en"))
            .unwrap()
            .1;
        assert_value(text, SUMMARY, None);
    }
}
