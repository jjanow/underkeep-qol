//! `feel-the-flow`: the Wizard's Feel the Flow passive also feeds mana
//! (PLAN section 9, backlog.md `feel-the-flow`).
//!
//! The game's skill (1.0.7) only gives +11 max mana per level. This mod keeps
//! that and adds one of three effects, the player's pick (`mode`), each
//! scaled by the skill's level (1-5) through a per-level setting:
//!
//! - `mana_on_kill` (default): after every kill (the shared point
//!   [`shared::Point::MonsterKilled`], every kill source goes through it),
//!   each party hero with the skill gets `mana_per_kill[L]` mana through the
//!   game's own `Hero::RestoreMana`, with the event Gravemind Link uses
//!   (`on_mana_restored_no_print_no_sound`: the blue face effect, no log
//!   line). RestoreMana clamps to max mana and ignores dead heroes and
//!   classes without mana.
//! - `mana_on_hit`: when a hero with the skill hits with their own melee or
//!   ranged weapon attack and deals damage, they get `mana_per_hit[L]`.
//!   Melee: [`shared::Point::MeleeAttack`] returns its result struct; the
//!   hit is `outcome == 0 && no_damage == 0` (the condition of the game's
//!   own on-hit effects). Ranged: [`shared::Point::RangedAttack`] keeps
//!   its result on the stack, so the mod notes the shot (hero, target)
//!   while it runs and reads the result when the shot's combat log line is
//!   written ([`shared::Point::AttackResult`], once per shot that has a
//!   target). Thrown items are left out: the thrown attack (0x140133760)
//!   gets no hero, and a thrown bomb isn't the wizard's weapon. Spells
//!   don't count (their damage doesn't go through these points).
//! - `spell_cost`: [`shared::Point::PaySkillCost`] gets the cost lowered by
//!   `cost_cut[L]` (never below 1, a cost of 0 or less untouched) before the
//!   game takes it, for heroes of a mana class with the skill. The check
//!   whether a skill can be cast, [`shared::Point::CanCastSkill`], computes
//!   the cost itself (it isn't an argument), so for the length of that call
//!   the mod raises the hero's mana by what the cut takes off the skill's
//!   cost (`base - cut_cost(base)`, `base` = `def+0x40 + def+0x44 x (level -
//!   1)` as the game computes it), and puts it back after: a cast can start
//!   with the reduced cost in mana. The skill tooltip still shows the full
//!   cost.
//!
//! Optionally an English sentence for the mode goes into the skill's
//! summary (a data patch, so it follows the mode chosen at launch).
//!
//! Nothing is stored: turned off, the skill is the game's again.

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU8, AtomicUsize, Ordering};

use uk_qol_runtime::formula::levels;
use uk_qol_runtime::game;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;
use uk_qol_runtime::savehook;
use uk_qol_runtime::shared::{self, Args, Next};
use uk_qol_runtime::toast;

const ID: &str = "feel-the-flow";
const MODE: &str = "mode";
const PER_KILL: &str = "mana_per_kill";
const PER_HIT: &str = "mana_per_hit";
const COST_CUT: &str = "cost_cut";
const TOOLTIP: &str = "tooltip_text";

/// The skill's def name (`SkillDef+0x00`).
const SKILL_NAME: &[u8] = b"skill_feel_the_flow";
/// Its max level in the game's data (`max_level = 5`).
const MAX_LEVEL: usize = 5;
/// The script event RestoreMana fires (Gravemind Link's), NUL-terminated
/// for the game's literal String; the NUL isn't counted.
const EVENT: &[u8] = b"on_mana_restored_no_print_no_sound\0";

// Hero (1.0.7): +0x00 valid (byte), +0x94 class (savehook::HERO_CLASS),
// +0x278 skill count, +0x280 skill states (0x18 bytes each: +0x00
// SkillDef*, +0x0c level). SkillDef +0x00 name (String).
const HERO_SKILL_COUNT: usize = 0x278;
const HERO_SKILLS: usize = 0x280;
const SKILL_STATE_SIZE: usize = 0x18;
const SS_LEVEL: usize = 0x0c;
const HERO_MANA: usize = 0x104; // i32, current mana
// A skill ref's item skill: the item in equipment slot N (+0x210, 11
// pointers), its "has a skill" flag (+0x5a0) and skill state (+0xd8, laid
// out as a hero's). SkillDef: +0x40 cost, +0x44 cost per level above 1.
const HERO_EQUIP: usize = 0x210;
const EQUIP_SLOTS: i32 = 11;
const ITEM_HAS_SKILL: usize = 0x5a0;
const ITEM_SKILL: usize = 0xd8;
const DEF_COST: usize = 0x40;
const DEF_COST_STEP: usize = 0x44;
/// More skill states than this is taken as a bad pointer.
const MAX_SKILLS: i32 = 256;
/// Classes that pay skills with mana: voidcaller (4) and wizard (5).
const MANA_CLASSES: [i32; 2] = [4, 5];

