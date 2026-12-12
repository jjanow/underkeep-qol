//! `ranged-balance`: control the ranged nerfs of game 1.0.6 and 1.0.7
//! (PLAN section 9, backlog.md "Ranged"; research.md "ranged-balance").
//!
//! What changed (research.md): 1.0.6 cut the ranged hit chance from
//! `DEX x 10` to `DEX x 9`; 1.0.7 raised most enemies' ranged physical
//! resistance (a def field, `ranged_physical_resist`, read into
//! `Monster+0x158`; 43 enemies went from 0 to 20) and stopped adding Aura
//! of Blades to ranged damage. The hidden per-level damage bonus (+1 flat
//! per level above 1) and the gear are unchanged.
//!
//! Hero side, after `Hero::RecalcStats` (shared point
//! [`shared::Point::RecalcStats`]; it rebuilds the stat block from zero on
//! every call, so an adjustment after it never stacks):
//! - hit formula: `Hero+0x168 += f(stats) - DEX x 9` (the game's part
//!   replaced; `DEX` is `Hero+0x110`, the effective Dexterity);
//! - per-level bonus: `Hero+0x150 += (level - 1) x (n - 1)` (level at
//!   `Hero+0x98`; ranged flat damage only);
//! - ranged damage %: `Hero+0x174 += pct` (the percentage the damage range
//!   0x140186ab0 multiplies ranged weapon damage by);
//! - Aura of Blades: the game's value recomputed (the highest `bonus +
//!   bonus_step x (level - 1)` of a type 0x13 skill among the party heroes
//!   whose `Hero+0x294` is 0x13, as RecalcStats does) and added to
//!   `Hero+0x150`.
//!
//! Each rule the mod undoes is checked at load against the bytes of
//! RecalcStats (patterns.toml), so a game patch that changes one turns the
//! mod off instead of stacking on a different rule. The game's clamp
//! (0x1400d10b0) leaves these fields alone. One edge: the clamp floors a
//! negative Dexterity at 0 after the game used it, so for a hero with
//! negative Dexterity the game's part the mod takes off is 0, not
//! `DEX x 9`.
//!
//! Enemy side: around each ranged shot of a hero (shared point
//! [`shared::Point::RangedAttack`]) the target's `Monster+0x158` holds the
//! mod's resistance, and the game's value is put back right after (unless
//! the game changed it meanwhile). The resistance is used only by Monster
//! TakeDamage (0x1401e5ee0) for physical damage with `is_ranged = 1`,
//! which the shot calls for its target; a ricochet or a second shot is
//! another call with its own target. So a change of settings applies from
//! the next shot, and turned off, the next shot is the game's own.
//! Thrown items (0x140133760) are not changed.
//!
//! Each shot is logged with its numbers (hit chance, evasions, resistance,
//! outcome and damage, read from the shot's combat log line, shared point
//! [`shared::Point::AttackResult`]), as are the stat changes when they
//! change. Nothing is kept anywhere.

mod text;

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use uk_qol_runtime::formula::Formula;
use uk_qol_runtime::game;
use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::savehook;
use uk_qol_runtime::shared::{self, Args, Next};
use uk_qol_runtime::toast;

const ID: &str = "ranged-balance";
const HIT: &str = "hit_formula";
const HIT_CUSTOM: &str = "hit_custom";
const RESIST: &str = "enemy_resist";
const RESIST_MINUS: &str = "resist_minus";
const RESIST_SCALE: &str = "resist_scale";
const RESIST_CUSTOM: &str = "resist_custom";
const DAMAGE_PCT: &str = "ranged_damage_pct";
const LEVEL_BONUS: &str = "level_bonus";
const AURA: &str = "aura_of_blades_ranged";

