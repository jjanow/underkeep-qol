//! `riposte`: the Warrior's Riposte counterattack hits more often and also
//! fires on a dodge (PLAN section 9, backlog.md; research.md "### riposte").
//!
//! The game's rules (1.0.7): casting Riposte makes a weapon attack on the
//! enemy in front (with the skill, so its `ignore_armor` 1..5 applies to that
//! swing) and puts the hero in the `riposte_stance` effect (0x4000025) for a
//! round. A monster's physical attack on the hero that **hits** then calls
//! the counter `riposte_counter(hero, monster)`, which, if the monster is next
//! to the party and the hero holds a one-handed melee weapon, makes a melee
//! attack with **no** weapon skill (so no armor piercing) at the stance's
//! power (100..140% damage) and removes the stance. A dodged attack returns
//! before that call, so the counter never fires on a dodge.
//!
//! The mod has two parts, each a setting:
//! - `accuracy_per_level`: a detour of the counter adds `level x amount` to
//!   the hero's melee hit bonus (`Hero+0x164`, the field `melee-accuracy`
//!   also raises) for the length of the call, while the hero has the stance,
//!   and puts it back after, unless the game rebuilt the field meanwhile.
//!   With `melee-accuracy` on, its detour of the melee attack runs inside
//!   this one; each restores only its own value, so both bonuses add and
//!   unwind cleanly.
//! - `on_dodge`: a detour of the monster's attack on a hero runs the game's
//!   function, then, if the hero dodged a physical attack that passes the
//!   game's own counter test (`attack[0] == 0 && attack[3] <= 1`), calls the
//!   counter at its game address (through the accuracy detour), which keeps
//!   every check of its own. Like the game's counter on a hit, there is no
//!   melee/ranged test: the counter's own adjacency check limits it to
//!   monsters next to the party.
//!
//! Casting Riposte is left as is: its pierce works on the cast's own swing,
//! so the tooltip's "Enemy armor ignored" line is true and stays.
//!
//! Nothing is kept anywhere: turned off, the next attack is the game's own.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::savehook;

const ID: &str = "riposte";
const ACCURACY: &str = "accuracy_per_level";
const ON_DODGE: &str = "on_dodge";
const DEFAULT_ACCURACY: i64 = 10;

// Hero fields (1.0.7).
const HERO_MELEE_HIT: usize = 0x164; // i32, melee hit bonus
const HERO_SKILL_COUNT: usize = 0x278; // i32
const HERO_SKILLS: usize = 0x280; // ptr to skill states, 0x18 each
const SKILL_STATE_SIZE: usize = 0x18; // +0 SkillDef*, +0xc level
const SKILL_LEVEL: usize = 0xc; // i32
const SKILLDEF_NAME: usize = 0x08; // char*, with its length (i32) at +0x10
const SKILLDEF_NAME_LEN: usize = 0x10;
const HERO_EFFECT_COUNT: usize = 0x2b0; // i32
const HERO_EFFECTS: usize = 0x2b8; // ptr to effects, 0x2d0 each, id at +0
const EFFECT_SIZE: usize = 0x2d0;
const RIPOSTE_STANCE: i32 = 0x4000025;
const RIPOSTE_SKILL: &[u8] = b"skill_riposte";

// Result of the monster's attack: +4 i32, 1 = dodged.
const OUT_DODGED: usize = 4;

/// Melee hit chance per Riposte level added to the counter; 0 = off.
static PER_LEVEL: AtomicI32 = AtomicI32::new(DEFAULT_ACCURACY as i32);
/// The `on_dodge` setting.
static DODGE: AtomicBool = AtomicBool::new(true);
/// Trampolines of the two detours, and the counter's game address.
static ORIG_COUNTER: AtomicUsize = AtomicUsize::new(0);
static ORIG_HIT: AtomicUsize = AtomicUsize::new(0);
static COUNTER: AtomicUsize = AtomicUsize::new(0);

type CounterFn = unsafe extern "system" fn(usize, usize);
type HitFn = unsafe extern "system" fn(usize, usize, usize, i32, usize) -> usize;

fn per_level(settings: &toml::Table) -> i32 {
    settings
        .get(ACCURACY)
        .and_then(toml::Value::as_integer)
        .unwrap_or(DEFAULT_ACCURACY)
        .clamp(0, 1000) as i32
}

