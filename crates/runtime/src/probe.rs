//! Shared-hook probe (debug and testing only, off by default): the
//! runtime subscribes callbacks of its own to every shared hook point
//! ([`crate::shared`]) and logs the calls, so the points can be checked in
//! game before any mod uses them (done.md section 9). It is not a mod:
//! release packaging copies every `mods/*/`, and this must never reach
//! players switched on.
//!
//! Turned on under `[runtime]` in `uk_qol/config.toml`:
//!
//! ```toml
//! [runtime]
//! probe_shared = true     # log every shared hook point
//! probe_stat_bonus = 5    # also add 5 armor after each RecalcStats
//! ```
//!
//! - `MonsterKilled`: one line per call, the monster pointer and its XP
//!   (`Monster+0x1d4`).
//! - `RecalcStats`: the hero pointer and name, armor (`Hero+0x134`) before
//!   and after the game's function (and after the bonus); the first few
//!   calls, then at most one line every 2 s with a count of the calls left
//!   out.
//! - Any other point: its name and the first four arguments, the first few
//!   calls, then at most one line every 5 s.
//!
//! `probe_stat_bonus = N` (needs `probe_shared`) adds N to the hero's armor
//! after every RecalcStats, so the character sheet shows the callback
//! working. The bonus lasts until the next recalculation.
//!
//! The probe subscribes before the mods load, so its callbacks are the
//! outermost in each chain: it sees the stats after every mod's change.

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use crate::game;
use crate::hook::HookSet;
use crate::shared::{Args, Around, Next, Point};

/// The guard id the probe's callbacks run under (not a valid mod id).
const OWNER: &str = "core:probe";

/// `Hero+0x134`: armor (`i32`, 1.0.7; `mods/hidden-stats` `ARMOR`).
const HERO_ARMOR: usize = 0x134;
/// `Hero+0x10`: the hero's name (the game's `String`).
const HERO_NAME: usize = 0x10;
/// `Monster+0x1d4`: XP the kill gives (`i32`, 1.0.7).
const MONSTER_XP: usize = 0x1d4;

/// The probe's settings, from `[runtime]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProbeConfig {
    /// `probe_shared`: subscribe to every point and log.
    pub on: bool,
    /// `probe_stat_bonus`: armor added after RecalcStats (0 = none).
    pub stat_bonus: i32,
}

impl ProbeConfig {
    /// Reads `probe_shared` and `probe_stat_bonus` from the config's
    /// top-level keys (`extra`). Returns the settings and warnings for
    /// values of the wrong type (those keys are then ignored).
    pub fn from_extra(extra: &toml::Table) -> (ProbeConfig, Vec<String>) {
        let mut cfg = ProbeConfig::default();
        let mut warn = Vec::new();
        let Some(rt) = extra.get("runtime").and_then(toml::Value::as_table) else {
            return (cfg, warn);
        };
        match rt.get("probe_shared") {
            None => {}
            Some(toml::Value::Boolean(b)) => cfg.on = *b,
            Some(_) => warn.push("runtime.probe_shared must be true or false; ignored".into()),
        }
        match rt.get("probe_stat_bonus") {
            None => {}
            Some(toml::Value::Integer(n)) => match i32::try_from(*n) {
                Ok(n) => cfg.stat_bonus = n,
                Err(_) => warn.push(format!(
                    "runtime.probe_stat_bonus {n} is out of range; ignored"
                )),
            },
            Some(_) => warn.push("runtime.probe_stat_bonus must be an integer; ignored".into()),
        }
        if cfg.stat_bonus != 0 && !cfg.on {
            warn.push("runtime.probe_stat_bonus needs probe_shared = true; ignored".into());
            cfg.stat_bonus = 0;
        }
        (cfg, warn)
    }
}

static BONUS: AtomicI32 = AtomicI32::new(0);

/// The probe's hook set; never dropped while the process runs.
static HOOKS: Mutex<Option<HookSet>> = Mutex::new(None);