// Hero fields (1.0.7).
const HERO_VALID: usize = 0x00; // u8
const HERO_LEVEL: usize = 0x98; // i32
const HERO_HP: usize = 0xfc; // i32
const HERO_STR: usize = 0x10c; // i32, effective
const HERO_DEX: usize = 0x110;
const HERO_END: usize = 0x114;
const HERO_WIS: usize = 0x118;
const HERO_RANGED_FLAT: usize = 0x150; // i32, flat ranged damage
const HERO_RANGED_HIT: usize = 0x168; // i32, ranged hit chance
const HERO_RANGED_PCT: usize = 0x174; // i32, ranged damage %
const HERO_SKILL_COUNT: usize = 0x278; // i32
const HERO_SKILLS: usize = 0x280; // SkillState*, 0x18 each
const HERO_AURA_TYPE: usize = 0x294; // i32, 0x13 for an Aura of Blades holder
const SKILL_STATE_SIZE: usize = 0x18;
const SS_TYPE: usize = 0x08; // i32 skill type
const SS_LEVEL: usize = 0x0c; // i32
const DEF_BONUS: usize = 0x55c; // i32
const DEF_BONUS_STEP: usize = 0x560; // i32
const SKILL_TYPE_AURA: i32 = 0x13;
const MAX_SKILLS: i32 = 256;

// Monster fields (1.0.7).
const MON_EVASION: usize = 0x130; // i32
const MON_RANGED_EVASION: usize = 0x138; // i32
const MON_MELEE_RESIST: usize = 0x154; // i32, physical, melee
const MON_RANGED_RESIST: usize = 0x158; // i32, physical, ranged

// Attack result struct (shared.rs, MeleeAttack): +0x04 outcome (0 landed,
// 1 missed, 2 out of reach), +0x08 no damage, +0x09 critical, +0x0c damage.
const RES_OUTCOME: usize = 0x04;
const RES_NO_DAMAGE: usize = 0x08;
const RES_CRIT: usize = 0x09;
const RES_DAMAGE: usize = 0x0c;

/// Where each checked rule sits in RecalcStats.
const DEX_BLOCK_OFFSET: usize = 0x693;
const LEVEL_BONUS_OFFSET: usize = 0x1f4;
const AURA_OFFSET: usize = 0x59d;

/// The game's ranged hit chance per point of Dexterity (1.0.6 on).
const GAME_TIMES: i32 = 9;
/// The hit formula's variables, in the order of [`hit_vars`].
const HIT_VARS: [&str; 5] = ["DEX", "STR", "END", "WIS", "LEVEL"];
/// The resistance formula's variables.
const RESIST_VARS: [&str; 2] = ["R", "MR"];

/// The ranged hit rule.
#[derive(Debug, Clone, PartialEq)]
pub enum HitRule {
    /// The game's `DEX x 9`.
    Game,
    /// `DEX x n`.
    Times(i32),
    /// A player's formula: (text as typed, parsed).
    Custom(String, Formula),
}

impl HitRule {
    /// The hit chance from `v` ([`HIT_VARS`] order); `None` when a formula
    /// gives no number (a division by zero).
    fn eval(&self, v: &[f64; 5]) -> Option<i32> {
        match self {
            HitRule::Game => Some((v[0] * f64::from(GAME_TIMES)).round() as i32),
            HitRule::Times(n) => Some((v[0] * f64::from(*n)).round() as i32),
            HitRule::Custom(_, f) => f.eval(v),
        }
    }

    fn show(&self) -> String {
        match self {
            HitRule::Game => format!("DEX x {GAME_TIMES} (game's)"),
            HitRule::Times(n) => format!("DEX x {n}"),
            HitRule::Custom(t, _) => t.clone(),
        }
    }
}

/// The enemy ranged resistance rule.
#[derive(Debug, Clone, PartialEq)]
pub enum ResistRule {
    Game,
    Minus(i32),
    Scale(i32),
    Custom(String, Formula),
}

impl ResistRule {
    /// The resistance for an enemy with ranged resistance `r` and melee
    /// resistance `mr`, within 0..100; `None` leaves the game's.
    pub fn apply(&self, r: i32, mr: i32) -> Option<i32> {
        let v = match self {
            ResistRule::Game => return None,
            ResistRule::Minus(n) => r.saturating_sub(*n).max(0),
            ResistRule::Scale(p) => (f64::from(r) * f64::from(*p) / 100.0).round() as i32,
            ResistRule::Custom(_, f) => f.eval(&[f64::from(r), f64::from(mr)])?,
        };
        Some(v.clamp(0, 100))
    }

    fn show(&self) -> String {
        match self {
            ResistRule::Game => "the game's".into(),
            ResistRule::Minus(n) => format!("minus {n}"),
            ResistRule::Scale(p) => format!("scale {p}%"),
            ResistRule::Custom(t, _) => t.clone(),
        }
    }
}

