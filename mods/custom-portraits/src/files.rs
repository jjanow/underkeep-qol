//! The portrait folder: which files become portraits, their names in the
//! game, and the `hero_faces` entries that offer them at creation.

use std::path::Path;

use uk_qol_runtime::patchtext::PatchText;
use uk_qol_runtime::texture::{self, Image};

/// Prefix of every face and sprite name the mod makes: `qol_portrait_<stem>`.
pub const PREFIX: &str = "qol_portrait_";
/// Suffix of a blink picture (`<stem>_blink.png`) and of the game's blink
/// sprite of a face (`<face>_blink`).
pub const BLINK: &str = "_blink";
/// Stem suffix marking a female face (`<name>_f.png`).
pub const FEMALE: &str = "_f";
/// At most this many portraits are read.
pub const MAX_PORTRAITS: usize = 200;
/// The size of the game's portraits; other sizes are scaled to it.
pub const FACE_SIZE: (u32, u32) = (60, 70);
/// Every race, for a portrait's `race` (enum order).
pub const ALL_RACES: &str = "human dwarf elk horemount raven slugman";

/// One portrait read from the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Portrait {
    /// File stem, lower case (`my_knight`).
    pub stem: String,
    pub female: bool,
    pub image: Image,
    /// `<stem>_blink.png`, if there is one.
    pub blink: Option<Image>,
}

impl Portrait {
    /// The face and sprite name in the game.
    pub fn face(&self) -> String {
        face_name(&self.stem)
    }
}

/// `qol_portrait_<stem>`.
pub fn face_name(stem: &str) -> String {
    format!("{PREFIX}{stem}")
}

/// The stem of a face name made by the mod, or `None` for the game's faces.
pub fn stem_of(face: &str) -> Option<&str> {
    face.strip_prefix(PREFIX).filter(|s| !s.is_empty())
}

/// A file stem usable as a name: ASCII letters, digits, `_` and `-`, at
/// most 48 characters; returned in lower case.
pub fn valid_stem(stem: &str) -> Option<String> {
    let ok = !stem.is_empty()
        && stem.len() <= 48
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    ok.then(|| stem.to_ascii_lowercase())
}

/// What reading the folder gave: the portraits (sorted by stem) and one line
/// per file that was skipped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    pub portraits: Vec<Portrait>,
    pub problems: Vec<String>,
}

/// Reads every `*.png` in `dir` (not `*_blink.png`, which go with their
/// portrait). A missing folder is an empty one.
pub fn read_folder(dir: &Path) -> Folder {
    let mut out = Folder::default();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    let mut files: Vec<(String, std::path::PathBuf)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?.to_owned();
            let stem = name
                .strip_suffix(".png")
                .or(name.strip_suffix(".PNG"))?
                .to_owned();
            Some((stem, p))
        })
        .collect();
    files.sort();
    for (stem, path) in &files {
        if stem.to_ascii_lowercase().ends_with(BLINK) {
            continue;
        }
        let Some(clean) = valid_stem(stem) else {
            out.problems.push(format!(
                "{stem}.png: skipped (use only letters, digits, _ and - in the name)"
            ));
            continue;
        };
        if out.portraits.iter().any(|p| p.stem == clean) {
            out.problems
                .push(format!("{stem}.png: skipped (same name as another file)"));
            continue;
        }
        if out.portraits.len() >= MAX_PORTRAITS {
            out.problems
                .push(format!("{stem}.png: skipped (more than {MAX_PORTRAITS})"));
            continue;
        }
        let image = match texture::load_png(path) {
            Ok(i) => i,
            Err(e) => {
                out.problems.push(format!("{stem}.png: {e}"));
                continue;
            }
        };
        let blink = files
            .iter()
            .find(|(s, _)| s.eq_ignore_ascii_case(&format!("{stem}{BLINK}")))
            .and_then(|(s, p)| match texture::load_png(p) {
                Ok(i) => Some(i),
                Err(e) => {
                    out.problems.push(format!("{s}.png: {e}"));
                    None
                }
            });
        out.portraits.push(Portrait {
            female: clean.ends_with(FEMALE),
            stem: clean,
            image,
            blink,
        });
    }
    out
}

