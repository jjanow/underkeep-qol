//! `stat-allocation`: spend a new hero's base stat points yourself on the
//! character creation screen (backlog.md section 10 `stat-allocation`,
//! part (b); research.md "stat-allocation").
//!
//! The game rolls a new hero's STR/DEX/END/WIS when the class or race is
//! picked, and again with the dice button on the picked race
//! (Hero::RollBaseStatsFromClassAndRace2). The mod draws a - and a + button next
//! to each of the four stats in the creator's hero panel (the quick info on
//! the left, `party_creator_hero_quick_info_position` + the
//! `hero_quick_info_<stat>_rect` rows of def_def's `gui` table) and a
//! "points left" line under them. A click moves one point: a stat can't go
//! below or above its limit (the game's own by default: the race's roll
//! range, the class's main stat from the class range plus the race's bonus),
//! and the four can't add up to more than the `total` setting. The game's
//! dice keeps working: a re-roll is the new starting point. The panel shows
//! no numbers of its own: the game's rows show the stats, with race bonuses
//! (a Raven's mutation) on top of the base stats the limits are for.
//!
//! Where it writes: the mod detours the creator's per-frame update
//! (Creator::Update, `creator_update`) and does the queued clicks there, on
//! the game's thread, before the game's own update: it writes the hero's base
//! stats (Hero+0xb0..+0xbc of the party hero the creator is making), runs
//! Hero::RecalcStats and refills HP, stamina and mana, as the game does after
//! a roll. The game then makes the hero from those stats as usual; the save
//! stores them like rolled ones (the load doesn't check them against the
//! ranges), so heroes made this way load with the mod off too.
//!
//! The panel is drawn on the creator's steps that show the hero's stats
//! (race, skill, face, name; the class step shows help text there) while the creator runs (its update seen in the last quarter of a
//! second), with the runtime's `Mod::hud_anywhere` (the HUD pass only covers
//! play otherwise). Mouse only: HUD widgets have no gamepad focus.

pub mod rules;

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rules::{GameData, Limits, Op};
use uk_qol_runtime::egui::{self, Color32, Pos2, Rect, Vec2};
use uk_qol_runtime::game;
use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::hud;
use uk_qol_runtime::savehook::{HERO_SIZE, HERO_VALID, PARTY_HEROES};

const ID: &str = "stat-allocation";

/// Hero fields (1.0.7).
const HERO_RACE: usize = 0x90;
const HERO_CLASS: usize = 0x94;
/// STR, DEX, END, WIS (i32 each).
const HERO_BASE_STATS: usize = 0xb0;
/// Max HP, stamina, mana (after RecalcStats) and the current values the
/// creator fills from them after a roll.
const HERO_MAX_POOLS: usize = 0xec;
const HERO_POOLS: usize = 0xfc;

/// Creator states whose hero panel shows the stats: race, face, name, skill
/// (3, the class step, shows help text in their place).
const PANEL_STATES: std::ops::RangeInclusive<i32> = 4..=7;
/// How long after the creator's last update the panel stays up.
const SEEN_FOR: Duration = Duration::from_millis(250);

type UpdateFn = unsafe extern "system" fn(usize, f32);
/// `Hero::RecalcStats(hero, bool, int)`; the int is new in 1.0.8.
type RecalcFn = unsafe extern "system" fn(usize, u32, i32);

static ORIG_UPDATE: AtomicUsize = AtomicUsize::new(0);
static INDEX_ADDR: AtomicUsize = AtomicUsize::new(0);
static RECALC: AtomicUsize = AtomicUsize::new(0);

/// Positions in the game's GUI space (640 x 360).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Layout {
    /// `party_creator_hero_quick_info_position`.
    origin: Pos2,
    /// `hero_quick_info_stats_bg_rect`'s width: the panel's right edge.
    panel_w: f32,
    /// `hero_quick_info_<stat>_rect`'s y, from the origin.
    rows: [f32; 4],
    /// The rows' spacing (the game's rects are 16 high but 12 apart).
    row_h: f32,
}