/// Everything the settings ask for.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    pub hit: HitRule,
    pub resist: ResistRule,
    pub damage_pct: i32,
    pub level_bonus: i32,
    pub aura: bool,
}

impl Rules {
    /// Whether any stat adjustment is on.
    fn touches_stats(&self) -> bool {
        self.hit != HitRule::Game || self.damage_pct != 0 || self.level_bonus != 1 || self.aura
    }
}

fn string<'a>(settings: &'a toml::Table, key: &str, default: &'a str) -> &'a str {
    settings
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or(default)
}

fn int(settings: &toml::Table, key: &str, default: i64, lo: i64, hi: i64) -> i32 {
    settings
        .get(key)
        .and_then(toml::Value::as_integer)
        .unwrap_or(default)
        .clamp(lo, hi) as i32
}

/// The hit rule, and an error for a custom formula that doesn't parse
/// (the rule is then the game's).
pub fn hit_rule(settings: &toml::Table) -> (HitRule, Option<String>) {
    match string(settings, HIT, "dex_x10") {
        "vanilla" => (HitRule::Game, None),
        "custom" => {
            let text = string(settings, HIT_CUSTOM, "DEX * 10").trim().to_owned();
            match Formula::parse(&text, &HIT_VARS) {
                Ok(f) => (HitRule::Custom(text, f), None),
                Err(e) => (HitRule::Game, Some(format!("{HIT_CUSTOM} {text:?}: {e}"))),
            }
        }
        _ => (HitRule::Times(10), None),
    }
}

/// The resistance rule, and an error for a custom formula that doesn't
/// parse (the rule is then the game's).
pub fn resist_rule(settings: &toml::Table) -> (ResistRule, Option<String>) {
    match string(settings, RESIST, "minus") {
        "vanilla" => (ResistRule::Game, None),
        "scale" => (
            ResistRule::Scale(int(settings, RESIST_SCALE, 50, 0, 200)),
            None,
        ),
        "custom" => {
            let text = string(settings, RESIST_CUSTOM, "max(0, R - 20)")
                .trim()
                .to_owned();
            match Formula::parse(&text, &RESIST_VARS) {
                Ok(f) => (ResistRule::Custom(text, f), None),
                Err(e) => (
                    ResistRule::Game,
                    Some(format!("{RESIST_CUSTOM} {text:?}: {e}")),
                ),
            }
        }
        _ => (
            ResistRule::Minus(int(settings, RESIST_MINUS, 20, 0, 100)),
            None,
        ),
    }
}

/// The rules from the settings, and the errors of custom formulas.
pub fn rules(settings: &toml::Table) -> (Rules, Vec<String>) {
    let (hit, e1) = hit_rule(settings);
    let (resist, e2) = resist_rule(settings);
    let r = Rules {
        hit,
        resist,
        damage_pct: int(settings, DAMAGE_PCT, 0, -90, 300),
        level_bonus: int(settings, LEVEL_BONUS, 1, 0, 5),
        aura: settings
            .get(AURA)
            .and_then(toml::Value::as_bool)
            .unwrap_or(false),
    };
    (r, e1.into_iter().chain(e2).collect())
}

static RULES: Mutex<Option<Rules>> = Mutex::new(None);
/// Set while the mod is loaded (for [`ranged_hit_part`]).
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Whether the aura rule's guard matched (else the knob stays off).
static AURA_OK: AtomicBool = AtomicBool::new(false);
/// Whether a hit formula that gave no number was logged (once per settings).
static WARNED: AtomicBool = AtomicBool::new(false);
/// A hero's ranged stats as logged: (hit, flat damage, damage %).
type Stats = (i32, i32, i32);
/// The last stats logged per hero.
static LAST: Mutex<Option<HashMap<usize, Stats>>> = Mutex::new(None);

fn set_rules(settings: &toml::Table) {
    let (r, errors) = rules(settings);
    for e in &errors {
        uk_qol_runtime::log(&format!("{ID}: {e}; that part stays the game's"));
        toast::show(format!(
            "Ranged balance: formula error ({e}); using the game's rule"
        ));
    }
    uk_qol_runtime::log(&format!(
        "{ID}: hit chance from {}; enemy ranged resistance {}; ranged damage {:+}%; \
         per-level ranged bonus {}; Aura of Blades to ranged {}",
        r.hit.show(),
        r.resist.show(),
        r.damage_pct,
        r.level_bonus,
        if r.aura { "on" } else { "off" }
    ));
    WARNED.store(false, Ordering::Relaxed);
    if let Some(m) = LAST.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
        m.clear();
    }
    *RULES.lock().unwrap_or_else(|p| p.into_inner()) = Some(r);
}