/// Subscribes the probe to every shared point that resolved. Call after
/// the core patterns are published and before the mods load. Does nothing
/// unless `cfg.on`.
pub fn install(cfg: ProbeConfig) {
    if !cfg.on {
        return;
    }
    BONUS.store(cfg.stat_bonus, Ordering::Relaxed);
    let mut hooks = HookSet::new(OWNER);
    let mut on = Vec::new();
    for (i, &p) in Point::ALL.iter().enumerate() {
        let cb: Around = if p == Point::RecalcStats {
            recalc
        } else if p == Point::MonsterKilled {
            killed
        } else {
            match GENERIC.get(i) {
                Some(&cb) => cb,
                None => {
                    crate::log(&format!("probe: no generic callback for {p:?}; skipped"));
                    continue;
                }
            }
        };
        match hooks.shared(p, cb) {
            Ok(()) => on.push(format!("{p:?}")),
            Err(e) => crate::log(&format!("probe: {p:?}: {e}")),
        }
    }
    match hooks.enable() {
        Ok(()) => crate::log(&format!(
            "probe: on (debug only), points {}; armor bonus {}",
            on.join(", "),
            cfg.stat_bonus
        )),
        Err(e) => {
            crate::log(&format!("probe: enabling failed: {e}"));
            return;
        }
    }
    *HOOKS.lock().unwrap_or_else(|e| e.into_inner()) = Some(hooks);
}

/// Rate limit for one point's log lines: the first `burst` calls, then
/// one per `every`.
struct Limiter {
    point: Point,
    calls: u64,
    last: Option<Instant>,
    skipped: u64,
}

static LIMITS: Mutex<Vec<Limiter>> = Mutex::new(Vec::new());

/// Whether to log this call of `point`; `Some(calls left out since the
/// last line)` if so.
fn should_log(point: Point, burst: u64, every: Duration) -> Option<u64> {
    let mut all = LIMITS.lock().unwrap_or_else(|e| e.into_inner());
    let i = match all.iter().position(|l| l.point == point) {
        Some(i) => i,
        None => {
            all.push(Limiter {
                point,
                calls: 0,
                last: None,
                skipped: 0,
            });
            all.len() - 1
        }
    };
    let l = &mut all[i];
    l.calls += 1;
    let now = Instant::now();
    let due = l.calls <= burst || l.last.is_none_or(|t| now.duration_since(t) >= every);
    if due {
        l.last = Some(now);
        Some(std::mem::take(&mut l.skipped))
    } else {
        l.skipped += 1;
        None
    }
}

fn more(skipped: u64) -> String {
    if skipped == 0 {
        String::new()
    } else {
        format!(" (+{skipped} calls not logged)")
    }
}

fn read_i32(addr: usize) -> Option<i32> {
    // SAFETY: i32 accepts any bits; `read` checks the range is readable.
    unsafe { game::read::<i32>(addr) }
}

fn show(v: Option<i32>) -> String {
    v.map_or_else(|| "?".into(), |v| v.to_string())
}

fn recalc(args: Args, next: Next) -> u64 {
    let hero = args[0];
    let before = read_i32(hero + HERO_ARMOR);
    let r = next(args);
    let after = read_i32(hero + HERO_ARMOR);
    let bonus = BONUS.load(Ordering::Relaxed);
    let mut boosted = None;
    if bonus != 0
        && let Some(a) = after
        && game::readable(hero + HERO_ARMOR, 4)
    {
        let v = a.saturating_add(bonus);
        // SAFETY: the field is readable, inside the hero's stat block the
        // game's function just rewrote (its memory is read-write).
        unsafe { std::ptr::write_unaligned((hero + HERO_ARMOR) as *mut i32, v) };
        boosted = Some(v);
    }
    if let Some(skipped) = should_log(Point::RecalcStats, 5, Duration::from_secs(2)) {
        // SAFETY: `read_string` checks every range it reads.
        let name = unsafe { game::read_string(hero + HERO_NAME) }.unwrap_or_default();
        let bonus = boosted.map_or_else(String::new, |v| format!(", {v} with the bonus"));
        crate::log(&format!(
            "probe: RecalcStats hero {hero:#x} {name:?} flag {} armor {} -> {}{bonus}{}",
            args[1] & 0xff,
            show(before),
            show(after),
            more(skipped)
        ));
    }
    r
}

