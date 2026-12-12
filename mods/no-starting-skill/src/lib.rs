//! `no-starting-skill`: finish a new hero on the character creation screen
//! with the starting skill point unspent (backlog.md section 9,
//! research.md "no-starting-skill").
//!
//! The creator's last step, "Choose Starting Skill", enables its Next button
//! only when the hero's skill points (Hero+0x290, 1 for a new hero) are 0:
//! `setz r8b` on that comparison is the button's "enabled" argument. The mod
//! turns it into `mov r8b, 1; nop`, so Next is always enabled. The hero is
//! then created with the point unspent and spends it later in the skill
//! panel, like the points of a level-up; nothing else in the game checks it.
//! Turning the mod off restores the four bytes.

use uk_qol_runtime::host::{LoadCtx, Mod};

const ID: &str = "no-starting-skill";

/// `setz r8b`, expected at the patch site.
const SETZ_R8B: [u8; 4] = [0x41, 0x0F, 0x94, 0xC0];
/// `mov r8b, 1; nop`: the same length, "enabled" always.
const MOV_R8B_1: [u8; 4] = [0x41, 0xB0, 0x01, 0x90];

pub struct NoStartingSkill;

impl Mod for NoStartingSkill {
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
        let rva = *cx
            .patterns
            .get("next_enabled")
            .ok_or("pattern next_enabled not resolved")?;
        let at = rva as usize;
        let code = cx.image.bytes.get(at..at + SETZ_R8B.len());
        if code != Some(&SETZ_R8B[..]) {
            return Err(format!(
                "unexpected code at the Next button check (rva {rva:#x}: {code:02x?}, expected setz r8b)"
            ));
        }
        // SAFETY: `rva` is a resolved, verified 4-byte `setz r8b` in the
        // exe's code, replaced by an instruction of the same length. Mods
        // load while the game waits at its first winmm call, before the
        // creator can run.
        unsafe { cx.hooks.patch(cx.base + at, &MOV_R8B_1) }.map_err(|e| e.to_string())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(NoStartingSkill)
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
        assert!(manifest.settings.is_empty());
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 1);
    }

    #[test]
    fn patch_keeps_the_length() {
        assert_eq!(SETZ_R8B.len(), MOV_R8B_1.len());
    }
}