/// 1.0.7's def_def values, used when the install's file can't be read.
const LAYOUT_1_0_7: Layout = Layout {
    origin: Pos2::new(20.0, 20.0),
    panel_w: 160.0,
    rows: [132.0, 144.0, 156.0, 168.0],
    row_h: 12.0,
};

impl Layout {
    fn from_doc(doc: &dft::Doc) -> Option<Layout> {
        let origin = rules::list(doc, &["gui", "party_creator_hero_quick_info_position"])?;
        let bg = rules::list(doc, &["gui", "hero_quick_info_stats_bg_rect"])?;
        let mut rows = [0.0; 4];
        for (i, stat) in rules::STATS.iter().enumerate() {
            let r = rules::list(doc, &["gui", &format!("hero_quick_info_{stat}_rect")])?;
            rows[i] = *r.get(1)?;
        }
        let row_h = (rows[1] - rows[0]).clamp(8.0, 20.0);
        Some(Layout {
            origin: Pos2::new(*origin.first()?, *origin.get(1)?),
            panel_w: *bg.get(2)?,
            rows,
            row_h,
        })
    }

    /// The - and + buttons of stat `i` (GUI space).
    fn buttons(&self, i: usize) -> (Rect, Rect) {
        let s = self.row_h - 1.0;
        let y = self.origin.y + self.rows[i] + 2.0;
        let x = self.origin.x + self.panel_w + 3.0;
        (
            Rect::from_min_size(Pos2::new(x, y), Vec2::splat(s)),
            Rect::from_min_size(Pos2::new(x + s + 2.0, y), Vec2::splat(s)),
        )
    }

    /// The "points left" line (GUI space).
    fn left_line(&self) -> Rect {
        let y = self.origin.y + self.rows[3] + self.row_h + 4.0;
        let x = self.origin.x + self.panel_w + 3.0;
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(64.0, self.row_h))
    }
}

/// What the creator's hero looks like now (from the last creator frame).
#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    stats: [i32; 4],
    limits: Limits,
}

struct Shared {
    /// The creator's last frame, and its state then.
    seen: Option<Instant>,
    state: i32,
    view: Option<View>,
    /// Clicks waiting for the creator's next frame.
    queue: Vec<Op>,
    total: i32,
    data: GameData,
    /// Per race: the player's limits, if set.
    custom: [Option<Limits>; 6],
    layout: Layout,
    /// The last creator state logged.
    logged: Option<i32>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> Option<R> {
    SHARED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
        .map(f)
}

impl Shared {
    fn limits(&self, race: i32, class: i32) -> Option<Limits> {
        let custom = usize::try_from(race)
            .ok()
            .and_then(|r| self.custom.get(r).copied().flatten());
        custom.or_else(|| self.data.limits(race, class))
    }
}

/// The settings: (total, the player's limits per race). Bad limit strings
/// are logged and ignored.
fn read_settings(settings: &toml::Table) -> (i32, [Option<Limits>; 6]) {
    let total = settings
        .get("total")
        .and_then(toml::Value::as_integer)
        .unwrap_or(25)
        .clamp(1, 120) as i32;
    let mut custom = [None; 6];
    for (r, race) in rules::RACES.iter().enumerate() {
        let key = format!("{race}_limits");
        let text = settings
            .get(&key)
            .and_then(toml::Value::as_str)
            .unwrap_or("");
        if text.trim().is_empty() {
            continue;
        }
        custom[r] = rules::parse_limits(text);
        if custom[r].is_none() {
            uk_qol_runtime::log(&format!(
                "{ID}: {key} = {text:?} isn't four ranges like \"3-8, 4-9, 3-8, 4-9\"; using the game's limits"
            ));
        }
    }
    (total, custom)
}

/// The game's roll data and the panel layout from the install's
/// def/def.txt, or 1.0.7's values.
fn read_game_data() -> (GameData, Layout) {
    let doc = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("base").join("def_def.txt.rfile")))
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| dft::Doc::parse(&b).ok());
    let Some(doc) = doc else {
        uk_qol_runtime::log(&format!(
            "{ID}: can't read base/def_def.txt.rfile; using game 1.0.7's stat ranges"
        ));
        return (rules::GAME_1_0_7, LAYOUT_1_0_7);
    };
    let data = GameData::from_doc(&doc).unwrap_or_else(|| {
        uk_qol_runtime::log(&format!(
            "{ID}: stat ranges not found in def_def; using game 1.0.7's"
        ));
        rules::GAME_1_0_7
    });
    let layout = Layout::from_doc(&doc).unwrap_or(LAYOUT_1_0_7);
    (data, layout)
}

