//! The point-buy rules, without the game: each stat's limits for a race and
//! class, and what a +/- does. Pure, so it is unit tested.

/// STR, DEX, END, WIS: the order of the hero's base stats (Hero+0xb0..+0xbc)
/// and of every `[_; 4]` here.
pub const STATS: [&str; 4] = ["str", "dex", "end", "wis"];
/// Upper-case names for the panel.
pub const STAT_LABELS: [&str; 4] = ["STR", "DEX", "END", "WIS"];

/// Race enum order (Hero+0x90; the game's to-string 0x1400ba830 in 1.0.7).
pub const RACES: [&str; 6] = ["human", "dwarf", "elk", "horemount", "raven", "slugman"];
/// Class enum order (Hero+0x94; 0x1400bb060 in 1.0.7).
pub const CLASSES: [&str; 7] = [
    "warrior",
    "paladin",
    "thief",
    "archer",
    "voidcaller",
    "wizard",
    "bloodmage",
];

/// A race's roll data (`global_params.base_stats_<race>`): each stat's range
/// and its modifier (added to the class range for the class's main stat).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Race {
    pub ranges: [(i32, i32); 4],
    pub mods: [i32; 4],
}

/// A class's main stat (index into [`STATS`]) and its range
/// (`global_params.base_stats_<class>.<stat>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Class {
    pub main: usize,
    pub range: (i32, i32),
}

/// The game's roll data for every race and class, in enum order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameData {
    pub races: [Race; 6],
    pub classes: [Class; 7],
}

/// Game 1.0.7's values (def/def.txt), used when the install's file can't be
/// read.
pub const GAME_1_0_7: GameData = GameData {
    races: [
        Race {
            ranges: [(4, 7), (4, 7), (4, 7), (4, 7)],
            mods: [0, 0, 0, 0],
        },
        Race {
            ranges: [(7, 9), (3, 5), (7, 9), (3, 6)],
            mods: [2, -1, 2, -2],
        },
        Race {
            ranges: [(3, 5), (6, 9), (3, 5), (6, 9)],
            mods: [-1, 2, -2, 2],
        },
        Race {
            ranges: [(8, 11), (1, 3), (6, 9), (2, 4)],
            mods: [4, -3, 1, -3],
        },
        Race {
            ranges: [(3, 6), (6, 8), (3, 6), (5, 8)],
            mods: [-1, 1, -1, 1],
        },
        Race {
            ranges: [(3, 6), (1, 3), (6, 9), (3, 7)],
            mods: [1, -3, 2, 1],
        },
    ],
    classes: [
        Class {
            main: 0,
            range: (8, 10),
        },
        Class {
            main: 0,
            range: (7, 9),
        },
        Class {
            main: 1,
            range: (8, 10),
        },
        Class {
            main: 1,
            range: (8, 10),
        },
        Class {
            main: 3,
            range: (8, 10),
        },
        Class {
            main: 3,
            range: (8, 10),
        },
        Class {
            main: 2,
            range: (8, 10),
        },
    ],
};

/// Each stat's lowest and highest value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub lo: [i32; 4],
    pub hi: [i32; 4],
}

impl GameData {
    /// The game's own limits for a hero of `race` and `class` (enum values):
    /// the race's ranges, but the class's main stat is the class range plus
    /// the race's modifier, as the game rolls it. `None` for an unknown
    /// race or class.
    pub fn limits(&self, race: i32, class: i32) -> Option<Limits> {
        let r = self.races.get(usize::try_from(race).ok()?)?;
        let c = self.classes.get(usize::try_from(class).ok()?)?;
        let mut l = Limits {
            lo: r.ranges.map(|(lo, _)| lo),
            hi: r.ranges.map(|(_, hi)| hi),
        };
        l.lo[c.main] = c.range.0 + r.mods[c.main];
        l.hi[c.main] = c.range.1 + r.mods[c.main];
        Some(l)
    }
}

/// Parses a player's limits for a race: four ranges in STR, DEX, END, WIS
/// order, `"3-8, 4-9, 3-8, 4-9"` (spaces, commas and `STR`-style names
/// between them are ignored). Every value 1 to 30, low <= high. `None` if the
/// text isn't that.
pub fn parse_limits(text: &str) -> Option<Limits> {
    let mut ranges = Vec::new();
    for part in text.split([',', ';']) {
        let part = part
            .trim()
            .trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == ':');
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (a, b) = part.split_once('-')?;
        let lo: i32 = a.trim().parse().ok()?;
        let hi: i32 = b.trim().parse().ok()?;
        if !(1..=30).contains(&lo) || !(1..=30).contains(&hi) || lo > hi {
            return None;
        }
        ranges.push((lo, hi));
    }
    let r: [(i32, i32); 4] = ranges.try_into().ok()?;
    Some(Limits {
        lo: r.map(|(lo, _)| lo),
        hi: r.map(|(_, hi)| hi),
    })
}

