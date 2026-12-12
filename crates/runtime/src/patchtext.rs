//! Building data patches from a mod's settings ([`crate::host::Mod::settings_patches`]).
//!
//! [`PatchText`] writes a patch file's TOML (the format of
//! [`dft::patch`], CONTRIBUTING "Data patches") with the `toml` crate, so a
//! value from a setting can't break the file. [`on_install`] is for mod
//! tests: it applies patches to the game files of the install named by
//! `UNDERKEEP_DIR`, so a test proves the patch fits the current game data.

/// One patch file being built: the document it changes and its ops in
/// order.
#[derive(Debug, Clone)]
pub struct PatchText {
    file: String,
    ops: Vec<toml::Table>,
}

impl PatchText {
    /// A patch of the document `file` (`def/def_skill.txt`, …).
    pub fn new(file: &str) -> PatchText {
        PatchText {
            file: file.to_owned(),
            ops: Vec::new(),
        }
    }

    fn op(&mut self, verb: &str, path: &str, value: Option<toml::Value>) -> &mut Self {
        let mut t = toml::Table::new();
        t.insert(verb.into(), path.into());
        if let Some(v) = value {
            t.insert("value".into(), v);
        }
        self.ops.push(t);
        self
    }

    /// Fails the patch unless `path` exists.
    pub fn exists(&mut self, path: &str) -> &mut Self {
        self.op("expect", path, None)
    }

    /// Fails the patch unless `path` equals `value`.
    pub fn expect(&mut self, path: &str, value: impl Into<toml::Value>) -> &mut Self {
        self.op("expect", path, Some(value.into()))
    }

    /// Changes an existing value.
    pub fn set(&mut self, path: &str, value: impl Into<toml::Value>) -> &mut Self {
        self.op("set", path, Some(value.into()))
    }

    /// Adds an entry that must not exist yet.
    pub fn add(&mut self, path: &str, value: impl Into<toml::Value>) -> &mut Self {
        self.op("add", path, Some(value.into()))
    }

    /// In the string at `path`, replaces the one occurrence of `find`.
    pub fn replace(&mut self, path: &str, find: &str, with: &str) -> &mut Self {
        self.op("replace", path, Some(with.into()));
        if let Some(t) = self.ops.last_mut() {
            t.insert("find".into(), find.into());
        }
        self
    }

    /// Whether no op was added.
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// The patch file's TOML text.
    pub fn text(&self) -> String {
        let mut root = toml::Table::new();
        root.insert("file".into(), self.file.clone().into());
        root.insert(
            "op".into(),
            toml::Value::Array(self.ops.iter().cloned().map(toml::Value::Table).collect()),
        );
        toml::to_string(&root).expect("a table of strings, ints and tables serializes")
    }
}

/// The `base/` file name of the document `file`: `def/def_skill.txt` is
/// `def_def_skill.txt.rfile`.
pub fn rfile_name(file: &str) -> String {
    format!("{}.rfile", file.replace('/', "_"))
}

/// For tests: applies `patches` ((file name, TOML text) pairs, as
/// [`crate::host::Mod::settings_patches`] returns them), in order, to the
/// documents of the install in `UNDERKEEP_DIR`, and returns each patched
/// document by its `file`. `None` when `UNDERKEEP_DIR` isn't set (the test
/// then checks nothing). Panics, naming the patch, when one doesn't parse
/// or doesn't apply. Reads the install; writes nothing.
pub fn on_install(patches: &[(String, String)]) -> Option<Vec<(String, dft::Doc)>> {
    let dir = std::env::var_os("UNDERKEEP_DIR")?;
    let mut docs: Vec<(String, dft::Doc)> = Vec::new();
    for (name, text) in patches {
        let p = dft::patch::Patch::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let i = match docs.iter().position(|(f, _)| *f == p.file) {
            Some(i) => i,
            None => {
                let path = std::path::Path::new(&dir)
                    .join("base")
                    .join(rfile_name(&p.file));
                let bytes = std::fs::read(&path)
                    .unwrap_or_else(|e| panic!("{name}: {}: {e}", path.display()));
                let doc = dft::Doc::parse(&bytes)
                    .unwrap_or_else(|e| panic!("{name}: {}: {e}", path.display()));
                docs.push((p.file.clone(), doc));
                docs.len() - 1
            }
        };
        p.apply(&mut docs[i].1)
            .unwrap_or_else(|e| panic!("{name} on the install: {e}"));
    }
    Some(docs)
}

/// For tests: checks `doc` with an `expect` patch (`path` equals `value`,
/// or with `None` just exists). Panics with the patch error otherwise.
pub fn assert_value(doc: &dft::Doc, path: &str, value: Option<toml::Value>) {
    let mut p = PatchText::new("test");
    match value {
        Some(v) => p.expect(path, v),
        None => p.exists(path),
    };
    let patch = dft::patch::Patch::parse(&p.text()).expect("an expect patch parses");
    patch
        .apply(&mut doc.clone())
        .unwrap_or_else(|e| panic!("{path}: {e}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_patch_that_parses() {
        let mut p = PatchText::new("def/def_skill.txt");
        p.expect("skills[name=skill_x].cooldown", 2)
            .set("skills[name=skill_x].cooldown", 3)
            .add("a.b", toml::Value::Table(toml::Table::new()))
            .replace("t.k", "say \"1\"\n", "say \"2\"\n")
            .exists("t.k");
        let parsed = dft::patch::Patch::parse(&p.text()).unwrap();
        assert_eq!(parsed.file, "def/def_skill.txt");
        assert_eq!(parsed.ops.len(), 5);
        assert!(matches!(
            &parsed.ops[3],
            dft::patch::Op::Replace { find, value, .. } if find == "say \"1\"\n" && value == "say \"2\"\n"
        ));
        assert!(!p.is_empty() && PatchText::new("x").is_empty());
        assert_eq!(rfile_name("def/def_skill.txt"), "def_def_skill.txt.rfile");
    }
}