fn current() -> Option<Rules> {
    RULES.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// For `melee-accuracy`'s `ranged_mirror`: the ranged hit chance this mod
/// gives a hero with Dexterity `dex` (the other stats real, in
/// [`HIT_VARS`] order after DEX: STR, END, WIS, LEVEL). `None` while the
/// mod is off or has failed (the game's `DEX x 9` then holds), or when a
/// custom formula gives no number.
pub fn ranged_hit_part(dex: f64, others: [f64; 4]) -> Option<i32> {
    if !ACTIVE.load(Ordering::Relaxed) || guard::is_failed(ID) {
        return None;
    }
    let r = current()?;
    let [s, e, w, l] = others;
    r.hit.eval(&[dex, s, e, w, l])
}

/// For displays such as `enemy-health`: the ranged resistance this mod
/// puts in place of an enemy's ranged resistance `r` (melee resistance
/// `mr`) during a hero's shot. `None` while the mod is off or has failed,
/// or when its rule leaves the game's value.
pub fn effective_ranged_resist(r: i32, mr: i32) -> Option<i32> {
    if !ACTIVE.load(Ordering::Relaxed) || guard::is_failed(ID) {
        return None;
    }
    current()?.resist.apply(r, mr)
}

/// # Safety
/// `p + off` must be readable (checked reads).
unsafe fn rd(p: usize, off: usize) -> Option<i32> {
    // SAFETY: checked read.
    unsafe { game::read::<i32>(p + off) }
}

/// # Safety
/// `p + off` must be a writable i32 of a live game struct.
unsafe fn add(p: usize, off: usize, v: i32) -> i32 {
    // SAFETY: forwarded.
    unsafe {
        let q = (p + off) as *mut i32;
        let n = q.read_unaligned().saturating_add(v);
        q.write_unaligned(n);
        n
    }
}

/// What a hit formula can read for `hero`.
///
/// # Safety
/// `hero` must point at a Hero (checked reads).
unsafe fn hit_vars(hero: usize) -> Option<[f64; 5]> {
    // SAFETY: checked reads.
    let r = |off| unsafe { rd(hero, off) }.map(f64::from);
    Some([
        r(HERO_DEX)?,
        r(HERO_STR)?,
        r(HERO_END)?,
        r(HERO_WIS)?,
        r(HERO_LEVEL)?,
    ])
}

/// The Aura of Blades value RecalcStats adds to melee flat damage: the
/// highest `bonus + bonus_step x (level - 1)` of a type 0x13 skill among
/// the four heroes at `heroes` whose `+0x294` is 0x13 and that are either
/// not in use or alive, at least 0.
///
/// # Safety
/// `heroes` must point at the party's four Hero structs (checked reads).
unsafe fn aura_value(heroes: usize) -> i32 {
    let mut best = 0;
    for i in 0..savehook::HERO_COUNT {
        let h = heroes + i * savehook::HERO_SIZE;
        // SAFETY: checked reads throughout.
        unsafe {
            let valid = game::read::<u8>(h + HERO_VALID).unwrap_or(0);
            let hp = rd(h, HERO_HP).unwrap_or(0);
            if !(valid == 0 || hp > 0) || rd(h, HERO_AURA_TYPE) != Some(SKILL_TYPE_AURA) {
                continue;
            }
            let n = rd(h, HERO_SKILL_COUNT).unwrap_or(0);
            let Some(list) = game::read::<usize>(h + HERO_SKILLS) else {
                continue;
            };
            if !(1..=MAX_SKILLS).contains(&n) || list == 0 {
                continue;
            }
            for j in 0..n as usize {
                let st = list + j * SKILL_STATE_SIZE;
                if rd(st, SS_TYPE) != Some(SKILL_TYPE_AURA) {
                    continue;
                }
                let lvl = rd(st, SS_LEVEL).unwrap_or(0);
                let v = if lvl < 1 {
                    0
                } else {
                    let Some(def) = game::read::<usize>(st).filter(|&d| d != 0) else {
                        break;
                    };
                    (lvl - 1).max(0) * rd(def, DEF_BONUS_STEP).unwrap_or(0)
                        + rd(def, DEF_BONUS).unwrap_or(0)
                };
                best = best.max(v);
                break;
            }
        }
    }
    best
}

/// Applies the stat rules to `hero` after the game's recalculation.
/// Returns (hit, flat, pct) after, or `None` when nothing was read.
///
/// # Safety
/// `hero` must be a live Hero, its stats just rebuilt.
unsafe fn apply(hero: usize, r: &Rules, heroes: Option<usize>) -> Option<(i32, i32, i32)> {
    // SAFETY: forwarded.
    unsafe {
        let v = hit_vars(hero)?;
        if r.hit != HitRule::Game {
            match r.hit.eval(&v) {
                Some(ours) => {
                    let game_part = v[0] as i32 * GAME_TIMES;
                    add(hero, HERO_RANGED_HIT, ours.saturating_sub(game_part));
                }
                None => {
                    if !WARNED.swap(true, Ordering::Relaxed) {
                        uk_qol_runtime::log(&format!(
                            "{ID}: {} gave no number for DEX {} (division by zero?); the game's hit chance stays",
                            r.hit.show(),
                            v[0]
                        ));
                    }
                }
            }
        }
        let level = v[4] as i32;
        if r.level_bonus != 1 && level > 1 {
            add(hero, HERO_RANGED_FLAT, (level - 1) * (r.level_bonus - 1));
        }
        if r.damage_pct != 0 {
            add(hero, HERO_RANGED_PCT, r.damage_pct);
        }
        if r.aura
            && AURA_OK.load(Ordering::Relaxed)
            && let Some(heroes) = heroes
        {
            let a = aura_value(heroes);
            if a != 0 {
                add(hero, HERO_RANGED_FLAT, a);
            }
        }
        Some((
            rd(hero, HERO_RANGED_HIT)?,
            rd(hero, HERO_RANGED_FLAT)?,
            rd(hero, HERO_RANGED_PCT)?,
        ))
    }
}

/// `Hero::RecalcStats(Hero*, bool)`, a callback on the shared point: the
/// game (and the mods loaded after this one) first, then the rules.
fn after_recalc(args: Args, next: Next) -> u64 {
    let r = next(args);
    let hero = args[0];
    if hero == 0 {
        return r;
    }
    let _ = guard::call(ID, || {
        let Some(rules) = current() else { return };
        if !rules.touches_stats() {
            return;
        }
        let heroes = savehook::party().map(|p| p + savehook::PARTY_HEROES);
        // SAFETY: the game passes a live Hero, its stats just rebuilt.
        let Some(now) = (unsafe { apply(hero, &rules, heroes) }) else {
            return;
        };
        let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
        let m = last.get_or_insert_with(HashMap::new);
        if m.insert(hero, now) != Some(now) {
            // SAFETY: as above.
            let key = unsafe { savehook::hero_key(hero) }.unwrap_or_else(|| format!("{hero:#x}"));
            uk_qol_runtime::log(&format!(
                "{ID}: {key}: ranged hit {}, ranged flat damage {}, ranged damage {}%",
                now.0, now.1, now.2
            ));
        }
    });
    r
}

/// A ranged shot being made, while its call runs.
#[derive(Debug, Clone, Copy)]
struct Shot {
    hero: usize,
    target: usize,
    /// The hit chance the game rolls against (before blindness).
    chance: i32,
    /// (game's resistance, the mod's), when the mod changed it.
    resist: Option<(i32, i32)>,
    /// The game's resistance when unchanged.
    game_resist: i32,
}

static SHOTS: Mutex<Vec<Shot>> = Mutex::new(Vec::new());

fn shots() -> std::sync::MutexGuard<'static, Vec<Shot>> {
    SHOTS.lock().unwrap_or_else(|e| e.into_inner())
}

