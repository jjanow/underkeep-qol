//! `divine-guard`: TODO (PLAN section 9, backlog.md).

use uk_qol_runtime::host::{LoadCtx, Mod};

const ID: &str = "divine-guard";

pub struct DivineGuard;

impl Mod for DivineGuard {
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
    Box::new(DivineGuard)
}