// Attack result struct (melee, ranged and thrown attacks): +0x04 outcome
// (0 landed, 1 missed, 2 out of reach), +0x08 no damage (byte).
const RES_OUTCOME: usize = 0x04;
const RES_NO_DAMAGE: usize = 0x08;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Kill = 0,
    Hit = 1,
    Cost = 2,
}

impl Mode {
    fn parse(s: &str) -> Option<Mode> {
        match s {
            "mana_on_kill" => Some(Mode::Kill),
            "mana_on_hit" => Some(Mode::Hit),
            "spell_cost" => Some(Mode::Cost),
            _ => None,
        }
    }

    fn from_u8(v: u8) -> Mode {
        match v {
            1 => Mode::Hit,
            2 => Mode::Cost,
            _ => Mode::Kill,
        }
    }

    /// The setting holding this mode's per-level amounts, and its default.
    fn amounts_key(self) -> (&'static str, &'static str) {
        match self {
            Mode::Kill => (PER_KILL, "2, 3, 4, 5, 6"),
            Mode::Hit => (PER_HIT, "1, 1, 2, 2, 3"),
            Mode::Cost => (COST_CUT, "1, 1, 2, 2, 3"),
        }
    }

    /// The sentence added to the skill's English summary.
    fn summary(self) -> &'static str {
        match self {
            Mode::Kill => "Restores mana whenever the party kills an enemy.",
            Mode::Hit => "Restores mana when the wizard's weapon attacks hit.",
            Mode::Cost => "Lowers the mana cost of the wizard's skills.",
        }
    }
}

/// The settings as the callbacks use them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    pub mode: Mode,
    /// The chosen mode's amount per skill level 1..5.
    pub amounts: [i32; MAX_LEVEL],
}

fn mode_of(settings: &toml::Table) -> Mode {
    settings
        .get(MODE)
        .and_then(toml::Value::as_str)
        .and_then(Mode::parse)
        .unwrap_or(Mode::Kill)
}

/// The rules from the settings; an error names a per-level setting that
/// doesn't parse (the rules then use that mode's defaults).
pub fn rules(settings: &toml::Table) -> (Rules, Option<String>) {
    let mode = mode_of(settings);
    let (key, default) = mode.amounts_key();
    let text = settings
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or(default);
    let parse = |t: &str| -> Result<[i32; MAX_LEVEL], String> {
        let v = levels(t, MAX_LEVEL)?;
        if let Some(n) = v.iter().find(|&&n| n < 0) {
            return Err(format!("{n} is below 0"));
        }
        Ok(v.try_into().expect("levels returns MAX_LEVEL numbers"))
    };
    match parse(text) {
        Ok(amounts) => (Rules { mode, amounts }, None),
        Err(e) => (
            Rules {
                mode,
                amounts: parse(default).expect("the defaults parse"),
            },
            Some(format!("{key} \"{text}\": {e}; using \"{default}\"")),
        ),
    }
}

/// The amount for skill level `level` (0 or below: nothing; above 5: the
/// level 5 amount).
pub fn amount_at(amounts: &[i32; MAX_LEVEL], level: i32) -> i32 {
    if level <= 0 {
        return 0;
    }
    amounts[(level as usize).min(MAX_LEVEL) - 1]
}

/// The cost after the cut: at least 1; a cost of 0 or less is left alone.
pub fn cut_cost(cost: i32, cut: i32) -> i32 {
    if cost <= 0 {
        cost
    } else {
        (cost - cut.max(0)).max(1)
    }
}

/// Whether an attack result struct records a hit that dealt damage.
///
/// # Safety
/// `res` must point at an attack result (checked reads otherwise).
pub unsafe fn result_hit(res: usize) -> bool {
    // SAFETY: checked reads.
    unsafe {
        game::read::<i32>(res + RES_OUTCOME) == Some(0)
            && game::read::<u8>(res + RES_NO_DAMAGE) == Some(0)
    }
}

