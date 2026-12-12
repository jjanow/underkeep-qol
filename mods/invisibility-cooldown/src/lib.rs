//! `invisibility-cooldown`: TODO (PLAN section 9, backlog.md).

use uk_qol_runtime::host::{LoadCtx, Mod};

const ID: &str = "invisibility-cooldown";

pub struct InvisibilityCooldown;

impl Mod for InvisibilityCooldown {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn on_load(&mut self, _cx: &mut LoadCtx) -> Result<(), String> {
        Ok(())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(InvisibilityCooldown)
}