/// The patch adding one `hero_faces` entry per portrait (every race; after
/// the game's faces, so a race's own faces stay first). `None` without
/// portraits.
pub fn patch(portraits: &[Portrait]) -> Option<(String, String)> {
    if portraits.is_empty() {
        return None;
    }
    let mut p = PatchText::new("def/def.txt");
    p.exists("hero_faces");
    for portrait in portraits {
        let mut t = toml::Table::new();
        t.insert("sprite".into(), portrait.face().into());
        t.insert("female".into(), i64::from(portrait.female).into());
        t.insert("race".into(), ALL_RACES.into());
        p.add("hero_faces[]", toml::Value::Table(t));
    }
    Some(("def_custom_portraits.toml".into(), p.text()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_png(path: &Path, w: u32, h: u32) {
        let f = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().unwrap();
        wr.write_image_data(&vec![200u8; (w * h * 4) as usize])
            .unwrap();
    }

    struct TempDir(std::path::PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_the_folder() {
        let dir = TempDir(
            std::env::temp_dir().join(format!("ukqol-portraits-test-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir.0).unwrap();
        write_png(&dir.0.join("Knight.png"), 60, 70);
        write_png(&dir.0.join("Knight_blink.png"), 60, 70);
        write_png(&dir.0.join("witch_f.png"), 120, 140);
        write_png(&dir.0.join("bad name.png"), 60, 70);
        std::fs::write(dir.0.join("broken.png"), b"nope").unwrap();
        std::fs::write(dir.0.join("notes.txt"), b"x").unwrap();
        let f = read_folder(&dir.0);
        let stems: Vec<_> = f.portraits.iter().map(|p| p.stem.as_str()).collect();
        assert_eq!(stems, ["knight", "witch_f"]);
        assert!(f.portraits[0].blink.is_some() && !f.portraits[0].female);
        assert!(f.portraits[1].blink.is_none() && f.portraits[1].female);
        assert_eq!(f.portraits[1].image.width, 120);
        assert_eq!(f.problems.len(), 2, "{:?}", f.problems);
        assert_eq!(read_folder(&dir.0.join("missing")), Folder::default());
    }

    #[test]
    fn names() {
        assert_eq!(valid_stem("My-Knight_2").as_deref(), Some("my-knight_2"));
        assert_eq!(valid_stem("a b"), None);
        assert_eq!(valid_stem(""), None);
        assert_eq!(face_name("x"), "qol_portrait_x");
        assert_eq!(stem_of("qol_portrait_x"), Some("x"));
        assert_eq!(stem_of("face_300"), None);
        assert_eq!(stem_of("qol_portrait_"), None);
    }

    fn portrait(stem: &str, female: bool) -> Portrait {
        Portrait {
            stem: stem.into(),
            female,
            image: Image {
                width: 1,
                height: 1,
                rgba: vec![0; 4],
            },
            blink: None,
        }
    }

    #[test]
    fn patch_adds_faces_for_every_race() {
        assert!(patch(&[]).is_none());
        let (name, text) = patch(&[portrait("a", false), portrait("b_f", true)]).unwrap();
        assert_eq!(name, "def_custom_portraits.toml");
        let p = uk_qol_dft_patch(&text);
        assert_eq!(p.ops.len(), 3);
        // With UNDERKEEP_DIR: applies to the game's def.txt.
        if let Some(docs) = uk_qol_runtime::patchtext::on_install(&[(name, text)]) {
            let d = &docs[0].1;
            uk_qol_runtime::patchtext::assert_value(
                d,
                "hero_faces[sprite=qol_portrait_b_f].female",
                Some(1.into()),
            );
            uk_qol_runtime::patchtext::assert_value(
                d,
                "hero_faces[sprite=qol_portrait_a].race",
                Some(ALL_RACES.into()),
            );
        }
    }

    fn uk_qol_dft_patch(text: &str) -> dft::patch::Patch {
        dft::patch::Patch::parse(text).unwrap()
    }
}
