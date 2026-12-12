//! `dex-crit`: more critical chance from Dexterity (PLAN section 9,
//! backlog.md; research.md "dex-crit").
//!
//! The game's rule (1.0.7): `Hero::RecalcStats` (shared point
//! [`shared::Point::RecalcStats`]) adds `DEX / 10` to the melee crit chance
//! (`Hero+0x180`) and `DEX / 7` to the ranged one (`Hero+0x184`), integer
//! divisions toward zero, with DEX the hero's effective Dexterity
//! (`Hero+0x110`: base, gear and mutations, summed by the equipment loop
//! just before). Later it clamps both to 0..100 (the same call,
//! 0x1400d10b0, floors DEX itself at 0: for a negative DEX the mod reads
//! 0, where the game divided the negative value), and a status (type 0x6d,
//! low health) then adds 4 to the melee one, past the clamp. Nothing else
//! in RecalcStats changes DEX or the crit fields after the block.
//!
//! The mod's callback runs after the game's RecalcStats and replaces the
//! DEX part, `+0x180 += f_melee(DEX) - DEX / 10` and
//! `+0x184 += f_ranged(DEX) - DEX / 7`, then clamps again ([`reclamp`]):
//! ranged to 0..100, melee to 0..max(100, game's value), so the status's +4
//! over 100 stays. Two cases
//! can't be undone after the game's clamp: a value the game already cut at
//! 100 or 0 (with a lower formula, or negative DEX), and a melee value near
//! 100 with the status on, which comes out up to 4 lower than the game's
//! order (clamp, then +4) would give.
//!
//! The game's stats page reads the two fields, so it shows the new chances
//! by itself; its descriptions state the formula, which [`text`] patches.
//!
//! Melee and ranged attacks read the fields and skip crits against
//! crit-immune enemies (`Monster+0x15c`), so those stay immune. Nothing is
//! kept anywhere: turned off, the next recalculation is the game's own.

mod text;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use uk_qol_runtime::formula::Formula;
use uk_qol_runtime::game;
use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::shared::{self, Args, Next};
use uk_qol_runtime::toast;

const ID: &str = "dex-crit";
const PRESET: &str = "preset";
const MELEE: &str = "melee_formula";
const RANGED: &str = "ranged_formula";
const DEFAULT_PRESET: &str = "dex_div_3";
const DEFAULT_FORMULA: &str = "floor(DEX / 3)";

// Hero fields (1.0.7), effective stats.
const HERO_STR: usize = 0x10c;
const HERO_DEX: usize = 0x110;
const HERO_END: usize = 0x114;
const HERO_WIS: usize = 0x118;
const HERO_MELEE_CRIT: usize = 0x180;
const HERO_RANGED_CRIT: usize = 0x184;

/// Where `dex_crit_block` sits in RecalcStats.
const DEX_BLOCK_OFFSET: usize = 0x693;

/// The game's divisors (melee, ranged).
const GAME_MELEE: i32 = 10;
const GAME_RANGED: i32 = 7;

/// A formula's variables, in the order of [`vars`].
const VAR_NAMES: [&str; 4] = ["DEX", "STR", "END", "WIS"];

/// How one crit chance is computed from DEX.
#[derive(Debug, Clone, PartialEq)]
enum Rule {
    /// `DEX / n`, toward zero like the game.
    Div(i32),
    /// A player's formula.
    Custom(String, Formula),
}

impl Rule {
    /// The crit chance from `v` (DEX first); `None` when a formula gives
    /// no number (a division by zero).
    fn eval(&self, v: &[f64; 4]) -> Option<i32> {
        match self {
            Rule::Div(n) => Some(v[0] as i32 / n),
            Rule::Custom(_, f) => f.eval(v),
        }
    }

    fn show(&self) -> String {
        match self {
            Rule::Div(n) => format!("DEX / {n}"),
            Rule::Custom(t, _) => t.clone(),
        }
    }
}

/// The two rules; `None` for one leaves it to the game.
#[derive(Debug, Clone, PartialEq, Default)]
struct Rules {
    melee: Option<Rule>,
    ranged: Option<Rule>,
}

fn string<'a>(settings: &'a toml::Table, key: &str, default: &'a str) -> &'a str {
    settings
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or(default)
}

/// The preset the settings name (unknown: the default).
fn preset(settings: &toml::Table) -> &str {
    match string(settings, PRESET, DEFAULT_PRESET) {
        p @ ("vanilla" | "dex_div_3" | "dex_div_2" | "custom") => p,
        _ => DEFAULT_PRESET,
    }
}

/// A custom formula setting, parsed: (text as typed, trimmed; formula).
fn custom(settings: &toml::Table, key: &str) -> Result<(String, Formula), String> {
    let text = string(settings, key, DEFAULT_FORMULA).trim().to_owned();
    let f = Formula::parse(&text, &VAR_NAMES)?;
    Ok((text, f))
}