/// A change the panel asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// One point more in a stat.
    Up(usize),
    /// One point less in a stat.
    Down(usize),
}

/// The points still to spend: `total` minus the stats' sum (negative when
/// the stats add up to more than the total).
pub fn left(stats: &[i32; 4], total: i32) -> i32 {
    total - stats.iter().sum::<i32>()
}

/// Whether stat `i` can go up: a point is left and it is below its high.
pub fn can_up(stats: &[i32; 4], l: &Limits, total: i32, i: usize) -> bool {
    left(stats, total) > 0 && stats[i] < l.hi[i]
}

/// Whether stat `i` can go down: it is above its low.
pub fn can_down(stats: &[i32; 4], l: &Limits, i: usize) -> bool {
    stats[i] > l.lo[i]
}

/// `stats` after `op`, or `None` if the rules don't allow it.
pub fn apply(stats: &[i32; 4], l: &Limits, total: i32, op: Op) -> Option<[i32; 4]> {
    let mut s = *stats;
    match op {
        Op::Up(i) if i < 4 && can_up(stats, l, total, i) => s[i] += 1,
        Op::Down(i) if i < 4 && can_down(stats, l, i) => s[i] -= 1,
        _ => return None,
    }
    Some(s)
}

// ---------------------------------------------------------------------------
// Reading the game's data

/// A value of a DfT document by a path of names (`["gui", "x_rect"]`).
fn get<'a>(doc: &'a dft::Doc, path: &[&str]) -> Option<&'a dft::Value> {
    let mut entries = &doc.root;
    let mut found = None;
    for (n, name) in path.iter().enumerate() {
        let e = entries.iter().find(|e| match e.key {
            dft::Key::Name(k) => doc.str(k) == *name,
            dft::Key::Index(_) => false,
        })?;
        if n + 1 < path.len() {
            match &e.value {
                dft::Value::Table(t) => entries = t,
                _ => return None,
            }
        } else {
            found = Some(&e.value);
        }
    }
    found
}

/// A number (int or float) as f32.
fn num(v: &dft::Value) -> Option<f32> {
    match *v {
        dft::Value::Int(i) => Some(i as f32),
        dft::Value::Float(bits) => Some(f32::from_bits(bits)),
        _ => None,
    }
}

/// The numbers of a list value (`{ [0] = a, [1] = b, ... }`).
pub fn list(doc: &dft::Doc, path: &[&str]) -> Option<Vec<f32>> {
    match get(doc, path)? {
        dft::Value::Table(t) => t.iter().map(|e| num(&e.value)).collect(),
        _ => None,
    }
}

fn int(doc: &dft::Doc, path: &[&str]) -> Option<i32> {
    match get(doc, path)? {
        dft::Value::Int(i) => Some(*i),
        _ => None,
    }
}

fn pair(doc: &dft::Doc, path: &[&str]) -> Option<(i32, i32)> {
    match list(doc, path)?.as_slice() {
        [a, b] => Some((*a as i32, *b as i32)),
        _ => None,
    }
}

