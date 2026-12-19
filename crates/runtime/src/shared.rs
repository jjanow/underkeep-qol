//! Shared hooks (PLAN section 9 groundwork): game functions that several mods
//! may want to hook at once.
//!
//! The hook layer allows one detour per address ([`HookError::Busy`]), so
//! a function two mods need (Hero::RecalcStats for `ranged-balance` and
//! `dex-crit`, say) can't be detoured by either of them. Instead the
//! runtime owns that detour and runs a chain of the mods' callbacks.
//!
//! A mod subscribes from `on_load` with [`HookSet::shared`] on its own hook
//! set, so the subscription goes live and away with the mod's hooks (on
//! enable, disable, a failed load or a panic). Each callback wraps the
//! rest of the chain, which ends in the game's function:
//!
//! ```ignore
//! fn after_recalc(args: shared::Args, next: shared::Next) -> u64 {
//!     let r = next(args); // the other mods' callbacks, then the game
//!     unsafe { adjust_stats(args[0]) };
//!     r
//! }
//! cx.hooks.shared(shared::Point::RecalcStats, after_recalc).map_err(|e| e.to_string())?;
//!
//! // Changing an argument: a copy, edited, passed on.
//! fn cheaper(mut args: shared::Args, next: shared::Next) -> u64 {
//!     args[2] = (args[2] as i32 / 2) as u32 as usize; // PaySkillCost's cost
//!     next(args)
//! }
//! ```
//!
//! - A callback calls `next` once to go on (it may change the arguments
//!   first and use or change the return value), or not at all to skip the
//!   rest of the chain and the game's function (then it returns what the
//!   caller should get).
//! - Callbacks run in load order, the first one loaded outermost. Each runs
//!   in [`guard::call`] under its mod's id; if it panics (or its mod has
//!   failed), the chain goes on without it, and `next` is never called
//!   twice.
//! - The runtime installs a point's detour the first time a mod subscribes
//!   to it and leaves it in for the life of the process (with no callbacks
//!   it only calls the game's function), so players with no such mod on
//!   get no detour there.
//! - Points take up to eight integer or pointer arguments (the four
//!   argument registers `rcx`, `rdx`, `r8`, `r9`, then four stack slots),
//!   passed through as `usize` (only the low bits of an `int` or `bool` are
//!   meaningful), and return their `rax` (ignore it for `void` functions).
//!   `Args` always holds eight; those past the function's real arguments
//!   are garbage (see below) and a callback must not read meaning into them
//!   or change them. A function with float arguments (passed in `xmm`
//!   registers, which the dispatcher doesn't keep) or more than eight
//!   can't be a point. A struct returned through a hidden pointer is fine:
//!   that pointer is the first argument and comes back in `rax`.
//!
//! Why eight arguments are safe for a function that takes fewer (win64):
//! the detour is an `extern "system"` function of eight `usize`
//! parameters, so on entry it reads `rcx`, `rdx`, `r8`, `r9` and the four
//! stack slots at `[rsp+0x28]` to `[rsp+0x40]` (above the return address
//! and the caller's 0x20-byte home area).
//! - Reading: when the game's caller passed fewer than eight, those slots
//!   are whatever its frame holds there (locals, saved registers, its own
//!   return address). That memory is the live stack above `rsp`, always
//!   mapped (a thread's stack is committed from `rsp` up to its base, and
//!   the thread's start frames sit far more than 0x48 bytes above any game
//!   function). The values are garbage, never used as more than numbers.
//! - Writing: the detour must never store into those slots, since for a
//!   short call they are the caller's live data. The Rust detours only load
//!   them (each `detour_N` copies them into the `Args` array in its own
//!   frame and calls `dispatch`); they don't take the address of a
//!   parameter and don't tail-call with stack arguments (which would
//!   overwrite the incoming area). Checked in the disassembly of the
//!   release DLL (2026-12-11, four points then): all four `detour_N` are `sub rsp, 0x68`, two
//!   16-byte loads of the entry `[rsp+0x28]..[rsp+0x48]`, stores into its
//!   own frame only, `call dispatch`; the trampoline call
//!   (`dispatch`'s closure) puts the four extra arguments at
//!   `[rsp+0x20]..[rsp+0x40]` of its own frame. (Those 16-byte loads also
//!   clobber `xmm0` and `xmm1` before anything else runs: one more reason
//!   float arguments can't pass.)
//! - Calling the game: the dispatcher calls the trampoline with eight
//!   arguments, the four extra ones in its own outgoing area
//!   (`[rsp+0x20]`..`[rsp+0x40]` of its own frame). A function of fewer
//!   arguments ignores those registers and slots; under win64 the caller
//!   cleans the stack, so nothing is unbalanced. Its home area and stack
//!   parameter slots are in our frame, so whatever it writes there (MSVC
//!   spills arguments to the home area) lands in our frame, not the
//!   game's caller's.
//! - Tail calls: if the game reaches a point by `jmp` instead of `call`,
//!   the stack slots are those of the jumping function's caller, still
//!   live stack above `rsp`; the same holds.
//!
//! Tested live under Wine (`hook::win_tests`): an eight-argument function
//! gets all its arguments through a point (a callback changes a stack
//! one), and a one-argument point leaves the caller's stack slots above
//! its home area untouched.
//!
//! The patterns are core patterns (`patterns/core.toml`), resolved at
//! startup with the others.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::guard;
use crate::hook::{HookError, HookSet};

