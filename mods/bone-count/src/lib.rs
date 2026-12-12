//! `bone-count`: the party's bones under each Blood Mage's portrait
//! (README, "Mod designs").
//!
//! A Blood Mage's spells cost one bone each (any bone in the party
//! inventory; with none left they cost health), but the game shows the
//! bones only as an item in the inventory. Under each portrait the game
//! draws the health bar and a second bar ([`hud::SECOND_BAR_DY`] lower):
//! for a Blood Mage (class 6) that is mana, `Hero+0x104` of `+0xf4`, and
//! with no maximum mana (the usual case) the bar stays empty. The mod
//! writes the party's bone count there (the sum of the type-16 stacks of
//! the party inventory, [`savehook::party_bones`]). If gear gives the
//! Blood Mage mana, the count goes just right of the bar, or nowhere (the
//! `with_mana` setting). It reads the game and changes nothing.

use uk_qol_runtime::egui::{self, Align2, Color32, FontId, Pos2, Vec2};
use uk_qol_runtime::game;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::hotkey;
use uk_qol_runtime::hud;
use uk_qol_runtime::input::InputEvent;
use uk_qol_runtime::savehook;
use uk_qol_runtime::toast;

const ID: &str = "bone-count";
const KEYS: [&str; 2] = ["toggle_key", "toggle_pad"];

// Hero fields (i32), 1.0.5 to 1.0.7.
const HERO_MAX_MANA: usize = 0xf4;
const HERO_HP: usize = 0xfc;
const CLASS_BLOODMAGE: i32 = 6;

const BONE_COLOR: Color32 = Color32::from_rgb(236, 226, 200);
/// At 0 bones the next spell costs health.
const EMPTY_COLOR: Color32 = Color32::from_rgb(255, 120, 110);

/// What a Blood Mage with mana gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WithMana {
    /// The count just right of the second bar.
    Beside,
    /// No count.
    Hide,
}

/// Where the count goes for a Blood Mage, given the second bar's centre and
/// size (GUI space) and whether the bar is in use (max mana > 0): the point
/// and its anchor, or `None`.
pub fn place(
    centre: Pos2,
    bar: Vec2,
    has_mana: bool,
    with_mana: WithMana,
) -> Option<(Pos2, Align2)> {
    match (has_mana, with_mana) {
        (false, _) => Some((centre, Align2::CENTER_CENTER)),
        (true, WithMana::Beside) => Some((
            Pos2::new(centre.x + bar.x / 2.0 + 2.0, centre.y),
            Align2::LEFT_CENTER,
        )),
        (true, WithMana::Hide) => None,
    }
}

/// The text for `n` bones.
pub fn text(n: i32) -> String {
    match n {
        1 => "1 bone".into(),
        n => format!("{} bones", n.max(0)),
    }
}

pub struct BoneCount {
    shown: bool,
    with_mana: WithMana,
    /// Text height in GUI units.
    size: f32,
}

impl Default for BoneCount {
    fn default() -> Self {
        BoneCount {
            shown: true,
            with_mana: WithMana::Beside,
            size: 6.0,
        }
    }
}

impl BoneCount {
    fn apply(&mut self, settings: &toml::Table) {
        self.shown = settings
            .get("shown")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        self.with_mana = match settings.get("with_mana").and_then(|v| v.as_str()) {
            Some("hide") => WithMana::Hide,
            _ => WithMana::Beside,
        };
        self.size = settings
            .get("text_size")
            .and_then(|v| v.as_float())
            .unwrap_or(6.0)
            .clamp(4.0, 10.0) as f32;
    }
}

impl Mod for BoneCount {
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
        if savehook::party_inventory().is_none() {
            return Err(
                "the party inventory was not found (core pattern g_party_inventory)".into(),
            );
        }
        self.apply(cx.settings);
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        self.apply(settings);
    }

    fn on_input(&mut self, ev: &InputEvent) -> bool {
        if !KEYS.iter().any(|k| hotkey::pressed(ID, k, ev)) {
            return false;
        }
        self.shown = !self.shown;
        uk_qol_runtime::bridge::request_setting(ID, "shown", toml::Value::Boolean(self.shown));
        toast::show(if self.shown {
            "Bone count on"
        } else {
            "Bone count off"
        });
        true
    }

    fn has_hud(&self) -> bool {
        self.shown
    }

    fn hud_display_only(&self) -> bool {
        true
    }

    fn hud(&mut self, ui: &mut egui::Ui) {
        let Some(t) = hud::transform() else { return };
        let mages: Vec<_> = savehook::party_heroes()
            .into_iter()
            .filter(|h| h.class == CLASS_BLOODMAGE)
            .collect();
        if mages.is_empty() {
            return;
        }
        let bones = savehook::party_bones();
        let (bar, _) = hud::bar_geometry();
        let font = FontId::proportional((self.size * t.points_per_unit()).max(6.0));
        let color = if bones > 0 { BONE_COLOR } else { EMPTY_COLOR };
        let label = text(bones);
        let p = ui.painter();
        for h in mages {
            // SAFETY: fields of a party hero struct; reads are checked.
            let (hp, max_mana) = unsafe {
                (
                    game::read::<i32>(h.ptr + HERO_HP),
                    game::read::<i32>(h.ptr + HERO_MAX_MANA),
                )
            };
            // A dead hero gets the game's tombstone bar: nothing.
            let (Some(hp), Some(max_mana)) = (hp, max_mana) else {
                continue;
            };
            if hp <= 0 {
                continue;
            }
            let Some(centre) = hud::hero_bar_centre(h.index, 1) else {
                continue;
            };
            if let Some((at, align)) = place(centre, bar, max_mana > 0, self.with_mana) {
                hud::outlined_text(p, t.to_points(at), align, &label, font.clone(), color);
            }
        }
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(BoneCount::default())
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
        assert!(manifest.enabled, "QoL: on by default");
        assert!(
            PatternFile::parse(m.patterns())
                .unwrap()
                .patterns
                .is_empty()
        );
        let mut bc = BoneCount::default();
        bc.apply(&manifest.defaults());
        assert!(bc.shown);
        assert_eq!(bc.with_mana, WithMana::Beside);
        assert_eq!(bc.size, 6.0);
        assert!(m.hud_display_only());
    }

    #[test]
    fn texts() {
        assert_eq!(text(0), "0 bones");
        assert_eq!(text(1), "1 bone");
        assert_eq!(text(124), "124 bones");
        assert_eq!(text(-3), "0 bones");
    }

    #[test]
    fn placement() {
        let c = Pos2::new(526.0, 82.5);
        let bar = Vec2::new(60.0, 3.0);
        assert_eq!(
            place(c, bar, false, WithMana::Hide),
            Some((c, Align2::CENTER_CENTER)),
            "an empty bar always gets the count"
        );
        assert_eq!(
            place(c, bar, true, WithMana::Beside),
            Some((Pos2::new(558.0, 82.5), Align2::LEFT_CENTER))
        );
        assert_eq!(place(c, bar, true, WithMana::Hide), None);
        let mut t = toml::Table::new();
        t.insert("with_mana".into(), toml::Value::String("hide".into()));
        let mut bc = BoneCount::default();
        bc.apply(&t);
        assert_eq!(bc.with_mana, WithMana::Hide);
    }
}
