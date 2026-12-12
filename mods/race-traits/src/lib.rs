//! `race-traits`: racial traits scaled up, a setting per race (backlog.md
//! section 10, research.md "race-traits"; findings in
//! `docs/plan/lanes/combat-data.md`).
//!
//! Racial traits are status effects (StatusEffectType ids 0x46..0x4c); the
//! save stores only their names, and the numbers come from the defs or the
//! code each time, so existing heroes get the new values.
//!
//! - Data (`status_effects.trait_*` in `def/def.txt`): Fast Learner's
//!   `experience_bonus` (Human), Deep Sight's four resistances (Dwarf),
//!   Beastwarden's `armor_vs_animals` (Elk), and a melee and ranged hit
//!   chance added to Eye Stalks (Slugman), whose own bonus, immunity to
//!   critical hits, is all or nothing. Each is its own patch file with an
//!   `expect` on the game's value, so one game change turns off only that
//!   trait's patch.
//! - Stonebound (Stoneborn): `Hero::RecalcStats` adds `(level - 1) / 4 + 1`
//!   armor (`Hero+0x134`) to a hero with the trait (0x14017c1cf). A
//!   callback on the shared `RecalcStats` point adds `(per_step - 1) x`
//!   that many steps after the game's function.
//! - Eye Stalks' fire weakness: `Hero::TakeDamage(hero, amount, element,
//!   a4)` doubles fire damage (element 1) after the resist for a hero with
//!   the trait. A detour scales the incoming fire `amount` by
//!   `percent / 200` first, so the result is `percent` of the resisted
//!   damage. Shields absorb before the resist, so with a shield up the
//!   absorbed part is scaled too (a small difference).
//! - Twisted Blood (Raven): `Hero::InitRaceTraits` gives a raven one
//!   stable mutation through the roller 0x1401740d0, which picks one the
//!   hero doesn't have. A detour calls the roller again for the extra
//!   stable mutations. Only for heroes made while the mod is on: the
//!   function runs at creation (and when the race or class is picked on
//!   the creation screen, where it first removes every trait and
//!   mutation), never on load.
//! - Texts: the numbers written in the Stonebound description (7
//!   languages), and in English the Eye Stalks "double" and the Twisted
//!   Blood "one stable", follow the settings.

use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;
use uk_qol_runtime::shared::{self, Args, Next};

const ID: &str = "race-traits";

const FAST_LEARNER: &str = "fast_learner_xp";
const DEEP_SIGHT: &str = "deep_sight_resist";
const BEASTWARDEN: &str = "beastwarden_armor";
const STONEBOUND: &str = "stonebound_armor";
const EYE_HIT: &str = "eye_stalks_hit_chance";
const EYE_FIRE: &str = "eye_stalks_fire_damage";
const TWISTED: &str = "twisted_blood_stable";

// The game's values (1.0.7).
const GAME_FAST_LEARNER: i64 = 10;
const GAME_DEEP_SIGHT: i64 = 3;
const GAME_BEASTWARDEN: i64 = 1;
const GAME_FIRE_PERCENT: i32 = 200;

/// The trait records in `def/def.txt`.
const EFFECTS: &str = "status_effects";
const RESISTS: [&str; 4] = [
    "resist_fire_bonus",
    "resist_ice_bonus",
    "resist_lightning_bonus",
    "resist_poison_bonus",
];
const LANGS: [&str; 7] = ["cs", "de", "en", "es", "fr", "pl", "ru"];

// Hero fields (1.0.7).
const HERO_RACE: usize = 0x90; // i32
const HERO_LEVEL: usize = 0x98; // i32
const HERO_ARMOR: usize = 0x134; // i32
const HERO_EFFECT_COUNT: usize = 0x2b0; // i32
const HERO_EFFECTS: usize = 0x2b8; // ptr to effects, 0x2d0 each, type at +0
const EFFECT_SIZE: usize = 0x2d0;
const RACE_RAVEN: i32 = 4;
const TRAIT_EYE_STALKS: i32 = 0x4a;
const TRAIT_STONEBOUND: i32 = 0x4b;
const ELEMENT_FIRE: i32 = 1;