impl GameData {
    /// The roll data from `def/def.txt` (`global_params.base_stats_*`).
    /// `None` if anything is missing or a class has no main stat.
    pub fn from_doc(doc: &dft::Doc) -> Option<GameData> {
        let mut out = GAME_1_0_7;
        for (r, name) in RACES.iter().enumerate() {
            let table = format!("base_stats_{name}");
            for (i, stat) in STATS.iter().enumerate() {
                out.races[r].ranges[i] = pair(doc, &["global_params", &table, stat])?;
                let m = format!("{stat}_mod");
                out.races[r].mods[i] = int(doc, &["global_params", &table, &m])?;
            }
        }
        for (c, name) in CLASSES.iter().enumerate() {
            let table = format!("base_stats_{name}");
            let (main, range) = STATS
                .iter()
                .enumerate()
                .find_map(|(i, stat)| Some((i, pair(doc, &["global_params", &table, stat])?)))?;
            out.classes[c] = Class { main, range };
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_limits() {
        let g = &GAME_1_0_7;
        // Human warrior: STR is the class's 8-10, the rest 4-7.
        let l = g.limits(0, 0).unwrap();
        assert_eq!(l.lo, [8, 4, 4, 4]);
        assert_eq!(l.hi, [10, 7, 7, 7]);
        // Horemount warrior: STR 12-14 (race 8-11 would be worse than the game).
        let l = g.limits(3, 0).unwrap();
        assert_eq!((l.lo[0], l.hi[0]), (12, 14));
        // Dwarf paladin: 7-9 + 2.
        let l = g.limits(1, 1).unwrap();
        assert_eq!((l.lo[0], l.hi[0]), (9, 11));
        // Elk wizard: WIS 8-10 + 2; slugman Blood Mage: END 8-10 + 2.
        assert_eq!(g.limits(2, 5).unwrap().hi[3], 12);
        assert_eq!(g.limits(5, 6).unwrap().lo[2], 10);
        assert!(g.limits(6, 0).is_none() && g.limits(0, 7).is_none());
        assert!(g.limits(-1, 0).is_none());
    }

    #[test]
    fn every_race_and_class_can_spend_25() {
        let g = &GAME_1_0_7;
        for r in 0..6 {
            for c in 0..7 {
                let l = g.limits(r, c).unwrap();
                let lo: i32 = l.lo.iter().sum();
                let hi: i32 = l.hi.iter().sum();
                assert!(
                    lo <= 25 && 25 <= hi,
                    "{} {}: {lo}..{hi}",
                    RACES[r as usize],
                    CLASSES[c as usize]
                );
            }
        }
    }

    #[test]
    fn ups_and_downs() {
        let l = GAME_1_0_7.limits(0, 0).unwrap();
        let s = [9, 5, 5, 6];
        assert_eq!(left(&s, 25), 0);
        assert_eq!(apply(&s, &l, 25, Op::Up(1)), None, "no point left");
        let s = apply(&s, &l, 25, Op::Down(1)).unwrap();
        assert_eq!(s, [9, 4, 5, 6]);
        assert_eq!(left(&s, 25), 1);
        assert_eq!(apply(&s, &l, 25, Op::Down(1)), None, "at the low");
        assert_eq!(apply(&s, &l, 25, Op::Up(0)), Some([10, 4, 5, 6]));
        let s = [10, 4, 5, 5];
        assert_eq!(apply(&s, &l, 25, Op::Up(0)), None, "at the high");
        assert_eq!(apply(&s, &l, 25, Op::Up(3)), Some([10, 4, 5, 6]));
        assert_eq!(apply(&s, &l, 25, Op::Up(4)), None);
        // More than the total: only downs.
        let s = [10, 6, 6, 6];
        assert_eq!(left(&s, 25), -3);
        assert!(!can_up(&s, &l, 25, 1) && can_down(&s, &l, 1));
    }

    #[test]
    fn player_limits() {
        let l = parse_limits("3-8, 4-9, 3-8, 4-9").unwrap();
        assert_eq!(l.lo, [3, 4, 3, 4]);
        assert_eq!(l.hi, [8, 9, 8, 9]);
        let l = parse_limits("STR 3-8, DEX: 4-9; END 3 - 8, WIS 4-9").unwrap();
        assert_eq!(l.hi, [8, 9, 8, 9]);
        assert_eq!(parse_limits(""), None);
        assert_eq!(parse_limits("3-8, 4-9, 3-8"), None);
        assert_eq!(parse_limits("3-8, 4-9, 3-8, 9-4"), None);
        assert_eq!(parse_limits("0-8, 4-9, 3-8, 4-9"), None);
        assert_eq!(parse_limits("3-8, 4-9, 3-8, 4-9, 1-2"), None);
        assert_eq!(parse_limits("a-b, 4-9, 3-8, 4-9"), None);
    }

    #[test]
    fn reads_the_install() {
        let Some(dir) = std::env::var_os("UNDERKEEP_DIR") else {
            return;
        };
        let path = std::path::Path::new(&dir).join("base/def_def.txt.rfile");
        let doc = dft::Doc::parse(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(GameData::from_doc(&doc).unwrap(), GAME_1_0_7);
        assert_eq!(
            list(&doc, &["gui", "hero_quick_info_str_rect"]).unwrap(),
            vec![5.0, 132.0, 150.0, 16.0]
        );
        assert_eq!(
            list(&doc, &["gui", "party_creator_hero_quick_info_position"]).unwrap(),
            vec![20.0, 20.0]
        );
    }
}