fn on_dodge(settings: &toml::Table) -> bool {
    settings
        .get(ON_DODGE)
        .and_then(toml::Value::as_bool)
        .unwrap_or(true)
}

fn set_settings(settings: &toml::Table) {
    PER_LEVEL.store(per_level(settings), Ordering::Relaxed);
    DODGE.store(on_dodge(settings), Ordering::Relaxed);
}

/// # Safety
/// `p + off` must be readable.
unsafe fn rd<T: Copy>(p: usize, off: usize) -> T {
    // SAFETY: forwarded.
    unsafe { std::ptr::read_unaligned((p + off) as *const T) }
}

/// # Safety
/// `p + off` must be writable.
unsafe fn wr(p: usize, off: usize, v: i32) {
    // SAFETY: forwarded.
    unsafe { std::ptr::write_unaligned((p + off) as *mut i32, v) }
}

/// Whether `hero` has the Riposte stance.
///
/// # Safety
/// `hero` must be a live Hero.
unsafe fn has_stance(hero: usize) -> bool {
    // SAFETY: forwarded; the effect array holds `count` entries.
    unsafe {
        let n: i32 = rd(hero, HERO_EFFECT_COUNT);
        let list: usize = rd(hero, HERO_EFFECTS);
        if list == 0 {
            return false;
        }
        (0..n.max(0) as usize).any(|i| rd::<i32>(list + i * EFFECT_SIZE, 0) == RIPOSTE_STANCE)
    }
}

/// The hero's level in Riposte, found by name as the counter does
/// (0x140181d70); 0 if the hero doesn't have it.
///
/// # Safety
/// `hero` must be a live Hero.
unsafe fn riposte_level(hero: usize) -> i32 {
    // SAFETY: forwarded; the skill array holds `count` states, each with a
    // SkillDef whose name is `len` bytes at `name`.
    unsafe {
        let n: i32 = rd(hero, HERO_SKILL_COUNT);
        let list: usize = rd(hero, HERO_SKILLS);
        if list == 0 {
            return 0;
        }
        for i in 0..n.max(0) as usize {
            let state = list + i * SKILL_STATE_SIZE;
            let def: usize = rd(state, 0);
            if def == 0 {
                continue;
            }
            let name: usize = rd(def, SKILLDEF_NAME);
            let len: i32 = rd(def, SKILLDEF_NAME_LEN);
            if name == 0 || len as usize != RIPOSTE_SKILL.len() {
                continue;
            }
            if std::slice::from_raw_parts(name as *const u8, RIPOSTE_SKILL.len()) == RIPOSTE_SKILL {
                return rd(state, SKILL_LEVEL);
            }
        }
        0
    }
}

/// The counter's extra hit chance at Riposte `level`.
fn bonus(level: i32, per_level: i32) -> i32 {
    level.max(0).saturating_mul(per_level.max(0))
}

/// Adds `add` to `hero`'s melee hit field. Returns (saved, written) for
/// [`restore`], or `None` when there's nothing to add.
///
/// # Safety
/// `hero` must be a live Hero.
unsafe fn apply(hero: usize, add: i32) -> Option<(i32, i32)> {
    if add == 0 {
        return None;
    }
    // SAFETY: forwarded.
    unsafe {
        let saved: i32 = rd(hero, HERO_MELEE_HIT);
        let ours = saved.saturating_add(add);
        wr(hero, HERO_MELEE_HIT, ours);
        Some((saved, ours))
    }
}

/// Puts the saved value back if the field still holds ours; if the game
/// rebuilt it during the counter, its new value stays.
///
/// # Safety
/// `hero` must be a live Hero.
unsafe fn restore(hero: usize, saved: i32, ours: i32) {
    // SAFETY: forwarded.
    unsafe {
        if rd::<i32>(hero, HERO_MELEE_HIT) == ours {
            wr(hero, HERO_MELEE_HIT, saved);
        }
    }
}

/// What the counter detour adds for `hero`, as [`apply`]'s result.
///
/// # Safety
/// `hero` must be a live Hero.
unsafe fn plan_counter(hero: usize, per_level: i32) -> Option<(i32, i32, i32)> {
    // SAFETY: forwarded.
    unsafe {
        if per_level <= 0 || !has_stance(hero) {
            return None;
        }
        let level = riposte_level(hero);
        let (saved, ours) = apply(hero, bonus(level, per_level))?;
        Some((level, saved, ours))
    }
}