static PER_STEP: AtomicI32 = AtomicI32::new(2);
static FIRE_PERCENT: AtomicI32 = AtomicI32::new(300);
static STABLE: AtomicI32 = AtomicI32::new(2);
static ORIG_INIT: AtomicUsize = AtomicUsize::new(0);
static ORIG_DAMAGE: AtomicUsize = AtomicUsize::new(0);
static ROLL_STABLE: AtomicUsize = AtomicUsize::new(0);

type InitFn = unsafe extern "system" fn(usize);
type RollFn = unsafe extern "system" fn(usize, u32);
type DamageFn = unsafe extern "system" fn(usize, i32, i32, i32) -> i32;

fn int(settings: &toml::Table, key: &str, default: i64) -> i64 {
    settings
        .get(key)
        .and_then(toml::Value::as_integer)
        .unwrap_or(default)
}

fn set_settings(s: &toml::Table) {
    PER_STEP.store(int(s, STONEBOUND, 2).clamp(1, 5) as i32, Ordering::Relaxed);
    FIRE_PERCENT.store(
        int(s, EYE_FIRE, 300).clamp(100, 400) as i32,
        Ordering::Relaxed,
    );
    STABLE.store(int(s, TWISTED, 2).clamp(1, 4) as i32, Ordering::Relaxed);
}

/// A trait's record path.
fn tr(name: &str) -> String {
    format!("{EFFECTS}.trait_{name}")
}

/// The data and text patches for the settings: (file name, TOML text).
fn patches(s: &toml::Table) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let def = "def/def.txt";

    let xp = int(s, FAST_LEARNER, 20);
    let p = format!("{}.bonus.experience_bonus", tr("more_exp"));
    let mut t = PatchText::new(def);
    t.expect(&p, GAME_FAST_LEARNER).set(&p, xp);
    out.push(("def_fast_learner.toml".into(), t.text()));

    let res = int(s, DEEP_SIGHT, 8);
    let mut t = PatchText::new(def);
    for r in RESISTS {
        t.expect(&format!("{}.bonus.{r}", tr("deep_sight")), GAME_DEEP_SIGHT);
    }
    for r in RESISTS {
        t.set(&format!("{}.bonus.{r}", tr("deep_sight")), res);
    }
    out.push(("def_deep_sight.toml".into(), t.text()));

    let armor = int(s, BEASTWARDEN, 3);
    let p = format!("{}.bonus.armor_vs_animals", tr("armor_vs_animals"));
    let mut t = PatchText::new(def);
    t.expect(&p, GAME_BEASTWARDEN).set(&p, armor);
    out.push(("def_beastwarden.toml".into(), t.text()));

    let hit = int(s, EYE_HIT, 5);
    if hit > 0 {
        let b = format!("{}.bonus", tr("eye_stalks"));
        let mut t = PatchText::new(def);
        t.expect(&format!("{b}.immunity_to_critical"), 1)
            .add(&format!("{b}.melee_hit_chance"), hit)
            .add(&format!("{b}.ranged_hit_chance"), hit);
        out.push(("def_eye_stalks.toml".into(), t.text()));
    }

    // Texts: each its own file (a text the game words differently turns
    // off only that one).
    let key = |name: &str| format!("stats_status_effect_trait_{name}_desc");
    let per = int(s, STONEBOUND, 2).clamp(1, 5);
    if per != 1 {
        for lang in LANGS {
            let mut t = PatchText::new(&format!("text/text_common_{lang}.txt"));
            t.replace(
                &format!("text_common_{lang}.{}", key("stonebound")),
                "+1",
                &format!("+{per}"),
            );
            out.push((format!("text_stonebound_{lang}.toml"), t.text()));
        }
    }
    let fire = int(s, EYE_FIRE, 300).clamp(100, 400) as i32;
    if fire != GAME_FIRE_PERCENT {
        let mut t = PatchText::new("text/text_common_en.txt");
        t.replace(
            &format!("text_common_en.{}", key("eye_stalks")),
            "Take double Fire damage",
            &fire_text(fire),
        );
        out.push(("text_eye_stalks_en.toml".into(), t.text()));
    }
    let stable = int(s, TWISTED, 2).clamp(1, 4);
    if stable != 1 {
        let mut t = PatchText::new("text/text_common_en.txt");
        t.replace(
            &format!("text_common_en.{}", key("twisted_blood")),
            "Start with one stable",
            &format!("Start with {} stable", number_word(stable)),
        );
        out.push(("text_twisted_blood_en.toml".into(), t.text()));
    }
    out
}

