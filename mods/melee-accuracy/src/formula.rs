//! The melee hit chance formula: the runtime's formula language
//! ([`uk_qol_runtime::formula`]) with this mod's variables.
//!
//! A formula gives the base hit chance that takes the place of the game's
//! flat 100; the game still adds melee hit bonuses and subtracts evasion.

use uk_qol_runtime::formula;

/// What a formula can read, for one attack.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vars {
    /// Effective Strength (gear and mutations in).
    pub str_: f64,
    /// Effective Dexterity.
    pub dex: f64,
    /// Effective Endurance.
    pub end: f64,
    /// Effective Wisdom.
    pub wis: f64,
    /// The weapon's stat: DEX for weapons that scale with it, else STR.
    pub wstat: f64,
    /// 1 when the attack carries Righteous Strike, else 0.
    pub rs: f64,
}

/// The variable names, in the order of [`Vars::values`].
const NAMES: [&str; 6] = ["STR", "DEX", "END", "WIS", "WSTAT", "RS"];

impl Vars {
    fn values(&self) -> [f64; 6] {
        [self.str_, self.dex, self.end, self.wis, self.wstat, self.rs]
    }
}

/// A parsed melee formula.
#[derive(Debug, Clone, PartialEq)]
pub struct Formula(formula::Formula);

impl Formula {
    /// Parses `text`; the error says what is wrong and where.
    pub fn parse(text: &str) -> Result<Formula, String> {
        formula::Formula::parse(text, &NAMES).map(Formula)
    }

    /// The base hit chance for `v`, rounded; `None` when it isn't a finite
    /// number (a division by zero).
    pub fn eval(&self, v: &Vars) -> Option<i32> {
        self.0.eval(&v.values())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(str_: f64, dex: f64) -> Vars {
        Vars {
            str_,
            dex,
            end: 4.0,
            wis: 3.0,
            wstat: str_,
            rs: 0.0,
        }
    }

    fn ev(f: &str, vars: &Vars) -> Option<i32> {
        Formula::parse(f).unwrap().eval(vars)
    }

    #[test]
    fn ranged_mirror_rounds_at_the_end() {
        let f = "(STR + DEX + 5) / 2 * 9";
        assert_eq!(ev(f, &v(8.0, 7.0)), Some(90));
        assert_eq!(ev(f, &v(8.0, 6.0)), Some(86));
        assert_eq!(ev(f, &v(3.0, 2.0)), Some(45));
        // The player's own notation.
        assert_eq!(ev("(STR+DEX+5) / 2 x 10", &v(8.0, 6.0)), Some(95));
    }

    #[test]
    fn every_variable() {
        let vars = Vars {
            end: 4.0,
            wis: 3.0,
            wstat: 6.0,
            rs: 1.0,
            ..Vars::default()
        };
        assert_eq!(ev("end + Wis + WSTAT x 2 + rs * 10", &vars), Some(29));
        assert_eq!(ev("100 + max(0, WSTAT * 2)", &vars), Some(112));
        assert!(Formula::parse("LUCK * 10").is_err());
    }
}
