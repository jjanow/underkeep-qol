//! `flame-of-conviction`: the Paladin's Flame of Conviction scales with its
//! skill level (PLAN section 9, backlog.md; research.md "flame-of-conviction").
//!
//! The game's rule (1.0.7): the skill damage function (pattern
//! `skill_damage`, 0x140186220) rolls a Paladin's damage skill as
//! `damage + damage_step x (n - 1)` where `n` is the **Zeal spent**, not the
//! skill level as for other classes. Flame's def has `damage = 3`,
//! `damage_step = 3`, so it deals 3 per Zeal at every level; the level only
//! raises the stun chance.
//!
//! The mod detours that function. When the skill being cast is Flame
//! (its def's name, `SkillDef+0x00`, is `skill_flame_of_conviction`) and
//! the caster a Paladin, it writes the setting's per-Zeal number for the
//! skill's level (`SkillState+0x0c`) into the def's damage min and max
//! (`+0x54`, `+0x58`) and step min and max (`+0x5c`, `+0x60`) for the
//! length of the call, and puts the game's values back after. The defs are
//! plain heap data read on the game thread; nothing else reads them during
//! the call.
//!
//! The tooltip: the game's skill text formatter (`skill_text`,
//! 0x140246b00) has a special case for Flame that shows `{skill_damage}` as
//! the def's `+0x54`..`+0x58`, the same at every level (the text itself
//! says "{skill_damage} fire damage per Zeal"). The mod detours it the same
//! way, with the level the tooltip is for (`state+0x0c` + its 4th
//! argument, 1 for the "next level" part), so the tooltip shows the
//! modded number for each level with no text patch: a text patch can't
//! know the hero's level, the formatter can.
//!
//! Nothing is kept anywhere: turned off, the next cast is the game's own.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use uk_qol_runtime::formula;
use uk_qol_runtime::game;
use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::toast;

const ID: &str = "flame-of-conviction";
const PER_ZEAL: &str = "damage_per_zeal";
const DEFAULT_PER_ZEAL: &str = "3, 4, 5, 6, 8";
/// Flame's def name.
const FLAME: &str = "skill_flame_of_conviction";
/// Flame's levels.
const LEVELS: usize = 5;
/// Highest per-Zeal number accepted.
const MAX_PER_ZEAL: i32 = 100;

/// Hero: class (1 = Paladin).
const HERO_CLASS: usize = 0x94;
const PALADIN: i32 = 1;
/// SkillState: +0x00 the `SkillDef*`, +0x0c the skill level.
const STATE_DEF: usize = 0x00;
const STATE_LEVEL: usize = 0x0c;
/// SkillDef: damage min, max, step min, step max (i32 each).
const DEF_DAMAGE: [usize; 4] = [0x54, 0x58, 0x5c, 0x60];

/// Where `skill_damage_zeal` sits in `skill_damage`.
const ZEAL_RULE_OFFSET: usize = 0x100;
/// Where `skill_text_flame` sits in `skill_text`.
const TEXT_RULE_OFFSET: usize = 0xce;

/// Per-Zeal damage by level (index 0 = level 1); `None` leaves Flame to the
/// game (a setting that doesn't parse).
static TABLE: Mutex<Option<[i32; LEVELS]>> = Mutex::new(None);
/// Set while a call has Flame's def changed, so a nested call doesn't
/// change it again (and restore the wrong values).
static BUSY: AtomicBool = AtomicBool::new(false);
static ORIG_DAMAGE: AtomicUsize = AtomicUsize::new(0);
static ORIG_TEXT: AtomicUsize = AtomicUsize::new(0);

type DamageFn = unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, i32) -> usize;
type TextFn = unsafe extern "system" fn(usize, usize, usize, i32) -> usize;

/// The per-level table the settings ask for, or what is wrong with it.
fn table(settings: &toml::Table) -> Result<[i32; LEVELS], String> {
    let text = settings
        .get(PER_ZEAL)
        .and_then(toml::Value::as_str)
        .unwrap_or(DEFAULT_PER_ZEAL);
    let v = formula::levels(text, LEVELS)?;
    if let Some(bad) = v.iter().find(|&&n| !(0..=MAX_PER_ZEAL).contains(&n)) {
        return Err(format!("{bad} is not between 0 and {MAX_PER_ZEAL}"));
    }
    let mut out = [0; LEVELS];
    out.copy_from_slice(&v);
    Ok(out)
}