// ---------------------------------------------------------------------------
// The creator hook (game thread)

/// The hero the creator is making: its address, if the index is sane.
///
/// # Safety
/// Reads game memory (checked reads).
unsafe fn creator_hero() -> Option<usize> {
    let at = INDEX_ADDR.load(Ordering::Relaxed);
    // SAFETY: a dword static of the exe (checked read).
    let index = unsafe { game::read::<i32>(at) }?;
    let index = usize::try_from(index).ok().filter(|&i| i < 4)?;
    let party = uk_qol_runtime::savehook::party()?;
    Some(party + PARTY_HEROES + index * HERO_SIZE)
}

/// Reads (valid, race, class, stats) of the hero at `hero`.
///
/// # Safety
/// Reads game memory (checked reads).
unsafe fn read_hero(hero: usize) -> Option<(bool, i32, i32, [i32; 4])> {
    // SAFETY: checked reads of the party hero.
    unsafe {
        let valid = game::read::<u8>(hero + HERO_VALID)? != 0;
        let race = game::read::<i32>(hero + HERO_RACE)?;
        let class = game::read::<i32>(hero + HERO_CLASS)?;
        let stats = game::read::<[i32; 4]>(hero + HERO_BASE_STATS)?;
        Some((valid, race, class, stats))
    }
}

/// Writes `stats` as the hero's base stats and redoes what the game does
/// after a roll: RecalcStats, then HP, stamina and mana full.
///
/// # Safety
/// `hero` is the creator's live party hero, on the game's thread.
unsafe fn write_stats(hero: usize, stats: [i32; 4]) {
    if !game::readable(hero, HERO_SIZE) {
        return;
    }
    // SAFETY: the hero struct is readable (and writable: the party array in
    // the exe's data); RecalcStats is the game's, called as the creator does.
    unsafe {
        (hero as *mut u8)
            .add(HERO_BASE_STATS)
            .cast::<[i32; 4]>()
            .write_unaligned(stats);
        let recalc = RECALC.load(Ordering::Relaxed);
        if recalc != 0 {
            let f: RecalcFn = std::mem::transmute(recalc);
            f(hero, 0, 0);
        }
        let max = (hero as *const u8)
            .add(HERO_MAX_POOLS)
            .cast::<[i32; 3]>()
            .read_unaligned();
        (hero as *mut u8)
            .add(HERO_POOLS)
            .cast::<[i32; 3]>()
            .write_unaligned(max);
    }
}

/// Before the creator's frame: does the queued clicks and takes the view.
///
/// # Safety
/// Called from the detour with the game's creator.
unsafe fn before_frame(this: usize) {
    // SAFETY: the creator object the game passes (checked read).
    let state = unsafe { game::read::<i32>(this) }.unwrap_or(0);
    // SAFETY: checked reads.
    let hero = unsafe { creator_hero() };
    // SAFETY: checked reads.
    let info = hero.and_then(|h| unsafe { read_hero(h) }.map(|i| (h, i)));
    let mut log = None;
    with(|sh| {
        sh.seen = Some(Instant::now());
        sh.state = state;
        // The update runs on every frame, in play too (step 0): log the
        // steps only.
        if sh.logged != Some(state) {
            sh.logged = Some(state);
            if PANEL_STATES.contains(&state) {
                log = Some(format!(
                    "{ID}: creator step {state}, hero {hero:#x?}: {info:?}"
                ));
            }
        }
        let queue = std::mem::take(&mut sh.queue);
        sh.view = None;
        let Some((h, (true, race, class, mut stats))) = info else {
            return;
        };
        if !PANEL_STATES.contains(&state) {
            return;
        }
        let Some(limits) = sh.limits(race, class) else {
            return;
        };
        let before = stats;
        for op in queue {
            if let Some(s) = rules::apply(&stats, &limits, sh.total, op) {
                stats = s;
            }
        }
        if stats != before {
            // SAFETY: the creator's hero, on the game's thread.
            unsafe { write_stats(h, stats) };
            // SAFETY: checked read of what was just written.
            if let Some((_, _, _, now)) = unsafe { read_hero(h) } {
                stats = now;
            }
        }
        sh.view = Some(View { stats, limits });
    });
    if let Some(msg) = log {
        uk_qol_runtime::log(&msg);
    }
}