/// Hero `hero`'s Feel the Flow level (0 if not learned).
///
/// # Safety
/// `hero` must point at a Hero (checked reads otherwise).
pub unsafe fn flow_level(hero: usize) -> i32 {
    // SAFETY: checked reads throughout.
    unsafe {
        let Some(count) = game::read::<i32>(hero + HERO_SKILL_COUNT) else {
            return 0;
        };
        if !(1..=MAX_SKILLS).contains(&count) {
            return 0;
        }
        let Some(states) = game::read::<usize>(hero + HERO_SKILLS) else {
            return 0;
        };
        for i in 0..count as usize {
            let st = states + i * SKILL_STATE_SIZE;
            let Some(def) = game::read::<usize>(st) else {
                continue;
            };
            if def == 0 {
                continue;
            }
            let (Some(data), Some(len)) = (
                game::read::<usize>(def + game::STRING_DATA),
                game::read::<i32>(def + game::STRING_LEN),
            ) else {
                continue;
            };
            if len as usize != SKILL_NAME.len() {
                continue;
            }
            if game::read_bytes(data, SKILL_NAME.len()).as_deref() == Some(SKILL_NAME) {
                return game::read::<i32>(st + SS_LEVEL).unwrap_or(0).max(0);
            }
        }
        0
    }
}

// ---------------------------------------------------------------------------
// Game state

static MODE_NOW: AtomicU8 = AtomicU8::new(Mode::Kill as u8);
static AMOUNTS: [AtomicI32; MAX_LEVEL] = [const { AtomicI32::new(0) }; MAX_LEVEL];
static RESTORE_MANA: AtomicUsize = AtomicUsize::new(0);

/// A ranged shot being made: whose, at whom, and its outcome once the
/// combat log line was written. A stack, in case shots nest.
#[derive(Debug, Clone, Copy)]
struct Shot {
    hero: usize,
    target: usize,
    hit: Option<bool>,
}

static SHOTS: Mutex<Vec<Shot>> = Mutex::new(Vec::new());

fn shots() -> std::sync::MutexGuard<'static, Vec<Shot>> {
    SHOTS.lock().unwrap_or_else(|e| e.into_inner())
}

fn mode() -> Mode {
    Mode::from_u8(MODE_NOW.load(Ordering::Relaxed))
}

fn set_rules(settings: &toml::Table) {
    let (r, err) = rules(settings);
    if let Some(e) = err {
        uk_qol_runtime::log(&format!("{ID}: {e}"));
        toast::show(format!("Feel the Flow: {e}"));
    }
    for (a, v) in AMOUNTS.iter().zip(r.amounts) {
        a.store(v, Ordering::Relaxed);
    }
    MODE_NOW.store(r.mode as u8, Ordering::Relaxed);
}

fn amount(level: i32) -> i32 {
    let a: [i32; MAX_LEVEL] = std::array::from_fn(|i| AMOUNTS[i].load(Ordering::Relaxed));
    amount_at(&a, level)
}

/// The game's literal `String`: no buffer, the bytes, their length.
#[repr(C)]
struct GString {
    buf: usize,
    data: *const u8,
    len: i32,
}

type RestoreFn = unsafe extern "system" fn(usize, i32, *const GString);

/// Gives party hero `hero` `n` mana through the game's RestoreMana.
fn restore(hero: usize, n: i32, why: &str) {
    let f = RESTORE_MANA.load(Ordering::Relaxed);
    if f == 0 || n <= 0 {
        return;
    }
    let event = GString {
        buf: 0,
        data: EVENT.as_ptr(),
        len: (EVENT.len() - 1) as i32,
    };
    // SAFETY: the game's RestoreMana (pattern restore_mana) on a party hero,
    // on the game's thread (inside a game function); the event is a literal
    // over static bytes, as the game passes it.
    unsafe {
        let before = game::read::<i32>(hero + HERO_MANA);
        let f: RestoreFn = std::mem::transmute(f);
        f(hero, n, &event);
        let after = game::read::<i32>(hero + HERO_MANA);
        uk_qol_runtime::log(&format!(
            "{ID}: hero {hero:#x} +{n} mana ({why}): {} -> {}",
            before.unwrap_or(-1),
            after.unwrap_or(-1)
        ));
    }
}