/// The English Eye Stalks line for `percent` fire damage taken.
fn fire_text(percent: i32) -> String {
    match percent {
        100 => "Take normal Fire damage".into(),
        200 => "Take double Fire damage".into(),
        300 => "Take triple Fire damage".into(),
        400 => "Take quadruple Fire damage".into(),
        p => format!("Take {p}% Fire damage"),
    }
}

fn number_word(n: i64) -> &'static str {
    match n {
        1 => "one",
        2 => "two",
        3 => "three",
        _ => "four",
    }
}

/// The Stonebound steps the game counts at `level`: 1, 5, 9, 13 -> 1..4.
fn stonebound_steps(level: i32) -> i32 {
    if level < 1 { 0 } else { (level - 1) / 4 + 1 }
}

/// Armor to add on top of the game's Stonebound bonus.
fn stonebound_extra(level: i32, per_step: i32) -> i32 {
    stonebound_steps(level) * (per_step - 1).max(0)
}

/// The fire `amount` passed on, so that the game's doubling gives
/// `percent` of it (rounded to nearest, at least 1 when there was any).
fn scaled_fire(amount: i32, percent: i32) -> i32 {
    if amount <= 0 || percent == GAME_FIRE_PERCENT {
        return amount;
    }
    let v = (i64::from(amount) * i64::from(percent) + 100) / 200;
    v.clamp(1, i64::from(i32::MAX)) as i32
}

/// # Safety
/// `p + off` must be readable.
unsafe fn rd<T: Copy>(p: usize, off: usize) -> T {
    // SAFETY: forwarded.
    unsafe { std::ptr::read_unaligned((p + off) as *const T) }
}

/// Whether `hero` has the status effect `kind`.
///
/// # Safety
/// `hero` must be a live Hero.
unsafe fn has_effect(hero: usize, kind: i32) -> bool {
    // SAFETY: forwarded; the effect array holds `count` entries.
    unsafe {
        let n: i32 = rd(hero, HERO_EFFECT_COUNT);
        let list: usize = rd(hero, HERO_EFFECTS);
        if list == 0 {
            return false;
        }
        (0..n.max(0) as usize).any(|i| rd::<i32>(list + i * EFFECT_SIZE, 0) == kind)
    }
}

/// The stable (positive) mutations' status ids (1.0.7).
const STABLE_MUTATIONS: std::ops::RangeInclusive<i32> = 0x64..=0x7b;

/// How many of `hero`'s status effects have a type in `kinds`.
///
/// # Safety
/// `hero` must be a live Hero.
unsafe fn count_effects(hero: usize, kinds: std::ops::RangeInclusive<i32>) -> usize {
    // SAFETY: forwarded; the effect array holds `count` entries.
    unsafe {
        let n: i32 = rd(hero, HERO_EFFECT_COUNT);
        let list: usize = rd(hero, HERO_EFFECTS);
        if list == 0 {
            return 0;
        }
        (0..n.max(0) as usize)
            .filter(|&i| kinds.contains(&rd::<i32>(list + i * EFFECT_SIZE, 0)))
            .count()
    }
}

/// `Hero::RecalcStats(hero, bool)`: the extra Stonebound armor.
fn after_recalc(args: Args, next: Next) -> u64 {
    let r = next(args);
    let hero = args[0];
    let per = PER_STEP.load(Ordering::Relaxed);
    // SAFETY: the game passes a live Hero, its stats just rebuilt.
    if hero != 0 && per > 1 && unsafe { has_effect(hero, TRAIT_STONEBOUND) } {
        // SAFETY: the same live Hero; armor is its i32 stat.
        unsafe {
            let level: i32 = rd(hero, HERO_LEVEL);
            let add = stonebound_extra(level, per);
            let p = (hero + HERO_ARMOR) as *mut i32;
            let before = std::ptr::read_unaligned(p);
            std::ptr::write_unaligned(p, before.saturating_add(add));
            log_stonebound(hero, level, before, add);
        }
    }
    r
}