/// The rules the settings ask for, and the errors of custom formulas that
/// don't parse (as (setting key, error)).
fn rules(settings: &toml::Table) -> (Rules, Vec<(&'static str, String)>) {
    let div = |n| Rules {
        melee: Some(Rule::Div(n)),
        ranged: Some(Rule::Div(n)),
    };
    match preset(settings) {
        "vanilla" => (Rules::default(), Vec::new()),
        "dex_div_2" => (div(2), Vec::new()),
        "custom" => {
            let mut errors = Vec::new();
            let mut one = |key: &'static str| match custom(settings, key) {
                Ok((t, f)) => Some(Rule::Custom(t, f)),
                Err(e) => {
                    errors.push((key, e));
                    None
                }
            };
            let r = Rules {
                melee: one(MELEE),
                ranged: one(RANGED),
            };
            (r, errors)
        }
        _ => (div(3), Vec::new()),
    }
}

static RULES: Mutex<Option<Rules>> = Mutex::new(None);
/// Whether a formula that gave no number was logged (once per settings).
static WARNED: AtomicBool = AtomicBool::new(false);

/// Parses the settings into [`RULES`]. A custom formula that doesn't parse
/// leaves that crit chance to the game until it is fixed, with a log line
/// and a toast saying why.
fn set_rules(settings: &toml::Table) {
    let (r, errors) = rules(settings);
    for (key, e) in &errors {
        let which = if *key == MELEE { "melee" } else { "ranged" };
        uk_qol_runtime::log(&format!(
            "{ID}: {key}: {e}; {which} crit uses the game's DEX part"
        ));
        toast::show(format!(
            "Dexterity crit: {which} formula error ({e}); using the game's {which} crit"
        ));
    }
    let show = |r: &Option<Rule>, game: i32| {
        r.as_ref()
            .map_or(format!("DEX / {game} (game's)"), Rule::show)
    };
    uk_qol_runtime::log(&format!(
        "{ID}: {}: melee crit from {}, ranged crit from {}",
        preset(settings),
        show(&r.melee, GAME_MELEE),
        show(&r.ranged, GAME_RANGED)
    ));
    WARNED.store(false, Ordering::Relaxed);
    *RULES.lock().unwrap_or_else(|p| p.into_inner()) = Some(r);
}

/// The new crit chance: the game's `cur` with `delta` added, clamped to 0
/// and to 100, or to `cur` when it is above 100 and `keep_over` (the
/// melee status bonus the game adds after its own clamp).
fn reclamp(cur: i32, delta: i32, keep_over: bool) -> i32 {
    let hi = if keep_over { cur.max(100) } else { 100 };
    cur.saturating_add(delta).clamp(0, hi)
}

/// What a formula can read for `hero`.
///
/// # Safety
/// `hero` must be a live Hero (reads are checked).
unsafe fn vars(hero: usize) -> Option<[f64; 4]> {
    // SAFETY: checked reads.
    let r = |off| unsafe { game::read::<i32>(hero + off) }.map(f64::from);
    Some([r(HERO_DEX)?, r(HERO_STR)?, r(HERO_END)?, r(HERO_WIS)?])
}

/// Replaces the DEX part of one crit field. Returns (old, new).
///
/// # Safety
/// `hero + off` must be a writable i32 of a live Hero.
unsafe fn adjust(
    hero: usize,
    off: usize,
    rule: &Rule,
    v: &[f64; 4],
    game_div: i32,
    keep_over: bool,
) -> Option<(i32, i32)> {
    let dex = v[0] as i32;
    let ours = rule.eval(v)?;
    let delta = ours.saturating_sub(dex / game_div);
    // SAFETY: forwarded.
    unsafe {
        let p = (hero + off) as *mut i32;
        let cur = p.read_unaligned();
        let new = reclamp(cur, delta, keep_over);
        p.write_unaligned(new);
        Some((cur, new))
    }
}

/// Applies the rules to `hero` after the game's recalculation.
///
/// # Safety
/// `hero` must be a live Hero.
unsafe fn apply(hero: usize, r: &Rules) {
    if r.melee.is_none() && r.ranged.is_none() {
        return;
    }
    // SAFETY: forwarded.
    let Some(v) = (unsafe { vars(hero) }) else {
        return;
    };
    let fields = [
        (&r.melee, HERO_MELEE_CRIT, GAME_MELEE, true),
        (&r.ranged, HERO_RANGED_CRIT, GAME_RANGED, false),
    ];
    for (rule, off, div, keep) in fields {
        let Some(rule) = rule else { continue };
        // SAFETY: forwarded; the field is inside the hero.
        if unsafe { adjust(hero, off, rule, &v, div, keep) }.is_none()
            && !WARNED.swap(true, Ordering::Relaxed)
        {
            uk_qol_runtime::log(&format!(
                "{ID}: {} gave no number for DEX {} (division by zero?); the game's value stays",
                rule.show(),
                v[0]
            ));
        }
    }
}