/// One ranged shot of a hero, a callback on the shared point: `(hero, a2,
/// target, weapon, a5, skill, a7)`. Sets the target's ranged resistance
/// for the length of the call.
fn ranged_attack(args: Args, next: Next) -> u64 {
    let (hero, target) = (args[0], args[2]);
    if hero == 0 || target == 0 {
        return next(args);
    }
    let shot = guard::call(ID, || {
        let rules = current()?;
        // SAFETY: the game passes a live Hero and Monster; checked reads.
        unsafe {
            let r = rd(target, MON_RANGED_RESIST)?;
            let mr = rd(target, MON_MELEE_RESIST).unwrap_or(0);
            let chance = rd(hero, HERO_RANGED_HIT)?
                - rd(target, MON_RANGED_EVASION).unwrap_or(0)
                - rd(target, MON_EVASION).unwrap_or(0);
            let ours = rules.resist.apply(r, mr).filter(|&o| o != r);
            if let Some(o) = ours {
                ((target + MON_RANGED_RESIST) as *mut i32).write_unaligned(o);
            }
            Some(Shot {
                hero,
                target,
                chance,
                resist: ours.map(|o| (r, o)),
                game_resist: r,
            })
        }
    })
    .flatten();
    if let Some(s) = shot {
        shots().push(s);
    }
    let ret = next(args);
    if let Some(s) = shot {
        if let Some((game, ours)) = s.resist {
            // SAFETY: the same monster; put back only if it still holds ours
            // (if the game rewrote it, its value stays).
            unsafe {
                let p = (target + MON_RANGED_RESIST) as *mut i32;
                if game::read::<i32>(p as usize) == Some(ours) {
                    p.write_unaligned(game);
                }
            }
        }
        let mut st = shots();
        if let Some(i) = st
            .iter()
            .rposition(|x| x.target == s.target && x.hero == s.hero)
        {
            st.remove(i);
        }
    }
    ret
}