/// Parses the settings into [`TABLE`]. A list that doesn't parse leaves
/// Flame to the game until it is fixed, with a log line and a toast.
fn set_table(settings: &toml::Table) {
    let t = match table(settings) {
        Ok(t) => {
            uk_qol_runtime::log(&format!("{ID}: fire damage per Zeal by level: {t:?}"));
            Some(t)
        }
        Err(e) => {
            uk_qol_runtime::log(&format!(
                "{ID}: damage_per_zeal: {e}; Flame of Conviction uses the game's damage"
            ));
            toast::show(format!(
                "Flame of Conviction: damage per Zeal setting error ({e}); using the game's damage"
            ));
            None
        }
    };
    *TABLE.lock().unwrap_or_else(|p| p.into_inner()) = t;
}

/// The table's number for skill level `level` (clamped to 1..=5).
fn per_zeal(t: &[i32; LEVELS], level: i32) -> i32 {
    let i = usize::try_from(level.clamp(1, LEVELS as i32) - 1).unwrap_or(0);
    t[i]
}

/// Flame's def, if `state` is a skill state of Flame.
///
/// # Safety
/// `state` must be 0 or a SkillState (every read is checked).
unsafe fn flame_def(state: usize) -> Option<usize> {
    if state == 0 {
        return None;
    }
    // SAFETY: checked reads.
    unsafe {
        let def = game::read::<usize>(state + STATE_DEF)?;
        (def != 0 && game::read_string(def)? == FLAME).then_some(def)
    }
}

/// The def's damage fields, saved while the mod's number is in.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Swap {
    def: usize,
    saved: [i32; 4],
}

impl Swap {
    /// Writes `n` into the def's damage and step (min and max), saving the
    /// game's values.
    ///
    /// # Safety
    /// `def` must be a live, writable SkillDef.
    unsafe fn apply(def: usize, n: i32) -> Swap {
        let mut saved = [0; 4];
        // SAFETY: forwarded.
        unsafe {
            for (s, off) in saved.iter_mut().zip(DEF_DAMAGE) {
                *s = std::ptr::read_unaligned((def + off) as *const i32);
                std::ptr::write_unaligned((def + off) as *mut i32, n);
            }
        }
        Swap { def, saved }
    }

    /// Puts the game's values back.
    ///
    /// # Safety
    /// The def must still be live.
    unsafe fn restore(self) {
        // SAFETY: forwarded.
        unsafe {
            for (s, off) in self.saved.into_iter().zip(DEF_DAMAGE) {
                std::ptr::write_unaligned((self.def + off) as *mut i32, s);
            }
        }
    }
}

