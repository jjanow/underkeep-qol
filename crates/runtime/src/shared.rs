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
//! - Points take up to four integer or pointer arguments, passed through
//!   as `usize` (only the low bits of an `int` or `bool` are meaningful),
//!   and return their `rax` (ignore it for `void` functions). A function
//!   with float arguments or more than four can't be a point.
//!
//! The patterns are core patterns (`patterns/core.toml`), resolved at
//! startup with the others.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::guard;
use crate::hook::{HookError, HookSet};

/// The four argument registers (`rcx`, `rdx`, `r8`, `r9`).
pub type Args = [usize; 4];
/// The rest of the chain: the next mods' callbacks, then the game.
pub type Next<'a> = &'a dyn Fn(Args) -> u64;
/// A mod's callback on a [`Point`].
pub type Around = fn(Args, Next) -> u64;

/// The functions mods can hook together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Point {
    /// `Hero::RecalcStats(Hero* hero, bool)` (0x14017bf20 in 1.0.7):
    /// rebuilds the hero's stat block from zero (base, items, skills,
    /// effects; it zeroes from `Hero+0x10c` up). A callback that calls
    /// `next` first sees the finished stats and can adjust them; they stay
    /// until the next recalculation. Callers pass `dl = 1`; its use is not
    /// known. Called often (equipping, effects, level-ups, loading).
    RecalcStats,
    /// `OnMonsterKilled(Monster* monster)` (0x140138320 in 1.0.7): XP
    /// (`Monster+0x1d4`), on-kill item features and the Gravemind Link
    /// trait. Every kill source goes through it (melee, ranged, skills,
    /// damage over time, reflected damage); there is no killer argument.
    MonsterKilled,
}

impl Point {
    pub const ALL: [Point; 2] = [Point::RecalcStats, Point::MonsterKilled];

    /// The core pattern that locates the function.
    pub fn pattern(self) -> &'static str {
        match self {
            Point::RecalcStats => "hero_recalc_stats",
            Point::MonsterKilled => "on_monster_killed",
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn detour(self) -> usize {
        match self {
            Point::RecalcStats => detour_0 as DetourFn as usize,
            Point::MonsterKilled => detour_1 as DetourFn as usize,
        }
    }
}

const POINTS: usize = Point::ALL.len();

type DetourFn = extern "system" fn(usize, usize, usize, usize) -> u64;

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
    chains: [None, None],
    hooks: [None, None],
});
/// Each point's trampoline (the game's function); 0 until installed.
static ORIG: [AtomicUsize; POINTS] = [AtomicUsize::new(0), AtomicUsize::new(0)];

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
pub(crate) static TEST_ADDRESS: [AtomicUsize; POINTS] = [AtomicUsize::new(0), AtomicUsize::new(0)];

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
    // detour forwards all four argument registers and the return value.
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
    // SAFETY: set before the detour was enabled; the game's function with
    // the same four registers.
    let orig: DetourFn =
        unsafe { std::mem::transmute(ORIG[point.index()].load(Ordering::Acquire)) };
    let call_orig = |a: Args| orig(a[0], a[1], a[2], a[3]);
    // A copy of the chain: no lock is held while callbacks or the game run
    // (a callback may reach the same point again). `attach` and `detach`
    // hold the lock only briefly and never call game code.
    let chain = state().chains[point.index()].clone();
    match chain {
        Some(c) => run(&c, args, &call_orig),
        None => call_orig(args),
    }
}

extern "system" fn detour_0(a: usize, b: usize, c: usize, d: usize) -> u64 {
    dispatch(Point::ALL[0], [a, b, c, d])
}

extern "system" fn detour_1(a: usize, b: usize, c: usize, d: usize) -> u64 {
    dispatch(Point::ALL[1], [a, b, c, d])
}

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

    fn outer(a: Args, next: Next) -> u64 {
        note("outer before");
        let r = next([a[0] + 1, a[1], a[2], a[3]]);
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

    fn chain(items: &[(&str, Around)]) -> Vec<(String, Around)> {
        items.iter().map(|&(id, cb)| (id.to_owned(), cb)).collect()
    }

    // One test: the log and the guard's failed set are process-wide.
    #[test]
    fn chains() {
        take_log();
        assert_eq!(run(&[], [3, 0, 0, 0], &orig), 30);
        assert_eq!(take_log(), ["game 3"]);

        let c = chain(&[("shared-a", outer), ("shared-b", inner)]);
        assert_eq!(run(&c, [3, 0, 0, 0], &orig), 41);
        assert_eq!(
            take_log(),
            ["outer before", "inner", "game 4", "outer after"]
        );

        // A callback that doesn't call next skips the rest and the game.
        let c = chain(&[("shared-c", skip), ("shared-d", inner)]);
        assert_eq!(run(&c, [3, 0, 0, 0], &orig), 7);
        assert_eq!(take_log(), ["skip"]);

        // A panic before next: the chain goes on without the callback.
        let c = chain(&[("shared-p1", panics_before), ("shared-e", inner)]);
        assert_eq!(run(&c, [5, 0, 0, 0], &orig), 50);
        assert_eq!(take_log(), ["inner", "game 5"]);
        assert!(guard::is_failed("shared-p1"));

        // A panic after next: the game ran once, its result is kept.
        let c = chain(&[("shared-p2", panics_after)]);
        assert_eq!(run(&c, [6, 0, 0, 0], &orig), 60);
        assert_eq!(take_log(), ["game 6"]);

        // A failed mod's callback is skipped from then on.
        let c = chain(&[("shared-p2", outer)]);
        assert_eq!(run(&c, [2, 0, 0, 0], &orig), 20);
        assert_eq!(take_log(), ["game 2"]);
    }

    #[test]
    fn attach_detach_without_detours() {
        // No points: nothing to install, nothing to fail.
        attach(9001, "m", &[]).unwrap();
        detach(9001);
        // Before the core patterns are published the points are missing.
        // (RecalcStats: the Windows hook test points MonsterKilled at a
        // function of its own.)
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