/// An attack's combat log line `(result, attacker_name, target)`: logs the
/// shot's numbers when it is a ranged shot this mod is watching.
fn attack_result(args: Args, next: Next) -> u64 {
    let (res, target) = (args[0], args[2]);
    let shot = shots().last().copied().filter(|s| s.target == target);
    if let Some(s) = shot
        && res != 0
    {
        let _ = guard::call(ID, || {
            // SAFETY: the result struct and hero the game passes; checked reads.
            unsafe {
                let outcome = match game::read::<i32>(res + RES_OUTCOME) {
                    Some(0) if game::read::<u8>(res + RES_NO_DAMAGE) == Some(1) => "no damage",
                    Some(0) if game::read::<u8>(res + RES_CRIT) == Some(1) => "critical hit",
                    Some(0) => "hit",
                    Some(1) => "missed",
                    Some(2) => "out of reach",
                    _ => "?",
                };
                let dmg = game::read::<i32>(res + RES_DAMAGE).unwrap_or(0);
                let key = savehook::hero_key(s.hero).unwrap_or_else(|| format!("{:#x}", s.hero));
                let resist = match s.resist {
                    Some((g, o)) => format!("ranged resist {g} -> {o}"),
                    None => format!("ranged resist {} (game's)", s.game_resist),
                };
                uk_qol_runtime::log(&format!(
                    "{ID}: {key} shot at {target:#x}: hit chance {}, {resist}: {outcome}, damage {dmg}",
                    s.chance
                ));
            }
        });
    }
    next(args)
}

/// Checks that pattern `name` sits at `offset` in RecalcStats.
fn check_at(cx: &LoadCtx, recalc: usize, name: &str, offset: usize) -> Result<(), String> {
    let at = cx
        .patterns
        .get(name)
        .map(|&rva| cx.base + rva as usize)
        .ok_or_else(|| format!("pattern {name} not resolved"))?;
    if at.wrapping_sub(recalc) != offset {
        return Err(format!(
            "{name} is at RecalcStats+{:#x}, expected +{offset:#x}",
            at.wrapping_sub(recalc)
        ));
    }
    Ok(())
}

pub struct RangedBalance;