/// Logs a Stonebound hero's armor once per (hero, level, armor) change;
/// RecalcStats runs often.
fn log_stonebound(hero: usize, level: i32, before: i32, add: i32) {
    static SEEN: std::sync::Mutex<Vec<(usize, i32, i32)>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let key = (hero, level, before);
    if seen.contains(&key) {
        return;
    }
    seen.retain(|&(h, _, _)| h != hero);
    seen.push(key);
    uk_qol_runtime::log(&format!(
        "{ID}: Stonebound hero {hero:#x} level {level}: armor {before} -> {} (+{add})",
        before + add
    ));
}

/// `Hero::TakeDamage(hero, amount, element, a4)`.
unsafe extern "system" fn take_damage(hero: usize, amount: i32, element: i32, a4: i32) -> i32 {
    let mut amount = amount;
    if element == ELEMENT_FIRE && amount > 0 && hero != 0 {
        let pct = FIRE_PERCENT.load(Ordering::Relaxed);
        if pct != GAME_FIRE_PERCENT {
            // SAFETY: the game passes a live Hero.
            let eye = guard::call(ID, || unsafe { has_effect(hero, TRAIT_EYE_STALKS) });
            if eye == Some(true) {
                let new = scaled_fire(amount, pct);
                uk_qol_runtime::log(&format!(
                    "{ID}: Eye Stalks hero {hero:#x} takes fire {amount} -> {new} before the game's x2 ({pct}% in all)"
                ));
                amount = new;
            }
        }
    }
    // SAFETY: set before the hook was enabled; the game's arguments.
    unsafe {
        let orig: DamageFn = std::mem::transmute(ORIG_DAMAGE.load(Ordering::Relaxed));
        orig(hero, amount, element, a4)
    }
}

/// `Hero::InitRaceTraits(hero)`.
unsafe extern "system" fn init_race_traits(hero: usize) {
    // SAFETY: set before the hook was enabled; the game's argument.
    unsafe {
        let orig: InitFn = std::mem::transmute(ORIG_INIT.load(Ordering::Relaxed));
        orig(hero);
    }
    if hero == 0 {
        return;
    }
    // SAFETY: the hero the game just set up.
    let race: i32 = unsafe { rd(hero, HERO_RACE) };
    let extra = STABLE.load(Ordering::Relaxed) - 1;
    let roll = ROLL_STABLE.load(Ordering::Relaxed);
    if race != RACE_RAVEN || extra <= 0 || roll == 0 {
        return;
    }
    // SAFETY: the hero's effect list, read as for has_effect.
    let before = unsafe { count_effects(hero, STABLE_MUTATIONS) };
    // SAFETY: the game's stable mutation roller, called as InitRaceTraits
    // itself calls it (hero, false), on the game's thread.
    unsafe {
        let f: RollFn = std::mem::transmute(roll);
        for _ in 0..extra {
            f(hero, 0);
        }
    }
    // SAFETY: as above.
    let after = unsafe { count_effects(hero, STABLE_MUTATIONS) };
    uk_qol_runtime::log(&format!(
        "{ID}: Raven hero {hero:#x}: rolled {extra} extra stable mutation(s); stable mutations {before} -> {after}"
    ));
}

pub struct RaceTraits;