/// The arguments: the four argument registers (`rcx`, `rdx`, `r8`, `r9`),
/// then the four stack slots `[rsp+0x28]`..`[rsp+0x40]` at entry. Those past
/// the function's real arguments are garbage.
pub type Args = [usize; 8];
/// The rest of the chain: the next mods' callbacks, then the game.
pub type Next<'a> = &'a dyn Fn(Args) -> u64;
/// A mod's callback on a [`Point`].
pub type Around = fn(Args, Next) -> u64;

/// The functions mods can hook together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Point {
    /// `Hero::RecalcStats(Hero* hero, bool, int)` (0x14017c710 in 1.0.8):
    /// rebuilds the hero's stat block from zero (base, items, skills,
    /// effects; it zeroes from `Hero+0x10c` up). A callback that calls
    /// `next` first sees the finished stats and can adjust them; they stay
    /// until the next recalculation. Most callers pass `(1, 0)`. With both
    /// 1 (1.0.8: the Mushroom Bond trait, effect 0x17, starting and running
    /// out), the current HP, mana
    /// and stamina move by the change of their maximums inside the call,
    /// before the callbacks' changes: a callback that raised a maximum
    /// would see that raise taken off the current value, so none should.
    /// Called often (equipping, effects, level-ups, loading).
    RecalcStats,
    /// `OnMonsterKilled(Monster* monster)` (0x140138320 in 1.0.7): XP
    /// (`Monster+0x1d4`), on-kill item features and the Gravemind Link
    /// trait. Every kill source goes through it (melee, ranged, skills,
    /// damage over time, reflected damage); there is no killer argument.
    MonsterKilled,
    /// `Hero::PaySkillCost(Hero* hero, SkillInstance* skill, int cost)`
    /// (0x140185c80 in 1.0.7): takes a skill's cost when it is cast, by
    /// class: Zeal, stamina, mana, or for a Blood Mage (class 6) one bone
    /// from the party inventory (the first item of item type 16 with a
    /// stack > 0) or, with none, health through `Hero::LoseHP` (after the
    /// equipped items' "red_mask" reductions; `skill_crimson_renewal` takes
    /// no bone). It starts with `test r8d, r8d; jle`: a cost <= 0 branches
    /// away at once. Only caller:
    /// `Hero::CastSkill`, once per cast. `bloodmage-cost` subscribes to it:
    /// for a Blood Mage paying with health it zeroes the party inventory's
    /// count around its `next`, so callbacks loaded after it see an empty
    /// inventory for that call.
    PaySkillCost,
    /// A hero's melee attack (0x140130e10 in 1.0.7): `(Result* out,
    /// Hero* hero, Monster* target, Item* weapon, a5, skill, a7) -> out`,
    /// seven arguments (`a5`..`a7` on the stack; `skill` is the weapon
    /// skill pointer, null for a plain attack). Rolls the hit (`100 +
    /// Hero+0x164 - Monster+0x134 - Monster+0x130`, at +0x135), then the
    /// damage. Called by the hero attack routine once per melee hit (plain
    /// attacks, weapon skills, a second hit with another item) and by
    /// Riposte's counter (0x14017def0, no skill), so a few times a round in
    /// a fight. `melee-accuracy`
    /// subscribes to it: it raises the hero's `Hero+0x164` around its
    /// `next`, so callbacks loaded after it see the raised value.
    ///
    /// The result struct `out` (0x38 bytes, zeroed on entry; the same
    /// layout in the ranged and thrown attacks): +0x04 int outcome (0 the
    /// attack landed, 1 missed, 2 out of reach), +0x08 byte "no damage"
    /// (landed but armour took it all), +0x09 byte critical hit, +0x0c int
    /// damage dealt, then the elemental damage. The game's own on-hit
    /// effects run only for `outcome == 0 && no_damage == 0`.
    MeleeAttack,
    /// One ranged shot of a hero (0x140134690 in 1.0.7): `(Hero* hero, int
    /// a2, Monster* target, Item* weapon, a5, skill, a7)`, seven arguments,
    /// returns nothing. Rolls the hit (`Hero+0x168 - Monster+0x138 ranged
    /// evasion - Monster+0x130 evasion`), then the damage. The ranged
    /// driver (0x140133ce0, called by `Hero::CastSkill` and the attack
    /// command) calls it once per arrow (a second shot or a ricochet is
    /// another call, with the byte at `a7+4` set). Its result struct (the
    /// layout of [`Point::MeleeAttack`]'s) is a local, not returned: it is
    /// passed to [`Point::AttackResult`] once per call that has a target,
    /// which is where a callback reads whether the shot hit.
    RangedAttack,
    /// The combat log line of an attack (0x1401293a0 in 1.0.7): `(const
    /// Result* result, const String* attacker_name, Monster* target)`,
    /// returns nothing. Writes "missed", "out of reach" (back line), "no
    /// damage", a hit or a critical hit from the result struct (layout in
    /// [`Point::MeleeAttack`]). Called once per attack that has a target,
    /// after its damage and before a kill is handled, by the melee attack,
    /// the ranged shot, the thrown attack (0x140133760, the thrown item's
    /// name as attacker) and skill damage (0x140186220). `attacker_name`
    /// is a copy of the hero's name String (`Hero+0x10`), so its buffer
    /// pointer is the hero's. Read-only use: a callback that wants an
    /// attack's outcome notes it here while that attack's own point is
    /// running (as `feel-the-flow` does for ranged shots).
    AttackResult,
    /// `Hero::CanCastSkill(Hero* hero, u64 skill_ref) -> int` (0x140182300
    /// in 1.0.7): whether a skill may be used now; 0 = yes, else a reason
    /// (3 silenced, 4 not learned, 5 level too low, 6 on cooldown, 8 not
    /// enough health, 9 Zeal, 10 stamina, 11 mana, 0x0c..0x15 wrong
    /// weapon). Only the low 32 bits of the return value mean anything.
    /// `skill_ref`'s low dword indexes the hero's skill list (`Hero+0x280`,
    /// 0x18-byte states: `SkillDef*` at +0, level at +0x0c); when it is out
    /// of range its high dword is an equipment slot (`Hero+0x210 + 8 *
    /// slot`) whose item's own skill state is at `Item+0xd8`. The cost it
    /// checks is computed inside, not passed: `def+0x40 + def+0x44 *
    /// (level - 1)`; for a mana class (4, 5) +1 under status 0xa0, minus
    /// the equipped items' feature 9 bonuses, raised to 1 if below 0, and
    /// compared with `Hero+0x104` (mana). Called by the HUD every frame
    /// (button state), the round action and `Hero::UseSelectedSkill`, so a
    /// callback must be cheap and must not log per call. `bloodmage-cost`
    /// subscribes to it (it hides the party's bones around its `next` for a
    /// Blood Mage paying with health); `feel-the-flow` raises the mana it
    /// sees by its spell cost cut.
    CanCastSkill,
}

