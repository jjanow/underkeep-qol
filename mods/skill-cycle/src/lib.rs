//! `skill-cycle`: the mouse wheel over a hero's skill slot switches to their
//! next or previous skill (README, "Mod designs").
//!
//! The game keeps each hero's selected skill as a pair at Hero+0x288 (see
//! [`cycle`]). Its skill picker (right-click on the slot) has no setter: on
//! a pick it writes the pair directly and plays "ui_slot_selected"; the
//! slot icon, CanCastSkill and the cast read the pair when they run. The
//! mod does the same: when the wheel turns over a hero's skill slot (the
//! HUD layout's `face_hand_slot_2`, 4, 6, 8) it writes the pair of the
//! next or previous skill the picker would offer (learned active class
//! skills, then the skills of equipped items) and swallows the wheel. The
//! game itself does nothing with the wheel there.
//!
//! It is allowed exactly when the game lets that slot open its picker (the
//! slot function 0x14021eae0): the hero-action gate passes, or the HUD
//! takes input (no console, menu or dialog, a HUD mode with the portraits),
//! and no target selection or skill panel is up. That also keeps it out of
//! `extra-skill-slots`' swap of the pair while a target is picked.
//!
//! Nothing is kept: the selected skill is the game's own field, saved as
//! the game saves it.

mod cycle;

use uk_qol_runtime::host::{FrameCtx, LoadCtx, Mod};
use uk_qol_runtime::hud;
use uk_qol_runtime::input::InputEvent;
use uk_qol_runtime::savehook;

const ID: &str = "skill-cycle";

// Hero fields (1.0.7, as in extra-skill-slots' `game`).
const H_EQUIP: usize = 0x210;
const H_SKILL_COUNT: usize = 0x278;
const H_SKILLS: usize = 0x280;
const H_SELECTED_SKILL: usize = 0x288;
const SKILL_STATE_SIZE: usize = 0x18;
const SS_LEVEL: usize = 0x0c;
/// SkillDef: non-zero for a passive skill.
const DEF_PASSIVE: usize = 0x5b4;
/// Item: non-zero if the item has a skill.
const ITEM_HAS_SKILL: usize = 0x5a0;
/// Equipment slots whose items' skills the picker offers (not the stowed
/// weapon set).
const EQUIP_SLOTS: i32 = 11;
const MAX_SKILLS: i32 = 256;
/// The heroes in the party array.
const HEROES: usize = 4;

/// HUD modes in which the slot opens the picker without the hero-action
/// gate (the slot function's own check): 1 to 3 plain HUD and gamepad
/// cursors, 6 to 9 the character sheet tabs, 10 alchemy.
const PICKER_MODES: &[i32] = &[1, 2, 3, 6, 7, 8, 9, 10];
/// The game state while playing.
const PLAYING: i32 = 4;
/// What the game's own controls pass to the hero-action gate.
const GATE_HERO_ACTION: i32 = 2;

fn log(msg: &str) {
    uk_qol_runtime::log(&format!("{ID}: {msg}"));
}

/// Resolved addresses (absolute).
#[derive(Debug, Clone, Copy)]
struct Game {
    can_queue: usize,
    input_blocked: usize,
    hud_modal: usize,
    sound: Option<usize>,
}

impl Game {
    /// Whether the game would open this slot's skill picker now.
    ///
    /// # Safety
    /// Game thread only; resolved addresses of this build.
    unsafe fn allowed(&self) -> bool {
        let st = hud::state();
        if st.game_state != Some(PLAYING) || st.interaction != Some(0) {
            return false;
        }
        // SAFETY: the resolved functions: `bool (int)`, `bool ()`; a dword.
        unsafe {
            let gate: extern "win64" fn(i32) -> u8 = std::mem::transmute(self.can_queue);
            if gate(GATE_HERO_ACTION) != 0 {
                return true;
            }
            let blocked: extern "win64" fn() -> u8 = std::mem::transmute(self.input_blocked);
            blocked() == 0
                && st.menu == Some(0)
                && std::ptr::read_volatile(self.hud_modal as *const i32) == 0
                && st.hud_mode.is_some_and(|m| PICKER_MODES.contains(&m))
        }
    }

    /// Plays the game's "skill selected" sound.
    ///
    /// # Safety
    /// Game thread only.
    unsafe fn click(&self) {
        if let Some(f) = self.sound {
            // SAFETY: the resolved function, `void ()`.
            let f: extern "win64" fn() = unsafe { std::mem::transmute(f) };
            f();
        }
    }
}