/// The creator's per-frame update (pattern `creator_update`).
unsafe extern "system" fn creator_update(this: usize, dt: f32) {
    // SAFETY: set before the hook was enabled.
    let orig: UpdateFn = unsafe { std::mem::transmute(ORIG_UPDATE.load(Ordering::Relaxed)) };
    // SAFETY: the game's creator, on the game's thread.
    guard::call(ID, || unsafe { before_frame(this) });
    // SAFETY: the original with the game's arguments.
    unsafe { orig(this, dt) }
}

// ---------------------------------------------------------------------------
// The panel (render thread)

/// The panel's colours: the HUD buttons' brown, grey when a click would do
/// nothing.
const FILL: Color32 = Color32::from_rgb(120, 84, 48);
const FILL_OFF: Color32 = Color32::from_rgb(70, 66, 62);

/// Whether the panel is up: the creator ran just now, on a step with a hero.
fn panel_view() -> Option<(View, i32, Layout)> {
    with(|sh| {
        let fresh = sh.seen.is_some_and(|t| t.elapsed() < SEEN_FOR);
        if !fresh || !PANEL_STATES.contains(&sh.state) {
            return None;
        }
        Some((sh.view?, sh.total, sh.layout))
    })
    .flatten()
}

fn draw_panel(ui: &mut egui::Ui) {
    let Some((view, total, layout)) = panel_view() else {
        return;
    };
    let Some(t) = hud::transform() else {
        return;
    };
    let mut clicks = Vec::new();
    for i in 0..4 {
        let (minus, plus) = layout.buttons(i);
        let down = rules::can_down(&view.stats, &view.limits, i);
        let up = rules::can_up(&view.stats, &view.limits, total, i);
        let range = format!(
            "{} {} to {}",
            rules::STAT_LABELS[i],
            view.limits.lo[i],
            view.limits.hi[i]
        );
        let fill = |on: bool| if on { FILL } else { FILL_OFF };
        if hud::button(ui, t.rect_to_points(minus), "-", fill(down))
            .on_hover_text(&range)
            .clicked()
            && down
        {
            clicks.push(Op::Down(i));
        }
        if hud::button(ui, t.rect_to_points(plus), "+", fill(up))
            .on_hover_text(&range)
            .clicked()
            && up
        {
            clicks.push(Op::Up(i));
        }
    }
    let left = rules::left(&view.stats, total);
    let line = t.rect_to_points(layout.left_line());
    let text = format!("Points left: {left}");
    let color = match left {
        0 => Color32::from_rgb(200, 200, 190),
        l if l > 0 => Color32::from_rgb(120, 230, 120),
        _ => Color32::from_rgb(240, 110, 90),
    };
    let size = (line.height() * 0.7).max(7.0);
    let p = ui.painter();
    p.text(
        line.left_center() + Vec2::new(1.0, 1.0),
        egui::Align2::LEFT_CENTER,
        &text,
        egui::FontId::proportional(size),
        Color32::from_black_alpha(220),
    );
    p.text(
        line.left_center(),
        egui::Align2::LEFT_CENTER,
        &text,
        egui::FontId::proportional(size),
        color,
    );
    if !clicks.is_empty() {
        with(|sh| sh.queue.extend(clicks));
    }
}

// ---------------------------------------------------------------------------

pub struct StatAllocation;