/// `Hero::RecalcStats(Hero*, bool)`, a callback on the shared point: the
/// game (and the mods loaded after this one) first, then the DEX part.
fn after_recalc(args: Args, next: Next) -> u64 {
    let r = next(args);
    let hero = args[0];
    if hero != 0 {
        let _ = guard::call(ID, || {
            let rules = RULES.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(rules) = rules.as_ref() {
                // SAFETY: the game passes a live Hero, its stats just rebuilt.
                unsafe { apply(hero, rules) };
            }
        });
    }
    r
}

pub struct DexCrit;

impl Mod for DexCrit {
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
        text::patches(&rules(settings).0)
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let recalc = shared::address(shared::Point::RecalcStats)
            .ok_or("Hero::RecalcStats was not found (core pattern hero_recalc_stats)")?;
        let block = cx
            .patterns
            .get("dex_crit_block")
            .map(|&rva| cx.base + rva as usize)
            .ok_or("pattern dex_crit_block not resolved")?;
        if block.wrapping_sub(recalc) != DEX_BLOCK_OFFSET {
            return Err(format!(
                "dex_crit_block is at RecalcStats+{:#x}, expected +{DEX_BLOCK_OFFSET:#x}",
                block.wrapping_sub(recalc)
            ));
        }
        set_rules(cx.settings);
        cx.hooks
            .shared(shared::Point::RecalcStats, after_recalc)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        set_rules(settings);
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(DexCrit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    fn with(pairs: &[(&str, &str)]) -> toml::Table {
        let mut t = defaults();
        for (k, v) in pairs {
            t.insert((*k).into(), (*v).into());
        }
        t
    }

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change: off by default");
        let d = defaults();
        assert_eq!(preset(&d), "dex_div_3");
        assert_eq!(
            rules(&d).0,
            Rules {
                melee: Some(Rule::Div(3)),
                ranged: Some(Rule::Div(3))
            }
        );
        // The shipped custom formulas parse.
        let (r, errors) = rules(&with(&[(PRESET, "custom")]));
        assert!(errors.is_empty());
        assert!(r.melee.is_some() && r.ranged.is_some());
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 1);
    }

    fn v(dex: f64) -> [f64; 4] {
        [dex, 5.0, 6.0, 7.0]
    }

    #[test]
    fn rules_from_settings() {
        assert_eq!(rules(&with(&[(PRESET, "vanilla")])).0, Rules::default());
        assert_eq!(
            rules(&with(&[(PRESET, "dex_div_2")])).0.melee,
            Some(Rule::Div(2))
        );
        assert_eq!(preset(&with(&[(PRESET, "nope")])), "dex_div_3");
        let (r, errors) = rules(&with(&[
            (PRESET, "custom"),
            (MELEE, "floor(DEX / 2) + STR"),
            (RANGED, "LUCK"),
        ]));
        assert_eq!(r.melee.as_ref().unwrap().eval(&v(9.0)), Some(9));
        assert_eq!(r.ranged, None);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, RANGED);
        // Custom formulas: every variable, any case.
        let (r, _) = rules(&with(&[
            (PRESET, "custom"),
            (MELEE, "dex + str + End + WIS"),
            (RANGED, "DEX / 0"),
        ]));
        assert_eq!(r.melee.unwrap().eval(&v(1.0)), Some(19));
        assert_eq!(r.ranged.unwrap().eval(&v(1.0)), None);
    }

    /// The game's own numbers, as integer division toward zero.
    fn game(dex: i32) -> (i32, i32) {
        (dex / 10, dex / 7)
    }

    #[test]
    fn presets_match_integer_division() {
        for dex in -30..=200 {
            let d = f64::from(dex);
            assert_eq!(Rule::Div(10).eval(&v(d)), Some(game(dex).0));
            assert_eq!(Rule::Div(7).eval(&v(d)), Some(game(dex).1));
            assert_eq!(Rule::Div(3).eval(&v(d)), Some(dex / 3));
        }
        // The author's examples: 10 DEX = 1% melee, 14 DEX = 2% ranged.
        assert_eq!(game(10), (1, 1));
        assert_eq!(game(14), (1, 2));
        // floor() in a custom formula is the game's division for DEX >= 0.
        let f = Formula::parse("floor(DEX / 10)", &VAR_NAMES).unwrap();
        for dex in 0..=200 {
            assert_eq!(f.eval(&v(f64::from(dex))), Some(dex / 10));
        }
    }

    #[test]
    fn reclamping() {
        assert_eq!(reclamp(5, 10, true), 15);
        assert_eq!(reclamp(95, 10, false), 100);
        assert_eq!(reclamp(95, 10, true), 100);
        // The status's +4 past the game's clamp stays.
        assert_eq!(reclamp(104, 10, true), 104);
        assert_eq!(reclamp(104, 10, false), 100);
        assert_eq!(reclamp(3, -10, true), 0);
        assert_eq!(reclamp(i32::MAX, 1, true), i32::MAX);
    }

    fn hero(dex: i32, melee: i32, ranged: i32) -> Vec<u8> {
        let mut h = vec![0u8; 0x2d0];
        let mut put = |off: usize, x: i32| h[off..off + 4].copy_from_slice(&x.to_le_bytes());
        put(HERO_DEX, dex);
        put(HERO_STR, 4);
        put(HERO_MELEE_CRIT, melee);
        put(HERO_RANGED_CRIT, ranged);
        h
    }

    fn crits(h: &[u8]) -> (i32, i32) {
        let g = |off: usize| i32::from_le_bytes(h[off..off + 4].try_into().unwrap());
        (g(HERO_MELEE_CRIT), g(HERO_RANGED_CRIT))
    }

    #[test]
    fn applies_to_a_hero() {
        // 12 DEX, +5 melee and +3 ranged from gear: the game gives 6 and 4.
        let (gm, gr) = game(12);
        let mut h = hero(12, 5 + gm, 3 + gr);
        let p = h.as_mut_ptr() as usize;
        let div3 = rules(&defaults()).0;
        // SAFETY: local buffer.
        unsafe { apply(p, &div3) };
        assert_eq!(crits(&h), (5 + 4, 3 + 4));

        // Vanilla: no change at all.
        let mut h = hero(12, 6, 4);
        let p = h.as_mut_ptr() as usize;
        // SAFETY: local buffer.
        unsafe { apply(p, &Rules::default()) };
        assert_eq!(crits(&h), (6, 4));

        // Clamped to 100 (ranged), status +4 kept (melee).
        let mut h = hero(300, 104, 100);
        let p = h.as_mut_ptr() as usize;
        // SAFETY: local buffer.
        unsafe { apply(p, &div3) };
        assert_eq!(crits(&h), (104, 100));

        // Custom: one formula broken (no number), the other applied.
        let r = Rules {
            melee: Some(Rule::Custom(
                "DEX / 0".into(),
                Formula::parse("DEX / 0", &VAR_NAMES).unwrap(),
            )),
            ranged: Some(Rule::Custom(
                "STR + 1".into(),
                Formula::parse("STR + 1", &VAR_NAMES).unwrap(),
            )),
        };
        let mut h = hero(14, 1, 2);
        let p = h.as_mut_ptr() as usize;
        // SAFETY: local buffer.
        unsafe { apply(p, &r) };
        assert_eq!(crits(&h), (1, 5));
    }

    /// Resolves `text`'s patterns against the installed game's exe
    /// (`UNDERKEEP_DIR`; skipped without it or on another build): name ->
    /// RVA.
    fn resolve_on_install(text: &str) -> Option<std::collections::BTreeMap<String, u32>> {
        use uk_qol_runtime::host::resolve_pattern;
        use uk_qol_runtime::pattern::Image;
        let exe =
            std::path::PathBuf::from(std::env::var_os("UNDERKEEP_DIR")?).join("underkeep.exe");
        let file = std::fs::read(&exe).ok()?;
        let build = uk_qol_runtime::build::detect_from_file(&exe)
            .ok()?
            .sha256_hex();
        if build != "97d0124cdc079fc206d439935941a959c75ae29fcad4482abe759ca7f1ddbc15" {
            return None; // another game version
        }
        let mapped = uk_qol_runtime::pe::map_file(&file).unwrap();
        let img = Image::new(&mapped).unwrap();
        let pats = PatternFile::parse(text).unwrap();
        Some(
            pats.patterns
                .iter()
                .map(|p| {
                    let r = resolve_pattern(&img, p, Some(&build))
                        .unwrap_or_else(|e| panic!("{}: {e}", p.name));
                    (p.name.clone(), r.rva)
                })
                .collect(),
        )
    }

    #[test]
    fn patterns_resolve_on_install() {
        let Some(core) = resolve_on_install(uk_qol_runtime::corehooks::PATTERNS) else {
            return;
        };
        let r = resolve_on_install(new().patterns()).unwrap();
        assert_eq!(core["hero_recalc_stats"], 0x17bf20);
        assert_eq!(
            r["dex_crit_block"] - core["hero_recalc_stats"],
            DEX_BLOCK_OFFSET as u32
        );
    }
}