/// # Safety
/// `a` must be readable for `size_of::<T>()` bytes.
unsafe fn rd<T: Copy>(a: usize) -> T {
    // SAFETY: forwarded.
    unsafe { (a as *const T).read_unaligned() }
}

/// The hero's skill state count (0 if implausible) and array.
unsafe fn states(h: usize) -> (i32, usize) {
    // SAFETY: fields of a valid party hero.
    let (n, arr) = unsafe { (rd::<i32>(h + H_SKILL_COUNT), rd::<usize>(h + H_SKILLS)) };
    if arr == 0 || !(0..=MAX_SKILLS).contains(&n) {
        return (0, 0);
    }
    (n, arr)
}

/// The pairs the game's skill picker offers this hero, in its order:
/// learned active class skills, then the skills of equipped items.
///
/// # Safety
/// `h` must be a valid party hero; game thread only.
unsafe fn choices(h: usize) -> Vec<u64> {
    let mut out = Vec::new();
    // SAFETY: the hero's own arrays, bounds-checked; equipped items are
    // live while equipped.
    unsafe {
        let (n, arr) = states(h);
        for i in 0..n {
            let st = arr + i as usize * SKILL_STATE_SIZE;
            let def = rd::<usize>(st);
            if def != 0 && rd::<u8>(def + DEF_PASSIVE) == 0 && rd::<i32>(st + SS_LEVEL) >= 1 {
                out.push(cycle::pair(i, -1));
            }
        }
        for slot in 0..EQUIP_SLOTS {
            let item = rd::<usize>(h + H_EQUIP + slot as usize * 8);
            if item != 0 && rd::<i32>(item + ITEM_HAS_SKILL) != 0 {
                out.push(cycle::pair(-1, slot));
            }
        }
    }
    out
}

#[derive(Default)]
pub struct SkillCycle {
    game: Option<Game>,
    reverse: bool,
    sound: bool,
    /// A switch happened: play the sound next frame.
    click: bool,
}

impl SkillCycle {
    fn apply(&mut self, s: &toml::Table) {
        self.reverse = s
            .get("reverse")
            .and_then(toml::Value::as_bool)
            .unwrap_or(false);
        self.sound = s
            .get("sound")
            .and_then(toml::Value::as_bool)
            .unwrap_or(true);
    }

    /// The wheel turned by `steps` over hero `index`'s skill slot.
    fn wheel(&mut self, g: Game, index: usize, h: usize, steps: i32) {
        // Wheel down (negative steps) is "next" unless reversed.
        let delta = if self.reverse { steps } else { -steps };
        // SAFETY: a valid party hero (from the runtime's party list), on
        // the game thread (the SDL_PollEvent hook), gate passed.
        unsafe {
            let (n, _) = states(h);
            let list = choices(h);
            let at = h + H_SELECTED_SKILL;
            let current = rd::<u64>(at);
            match cycle::next(&list, current, n, delta) {
                Some(p) => {
                    std::ptr::write_unaligned(at as *mut u64, p);
                    let (i, slot) = cycle::split(p);
                    log(&format!(
                        "hero {index}: skill {current:#x} -> {p:#x} (state {i}, item slot {slot}; {} choices)",
                        list.len()
                    ));
                    self.click = self.sound && g.sound.is_some();
                }
                None => log(&format!(
                    "hero {index}: nothing to switch to ({} choices)",
                    list.len()
                )),
            }
        }
    }
}