/// Whether `ptr` is one of the party's heroes.
fn party_hero(ptr: usize) -> bool {
    ptr != 0 && savehook::party_heroes().iter().any(|h| h.ptr == ptr)
}

/// Gives hero `hero` (if in the party, with the skill) the hit amount.
fn on_hit(hero: usize, why: &str) {
    if !party_hero(hero) {
        return;
    }
    // SAFETY: a party hero.
    let level = unsafe { flow_level(hero) };
    restore(hero, amount(level), why);
}

/// `OnMonsterKilled(Monster*)`.
fn monster_killed(args: Args, next: Next) -> u64 {
    let r = next(args);
    if mode() == Mode::Kill {
        for h in savehook::party_heroes() {
            // SAFETY: a party hero.
            let level = unsafe { flow_level(h.ptr) };
            if level > 0 {
                restore(h.ptr, amount(level), "kill");
            }
        }
    }
    r
}

/// The melee attack `(out, hero, target, weapon, a5, skill, a7) -> out`.
fn melee_attack(args: Args, next: Next) -> u64 {
    let r = next(args);
    let [out, hero, target, ..] = args;
    // SAFETY: `out` is the result struct the game just filled.
    if mode() == Mode::Hit && target != 0 && out != 0 && unsafe { result_hit(out) } {
        on_hit(hero, "melee hit");
    }
    r
}

/// One ranged shot `(hero, a2, target, weapon, a5, skill, a7)`.
fn ranged_attack(args: Args, next: Next) -> u64 {
    let [hero, _, target, ..] = args;
    if mode() != Mode::Hit || target == 0 {
        return next(args);
    }
    shots().push(Shot {
        hero,
        target,
        hit: None,
    });
    let r = next(args);
    let shot = shots().pop();
    if let Some(Shot {
        hero,
        hit: Some(true),
        ..
    }) = shot
    {
        on_hit(hero, "ranged hit");
    }
    r
}

/// An attack's combat log line `(const Result*, const String* name,
/// Monster* target)`: the outcome of the shot being made, if it's this
/// one's.
fn attack_result(args: Args, next: Next) -> u64 {
    let [res, _, target, ..] = args;
    if mode() == Mode::Hit && res != 0 {
        let mut s = shots();
        if let Some(shot) = s.last_mut()
            && shot.hit.is_none()
            && shot.target == target
        {
            // SAFETY: the result struct the game passes.
            shot.hit = Some(unsafe { result_hit(res) });
        }
    }
    next(args)
}

/// `Hero::PaySkillCost(hero, skill, cost)`.
fn pay_skill_cost(mut args: Args, next: Next) -> u64 {
    if mode() == Mode::Cost {
        let hero = args[0];
        let cost = args[2] as i32;
        // SAFETY: the hero the game passes; checked reads.
        let class = unsafe { game::read::<i32>(hero + savehook::HERO_CLASS) };
        if cost > 0 && class.is_some_and(|c| MANA_CLASSES.contains(&c)) && party_hero(hero) {
            // SAFETY: a party hero.
            let level = unsafe { flow_level(hero) };
            let new = cut_cost(cost, amount(level));
            if new != cost {
                uk_qol_runtime::log(&format!(
                    "{ID}: hero {hero:#x} skill cost {cost} -> {new} (level {level})"
                ));
                args[2] = new as u32 as usize;
            }
        }
    }
    next(args)
}

/// Whether `ptr` is one of the party's four hero structs (cheap: no
/// reads, for the every-frame [`can_cast_skill`]).
fn in_party(ptr: usize) -> bool {
    savehook::party().is_some_and(|p| {
        let first = p + savehook::PARTY_HEROES;
        ptr >= first
            && ptr < first + savehook::HERO_COUNT * savehook::HERO_SIZE
            && (ptr - first).is_multiple_of(savehook::HERO_SIZE)
    })
}