/// Whether a monster's attack that just returned `out` was a dodge the
/// game would have countered had it hit.
///
/// # Safety
/// `out` and `attack` must be the game's result and attack def, `hero` a
/// live Hero.
unsafe fn counter_on_dodge(out: usize, hero: usize, attack: usize) -> bool {
    if out == 0 || hero == 0 || attack == 0 {
        return false;
    }
    // SAFETY: forwarded.
    unsafe {
        rd::<i32>(out, OUT_DODGED) == 1
            && rd::<i32>(attack, 0) == 0
            && rd::<i32>(attack, 0xc) <= 1
            && has_stance(hero)
    }
}

fn hero_name(hero: usize) -> String {
    // SAFETY: the game passes a live Hero.
    unsafe { savehook::hero_key(hero) }.unwrap_or_else(|| format!("hero {hero:#x}"))
}

/// Riposte's counter (pattern `riposte_counter`).
unsafe extern "system" fn riposte_counter(hero: usize, monster: usize) {
    // SAFETY: set before the hook was enabled.
    let orig: CounterFn = unsafe { std::mem::transmute(ORIG_COUNTER.load(Ordering::Relaxed)) };
    let per = PER_LEVEL.load(Ordering::Relaxed);
    // Only the decision runs in the guard; the original runs once, outside.
    let plan = if per > 0 && hero != 0 {
        // SAFETY: the game passes a live Hero.
        guard::call(ID, || unsafe { plan_counter(hero, per) }).flatten()
    } else {
        None
    };
    if let Some((level, saved, ours)) = plan {
        uk_qol_runtime::log(&format!(
            "{ID}: {} in the Riposte stance, counter check: Riposte level {level}, melee hit bonus {saved} -> {ours} for the call",
            hero_name(hero)
        ));
    }
    // SAFETY: the original with the game's arguments.
    unsafe { orig(hero, monster) };
    if let Some((_, saved, ours)) = plan {
        // SAFETY: the same hero, still live (party heroes are static).
        unsafe { restore(hero, saved, ours) };
    }
}

/// A monster's attack on a hero (pattern `enemy_hit`).
unsafe extern "system" fn enemy_hit(
    out: usize,
    monster: usize,
    hero: usize,
    ranged: i32,
    attack: usize,
) -> usize {
    // SAFETY: set before the hook was enabled; the game's arguments.
    let r = unsafe {
        let orig: HitFn = std::mem::transmute(ORIG_HIT.load(Ordering::Relaxed));
        orig(out, monster, hero, ranged, attack)
    };
    if DODGE.load(Ordering::Relaxed) && monster != 0 {
        // SAFETY: the game's result, attack def and hero.
        let due = guard::call(ID, || unsafe { counter_on_dodge(r, hero, attack) }).unwrap_or(false);
        let counter = COUNTER.load(Ordering::Relaxed);
        if due && counter != 0 {
            uk_qol_runtime::log(&format!(
                "{ID}: {} dodged in the Riposte stance: calling the counter (it checks range and weapon itself)",
                hero_name(hero)
            ));
            // SAFETY: the game's counter at its address (through our
            // detour), with the arguments the game itself passes it.
            unsafe {
                let f: CounterFn = std::mem::transmute(counter);
                f(hero, monster);
            }
        }
    }
    r
}

pub struct Riposte;