impl Mod for RangedBalance {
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
        text::patches(&hit_rule(settings).0)
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let recalc = shared::address(shared::Point::RecalcStats)
            .ok_or("Hero::RecalcStats was not found (core pattern hero_recalc_stats)")?;
        check_at(cx, recalc, "dex_block", DEX_BLOCK_OFFSET)?;
        check_at(cx, recalc, "level_bonus", LEVEL_BONUS_OFFSET)?;
        // The aura knob alone turns off when its rule moved.
        match check_at(cx, recalc, "aura_melee_add", AURA_OFFSET) {
            Ok(()) => AURA_OK.store(true, Ordering::Relaxed),
            Err(e) => {
                AURA_OK.store(false, Ordering::Relaxed);
                uk_qol_runtime::log(&format!("{ID}: {e}; Aura of Blades setting off"));
            }
        }
        set_rules(cx.settings);
        shots().clear();
        for (point, cb) in [
            (shared::Point::RecalcStats, after_recalc as shared::Around),
            (shared::Point::RangedAttack, ranged_attack),
            (shared::Point::AttackResult, attack_result),
        ] {
            cx.hooks.shared(point, cb).map_err(|e| e.to_string())?;
        }
        ACTIVE.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn on_unload(&mut self) {
        ACTIVE.store(false, Ordering::Relaxed);
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        set_rules(settings);
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(RangedBalance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};

    pub fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    pub fn with(t: &toml::Table, k: &str, v: impl Into<toml::Value>) -> toml::Table {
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
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 3);
        // The defaults undo both nerfs, nothing else.
        let (r, errors) = rules(&manifest.defaults());
        assert!(errors.is_empty());
        assert_eq!(
            r,
            Rules {
                hit: HitRule::Times(10),
                resist: ResistRule::Minus(20),
                damage_pct: 0,
                level_bonus: 1,
                aura: false,
            }
        );
        // The shipped custom examples parse.
        let d = manifest.defaults();
        assert!(matches!(
            hit_rule(&with(&d, HIT, "custom")).0,
            HitRule::Custom(..)
        ));
        assert!(matches!(
            resist_rule(&with(&d, RESIST, "custom")).0,
            ResistRule::Custom(..)
        ));
    }

    #[test]
    fn hit_rules() {
        let d = defaults();
        let v = [7.0, 3.0, 4.0, 2.0, 5.0];
        assert_eq!(hit_rule(&d).0.eval(&v), Some(70));
        assert_eq!(hit_rule(&with(&d, HIT, "vanilla")).0.eval(&v), Some(63));
        let c = with(&with(&d, HIT, "custom"), HIT_CUSTOM, "DEX * 9 + LEVEL * 2");
        assert_eq!(hit_rule(&c).0.eval(&v), Some(73));
        // An error: the game's rule, and the error is reported.
        let (r, e) = hit_rule(&with(&with(&d, HIT, "custom"), HIT_CUSTOM, "DEX *"));
        assert_eq!(r, HitRule::Game);
        assert!(e.is_some());
        // Unknown mode: the default.
        assert_eq!(hit_rule(&with(&d, HIT, "nope")).0, HitRule::Times(10));
    }

    #[test]
    fn resist_rules() {
        let d = defaults();
        let r = |s: &toml::Table, res, mr| resist_rule(s).0.apply(res, mr);
        // minus 20: floored at 0.
        assert_eq!(r(&d, 20, 0), Some(0));
        assert_eq!(r(&d, 70, 0), Some(50));
        assert_eq!(r(&d, 5, 0), Some(0));
        assert_eq!(r(&with(&d, RESIST_MINUS, 10), 25, 0), Some(15));
        // scale
        let s = with(&d, RESIST, "scale");
        assert_eq!(r(&s, 25, 0), Some(13));
        assert_eq!(r(&with(&s, RESIST_SCALE, 200), 70, 0), Some(100));
        assert_eq!(r(&with(&s, RESIST_SCALE, 0), 70, 0), Some(0));
        // custom, kept within 0..100
        let c = with(&d, RESIST, "custom");
        assert_eq!(r(&c, 30, 0), Some(10));
        assert_eq!(r(&with(&c, RESIST_CUSTOM, "min(R, MR)"), 30, 10), Some(10));
        assert_eq!(r(&with(&c, RESIST_CUSTOM, "R * 3"), 40, 0), Some(100));
        assert_eq!(r(&with(&c, RESIST_CUSTOM, "R - 50"), 40, 0), Some(0));
        assert_eq!(r(&with(&c, RESIST_CUSTOM, "R / (MR - MR)"), 40, 0), None);
        // vanilla
        assert_eq!(r(&with(&d, RESIST, "vanilla"), 20, 0), None);
        let (g, e) = resist_rule(&with(&c, RESIST_CUSTOM, "R +"));
        assert_eq!(g, ResistRule::Game);
        assert!(e.is_some());
    }