/// The base cost of the skill `skill_ref` names for `hero`, as
/// `Hero::CanCastSkill` computes it: the skill state is the hero's skill
/// list entry (low dword) or, out of range, the item skill of the
/// equipment slot in the high dword; `def+0x40 + def+0x44 x (level - 1)`.
/// `None` for no skill or a level below 1.
///
/// # Safety
/// `hero` must point at a Hero (checked reads otherwise).
pub unsafe fn base_cost(hero: usize, skill_ref: u64) -> Option<i32> {
    // SAFETY: checked reads throughout.
    unsafe {
        let i = skill_ref as u32 as i32;
        let count = game::read::<i32>(hero + HERO_SKILL_COUNT)?;
        let state = if i >= 0 && i < count {
            game::read::<usize>(hero + HERO_SKILLS)? + i as usize * SKILL_STATE_SIZE
        } else {
            let slot = (skill_ref >> 32) as u32 as i32;
            if !(0..EQUIP_SLOTS).contains(&slot) {
                return None;
            }
            let item = game::read::<usize>(hero + HERO_EQUIP + slot as usize * 8)?;
            if item == 0 || game::read::<i32>(item + ITEM_HAS_SKILL)? == 0 {
                return None;
            }
            item + ITEM_SKILL
        };
        let def = game::read::<usize>(state)?;
        let level = game::read::<i32>(state + SS_LEVEL)?;
        if def == 0 || level < 1 {
            return None;
        }
        let cost = game::read::<i32>(def + DEF_COST)?;
        let step = game::read::<i32>(def + DEF_COST_STEP)?;
        Some(cost.saturating_add(step.saturating_mul(level - 1)))
    }
}

/// `Hero::CanCastSkill(hero, skill_ref) -> int`: in `spell_cost` mode, the
/// hero's mana is raised by the cut for the length of the call (module
/// docs). Called every frame by the HUD, so it logs nothing.
fn can_cast_skill(args: Args, next: Next) -> u64 {
    if mode() != Mode::Cost {
        return next(args);
    }
    let hero = args[0];
    // SAFETY: the hero the game passes; checked reads.
    let raise = unsafe {
        let class = game::read::<i32>(hero + savehook::HERO_CLASS);
        if !class.is_some_and(|c| MANA_CLASSES.contains(&c)) || !in_party(hero) {
            0
        } else {
            match base_cost(hero, args[1] as u64) {
                Some(base) if base > 0 => base - cut_cost(base, amount(flow_level(hero))),
                _ => 0,
            }
        }
    };
    if raise <= 0 {
        return next(args);
    }
    let p = (hero + HERO_MANA) as *mut i32;
    // SAFETY: a party hero's mana field, on the game thread.
    let (saved, ours) = unsafe {
        let saved = p.read_unaligned();
        let ours = saved.saturating_add(raise);
        p.write_unaligned(ours);
        (saved, ours)
    };
    let r = next(args);
    // SAFETY: as above; put back only if it still holds ours.
    unsafe {
        if p.read_unaligned() == ours {
            p.write_unaligned(saved);
        }
    }
    r
}

pub struct FeelTheFlow;

impl Mod for FeelTheFlow {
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
        summary_patch(settings).into_iter().collect()
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let restore = cx
            .patterns
            .get("restore_mana")
            .map(|&rva| cx.base + rva as usize)
            .ok_or("pattern restore_mana not resolved")?;
        RESTORE_MANA.store(restore, Ordering::Relaxed);
        set_rules(cx.settings);
        shots().clear();
        // All points, whatever the mode, so the mode can change in play;
        // each callback passes straight through in the other modes.
        for (point, cb) in [
            (
                shared::Point::MonsterKilled,
                monster_killed as shared::Around,
            ),
            (shared::Point::MeleeAttack, melee_attack),
            (shared::Point::RangedAttack, ranged_attack),
            (shared::Point::AttackResult, attack_result),
            (shared::Point::PaySkillCost, pay_skill_cost),
            (shared::Point::CanCastSkill, can_cast_skill),
        ] {
            cx.hooks.shared(point, cb).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        set_rules(settings);
    }
}

/// The English summary patch for the chosen mode, unless turned off.
fn summary_patch(settings: &toml::Table) -> Option<(String, String)> {
    let on = settings
        .get(TOOLTIP)
        .and_then(toml::Value::as_bool)
        .unwrap_or(true);
    if !on {
        return None;
    }
    let mut p = PatchText::new("text/text_skills_en.txt");
    p.replace(
        SUMMARY_KEY,
        SUMMARY_FIND,
        &format!("{SUMMARY_FIND} {}", mode_of(settings).summary()),
    );
    Some(("feel-the-flow-summary.toml".into(), p.text()))
}