fn killed(args: Args, next: Next) -> u64 {
    let monster = args[0];
    // Read before the game's function, which may free or reset the monster.
    let xp = read_i32(monster + MONSTER_XP);
    let r = next(args);
    crate::log(&format!(
        "probe: MonsterKilled monster {monster:#x} xp {}",
        show(xp)
    ));
    r
}

/// The callback for any other point: `Point::ALL[I]`.
fn generic<const I: usize>(args: Args, next: Next) -> u64 {
    if let Some(&p) = Point::ALL.get(I)
        && let Some(skipped) = should_log(p, 3, Duration::from_secs(5))
    {
        crate::log(&format!(
            "probe: {p:?} ({}) args {:#x} {:#x} {:#x} {:#x}{}",
            p.pattern(),
            args[0],
            args[1],
            args[2],
            args[3],
            more(skipped)
        ));
    }
    next(args)
}

/// One generic callback per index of [`Point::ALL`] (a callback is a plain
/// `fn`, so it can't carry its point).
const GENERIC: [Around; 16] = [
    generic::<0>,
    generic::<1>,
    generic::<2>,
    generic::<3>,
    generic::<4>,
    generic::<5>,
    generic::<6>,
    generic::<7>,
    generic::<8>,
    generic::<9>,
    generic::<10>,
    generic::<11>,
    generic::<12>,
    generic::<13>,
    generic::<14>,
    generic::<15>,
];

const _: () = assert!(
    Point::ALL.len() < GENERIC.len(),
    "add generic probe callbacks"
);

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> (ProbeConfig, Vec<String>) {
        let cfg = crate::config::Config::parse(text).unwrap();
        ProbeConfig::from_extra(&cfg.extra)
    }

    #[test]
    fn off_by_default() {
        assert_eq!(parse(""), (ProbeConfig::default(), vec![]));
        assert_eq!(
            parse("[runtime]\nlog_defs = true\n"),
            (ProbeConfig::default(), vec![])
        );
    }

    #[test]
    fn keys() {
        let (c, w) = parse("[runtime]\nprobe_shared = true\n");
        assert_eq!(
            c,
            ProbeConfig {
                on: true,
                stat_bonus: 0
            }
        );
        assert!(w.is_empty());
        let (c, w) = parse("[runtime]\nprobe_shared = true\nprobe_stat_bonus = -3\n");
        assert_eq!(
            c,
            ProbeConfig {
                on: true,
                stat_bonus: -3
            }
        );
        assert!(w.is_empty());
    }

    #[test]
    fn bad_values() {
        let (c, w) = parse("[runtime]\nprobe_shared = \"yes\"\nprobe_stat_bonus = 5\n");
        assert_eq!(c, ProbeConfig::default());
        assert_eq!(w.len(), 2, "{w:?}");
        let (c, w) = parse("[runtime]\nprobe_shared = true\nprobe_stat_bonus = 1.5\n");
        assert_eq!(
            c,
            ProbeConfig {
                on: true,
                stat_bonus: 0
            }
        );
        assert_eq!(w.len(), 1);
        let (c, w) = parse("[runtime]\nprobe_shared = true\nprobe_stat_bonus = 9999999999\n");
        assert_eq!(c.stat_bonus, 0);
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn limiter() {
        // MonsterKilled isn't rate-limited by the probe, so its limiter
        // entry is free for this test.
        let p = Point::MonsterKilled;
        let long = Duration::from_secs(3600);
        assert_eq!(should_log(p, 2, long), Some(0));
        assert_eq!(should_log(p, 2, long), Some(0));
        assert_eq!(should_log(p, 2, long), None);
        assert_eq!(should_log(p, 2, long), None);
        assert_eq!(should_log(p, 2, Duration::ZERO), Some(2));
    }

    #[test]
    fn generic_passes_through() {
        fn orig(a: Args) -> u64 {
            a[0] as u64 + 1
        }
        // The last slot has no point yet, so it only passes through.
        let mut args: Args = Default::default();
        args[0] = 41;
        assert_eq!(GENERIC[GENERIC.len() - 1](args, &orig), 42);
    }
}