/// The current table, if the setting parsed.
fn current() -> Option<[i32; LEVELS]> {
    *TABLE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Runs `call` with Flame's def holding the number for `level`, when
/// `state` is Flame's and a table is set; `check` sees (def, level,
/// number) first, inside the guard.
fn around(
    state: usize,
    level_delta: i32,
    check: impl FnOnce(usize, i32, i32),
    call: impl FnOnce() -> usize,
) -> usize {
    if BUSY.swap(true, Ordering::Relaxed) {
        return call();
    }
    let swap = guard::call(ID, || {
        let t = current()?;
        // SAFETY: the game passes a skill state (or null).
        let def = unsafe { flame_def(state) }?;
        // SAFETY: as above; a checked read.
        let level = unsafe { game::read::<i32>(state + STATE_LEVEL) }?.saturating_add(level_delta);
        let n = per_zeal(&t, level);
        check(def, level, n);
        // SAFETY: Flame's live def (just read through the state).
        Some(unsafe { Swap::apply(def, n) })
    })
    .flatten();
    let r = call();
    if let Some(s) = swap {
        // SAFETY: the same def, still live.
        unsafe { s.restore() };
    }
    BUSY.store(false, Ordering::Relaxed);
    r
}

/// The skill damage function (pattern `skill_damage`).
unsafe extern "system" fn skill_damage(
    hero: usize,
    target: usize,
    a3: usize,
    a4: usize,
    state: usize,
    def: usize,
    zeals: i32,
) -> usize {
    // SAFETY: set before the hook was enabled.
    let orig: DamageFn = unsafe { std::mem::transmute(ORIG_DAMAGE.load(Ordering::Relaxed)) };
    // SAFETY: the game passes a live Hero (checked read).
    let paladin = unsafe { game::read::<i32>(hero + HERO_CLASS) } == Some(PALADIN);
    // SAFETY (both calls): the original with the game's arguments.
    if !paladin {
        return unsafe { orig(hero, target, a3, a4, state, def, zeals) };
    }
    around(
        state,
        0,
        |_, level, n| {
            uk_qol_runtime::log(&format!(
                "{ID}: Flame of Conviction level {level}, {zeals} Zeal: {n} fire damage per Zeal"
            ));
        },
        || unsafe { orig(hero, target, a3, a4, state, def, zeals) },
    )
}

/// The skill text formatter (pattern `skill_text`).
unsafe extern "system" fn skill_text(out: usize, state: usize, def: usize, delta: i32) -> usize {
    // SAFETY: set before the hook was enabled.
    let orig: TextFn = unsafe { std::mem::transmute(ORIG_TEXT.load(Ordering::Relaxed)) };
    around(
        state,
        delta,
        |_, _, _| {},
        // SAFETY: the original with the game's arguments.
        || unsafe { orig(out, state, def, delta) },
    )
}

pub struct FlameOfConviction;

impl Mod for FlameOfConviction {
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
        let at = |name: &str| cx.patterns.get(name).map(|&rva| cx.base + rva as usize);
        let damage = at("skill_damage").ok_or("pattern skill_damage not resolved")?;
        let rule = at("skill_damage_zeal").ok_or("pattern skill_damage_zeal not resolved")?;
        if rule.wrapping_sub(damage) != ZEAL_RULE_OFFSET {
            return Err(format!(
                "skill_damage_zeal is at skill_damage+{:#x}, expected +{ZEAL_RULE_OFFSET:#x}",
                rule.wrapping_sub(damage)
            ));
        }
        // The tooltip is optional: without it the mod still changes the
        // damage, and the tooltip shows the game's number.
        let text = match (at("skill_text"), at("skill_text_flame")) {
            (Some(f), Some(r)) if r.wrapping_sub(f) == TEXT_RULE_OFFSET => Some(f),
            (f, r) => {
                uk_qol_runtime::log(&format!(
                    "{ID}: skill text formatter not found ({f:?}, {r:?}); the tooltip shows the game's damage per Zeal"
                ));
                None
            }
        };
        set_table(cx.settings);
        BUSY.store(false, Ordering::Relaxed);
        let e = |e: uk_qol_runtime::hook::HookError| e.to_string();
        // SAFETY: each target is the start of the named function (verified
        // patterns); each detour has the same signature and ABI. The
        // trampolines are stored before the host enables the hooks.
        unsafe {
            ORIG_DAMAGE.store(
                cx.hooks
                    .detour(damage, skill_damage as DamageFn as usize)
                    .map_err(e)?,
                Ordering::Relaxed,
            );
            if let Some(f) = text {
                match cx.hooks.detour(f, skill_text as TextFn as usize) {
                    Ok(t) => ORIG_TEXT.store(t, Ordering::Relaxed),
                    Err(err) => uk_qol_runtime::log(&format!(
                        "{ID}: skill text formatter not hooked ({err}); the tooltip shows the game's damage per Zeal"
                    )),
                }
            }
        }
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        set_table(settings);
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(FlameOfConviction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    fn with(v: &str) -> toml::Table {
        let mut t = defaults();
        t.insert(PER_ZEAL.into(), v.into());
        t
    }

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change: off by default");
        assert_eq!(table(&defaults()), Ok([3, 4, 5, 6, 8]));
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 4);
    }

    #[test]
    fn settings() {
        assert_eq!(table(&with("3,3,3,3,3")), Ok([3; 5]));
        assert_eq!(table(&with(" 0, 1, 2, 3, 100 ")), Ok([0, 1, 2, 3, 100]));
        assert!(table(&with("3, 4, 5")).unwrap_err().contains("needs 5"));
        assert!(table(&with("3, 4, 5, 6, x")).is_err());
        assert!(table(&with("3, 4, 5, 6, 101")).unwrap_err().contains("101"));
        assert!(table(&with("-1, 4, 5, 6, 8")).is_err());
        // Missing setting: the default.
        assert_eq!(table(&toml::Table::new()), Ok([3, 4, 5, 6, 8]));
    }

    #[test]
    fn levels_are_clamped() {
        let t = [3, 4, 5, 6, 8];
        assert_eq!(per_zeal(&t, 1), 3);
        assert_eq!(per_zeal(&t, 5), 8);
        assert_eq!(per_zeal(&t, 0), 3);
        assert_eq!(per_zeal(&t, -7), 3);
        assert_eq!(per_zeal(&t, 6), 8);
        assert_eq!(per_zeal(&t, i32::MAX), 8);
    }

    /// A fake def (name at +0, the damage fields set to the game's 3s) and
    /// a skill state pointing at it.
    struct Fake {
        _name: Vec<u8>,
        def: Vec<u8>,
        state: Vec<u8>,
    }

    fn fake(name: &str, level: i32) -> Fake {
        let name = name.as_bytes().to_vec();
        let mut def = vec![0u8; 0x600];
        def[8..16].copy_from_slice(&(name.as_ptr() as usize).to_le_bytes());
        def[16..20].copy_from_slice(&(name.len() as i32).to_le_bytes());
        for off in DEF_DAMAGE {
            def[off..off + 4].copy_from_slice(&3i32.to_le_bytes());
        }
        let mut state = vec![0u8; 0x18];
        state[0..8].copy_from_slice(&(def.as_ptr() as usize).to_le_bytes());
        state[STATE_LEVEL..STATE_LEVEL + 4].copy_from_slice(&level.to_le_bytes());
        Fake {
            _name: name,
            def,
            state,
        }
    }

    fn fields(def: &[u8]) -> [i32; 4] {
        DEF_DAMAGE.map(|o| i32::from_le_bytes(def[o..o + 4].try_into().unwrap()))
    }

    #[test]
    fn finds_flame_by_name() {
        let f = fake(FLAME, 3);
        let other = fake("skill_lay_on_hands", 3);
        // SAFETY: local buffers.
        unsafe {
            assert_eq!(
                flame_def(f.state.as_ptr() as usize),
                Some(f.def.as_ptr() as usize)
            );
            assert_eq!(flame_def(other.state.as_ptr() as usize), None);
            assert_eq!(flame_def(0), None);
        }
    }

    #[test]
    fn swap_and_restore() {
        let mut f = fake(FLAME, 3);
        f.def[0x58..0x5c].copy_from_slice(&4i32.to_le_bytes());
        let def = f.def.as_mut_ptr() as usize;
        // SAFETY: local buffer.
        unsafe {
            let s = Swap::apply(def, 7);
            assert_eq!(fields(&f.def), [7; 4]);
            s.restore();
        }
        assert_eq!(fields(&f.def), [3, 4, 3, 3]);
    }

    /// The whole path, with a fake "game function" that computes the
    /// Paladin rule from the def as the game does.
    #[test]
    fn around_changes_the_def_for_the_call_only() {
        *TABLE.lock().unwrap() = Some([3, 4, 5, 6, 8]);
        let f = fake(FLAME, 4);
        let (state, def) = (f.state.as_ptr() as usize, f.def.as_ptr() as usize);
        let paladin_rule = |zeals: i32| {
            let d = |o: usize| unsafe { std::ptr::read_unaligned((def + o) as *const i32) };
            (d(0x54) + (zeals - 1) * d(0x5c)) as usize
        };
        assert_eq!(around(state, 0, |_, _, _| {}, || paladin_rule(5)), 30);
        // The "next level" tooltip line.
        assert_eq!(around(state, 1, |_, _, _| {}, || paladin_rule(5)), 40);
        assert_eq!(fields(&f.def), [3; 4]);
        assert_eq!(paladin_rule(5), 15);
        // Not Flame: untouched.
        let o = fake("skill_judgment", 4);
        let od = o.def.as_ptr() as usize;
        let r = around(
            o.state.as_ptr() as usize,
            0,
            |_, _, _| {},
            || unsafe { std::ptr::read_unaligned((od + 0x54) as *const i32) } as usize,
        );
        assert_eq!(r, 3);
        // A setting that didn't parse: the game's numbers.
        *TABLE.lock().unwrap() = None;
        assert_eq!(around(state, 0, |_, _, _| {}, || paladin_rule(5)), 15);
        assert!(!BUSY.load(Ordering::Relaxed));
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
        let Some(r) = resolve_on_install(new().patterns()) else {
            return;
        };
        assert_eq!(r["skill_damage"], 0x186220);
        assert_eq!(
            r["skill_damage_zeal"] - r["skill_damage"],
            ZEAL_RULE_OFFSET as u32
        );
        assert_eq!(r["skill_text"], 0x246b00);
        assert_eq!(
            r["skill_text_flame"] - r["skill_text"],
            TEXT_RULE_OFFSET as u32
        );
    }
}