impl Mod for Riposte {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let at = |name: &str| {
            cx.patterns
                .get(name)
                .map(|&rva| cx.base + rva as usize)
                .ok_or_else(|| format!("pattern {name} not resolved"))
        };
        let (counter, hit) = (at("riposte_counter")?, at("enemy_hit")?);
        set_settings(cx.settings);
        COUNTER.store(counter, Ordering::Relaxed);
        let e = |e: uk_qol_runtime::hook::HookError| e.to_string();
        // SAFETY: each target is the start of the named function (verified
        // patterns); each detour has the same signature and ABI. The
        // trampolines are stored before the host enables the hooks.
        unsafe {
            ORIG_COUNTER.store(
                cx.hooks
                    .detour(counter, riposte_counter as CounterFn as usize)
                    .map_err(e)?,
                Ordering::Relaxed,
            );
            ORIG_HIT.store(
                cx.hooks
                    .detour(hit, enemy_hit as HitFn as usize)
                    .map_err(e)?,
                Ordering::Relaxed,
            );
        }
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        set_settings(settings);
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(Riposte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change: off by default");
        let d = manifest.defaults();
        assert_eq!(per_level(&d), 10);
        assert!(on_dodge(&d));
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 2);
        let mut t = d.clone();
        t.insert(ACCURACY.into(), 0.into());
        t.insert(ON_DODGE.into(), false.into());
        assert_eq!(per_level(&t), 0);
        assert!(!on_dodge(&t));
    }

    /// The game data the mod is built around (the counter finds the skill by
    /// this name; the cast's pierce is the vanilla one the mod leaves alone).
    /// Checks nothing without `UNDERKEEP_DIR`.
    #[test]
    fn game_data() {
        use uk_qol_runtime::patchtext::{assert_value, rfile_name};
        let Some(dir) = std::env::var_os("UNDERKEEP_DIR") else {
            return;
        };
        let path = std::path::Path::new(&dir)
            .join("base")
            .join(rfile_name("def/def_skill.txt"));
        let doc = dft::Doc::parse(&std::fs::read(path).unwrap()).unwrap();
        let s = "skills[name=skill_riposte]";
        assert_value(
            &doc,
            &format!("{s}.skill_type"),
            Some("weapon_attack".into()),
        );
        assert_value(&doc, &format!("{s}.ignore_armor"), Some(1.into()));
        assert_value(&doc, &format!("{s}.max_level"), Some(5.into()));
        assert_value(
            &doc,
            &format!("{s}.status_effect.type"),
            Some("riposte_stance".into()),
        );
    }

    /// A fake hero with `effects` (ids) and the skills `(name, level)`.
    /// The returned buffers must outlive the hero's use.
    struct Fake {
        hero: Vec<u8>,
        _effects: Vec<u8>,
        _states: Vec<u8>,
        _defs: Vec<Vec<u8>>,
        _names: Vec<Vec<u8>>,
    }

    fn put<T: Copy>(b: &mut [u8], off: usize, v: T) {
        // SAFETY: the callers' buffers are big enough.
        unsafe { std::ptr::write_unaligned(b.as_mut_ptr().add(off) as *mut T, v) }
    }

    fn fake(effects: &[i32], skills: &[(&str, i32)], melee: i32) -> Fake {
        let mut hero = vec![0u8; 0x2d0];
        let mut eff = vec![0u8; EFFECT_SIZE * effects.len().max(1)];
        for (i, id) in effects.iter().enumerate() {
            put(&mut eff, i * EFFECT_SIZE, *id);
        }
        let names: Vec<Vec<u8>> = skills.iter().map(|(n, _)| n.as_bytes().to_vec()).collect();
        let mut defs: Vec<Vec<u8>> = Vec::new();
        for n in &names {
            let mut d = vec![0u8; 0x80];
            put(&mut d, SKILLDEF_NAME, n.as_ptr() as usize);
            put(&mut d, SKILLDEF_NAME_LEN, n.len() as i32);
            defs.push(d);
        }
        let mut states = vec![0u8; SKILL_STATE_SIZE * skills.len().max(1)];
        for (i, (_, lvl)) in skills.iter().enumerate() {
            put(&mut states, i * SKILL_STATE_SIZE, defs[i].as_ptr() as usize);
            put(&mut states, i * SKILL_STATE_SIZE + SKILL_LEVEL, *lvl);
        }
        put(&mut hero, HERO_EFFECT_COUNT, effects.len() as i32);
        put(&mut hero, HERO_EFFECTS, eff.as_ptr() as usize);
        put(&mut hero, HERO_SKILL_COUNT, skills.len() as i32);
        put(&mut hero, HERO_SKILLS, states.as_ptr() as usize);
        put(&mut hero, HERO_MELEE_HIT, melee);
        Fake {
            hero,
            _effects: eff,
            _states: states,
            _defs: defs,
            _names: names,
        }
    }

    fn melee(h: &[u8]) -> i32 {
        i32::from_le_bytes(h[HERO_MELEE_HIT..HERO_MELEE_HIT + 4].try_into().unwrap())
    }

    #[test]
    fn reads_stance_and_level() {
        let f = fake(
            &[0x1000007, RIPOSTE_STANCE],
            &[("skill_slice_and_dice", 4), ("skill_riposte", 3)],
            0,
        );
        let p = f.hero.as_ptr() as usize;
        // SAFETY: local buffers.
        unsafe {
            assert!(has_stance(p));
            assert_eq!(riposte_level(p), 3);
        }
        let f = fake(
            &[0x1000007],
            &[("skill_riposte_x", 2), ("skill_cleave", 5)],
            0,
        );
        let p = f.hero.as_ptr() as usize;
        // SAFETY: local buffers.
        unsafe {
            assert!(!has_stance(p));
            assert_eq!(riposte_level(p), 0);
        }
        let f = fake(&[], &[], 0);
        // SAFETY: local buffers.
        unsafe {
            assert!(!has_stance(f.hero.as_ptr() as usize));
            assert_eq!(riposte_level(f.hero.as_ptr() as usize), 0);
        }
    }

    #[test]
    fn bonus_per_level() {
        assert_eq!(bonus(1, 10), 10);
        assert_eq!(bonus(5, 10), 50);
        assert_eq!(bonus(0, 10), 0);
        assert_eq!(bonus(3, 0), 0);
        assert_eq!(bonus(-1, 10), 0);
    }

    #[test]
    fn counter_plan_and_restore() {
        let mut f = fake(&[RIPOSTE_STANCE], &[("skill_riposte", 2)], -5);
        let p = f.hero.as_mut_ptr() as usize;
        // SAFETY: local buffers.
        unsafe {
            let (level, saved, ours) = plan_counter(p, 10).unwrap();
            assert_eq!((level, saved, ours), (2, -5, 15));
            assert_eq!(melee(&f.hero), 15);
            // melee-accuracy inside ours: adds its own and restores it.
            let (s2, o2) = apply(p, 12).unwrap();
            assert_eq!(melee(&f.hero), 27);
            restore(p, s2, o2);
            assert_eq!(melee(&f.hero), 15);
            restore(p, saved, ours);
            assert_eq!(melee(&f.hero), -5);

            // The game rebuilt the field during the counter: its value stays.
            let (_, saved, ours) = plan_counter(p, 10).unwrap();
            put(&mut f.hero, HERO_MELEE_HIT, 3i32);
            restore(p, saved, ours);
            assert_eq!(melee(&f.hero), 3);

            // Setting at 0: nothing.
            assert_eq!(plan_counter(p, 0), None);
            assert_eq!(melee(&f.hero), 3);
        }
        // No stance, or no Riposte skill: nothing.
        let f = fake(&[], &[("skill_riposte", 2)], 0);
        // SAFETY: local buffers.
        assert_eq!(unsafe { plan_counter(f.hero.as_ptr() as usize, 10) }, None);
        let f = fake(&[RIPOSTE_STANCE], &[], 0);
        // SAFETY: local buffers.
        assert_eq!(unsafe { plan_counter(f.hero.as_ptr() as usize, 10) }, None);
        assert_eq!(melee(&f.hero), 0);
    }

    #[test]
    fn dodge_guard() {
        let f = fake(&[RIPOSTE_STANCE], &[("skill_riposte", 1)], 0);
        let hero = f.hero.as_ptr() as usize;
        let out = |dodged: i32| {
            let mut o = vec![0u8; 0x38];
            put(&mut o, OUT_DODGED, dodged);
            o
        };
        let attack = |kind: i32, a3: i32| {
            let mut a = vec![0u8; 0x40];
            put(&mut a, 0, kind);
            put(&mut a, 0xc, a3);
            a
        };
        let due = |o: &[u8], a: &[u8], h: usize| {
            // SAFETY: local buffers.
            unsafe { counter_on_dodge(o.as_ptr() as usize, h, a.as_ptr() as usize) }
        };
        assert!(due(&out(1), &attack(0, 0), hero));
        assert!(due(&out(1), &attack(0, 1), hero));
        assert!(due(&out(1), &attack(0, -1), hero));
        // A hit: the game counters it itself.
        assert!(!due(&out(0), &attack(0, 0), hero));
        // Not a physical attack, or one the game never counters.
        assert!(!due(&out(1), &attack(1, 0), hero));
        assert!(!due(&out(1), &attack(0, 2), hero));
        // No stance.
        let g = fake(&[], &[("skill_riposte", 1)], 0);
        assert!(!due(&out(1), &attack(0, 0), g.hero.as_ptr() as usize));
        // Null pointers.
        // SAFETY: nulls are rejected before any read.
        unsafe {
            assert!(!counter_on_dodge(0, hero, 1));
            assert!(!counter_on_dodge(1, 0, 1));
            assert!(!counter_on_dodge(1, hero, 0));
        }
    }
}
