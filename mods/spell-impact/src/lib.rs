//! `spell-impact`: an explosion where Fireball lands (backlog.md section 9,
//! research.md "spell-impact").
//!
//! Cosmetic, a data patch of `def/def_item.txt`: a projectile's
//! `death_effect` is a particle effect def, and Fireball's
//! (`fx_projectile_fireball_death`) is a burst of 20 small sparks and a red
//! glow. The patch appends particle layers to it, in the shapes the game's
//! own effects use (`fx_smoke_bomb_explosion`): a large additive flash, an
//! orange flame burst of expanding clouds, fast sparks, and optionally dark
//! smoke and the Smoke Bomb's sound. Fireball is the game's only projectile
//! spell with area damage; the other area spells play scheduled effects
//! from `fx/def_fx.txt` and aren't changed.

use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "spell-impact";
const FX: &str = "fx_projectile_fireball_death";

fn table(pairs: &[(&str, toml::Value)]) -> toml::Value {
    toml::Value::Table(
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn pair(a: i64, b: i64) -> toml::Value {
    toml::Value::Array(vec![a.into(), b.into()])
}

/// One particle layer: `generic` with one particle kind.
fn layer(particle: toml::Value, generic: &[(&str, toml::Value)], delay: i64) -> toml::Value {
    let mut g = vec![("particles", toml::Value::Array(vec![particle]))];
    g.extend(generic.iter().cloned());
    table(&[
        ("enabled", 1.into()),
        ("duration", 0.into()),
        ("rate", 0.into()),
        ("delay", delay.into()),
        ("generic", table(&g)),
    ])
}

/// The layers for a size in percent.
fn layers(size: i64, smoke: bool) -> Vec<toml::Value> {
    let k = |n: i64| n * size / 100;
    let mut out = vec![
        // The flash.
        layer(
            table(&[
                ("sprite", "fx_dot_100_soft".into()),
                ("additive", 1.into()),
                ("scale", k(380).into()),
                ("color", "#ffb347".into()),
                ("alpha", 255.into()),
            ]),
            &[
                ("count", 1.into()),
                ("duration", 250.into()),
                ("fade_duration", 250.into()),
                ("spawn_offset", pair(0, 0)),
            ],
            0,
        ),
        // The flame burst.
        layer(
            table(&[
                ("anim", "anim_cloud_expand1".into()),
                ("additive", 1.into()),
                ("color", "#ff6a1f".into()),
                ("alpha", 220.into()),
                ("scale", k(80).into()),
            ]),
            &[
                ("count", 14.into()),
                ("spawn_offset", pair(0, 0)),
                ("spawn_box", pair(k(50), k(30))),
                ("linear_velocity_x", pair(-140, 140)),
                ("linear_velocity_y", pair(-120, -20)),
                ("angle", pair(-45, 45)),
                ("rotation_speed", pair(-40, 40)),
            ],
            0,
        ),
        // Fast sparks, like the game's but more and faster.
        layer(
            table(&[
                ("anim", "anim_torch_spark".into()),
                ("scale", 60.into()),
                ("additive", 1.into()),
                ("color", "#ffa040".into()),
            ]),
            &[
                ("count", pair(15, 25)),
                ("spawn_offset", pair(0, 0)),
                ("spawn_box", pair(0, 0)),
                ("linear_velocity_x", pair(-320, 320)),
                ("linear_velocity_y", pair(-420, -60)),
                ("gravity", (-500).into()),
                ("length_from_velocity", 1000.into()),
                ("angle_from_velocity", 1.into()),
            ],
            0,
        ),
    ];
    if smoke {
        out.push(layer(
            table(&[
                ("anim", "anim_cloud_expand1".into()),
                ("color", "#3a3330".into()),
                ("alpha", 140.into()),
                ("scale", k(70).into()),
            ]),
            &[
                ("count", 8.into()),
                ("duration", pair(500, 1500)),
                ("fade_duration", 500.into()),
                ("spawn_offset", pair(0, 0)),
                ("spawn_box", pair(k(40), k(30))),
                ("linear_velocity_x", pair(-40, 40)),
                ("linear_velocity_y", pair(-30, -10)),
                ("angle", pair(-45, 45)),
                ("rotation_speed", pair(-20, 20)),
            ],
            150,
        ));
    }
    out
}

/// The patch for the settings: (file name, TOML text).
fn patches(settings: &toml::Table) -> Vec<(String, String)> {
    let size = settings
        .get("size")
        .and_then(toml::Value::as_integer)
        .unwrap_or(100)
        .clamp(50, 200);
    let flag = |k: &str, d: bool| settings.get(k).and_then(toml::Value::as_bool).unwrap_or(d);
    let mut p = PatchText::new("def/def_item.txt");
    p.expect("projectile_fireball.death_effect", FX)
        .expect(&format!("{FX}.sounds[0].sound"), "fireball_death");
    for l in layers(size, flag("smoke", true)) {
        p.add(&format!("{FX}.particles[]"), l);
    }
    if flag("sound", false) {
        p.add(
            &format!("{FX}.sounds[]"),
            table(&[("sound", "smoke_bomb_explosion".into())]),
        );
    }
    vec![("def_item.toml".into(), p.text())]
}

pub struct SpellImpact;

impl Mod for SpellImpact {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn settings_patches(&self, settings: &toml::Table) -> Vec<(String, String)> {
        patches(settings)
    }

    fn on_load(&mut self, _cx: &mut LoadCtx) -> Result<(), String> {
        Ok(())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(SpellImpact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    #[test]
    fn manifest_parses_and_is_off() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled);
        for (name, text) in patches(&defaults()) {
            dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        assert_eq!(layers(100, true).len(), 4);
        assert_eq!(layers(100, false).len(), 3);
    }

    /// With `UNDERKEEP_DIR`: the layers land after the game's two, and the
    /// sound after its one.
    #[test]
    fn applies_to_the_install() {
        let mut s = defaults();
        s.insert("sound".into(), true.into());
        s.insert("size".into(), 150.into());
        let Some(docs) = on_install(&patches(&s)) else {
            return;
        };
        let d = &docs[0].1;
        assert_value(
            d,
            &format!("{FX}.particles[2].generic.particles[0].scale"),
            Some(570.into()),
        );
        assert_value(d, &format!("{FX}.particles[5].delay"), Some(150.into()));
        assert_value(
            d,
            &format!("{FX}.sounds[1].sound"),
            Some("smoke_bomb_explosion".into()),
        );
    }
}