impl Mod for RaceTraits {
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

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let at = |name: &str| {
            cx.patterns
                .get(name)
                .map(|&rva| cx.base + rva as usize)
                .ok_or_else(|| format!("pattern {name} not resolved"))
        };
        let (init, roll, damage) = (
            at("init_race_traits")?,
            at("stable_mutation")?,
            at("hero_take_damage")?,
        );
        set_settings(cx.settings);
        ROLL_STABLE.store(roll, Ordering::Relaxed);
        let e = |e: uk_qol_runtime::hook::HookError| e.to_string();
        // SAFETY: each target is the start of the named function (verified
        // patterns); each detour has the same signature and ABI. The
        // trampolines are stored before the host enables the hooks.
        unsafe {
            ORIG_INIT.store(
                cx.hooks
                    .detour(init, init_race_traits as InitFn as usize)
                    .map_err(e)?,
                Ordering::Relaxed,
            );
            ORIG_DAMAGE.store(
                cx.hooks
                    .detour(damage, take_damage as DamageFn as usize)
                    .map_err(e)?,
                Ordering::Relaxed,
            );
        }
        cx.hooks
            .shared(shared::Point::RecalcStats, after_recalc)
            .map_err(e)?;
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        set_settings(settings);
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(RaceTraits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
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
    fn game_values_give_no_text_patches() {
        let mut s = defaults();
        s.insert(STONEBOUND.into(), 1.into());
        s.insert(EYE_FIRE.into(), 200.into());
        s.insert(TWISTED.into(), 1.into());
        s.insert(EYE_HIT.into(), 0.into());
        let names: Vec<String> = patches(&s).into_iter().map(|(n, _)| n).collect();
        assert_eq!(
            names,
            [
                "def_fast_learner.toml",
                "def_deep_sight.toml",
                "def_beastwarden.toml"
            ]
        );
    }

    #[test]
    fn stonebound_math() {
        // The game: +1 at levels 1, 5, 9, 13.
        assert_eq!(
            (0..=15).map(stonebound_steps).collect::<Vec<_>>(),
            [0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4]
        );
        assert_eq!(stonebound_extra(13, 2), 4);
        assert_eq!(stonebound_extra(13, 1), 0);
        assert_eq!(stonebound_extra(5, 3), 4);
    }

    #[test]
    fn fire_math() {
        assert_eq!(scaled_fire(10, 200), 10);
        assert_eq!(scaled_fire(10, 300), 15);
        assert_eq!(scaled_fire(10, 100), 5);
        assert_eq!(scaled_fire(1, 100), 1);
        assert_eq!(scaled_fire(7, 400), 14);
        assert_eq!(scaled_fire(0, 300), 0);
        assert_eq!(fire_text(250), "Take 250% Fire damage");
    }

    #[test]
    fn effect_lookup() {
        let mut effects = vec![0u8; EFFECT_SIZE * 2];
        effects[..4].copy_from_slice(&0x47i32.to_le_bytes());
        effects[EFFECT_SIZE..EFFECT_SIZE + 4].copy_from_slice(&TRAIT_STONEBOUND.to_le_bytes());
        let mut hero = vec![0u8; 0x2d0];
        hero[HERO_EFFECT_COUNT..HERO_EFFECT_COUNT + 4].copy_from_slice(&2i32.to_le_bytes());
        hero[HERO_EFFECTS..HERO_EFFECTS + 8]
            .copy_from_slice(&(effects.as_ptr() as usize).to_le_bytes());
        let h = hero.as_ptr() as usize;
        // SAFETY: the fake hero and its effect array live to the end.
        unsafe {
            assert!(has_effect(h, TRAIT_STONEBOUND));
            assert!(!has_effect(h, TRAIT_EYE_STALKS));
        }
    }

    #[test]
    fn applies_to_the_install() {
        let s = defaults();
        let Some(docs) = on_install(&patches(&s)) else {
            return;
        };
        let def = doc(&docs, "def/def.txt");
        assert_value(
            def,
            &format!("{}.bonus.experience_bonus", tr("more_exp")),
            Some(20.into()),
        );
        assert_value(
            def,
            &format!("{}.bonus.resist_ice_bonus", tr("deep_sight")),
            Some(8.into()),
        );
        assert_value(
            def,
            &format!("{}.bonus.armor_vs_animals", tr("armor_vs_animals")),
            Some(3.into()),
        );
        assert_value(
            def,
            &format!("{}.bonus.ranged_hit_chance", tr("eye_stalks")),
            Some(5.into()),
        );
        for lang in LANGS {
            let f = format!("text/text_common_{lang}.txt");
            assert_value(
                doc(&docs, &f),
                &format!("text_common_{lang}.stats_status_effect_trait_stonebound_desc"),
                None,
            );
        }
    }
}
