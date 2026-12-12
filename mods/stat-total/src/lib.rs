//! `stat-total`: every race rolls the same base stat total (backlog.md
//! section 10 `stat-allocation`, part (a); research.md "stat-allocation").
//!
//! A data patch. The creator's roll (Hero::RollBaseStatsFromClassAndRace2,
//! 0x140174820 in 1.0.7) draws STR/DEX/END/WIS inside the race's ranges,
//! sets the class's main stat from the class range plus the race's modifier,
//! then nudges the other stats by 1 (inside their race ranges) until the
//! total is inside `global_params.base_stats_<race>.stats_range` (22-24 for
//! humans and elks, 23-25 for dwarves, horemounts and slugmen, 22-25 for
//! ravens), re-rolling up to 100 times. Setting both ends of every race's
//! range to the same number makes every roll add up to it. 24 to 28 is what
//! every race and class can reach (dwarf thieves and archers don't go below
//! 24, slugman Blood Mages not above 28), so the setting is bounded to that.
//! The `expect`s on the game's ranges turn the patch off if an update
//! changes them.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "stat-total";

/// Each race's `stats_range` in game 1.0.7: (race, min, max).
pub const RANGES: [(&str, i64, i64); 6] = [
    ("human", 22, 24),
    ("dwarf", 23, 25),
    ("elk", 22, 24),
    ("horemount", 23, 25),
    ("raven", 22, 25),
    ("slugman", 23, 25),
];

/// The default total, and the limits every race and class can reach.
pub const DEFAULT_TOTAL: i64 = 25;
pub const MIN_TOTAL: i64 = 24;
pub const MAX_TOTAL: i64 = 28;

/// The base stat total from the settings, within the limits.
pub fn total(settings: &toml::Table) -> i64 {
    settings
        .get("total")
        .and_then(toml::Value::as_integer)
        .unwrap_or(DEFAULT_TOTAL)
        .clamp(MIN_TOTAL, MAX_TOTAL)
}

/// The patch for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let t = total(settings);
    let mut p = PatchText::new("def/def.txt");
    for (race, lo, hi) in RANGES {
        let path = format!("global_params.base_stats_{race}.stats_range");
        p.expect(&format!("{path}[0]"), lo)
            .expect(&format!("{path}[1]"), hi);
    }
    for (race, _, _) in RANGES {
        let path = format!("global_params.base_stats_{race}.stats_range");
        p.set(&format!("{path}[0]"), t)
            .set(&format!("{path}[1]"), t);
    }
    vec![("def_def.toml".into(), p.text())]
}

pub struct StatTotal;

impl Mod for StatTotal {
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
    Box::new(StatTotal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    #[test]
    fn manifest_parses_and_is_on() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(manifest.enabled, "QoL: on by default");
        let s = manifest.setting("total").unwrap();
        assert_eq!(s.default, toml::Value::Integer(DEFAULT_TOTAL));
        assert_eq!(total(&defaults()), DEFAULT_TOTAL);
        for (name, text) in patches(&defaults()) {
            dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn total_is_clamped() {
        let mut s = defaults();
        s.insert("total".into(), 40.into());
        assert_eq!(total(&s), MAX_TOTAL);
        s.insert("total".into(), 3.into());
        assert_eq!(total(&s), MIN_TOTAL);
    }

    #[test]
    fn applies_to_the_install() {
        for t in [MIN_TOTAL, DEFAULT_TOTAL, MAX_TOTAL] {
            let mut s = defaults();
            s.insert("total".into(), t.into());
            let Some(docs) = on_install(&patches(&s)) else {
                return;
            };
            let doc = &docs.iter().find(|(f, _)| f == "def/def.txt").unwrap().1;
            for (race, _, _) in RANGES {
                for end in 0..2 {
                    assert_value(
                        doc,
                        &format!("global_params.base_stats_{race}.stats_range[{end}]"),
                        Some(t.into()),
                    );
                }
            }
        }
    }
}