impl Point {
    pub const ALL: [Point; 7] = [
        Point::RecalcStats,
        Point::MonsterKilled,
        Point::PaySkillCost,
        Point::MeleeAttack,
        Point::RangedAttack,
        Point::AttackResult,
        Point::CanCastSkill,
    ];

    /// The core pattern that locates the function.
    pub fn pattern(self) -> &'static str {
        match self {
            Point::RecalcStats => "hero_recalc_stats",
            Point::MonsterKilled => "on_monster_killed",
            Point::PaySkillCost => "pay_skill_cost",
            Point::MeleeAttack => "melee_attack",
            Point::RangedAttack => "ranged_attack",
            Point::AttackResult => "attack_result",
            Point::CanCastSkill => "can_cast_skill",
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn detour(self) -> usize {
        DETOURS[self.index()] as usize
    }
}

const POINTS: usize = Point::ALL.len();

/// A point's detour, and the trampoline it calls: eight integer arguments.
type DetourFn = extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> u64;

/// One mod's callback.
#[derive(Clone)]
struct Sub {
    point: Point,
    /// The [`HookSet`] it belongs to (one per mod load).
    set: u64,
    owner: String,
    cb: Around,
}

/// The chain one point runs: (mod id, callback), outermost first.
type Chain = Arc<Vec<(String, Around)>>;

struct State {
    subs: Vec<Sub>,
    chains: [Option<Chain>; POINTS],
    /// One set per point, never dropped once enabled: the detours stay in.
    hooks: [Option<HookSet>; POINTS],
}

static STATE: Mutex<State> = Mutex::new(State {
    subs: Vec::new(),
    chains: [const { None }; POINTS],
    hooks: [const { None }; POINTS],
});
/// Each point's trampoline (the game's function); 0 until installed.
static ORIG: [AtomicUsize; POINTS] = [const { AtomicUsize::new(0) }; POINTS];

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Address of `point`'s function, if its core pattern resolved.
pub fn address(point: Point) -> Option<usize> {
    #[cfg(test)]
    if let a @ 1.. = TEST_ADDRESS[point.index()].load(Ordering::Acquire) {
        return Some(a);
    }
    crate::corehooks::address(point.pattern())
}

/// Tests point a [`Point`] at a function of their own.
#[cfg(test)]
pub(crate) static TEST_ADDRESS: [AtomicUsize; POINTS] = [const { AtomicUsize::new(0) }; POINTS];

/// Whether `point` can be subscribed to (its pattern resolved).
pub fn available(point: Point) -> bool {
    address(point).is_some()
}

/// Installs `point`'s detour if it isn't in yet.
fn install(st: &mut State, point: Point) -> Result<(), HookError> {
    if ORIG[point.index()].load(Ordering::Acquire) != 0 {
        return Ok(());
    }
    let target = address(point).ok_or_else(|| missing(point))?;
    // A set of its own, still disabled: the trampoline is stored before the
    // jump is written, so the detour never runs without it.
    let mut hooks = HookSet::new("shared");
    // SAFETY: the core pattern locates the start of the function; the
    // detour forwards eight integer arguments and the return value (module
    // doc: why that is safe for a function of fewer).
    let tramp = unsafe { hooks.detour(target, point.detour()) }?;
    ORIG[point.index()].store(tramp, Ordering::Release);
    if let Err(e) = hooks.enable() {
        // Nothing was written; dropping the set releases its claim.
        ORIG[point.index()].store(0, Ordering::Release);
        return Err(e);
    }
    st.hooks[point.index()] = Some(hooks);
    crate::log(&format!(
        "shared hooks: {} installed at {target:#x}",
        point.pattern()
    ));
    Ok(())
}

fn missing(point: Point) -> HookError {
    HookError::Missing(format!("core pattern {} not resolved", point.pattern()))
}

fn rebuild(st: &mut State) {
    for p in Point::ALL {
        let chain: Vec<(String, Around)> = st
            .subs
            .iter()
            .filter(|s| s.point == p)
            .map(|s| (s.owner.clone(), s.cb))
            .collect();
        st.chains[p.index()] = (!chain.is_empty()).then(|| Arc::new(chain));
    }
}

/// Turns on the callbacks of hook set `set` (owned by mod `owner`),
/// installing the detours they need. All or nothing.
pub(crate) fn attach(set: u64, owner: &str, subs: &[(Point, Around)]) -> Result<(), HookError> {
    if subs.is_empty() {
        return Ok(());
    }
    let mut st = state();
    for &(point, _) in subs {
        install(&mut st, point)?;
    }
    st.subs.retain(|s| s.set != set);
    st.subs.extend(subs.iter().map(|&(point, cb)| Sub {
        point,
        set,
        owner: owner.to_owned(),
        cb,
    }));
    rebuild(&mut st);
    Ok(())
}

/// Turns off the callbacks of hook set `set`.
pub(crate) fn detach(set: u64) {
    let mut st = state();
    let before = st.subs.len();
    st.subs.retain(|s| s.set != set);
    if st.subs.len() != before {
        rebuild(&mut st);
    }
}

/// The callbacks now on `point`, by mod id (for logs and tests).
pub fn subscribers(point: Point) -> Vec<String> {
    state().chains[point.index()]
        .as_ref()
        .map_or_else(Vec::new, |c| c.iter().map(|(id, _)| id.clone()).collect())
}

/// Runs `chain` around `orig`.
fn run(chain: &[(String, Around)], args: Args, orig: &dyn Fn(Args) -> u64) -> u64 {
    let Some(((owner, cb), rest)) = chain.split_first() else {
        return orig(args);
    };
    let called = std::cell::Cell::new(None);
    let next = |a: Args| {
        let r = run(rest, a, orig);
        called.set(Some(r));
        r
    };
    match guard::call(owner, || cb(args, &next)) {
        Some(r) => r,
        // Panicked or failed: go on without it, unless it already did.
        None => called.get().unwrap_or_else(|| run(rest, args, orig)),
    }
}

fn dispatch(point: Point, args: Args) -> u64 {
    // SAFETY: set before the detour was enabled; the game's function, given
    // its own arguments and ignoring the extra ones (module doc).
    let orig: DetourFn =
        unsafe { std::mem::transmute(ORIG[point.index()].load(Ordering::Acquire)) };
    let call_orig = |a: Args| orig(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
    // A copy of the chain: no lock is held while callbacks or the game run
    // (a callback may reach the same point again). `attach` and `detach`
    // hold the lock only briefly and never call game code.
    let chain = state().chains[point.index()].clone();
    match chain {
        Some(c) => run(&c, args, &call_orig),
        None => call_orig(args),
    }
}

/// One detour per point, by [`Point::index`]. Each only copies its
/// arguments into an [`Args`] in its own frame: it never writes to its
/// stack parameters, which for a function of fewer arguments are the
/// game's caller's frame (module doc).
macro_rules! detours {
    ($($name:ident = $i:expr),* $(,)?) => {
        $(
            #[allow(clippy::too_many_arguments)]
            extern "system" fn $name(
                a: usize, b: usize, c: usize, d: usize,
                e: usize, f: usize, g: usize, h: usize,
            ) -> u64 {
                dispatch(Point::ALL[$i], [a, b, c, d, e, f, g, h])
            }
        )*
        const DETOURS: [DetourFn; POINTS] = [$($name),*];
    };
}

detours!(
    detour_0 = 0,
    detour_1 = 1,
    detour_2 = 2,
    detour_3 = 3,
    detour_4 = 4,
    detour_5 = 5,
    detour_6 = 6,
);

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    static LOG: StdMutex<Vec<String>> = StdMutex::new(Vec::new());

    fn note(s: impl Into<String>) {
        LOG.lock().unwrap().push(s.into());
    }

    fn take_log() -> Vec<String> {
        std::mem::take(&mut *LOG.lock().unwrap())
    }

    fn orig(a: Args) -> u64 {
        note(format!("game {}", a[0]));
        a[0] as u64 * 10
    }

    fn outer(mut a: Args, next: Next) -> u64 {
        note("outer before");
        a[0] += 1;
        let r = next(a);
        note("outer after");
        r + 1
    }

    fn inner(a: Args, next: Next) -> u64 {
        note("inner");
        next(a)
    }

    fn skip(_: Args, _: Next) -> u64 {
        note("skip");
        7
    }

    fn panics_before(_: Args, _: Next) -> u64 {
        panic!("before")
    }

    fn panics_after(a: Args, next: Next) -> u64 {
        next(a);
        panic!("after")
    }

    fn args(x: usize) -> Args {
        [x, 0, 0, 0, 0, 0, 0, 0]
    }

    fn chain(items: &[(&str, Around)]) -> Vec<(String, Around)> {
        items.iter().map(|&(id, cb)| (id.to_owned(), cb)).collect()
    }

    // One test: the log and the guard's failed set are process-wide.
    #[test]
    fn chains() {
        take_log();
        assert_eq!(run(&[], args(3), &orig), 30);
        assert_eq!(take_log(), ["game 3"]);

        let c = chain(&[("shared-a", outer), ("shared-b", inner)]);
        assert_eq!(run(&c, args(3), &orig), 41);
        assert_eq!(
            take_log(),
            ["outer before", "inner", "game 4", "outer after"]
        );

        // A callback that doesn't call next skips the rest and the game.
        let c = chain(&[("shared-c", skip), ("shared-d", inner)]);
        assert_eq!(run(&c, args(3), &orig), 7);
        assert_eq!(take_log(), ["skip"]);

        // A panic before next: the chain goes on without the callback.
        let c = chain(&[("shared-p1", panics_before), ("shared-e", inner)]);
        assert_eq!(run(&c, args(5), &orig), 50);
        assert_eq!(take_log(), ["inner", "game 5"]);
        assert!(guard::is_failed("shared-p1"));

        // A panic after next: the game ran once, its result is kept.
        let c = chain(&[("shared-p2", panics_after)]);
        assert_eq!(run(&c, args(6), &orig), 60);
        assert_eq!(take_log(), ["game 6"]);

        // A failed mod's callback is skipped from then on.
        let c = chain(&[("shared-p2", outer)]);
        assert_eq!(run(&c, args(2), &orig), 20);
        assert_eq!(take_log(), ["game 2"]);
    }

    #[test]
    fn attach_detach_without_detours() {
        // No points: nothing to install, nothing to fail.
        attach(9001, "m", &[]).unwrap();
        detach(9001);
        // Before the core patterns are published the points are missing.
        // (RecalcStats: the Windows hook tests point the others at
        // functions of their own.)
        if crate::corehooks::patterns().is_none() {
            assert!(!available(Point::RecalcStats));
            assert!(matches!(
                attach(9002, "m", &[(Point::RecalcStats, inner)]),
                Err(HookError::Missing(_))
            ));
            assert!(subscribers(Point::RecalcStats).is_empty());
        }
    }

    #[test]
    fn points_have_core_patterns() {
        let f = crate::host::PatternFile::parse(crate::corehooks::PATTERNS).unwrap();
        for p in Point::ALL {
            assert_eq!(Point::ALL[p.index()], p);
            assert!(
                f.patterns.iter().any(|d| d.name == p.pattern()),
                "{} missing in core.toml",
                p.pattern()
            );
        }
    }
}