    fn put(buf: &mut [u8], off: usize, v: i32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn get(buf: &[u8], off: usize) -> i32 {
        i32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
    }

    #[test]
    fn stats_after_recalc() {
        let mut h = vec![0u8; savehook::HERO_SIZE];
        put(&mut h, HERO_DEX, 7);
        put(&mut h, HERO_LEVEL, 4);
        put(&mut h, HERO_RANGED_HIT, 63 + 5); // DEX x 9 + a ring
        put(&mut h, HERO_RANGED_FLAT, 3 + 2); // level bonus + gear
        put(&mut h, HERO_RANGED_PCT, 10);
        let p = h.as_mut_ptr() as usize;
        let r = Rules {
            hit: HitRule::Times(10),
            resist: ResistRule::Game,
            damage_pct: 15,
            level_bonus: 2,
            aura: false,
        };
        // SAFETY: a local buffer of a hero's size.
        let now = unsafe { apply(p, &r, None) };
        assert_eq!(now, Some((75, 8, 25)));
        assert_eq!(get(&h, HERO_RANGED_HIT), 75);
        // Level bonus 0 takes the game's off; level 1 gets none.
        put(&mut h, HERO_RANGED_FLAT, 5);
        let r0 = Rules {
            hit: HitRule::Game,
            level_bonus: 0,
            damage_pct: 0,
            ..r.clone()
        };
        // SAFETY: as above.
        assert_eq!(unsafe { apply(p, &r0, None) }, Some((75, 2, 25)));
        put(&mut h, HERO_LEVEL, 1);
        // SAFETY: as above.
        assert_eq!(unsafe { apply(p, &r0, None) }, Some((75, 2, 25)));
    }

    #[test]
    fn aura_from_the_party() {
        // Four heroes; hero 2 holds the aura at level 3 (bonus 2, step 1).
        let mut party = vec![0u8; savehook::HERO_SIZE * 4];
        let mut def = vec![0u8; 0x600];
        put(&mut def, DEF_BONUS, 2);
        put(&mut def, DEF_BONUS_STEP, 1);
        let mut states = vec![0u8; SKILL_STATE_SIZE * 2];
        states[SKILL_STATE_SIZE..SKILL_STATE_SIZE + 8]
            .copy_from_slice(&(def.as_ptr() as usize).to_le_bytes());
        put(&mut states, SKILL_STATE_SIZE + SS_TYPE, SKILL_TYPE_AURA);
        put(&mut states, SKILL_STATE_SIZE + SS_LEVEL, 3);
        let h2 = 2 * savehook::HERO_SIZE;
        party[h2] = 1;
        put(&mut party, h2 + HERO_HP, 10);
        put(&mut party, h2 + HERO_AURA_TYPE, SKILL_TYPE_AURA);
        put(&mut party, h2 + HERO_SKILL_COUNT, 2);
        party[h2 + HERO_SKILLS..h2 + HERO_SKILLS + 8]
            .copy_from_slice(&(states.as_ptr() as usize).to_le_bytes());
        let base = party.as_ptr() as usize;
        // SAFETY: local buffers laid out as the game's.
        assert_eq!(unsafe { aura_value(base) }, 4);
        // A dead holder gives nothing.
        put(&mut party, h2 + HERO_HP, 0);
        // SAFETY: as above.
        assert_eq!(unsafe { aura_value(base) }, 0);
    }

    #[test]
    fn mirror_follows_only_while_loaded() {
        ACTIVE.store(false, Ordering::Relaxed);
        assert_eq!(ranged_hit_part(7.0, [0.0; 4]), None);
    }

    /// Resolves `text`'s patterns against the installed game's exe
    /// (`UNDERKEEP_DIR`; skipped without it or on another build).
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
            return None;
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
        let recalc = core["hero_recalc_stats"];
        assert_eq!(r["dex_block"] - recalc, DEX_BLOCK_OFFSET as u32);
        assert_eq!(r["level_bonus"] - recalc, LEVEL_BONUS_OFFSET as u32);
        assert_eq!(r["aura_melee_add"] - recalc, AURA_OFFSET as u32);
    }
}