/// The skill's English summary ("Increases the wizard's maximum mana." in
/// 1.0.7) and the words the mode's sentence goes after.
const SUMMARY_KEY: &str = "text_skills_en.skill_feel_the_flow_summary";
const SUMMARY_FIND: &str = "maximum mana.";

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(FeelTheFlow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};
    use uk_qol_runtime::patchtext;

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    fn with(t: &toml::Table, k: &str, v: impl Into<toml::Value>) -> toml::Table {
        let mut t = t.clone();
        t.insert(k.into(), v.into());
        t
    }

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change: off by default");
        let f = PatternFile::parse(m.patterns()).unwrap();
        assert!(f.patterns.iter().any(|p| p.name == "restore_mana"));
    }

    #[test]
    fn defaults_parse() {
        let d = defaults();
        let (r, err) = rules(&d);
        assert_eq!(err, None);
        assert_eq!(
            r,
            Rules {
                mode: Mode::Kill,
                amounts: [2, 3, 4, 5, 6]
            }
        );
        // Every mode's default list parses, and matches the code's fallback.
        for (mode, want) in [
            ("mana_on_hit", [1, 1, 2, 2, 3]),
            ("spell_cost", [1, 1, 2, 2, 3]),
        ] {
            let (r, err) = rules(&with(&d, MODE, mode));
            assert_eq!(err, None);
            assert_eq!(r.amounts, want, "{mode}");
            let (key, default) = r.mode.amounts_key();
            assert_eq!(d.get(key).and_then(toml::Value::as_str), Some(default));
        }
        assert_eq!(
            d.get(PER_KILL).and_then(toml::Value::as_str),
            Some("2, 3, 4, 5, 6")
        );
    }

    #[test]
    fn bad_amounts_fall_back() {
        let d = with(&defaults(), PER_KILL, "1, 2, x, 4, 5");
        let (r, err) = rules(&d);
        assert_eq!(r.amounts, [2, 3, 4, 5, 6]);
        assert!(err.unwrap().contains("\"x\" is not a whole number"));
        let (_, err) = rules(&with(&d, PER_KILL, "1, 2, 3"));
        assert!(err.unwrap().contains("needs 5"));
        let (_, err) = rules(&with(&d, PER_KILL, "1, 2, -3, 4, 5"));
        assert!(err.unwrap().contains("below 0"));
        // An unknown mode is the default one.
        assert_eq!(rules(&with(&d, MODE, "nope")).0.mode, Mode::Kill);
    }

    #[test]
    fn amounts_by_level() {
        let a = [2, 3, 4, 5, 6];
        assert_eq!(amount_at(&a, 0), 0);
        assert_eq!(amount_at(&a, -1), 0);
        assert_eq!(amount_at(&a, 1), 2);
        assert_eq!(amount_at(&a, 5), 6);
        assert_eq!(amount_at(&a, 7), 6);
    }

    #[test]
    fn costs() {
        assert_eq!(cut_cost(8, 2), 6);
        assert_eq!(cut_cost(2, 3), 1);
        assert_eq!(cut_cost(1, 1), 1);
        assert_eq!(cut_cost(0, 3), 0);
        assert_eq!(cut_cost(-1, 3), -1);
        assert_eq!(cut_cost(5, -2), 5);
    }

    fn put<T: Copy>(buf: &mut [u8], off: usize, v: T) {
        // SAFETY: tests write inside their own buffers.
        unsafe { std::ptr::write_unaligned(buf.as_mut_ptr().add(off).cast::<T>(), v) }
    }

    /// A fake SkillDef: its name String at +0.
    fn def(name: &'static [u8]) -> Vec<u8> {
        let mut d = vec![0u8; 0x20];
        put(&mut d, game::STRING_DATA, name.as_ptr() as usize);
        put(&mut d, game::STRING_LEN, name.len() as i32);
        d
    }

    #[test]
    fn finds_the_skill_level() {
        let other = def(b"skill_fire_spark");
        let close = def(b"skill_feel_the_flow_x");
        let flow = def(SKILL_NAME);
        let mut states = vec![0u8; 4 * SKILL_STATE_SIZE];
        let mut hero = vec![0u8; 0x2d0];
        // SAFETY (all reads below): local buffers, the pointers in them
        // point at live local buffers.
        let level = |hero: &mut Vec<u8>| unsafe { flow_level(hero.as_mut_ptr() as usize) };
        put(&mut hero, HERO_SKILLS, states.as_ptr() as usize);
        assert_eq!(level(&mut hero), 0, "no skills");
        for (i, d) in [&other, &close, &flow].iter().enumerate() {
            put(&mut states, i * SKILL_STATE_SIZE, d.as_ptr() as usize);
            put(&mut states, i * SKILL_STATE_SIZE + SS_LEVEL, i as i32 + 1);
        }
        put(&mut hero, HERO_SKILLS, states.as_ptr() as usize);
        put(&mut hero, HERO_SKILL_COUNT, 2i32);
        assert_eq!(level(&mut hero), 0, "only other skills");
        put(&mut hero, HERO_SKILL_COUNT, 3i32);
        assert_eq!(level(&mut hero), 3);
        put(&mut hero, HERO_SKILL_COUNT, 9999i32);
        assert_eq!(level(&mut hero), 0, "a bad count");
    }

    #[test]
    fn base_cost_from_a_skill_ref() {
        let mut def = vec![0u8; 0x100];
        put(&mut def, DEF_COST, 4i32);
        put(&mut def, DEF_COST_STEP, 2i32);
        let mut states = vec![0u8; SKILL_STATE_SIZE * 2];
        put(&mut states, SKILL_STATE_SIZE, def.as_ptr() as usize);
        put(&mut states, SKILL_STATE_SIZE + SS_LEVEL, 3i32);
        let mut item = vec![0u8; 0x600];
        put(&mut item, ITEM_HAS_SKILL, 1i32);
        put(&mut item, ITEM_SKILL, def.as_ptr() as usize);
        put(&mut item, ITEM_SKILL + SS_LEVEL, 1i32);
        let mut hero = vec![0u8; savehook::HERO_SIZE];
        put(&mut hero, HERO_SKILL_COUNT, 2i32);
        put(&mut hero, HERO_SKILLS, states.as_ptr() as usize);
        put(&mut hero, HERO_EQUIP + 5 * 8, item.as_ptr() as usize);
        let h = hero.as_ptr() as usize;
        // SAFETY: local buffers laid out as the game's.
        unsafe {
            // Skill list entry 1, level 3: 4 + 2 x 2.
            assert_eq!(base_cost(h, 1), Some(8));
            // Entry 0 has no def.
            assert_eq!(base_cost(h, 0), None);
            // Out of range: the item skill in slot 5, level 1.
            assert_eq!(base_cost(h, (5u64 << 32) | 0xffff_ffff), Some(4));
            assert_eq!(base_cost(h, (4u64 << 32) | 0xffff_ffff), None);
            assert_eq!(base_cost(h, (99u64 << 32) | 0xffff_ffff), None);
        }
        // The mana raised is what the cut takes off: never below a cost of 1.
        assert_eq!(8 - cut_cost(8, 3), 3);
        assert_eq!(2 - cut_cost(2, 3), 1);
        assert_eq!(1 - cut_cost(1, 3), 0);
    }

    #[test]
    fn reads_hits() {
        let mut r = vec![0u8; 0x38];
        let p = r.as_ptr() as usize;
        // SAFETY: a local buffer of the struct's size.
        assert!(unsafe { result_hit(p) });
        put(&mut r, RES_NO_DAMAGE, 1u8);
        // SAFETY: as above.
        assert!(!unsafe { result_hit(r.as_ptr() as usize) });
        put(&mut r, RES_NO_DAMAGE, 0u8);
        put(&mut r, RES_OUTCOME, 1i32);
        // SAFETY: as above.
        assert!(!unsafe { result_hit(r.as_ptr() as usize) });
    }

    /// The summary patch applies to the install's English text, for every
    /// mode (with `UNDERKEEP_DIR` set).
    #[test]
    fn summary_patch_fits_the_game() {
        let d = defaults();
        assert_eq!(summary_patch(&with(&d, TOOLTIP, false)), None);
        for m in ["mana_on_kill", "mana_on_hit", "spell_cost"] {
            let s = with(&d, MODE, m);
            let patches = new().settings_patches(&s);
            assert_eq!(patches.len(), 1);
            let Some(docs) = patchtext::on_install(&patches) else {
                eprintln!("UNDERKEEP_DIR not set; skipped");
                return;
            };
            // The sentence now follows the words it was put after, once.
            let mut check = PatchText::new("text/text_skills_en.txt");
            let added = format!("{SUMMARY_FIND} {}", mode_of(&s).summary());
            check.replace(SUMMARY_KEY, &added, "x");
            let check = dft::patch::Patch::parse(&check.text()).unwrap();
            check.apply(&mut docs[0].1.clone()).unwrap();
        }
    }
}
