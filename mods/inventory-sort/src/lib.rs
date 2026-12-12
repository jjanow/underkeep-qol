//! `inventory-sort`: sorts the party inventory with one key press (README,
//! "Mod designs").
//!
//! The game has one party inventory (heroes only hold their equipment) and
//! keeps it grouped by category itself: the inventory panel sorts the
//! entries by (category, sequence number) whenever it rebuilds. The mod
//! renumbers the sequence numbers in its own order (see `sort`), moves the
//! entries into that order and flags the panels to rebuild. Stackable items
//! that ended up in two stacks are merged first, through the game's own
//! remove and add. Saves write the inventory in array order, so the order
//! is kept in the save; nothing goes into a sidecar.
//!
//! The hotkey is read in `on_input` (the `SDL_PollEvent` hook) and the sort
//! runs at the end of that frame in `on_frame` (the `SDL_GL_SwapWindow`
//! hook); both run on the game's main thread. The key is swallowed only when
//! a sort is allowed: in game with no menu or dialog open, in the HUD modes
//! where the party inventory is on screen, and with no mouse press or drag
//! in progress (an item being dragged).
//!
//! The same sort runs from a small "Sort" button the mod draws on the
//! inventory panel's top-right corner (the HUD layout's `inventory_rect`),
//! shown only while a sort is allowed.
//!
//! Pinned items (`pinned`, default bones and the Mortar and Pestle) go
//! first: inside their section when sorting (`pin_place = "section"`), or
//! on top of the whole inventory (`"top"`) through a detour of the game's
//! grid sort comparator (see `pin`), which keeps them there between sorts.

mod game;
mod pin;
mod sort;

use std::time::{Duration, Instant};

use uk_qol_runtime::egui;
use uk_qol_runtime::host::{FrameCtx, LoadCtx, Mod};
use uk_qol_runtime::hud;
use uk_qol_runtime::input::InputEvent;

use game::{Game, Sorted};

pub(crate) const ID: &str = "inventory-sort";
/// The `pinned` setting's default.
const DEFAULT_PINS: &str = "bone, mortar";
/// Hotkey settings (both bound to the same action).
const KEYS: [&str; 2] = ["sort_key", "sort_pad"];
/// Don't log "can't sort" more often than this.
const REFUSE_LOG_EVERY: Duration = Duration::from_secs(2);
/// The Sort button's size in GUI units (the panel's header rows are about
/// 12 units high).
const BUTTON: egui::Vec2 = egui::vec2(24.0, 9.0);

#[derive(Default)]
pub struct InventorySort {
    game: Option<Game>,
    pending: bool,
    merge: bool,
    debug: bool,
    button: bool,
    pins: sort::Pins,
    /// The pins changed: let the panels sort again (next frame).
    repin: bool,
    last_refusal: Option<Instant>,
}

/// The Sort button's rect in GUI space: the inventory panel's top-right
/// corner.
fn button_rect(panel: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(panel.max.x - BUTTON.x - 2.0, panel.min.y + 2.0),
        BUTTON,
    )
}

fn log(msg: &str) {
    uk_qol_runtime::log(&format!("{ID}: {msg}"));
}

/// Logs `msg` and shows `shown` on screen.
fn say(msg: &str, shown: &str) {
    log(msg);
    uk_qol_runtime::toast::show(shown.to_owned());
}

/// The Sort button's tooltip: what the sort does.
const BUTTON_TIP: &str = "Sort the inventory: pinned items first, then inside each of the game's \
                          sections by item type, then value (highest first), then name. Merges \
                          split stacks.";

impl InventorySort {
    fn apply(&mut self, settings: &toml::Table) {
        self.merge = settings
            .get("merge_stacks")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        self.debug = settings
            .get("debug")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        self.button = settings
            .get("hud_button")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let pins = sort::Pins::parse(
            settings
                .get("pinned")
                .and_then(|v| v.as_str())
                .unwrap_or(DEFAULT_PINS),
            sort::Place::parse(
                settings
                    .get("pin_place")
                    .and_then(|v| v.as_str())
                    .unwrap_or("top"),
            ),
        );
        if pins != self.pins {
            self.pins = pins.clone();
            pin::set_pins(pins);
            self.repin = true;
        }
    }