impl Mod for SkillCycle {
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
        let at = |n: &str| {
            cx.patterns
                .get(n)
                .map(|r| cx.base + *r as usize)
                .ok_or(format!("pattern {n} not resolved"))
        };
        self.game = Some(Game {
            can_queue: at("can_queue_hero_action")?,
            input_blocked: at("input_blocked")?,
            hud_modal: at("hud_modal")?,
            sound: at("slot_selected_sound").ok(),
        });
        self.click = false;
        self.apply(cx.settings);
        Ok(())
    }

    fn on_unload(&mut self) {
        self.game = None;
        self.click = false;
    }

    fn on_settings(&mut self, s: &toml::Table) {
        self.apply(s);
    }

    fn on_input(&mut self, ev: &InputEvent) -> bool {
        let Some(g) = self.game else { return false };
        let InputEvent::Wheel { steps, .. } = *ev else {
            return false;
        };
        let Some(p) = ev.pointer() else { return false };
        let Some(hero) = (0..HEROES)
            .find(|&i| hud::rect(&hud::skill_slot_name(i)).is_some_and(|r| r.contains(p)))
        else {
            return false;
        };
        // SAFETY: game thread (the SDL_PollEvent hook); resolved addresses.
        if !unsafe { g.allowed() } {
            return false;
        }
        let Some(h) = savehook::party_heroes()
            .into_iter()
            .find(|ph| ph.index == hero)
        else {
            return false;
        };
        // Part of a step (smooth wheel, touchpad): swallowed, no switch.
        if steps != 0 {
            self.wheel(g, hero, h.ptr, steps);
        }
        true
    }

    fn on_frame(&mut self, _cx: &mut FrameCtx) {
        if std::mem::take(&mut self.click)
            && let Some(g) = self.game
        {
            // SAFETY: game thread (the frame hook).
            unsafe { g.click() };
        }
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(SkillCycle::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile, resolve_pattern};
    use uk_qol_runtime::pattern::Image;

    /// Game 1.0.7 (Steam).
    const BUILD_107: &str = "97d0124cdc079fc206d439935941a959c75ae29fcad4482abe759ca7f1ddbc15";

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(manifest.enabled, "QoL: on by default");
        let d = manifest.defaults();
        assert_eq!(d["reverse"].as_bool(), Some(false));
        assert_eq!(d["sound"].as_bool(), Some(true));
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 4);
    }

    /// A fake hero: three class skills (one passive, one unlearned) and an
    /// item with a skill in equipment slot 2.
    #[test]
    fn choices_follow_the_picker() {
        let mut hero = vec![0u8; 0x2d0];
        let mut states_buf = vec![0u8; 4 * SKILL_STATE_SIZE];
        let active = vec![0u8; 0x600];
        let mut passive = vec![0u8; 0x600];
        passive[DEF_PASSIVE] = 1;
        let mut item = vec![0u8; 0x600];
        item[ITEM_HAS_SKILL] = 1;
        let plain_item = vec![0u8; 0x600];
        let put =
            |b: &mut [u8], at: usize, v: usize| b[at..at + 8].copy_from_slice(&v.to_le_bytes());
        let put32 =
            |b: &mut [u8], at: usize, v: i32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        // 0 active lv 1, 1 passive lv 1, 2 active lv 0, 3 active lv 2.
        for (i, (def, lv)) in [
            (active.as_ptr(), 1),
            (passive.as_ptr(), 1),
            (active.as_ptr(), 0),
            (active.as_ptr(), 2),
        ]
        .into_iter()
        .enumerate()
        {
            put(&mut states_buf, i * SKILL_STATE_SIZE, def as usize);
            put32(&mut states_buf, i * SKILL_STATE_SIZE + SS_LEVEL, lv);
        }
        put32(&mut hero, H_SKILL_COUNT, 4);
        put(&mut hero, H_SKILLS, states_buf.as_ptr() as usize);
        put(&mut hero, H_EQUIP + 8, plain_item.as_ptr() as usize);
        put(&mut hero, H_EQUIP + 2 * 8, item.as_ptr() as usize);
        // The stowed weapon set (slot 11) isn't offered.
        put(&mut hero, H_EQUIP + 11 * 8, item.as_ptr() as usize);
        // SAFETY: the fake is laid out like the game's.
        let c = unsafe { choices(hero.as_ptr() as usize) };
        assert_eq!(
            c,
            [cycle::pair(0, -1), cycle::pair(3, -1), cycle::pair(-1, 2)]
        );
    }

    /// With `UNDERKEEP_DIR` set to a 1.0.7 install: every pattern matches
    /// exactly once and lands where the static analysis says.
    #[test]
    fn patterns_resolve_on_107() {
        let Some(dir) = std::env::var_os("UNDERKEEP_DIR") else {
            return;
        };
        let Ok(file) = std::fs::read(std::path::Path::new(&dir).join("underkeep.exe")) else {
            return;
        };
        let bytes = uk_qol_runtime::pe::map_file(&file).unwrap();
        let img = Image::new(&bytes).unwrap();
        let expected = [
            ("can_queue_hero_action", 0x141c50),
            ("input_blocked", 0x545b0),
            ("hud_modal", 0x4435bc),
            ("slot_selected_sound", 0x136c20),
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