impl Mod for StatAllocation {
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
        let update = at("creator_update").ok_or("pattern creator_update not resolved")?;
        let index = at("creator_hero_index").ok_or("pattern creator_hero_index not resolved")?;
        let recalc = at("hero_recalc_stats").ok_or("pattern hero_recalc_stats not resolved")?;
        if uk_qol_runtime::savehook::party().is_none() {
            return Err("the party (core pattern g_party) wasn't found".into());
        }
        let (data, layout) = read_game_data();
        let (total, custom) = read_settings(cx.settings);
        *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Shared {
            seen: None,
            state: 0,
            view: None,
            queue: Vec::new(),
            total,
            data,
            custom,
            layout,
            logged: None,
        });
        INDEX_ADDR.store(index, Ordering::Relaxed);
        RECALC.store(recalc, Ordering::Relaxed);
        // SAFETY: `update` is the start of Creator::Update (verified
        // pattern); the detour has its signature and ABI. The trampoline is
        // stored before the host enables the hook.
        let tramp = unsafe { cx.hooks.detour(update, creator_update as UpdateFn as usize) }
            .map_err(|e| e.to_string())?;
        ORIG_UPDATE.store(tramp, Ordering::Relaxed);
        Ok(())
    }

    fn on_unload(&mut self) {
        *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        let (total, custom) = read_settings(settings);
        with(|sh| {
            sh.total = total;
            sh.custom = custom;
        });
    }

    fn has_hud(&self) -> bool {
        panel_view().is_some()
    }

    fn hud_anywhere(&self) -> bool {
        true
    }

    fn hud(&mut self, ui: &mut egui::Ui) {
        draw_panel(ui);
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(StatAllocation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(manifest.enabled, "QoL: on by default");
        assert_eq!(manifest.settings.len(), 7);
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 3);
    }

    #[test]
    fn settings() {
        let (total, custom) = read_settings(&defaults());
        assert_eq!(total, 25);
        assert!(custom.iter().all(Option::is_none));
        let mut s = defaults();
        s.insert("elk_limits".into(), "3-8, 4-9, 3-8, 4-9".into());
        s.insert("human_limits".into(), "nonsense".into());
        let (_, custom) = read_settings(&s);
        assert_eq!(custom[2].unwrap().hi, [8, 9, 8, 9]);
        assert!(custom[0].is_none());
    }

    #[test]
    fn custom_limits_win() {
        let mut sh = Shared {
            seen: None,
            state: 0,
            view: None,
            queue: Vec::new(),
            total: 25,
            data: rules::GAME_1_0_7,
            custom: [None; 6],
            layout: LAYOUT_1_0_7,
            logged: None,
        };
        assert_eq!(sh.limits(2, 0).unwrap().lo, [7, 6, 3, 6]);
        sh.custom[2] = rules::parse_limits("1-9, 1-9, 1-9, 1-9");
        assert_eq!(sh.limits(2, 0).unwrap().lo, [1, 1, 1, 1]);
        assert_eq!(sh.limits(0, 0).unwrap().lo, [8, 4, 4, 4]);
        assert!(sh.limits(9, 0).is_none());
    }

    #[test]
    fn layout_beside_the_hero_panel() {
        let l = LAYOUT_1_0_7;
        let (minus, plus) = l.buttons(0);
        // Right of the quick info's stats panel (20 + 160), on the STR row.
        assert!(minus.min.x > 180.0 && plus.min.x > minus.max.x);
        assert!(minus.min.y >= 152.0 && minus.max.y <= 152.0 + 16.0);
        // Rows don't overlap; the points line is under WIS.
        assert!(l.buttons(1).0.min.y >= minus.max.y);
        assert!(l.left_line().min.y >= l.buttons(3).0.max.y);
        // Clear of the class/race list (x 251).
        assert!(l.left_line().max.x <= 251.0 && plus.max.x <= 251.0);
        let Some(dir) = std::env::var_os("UNDERKEEP_DIR") else {
            return;
        };
        let path = std::path::Path::new(&dir).join("base/def_def.txt.rfile");
        let doc = dft::Doc::parse(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(Layout::from_doc(&doc), Some(LAYOUT_1_0_7));
    }
}