    fn run(&mut self, g: Game) {
        // SAFETY: resolved addresses of this build, on the game thread.
        if let Err(why) = unsafe { g.can_sort() } {
            say(
                &format!("not sorting: {why}"),
                "Inventory not sorted: not now",
            );
            return;
        }
        if self.debug {
            for l in unsafe { g.dump("before") } {
                log(&l);
            }
        }
        // SAFETY: as above; `can_sort` just passed.
        match unsafe { g.sort(self.merge, &self.pins) } {
            Ok(Sorted::AlreadySorted { entries }) => say(
                &format!("already sorted ({entries} entries)"),
                "Inventory already sorted",
            ),
            Ok(Sorted::Sorted { entries, merged }) => say(
                &format!("sorted {entries} entries, merged {merged} duplicate stacks"),
                &match merged {
                    0 => "Inventory sorted".to_owned(),
                    1 => "Inventory sorted, 1 split stack merged".to_owned(),
                    n => format!("Inventory sorted, {n} split stacks merged"),
                },
            ),
            Err(e) => say(
                &format!("sort failed: {e}"),
                "Inventory sort failed (see the log)",
            ),
        }
        if self.debug {
            for l in unsafe { g.dump("after") } {
                log(&l);
            }
        }
    }
}

impl Mod for InventorySort {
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
        let p = |n: &str| {
            cx.patterns
                .get(n)
                .map(|r| cx.base + *r as usize)
                .ok_or(format!("pattern {n} not resolved"))
        };
        let inventory = uk_qol_runtime::savehook::party_inventory()
            .ok_or("the party inventory was not found (core pattern g_party_inventory)")?;
        let compare = p("grid_compare")?;
        pin::PARTY_INVENTORY.store(inventory, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: the target is the comparator's start (verified pattern);
        // the detour has its signature and ABI. The trampoline is stored
        // before the host enables the hook.
        unsafe {
            pin::ORIG_COMPARE.store(
                cx.hooks
                    .detour(compare, pin::compare_entries as pin::CompareFn as usize)
                    .map_err(|e| e.to_string())?,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        self.game = Some(Game {
            inventory,
            hud_mode: p("hud_mode")?,
            gui_ctx: p("gui_ctx")?,
            game_state: p("game_state")?,
            menu_state: p("menu_state")?,
            hud_modal: p("hud_modal")?,
            input_blocked: p("input_blocked")?,
            inventory_add: p("inventory_add")?,
            inventory_remove: p("inventory_remove")?,
        });
        self.pending = false;
        self.pins = sort::Pins::default();
        pin::set_pins(sort::Pins::default());
        self.apply(cx.settings);
        // Sort the panels once with the pins (or without, see on_unload).
        self.repin = true;
        Ok(())
    }

    fn on_unload(&mut self) {
        // The hook is gone: let the panels sort the game's way again.
        if let Some(g) = self.game.take() {
            // SAFETY: resolved addresses of this build; the host unloads on
            // the game thread.
            unsafe { g.mark_changed() };
        }
        self.pending = false;
        self.repin = false;
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        self.apply(settings);
    }

    fn on_frame(&mut self, _cx: &mut FrameCtx) {
        let Some(g) = self.game else { return };
        if std::mem::take(&mut self.repin) {
            // SAFETY: resolved addresses of this build, on the game thread.
            unsafe { g.mark_changed() };
        }
        if std::mem::take(&mut self.pending) {
            self.run(g);
        }
    }

    fn has_hud(&self) -> bool {
        self.button && self.game.is_some()
    }

    fn hud(&mut self, ui: &mut egui::Ui) {
        let Some(g) = self.game else { return };
        // SAFETY: resolved addresses of this build, on the game thread.
        if self.pending || unsafe { g.can_sort_unfocused() }.is_err() {
            return;
        }
        let Some(r) =
            hud::gui_rect("inventory_rect").and_then(|p| hud::rect_to_screen(button_rect(p)))
        else {
            return;
        };
        let b = hud::button(ui, r, "Sort", egui::Color32::from_rgb(70, 62, 52));
        if b.on_hover_text(BUTTON_TIP).clicked() {
            log("Sort button clicked");
            self.pending = true;
        }
    }

    fn on_input(&mut self, ev: &InputEvent) -> bool {
        let Some(g) = self.game else { return false };
        if !KEYS
            .iter()
            .any(|k| uk_qol_runtime::hotkey::pressed(ID, k, ev))
        {
            return false;
        }
        // SAFETY: resolved addresses of this build, on the game thread.
        match unsafe { g.can_sort() } {
            Ok(()) => {
                self.pending = true;
                true
            }
            Err(why) => {
                let now = Instant::now();
                if self
                    .last_refusal
                    .is_none_or(|t| now.duration_since(t) >= REFUSE_LOG_EVERY)
                {
                    self.last_refusal = Some(now);
                    log(&format!("key ignored: {why}"));
                }
                false
            }
        }
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(InventorySort::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile, SettingKind, resolve_pattern};
    use uk_qol_runtime::pattern::Image;

    /// Game 1.0.7 (Steam).
    const BUILD_107: &str = "97d0124cdc079fc206d439935941a959c75ae29fcad4482abe759ca7f1ddbc15";

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        for k in KEYS {
            assert_eq!(manifest.setting(k).unwrap().kind, SettingKind::Key);
        }
        // Not S: the game binds S to "move backward".
        let d = manifest.defaults();
        assert_eq!(d["sort_key"].as_str(), Some("Z"));
        assert_eq!(d["sort_pad"].as_str(), Some(""));
        assert_eq!(d["hud_button"].as_bool(), Some(true));
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 10);
        assert_eq!(d["pinned"].as_str(), Some(DEFAULT_PINS));
        assert_eq!(d["pin_place"].as_str(), Some("top"));
    }

    /// Every character sheet tab (6 Equip, 7 Char, 8 Skills, 9 Quests in
    /// 1.0.7) shows the party inventory, so all four sort; the gamepad's
    /// pick-from-floor (2) and the alchemy panel (10) don't.
    #[test]
    fn sort_modes_cover_every_sheet_tab() {
        for mode in [1, 3, 6, 7, 8, 9] {
            assert!(game::SORT_MODES.contains(&mode), "{mode}");
        }
        for mode in [0, 2, 4, 5, 10, 11] {
            assert!(!game::SORT_MODES.contains(&mode), "{mode}");
        }
    }

    #[test]
    fn button_in_the_panel_corner() {
        let panel = egui::Rect::from_min_size(egui::pos2(3.0, 3.0), egui::vec2(142.0, 257.0));
        let b = button_rect(panel);
        assert!(panel.contains_rect(b));
        assert!(b.max.x > panel.max.x - 4.0 && b.min.y < panel.min.y + 4.0);
    }

    /// With `UNDERKEEP_DIR` set to a 1.0.7 install: every pattern matches
    /// exactly once (the runtime's own scanner) and lands where the static
    /// analysis says. Skipped without the game or on another build.
    #[test]
    fn patterns_resolve_on_107() {
        let Some(dir) = std::env::var_os("UNDERKEEP_DIR") else {
            return;
        };
        let exe = std::path::Path::new(&dir).join("underkeep.exe");
        let Ok(file) = std::fs::read(&exe) else {
            return;
        };
        let bytes = uk_qol_runtime::pe::map_file(&file).unwrap();
        let img = Image::new(&bytes).unwrap();
        let expected = [
            ("hud_mode", 0x442598),
            ("gui_ctx", 0x43eb68),
            ("game_state", 0x43eb50),
            ("menu_state", 0x440780),
            ("hud_modal", 0x4435bc),
            ("input_blocked", 0x545b0),
            ("inventory_add", 0x199d80),
            ("inventory_remove", 0x19a170),
            ("inventory_view", 0x442478),
            ("grid_compare", 0x19a230),
        ];
        let pats = PatternFile::parse(new().patterns()).unwrap();
        for def in &pats.patterns {
            let r = resolve_pattern(&img, def, Some(BUILD_107));
            let want = expected.iter().find(|(n, _)| *n == def.name).map(|e| e.1);
            match (r, want) {
                (Ok(r), Some(w)) => assert_eq!(r.rva, w, "{}", def.name),
                (r, w) => panic!("{}: {r:?}, expected {w:?}", def.name),
            }
        }
    }
}
