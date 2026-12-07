//! Turning a template plus a context into a directory on disk.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::{Addon, Context, TemplateManifest};
use crate::render;

/// One file the generator is about to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFile {
    /// Path relative to the project root, already rendered.
    pub path: PathBuf,
    pub contents: Vec<u8>,
    /// Whether the file needs the executable bit on Unix.
    pub executable: bool,
}

/// Everything a generation will do, before it does any of it.
///
/// Building the whole plan first is what makes `--dry-run` honest and keeps a
/// failure from leaving a half-written project behind.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub files: Vec<PlannedFile>,
}

impl Plan {
    /// The directories the plan implies, without duplicates.
    pub fn directories(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self
            .files
            .iter()
            .filter_map(|f| f.path.parent())
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        dirs.sort();
        dirs.dedup();
        dirs
    }

    /// A tree of what will be created, for `--dry-run` and for the preview
    /// shown before anything is written.
    pub fn tree(&self) -> String {
        draw_tree(self.files.iter().map(|f| (f.path.as_path(), None)))
    }
}

/// Draw paths as a tree: directories first, then files, each group in byte
/// order, with an optional note after a file.
///
/// A flat list of forty paths hides the one thing a preview is for - where
/// things land. Twelve files under `src-tauri/` read as a list of twelve
/// strings; as a tree they read as one directory, and a file that landed in
/// the wrong one stands out by its indentation.
pub fn draw_tree<'a>(entries: impl IntoIterator<Item = (&'a Path, Option<&'a str>)>) -> String {
    #[derive(Default)]
    struct Dir<'a> {
        dirs: BTreeMap<String, Dir<'a>>,
        files: BTreeMap<String, Option<&'a str>>,
    }

    fn walk(dir: &Dir, prefix: &str, out: &mut String) {
        let total = dir.dirs.len() + dir.files.len();
        let entries = dir
            .dirs
            .iter()
            .map(|(name, sub)| (name, Some(sub), None))
            .chain(dir.files.iter().map(|(name, note)| (name, None, *note)));
        for (index, (name, sub, note)) in entries.enumerate() {
            let last = index + 1 == total;
            out.push_str(prefix);
            out.push_str(if last { "└── " } else { "├── " });
            out.push_str(name);
            match sub {
                Some(sub) => {
                    out.push_str("/\n");
                    walk(sub, &format!("{prefix}{}", if last { "    " } else { "│   " }), out);
                }
                None => {
                    if let Some(note) = note {
                        out.push_str("  (");
                        out.push_str(note);
                        out.push(')');
                    }
                    out.push('\n');
                }
            }
        }
    }

    let mut root = Dir::default();
    for (path, note) in entries {
        let parts: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let Some((file, dirs)) = parts.split_last() else { continue };
        let mut at = &mut root;
        for dir in dirs {
            at = at.dirs.entry(dir.clone()).or_default();
        }
        at.files.insert(file.clone(), note);
    }

    let mut out = String::new();
    walk(&root, "", &mut out);
    out.pop();
    out
}

/// What went wrong while planning or writing.
#[derive(Debug)]
pub enum GenerateError {
    /// The destination exists and is not empty.
    DestinationNotEmpty(PathBuf),
    /// A form that adds to a repository was pointed at nothing.
    DestinationMissing(PathBuf),
    /// Files the plan would write already exist. Every one of them is named,
    /// so a single run says everything that is in the way.
    WouldOverwrite {
        root: PathBuf,
        paths: Vec<PathBuf>,
        /// What to do instead, when the command knows a way round.
        hint: Option<&'static str>,
    },
    /// The repository already carries a documentation site of another kind;
    /// a second one beside it would be two truths about the same product.
    ForeignSite {
        root: PathBuf,
        marker: &'static str,
    },
    Placeholder {
        file: PathBuf,
        source: render::UnknownPlaceholder,
    },
    /// A path that rendered to somewhere outside the project: absolute, or
    /// climbing out through `..`. A template - or an answer it pasted into a
    /// file name - must not be able to write beside the project.
    OutsideTheProject {
        file: String,
        rendered: String,
    },
    Io(io::Error),
}

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GenerateError::DestinationNotEmpty(p) => {
                write!(f, "`{}` already exists and is not empty", p.display())
            }
            GenerateError::DestinationMissing(p) => {
                write!(f, "`{}` does not exist - this form adds to an existing repository", p.display())
            }
            GenerateError::WouldOverwrite { root, paths, hint: _ } => {
                write!(
                    f,
                    "nothing was written: {} already in `{}`:",
                    if paths.len() == 1 { "this file is" } else { "these files are" },
                    root.display()
                )?;
                for path in paths {
                    write!(f, "\n  {}", path.display().to_string().replace('\\', "/"))?;
                }
                Ok(())
            }
            GenerateError::ForeignSite { root, marker } => {
                write!(f, "nothing was written: `{}` already has a documentation site (`{marker}`)", root.display())
            }
            GenerateError::Placeholder { file, source } => {
                write!(f, "in `{}`: {source}", file.display())
            }
            GenerateError::OutsideTheProject { file, rendered } => {
                write!(f, "`{file}` would be written to `{rendered}`, which is outside the project")
            }
            GenerateError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for GenerateError {}

impl GenerateError {
    /// What gets past the refusal: said under the error, apart from what
    /// went wrong (see `crate::fail`).
    pub fn recipe(&self) -> Option<String> {
        match self {
            GenerateError::DestinationNotEmpty(_) => {
                Some("give the project another name, or another directory with `--path`; `lyrn init` starts one in a directory that has files".to_string())
            }
            GenerateError::DestinationMissing(_) => Some("run it inside the repository it adds to, or name that one with `--path`".to_string()),
            GenerateError::WouldOverwrite { paths, hint, .. } => Some(hint.map(str::to_string).unwrap_or_else(|| {
                if paths.len() == 1 {
                    "move it aside and run again"
                } else {
                    "move them aside and run again"
                }
                .to_string()
            })),
            GenerateError::ForeignSite { .. } => {
                Some("keep the site the repository has, or remove it before adding the line's: one repository, one site".to_string())
            }
            GenerateError::Placeholder { .. } => Some("`lyrn template check` names every placeholder the template uses and what it is given".to_string()),
            GenerateError::OutsideTheProject { .. } => {
                Some("a file's path stays inside the project: fix the template's file name, or the answer it takes".to_string())
            }
            GenerateError::Io(_) => None,
        }
    }
}

impl From<io::Error> for GenerateError {
    fn from(e: io::Error) -> Self {
        GenerateError::Io(e)
    }
}

/// What a template file is made of: text that gets rendered, or bytes that do
/// not. An icon has no placeholders to fill and must not be read as UTF-8.
#[derive(Debug, Clone, Copy)]
pub enum Contents {
    Text(&'static str),
    Binary(&'static [u8]),
}

/// A template file as it lives inside the binary.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// Path relative to the template root, placeholders still in place.
    pub path: &'static str,
    pub contents: Contents,
    pub executable: bool,
    /// The add-on this file belongs to; `None` means the form always writes it.
    ///
    /// A whole file is the cheap case. Where an add-on only contributes a few
    /// lines to a shared file - a dependency, a match arm - the file carries
    /// `{{#addon}}` sections instead, so the template stays readable rather
    /// than turning into nested conditions.
    pub addon: Option<Addon>,
}

/// What a template file is made of, owned: the generator's input whichever
/// template it came from - built in, a directory, a checkout of a tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Text(String),
    Binary(Vec<u8>),
}

/// A template file as the generator reads it.
///
/// Built-in forms are a table of `SourceFile`s borrowed from the binary; a
/// template from outside is read from disk. Both become this, so there is one
/// way from a template to a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateFile {
    /// Path relative to the template root, placeholders still in place.
    pub path: String,
    pub body: Body,
    pub executable: bool,
    /// The add-on this file belongs to; `None` means it is always written.
    pub addon: Option<String>,
}

impl From<SourceFile> for TemplateFile {
    fn from(source: SourceFile) -> Self {
        Self {
            path: source.path.to_string(),
            body: match source.contents {
                Contents::Text(text) => Body::Text(text.to_string()),
                Contents::Binary(bytes) => Body::Binary(bytes.to_vec()),
            },
            executable: source.executable,
            addon: source.addon.map(|a| a.as_str().to_string()),
        }
    }
}

/// The path a rendered template path names, if it stays inside the project:
/// relative, and made only of ordinary names.
pub fn inside_the_project(rendered: &str) -> Option<PathBuf> {
    use std::path::Component;
    let path = PathBuf::from(rendered);
    let ordinary = path.components().all(|c| matches!(c, Component::Normal(_)));
    (ordinary && path.components().next().is_some()).then_some(path)
}

/// Strip the sections whose condition does not hold, and unwrap the ones whose
/// does: `{{#name}} ... {{/name}}` keeps its body when the add-on is enabled,
/// `{{^name}} ... {{/name}}` when it is not.
///
/// The markers live on their own lines and are removed with them, so a kept
/// section leaves no trace of ever having been conditional. The inverted form
/// exists because a file often needs a line either way in slightly different
/// shape - a `lint` script with and without the locale step - and duplicating
/// the whole file to say that would be worse.
pub fn apply_sections(text: &str, enabled: &[String]) -> String {
    decide_sections(text, enabled, |_| true)
}

/// Decide only the sections `decides` picks, and leave the rest - markers and
/// all - as they are.
///
/// Writing a form out as a template is the case: the desktop form carries the
/// spa's files, with sections of the spa's add-ons it can never enable. The
/// export decides those, as the desktop form always does - off - and keeps
/// the desktop's own sections for the template to decide later.
pub fn decide_sections(text: &str, enabled: &[String], decides: impl Fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    // Sections do not nest: an add-on is either on or off, and a section
    // inside a section of another add-on would be a way to express "both",
    // which the manifest says with two flags instead. The name is kept so a
    // stray closing marker cannot end a section it did not open.
    let mut skipping: Option<&str> = None;
    // The section being decided, so its closing marker goes with it; one left
    // for later keeps both of its markers.
    let mut deciding: Option<&str> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        let marker = |prefix: &str| trimmed.strip_prefix(prefix).and_then(|r| r.strip_suffix("}}"));

        if let Some(name) = marker("{{#") {
            if decides(name) {
                deciding = Some(name);
                if !enabled.iter().any(|a| a == name) {
                    skipping = Some(name);
                }
                continue;
            }
        } else if let Some(name) = marker("{{^") {
            if decides(name) {
                deciding = Some(name);
                if enabled.iter().any(|a| a == name) {
                    skipping = Some(name);
                }
                continue;
            }
        } else if let Some(name) = marker("{{/")
            && deciding == Some(name)
        {
            deciding = None;
            if skipping == Some(name) {
                skipping = None;
            }
            continue;
        }
        if skipping.is_some() {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }

    // A file that did not end in a newline should not gain one.
    if !text.ends_with('\n') {
        out.pop();
    }
    out
}

/// Render every source file into a plan, with no add-ons enabled.
pub fn plan(sources: &[TemplateFile], manifest: &TemplateManifest, context: &Context) -> Result<Plan, GenerateError> {
    plan_with(sources, manifest, context, &[])
}

/// Render every source file into a plan, with the given add-ons enabled.
pub fn plan_with(sources: &[TemplateFile], manifest: &TemplateManifest, context: &Context, addons: &[String]) -> Result<Plan, GenerateError> {
    let mut files = Vec::with_capacity(sources.len());

    for source in sources {
        // A file belonging to an add-on that was not asked for is simply not
        // written; nothing downstream has to know it exists.
        if source.addon.as_ref().is_some_and(|required| !addons.contains(required)) {
            continue;
        }

        // A path can carry placeholders too, so `src/{{ name }}.ts` works.
        let rendered_path = render::render(&source.path, context).map_err(|source_err| GenerateError::Placeholder {
            file: PathBuf::from(&source.path),
            source: source_err,
        })?;
        let path = inside_the_project(&rendered_path).ok_or_else(|| GenerateError::OutsideTheProject {
            file: source.path.clone(),
            rendered: rendered_path.clone(),
        })?;

        let verbatim = manifest.verbatim.contains(&source.path);
        let contents = match &source.body {
            Body::Binary(bytes) => bytes.clone(),
            Body::Text(text) if verbatim => text.as_bytes().to_vec(),
            Body::Text(text) => {
                // Sections first: a section that is switched off must not have
                // its placeholders resolved, and may legitimately mention
                // variables that only make sense with that add-on enabled.
                let sectioned = apply_sections(text, addons);
                render::render(&sectioned, context)
                    .map_err(|source_err| GenerateError::Placeholder {
                        file: PathBuf::from(&source.path),
                        source: source_err,
                    })?
                    .into_bytes()
            }
        };

        files.push(PlannedFile {
            path,
            contents,
            executable: source.executable,
        });
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Plan { files })
}

/// A destination is usable when it does not exist, or exists and is empty.
pub fn check_destination(root: &Path) -> Result<(), GenerateError> {
    match fs::read_dir(root) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                Err(GenerateError::DestinationNotEmpty(root.to_path_buf()))
            } else {
                Ok(())
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(GenerateError::Io(e)),
    }
}

/// A destination a form adds to: it exists, carries no site of another kind,
/// and holds none of the files the plan is about to write.
///
/// Checked as a whole before anything is written, so a refusal leaves the
/// repository exactly as it was rather than half-documented.
pub fn check_additions(plan: &Plan, root: &Path, foreign_sites: &[&'static str]) -> Result<(), GenerateError> {
    if !root.is_dir() {
        return Err(GenerateError::DestinationMissing(root.to_path_buf()));
    }
    if let Some(marker) = foreign_sites.iter().find(|m| root.join(m).exists()) {
        return Err(GenerateError::ForeignSite {
            root: root.to_path_buf(),
            marker,
        });
    }
    let taken: Vec<PathBuf> = plan.files.iter().filter(|f| root.join(&f.path).exists()).map(|f| f.path.clone()).collect();
    if taken.is_empty() {
        Ok(())
    } else {
        Err(GenerateError::WouldOverwrite {
            root: root.to_path_buf(),
            paths: taken,
            hint: None,
        })
    }
}

/// Write the plan under `root`.
///
/// Every file is created, never replaced: the checks above say whether the
/// way is clear, and this is what makes an overwrite impossible rather than
/// merely checked for - a file that appeared since is an error, not a loss.
pub fn write(plan: &Plan, root: &Path) -> Result<(), GenerateError> {
    use std::io::Write as _;

    fs::create_dir_all(root)?;
    for dir in plan.directories() {
        fs::create_dir_all(root.join(dir))?;
    }
    for file in &plan.files {
        let target = root.join(&file.path);
        let mut handle = fs::OpenOptions::new().write(true).create_new(true).open(&target)?;
        handle.write_all(&file.contents)?;
        drop(handle);
        set_executable(&target, file.executable)?;
    }
    Ok(())
}

#[cfg(unix)]
pub fn set_executable(path: &Path, executable: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if !executable {
        return Ok(());
    }
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)
}

#[cfg(not(unix))]
pub fn set_executable(_path: &Path, _executable: bool) -> io::Result<()> {
    // Windows has no executable bit; git carries the mode instead.
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        let mut c = Context::new();
        c.set("name", "demo-app");
        c
    }

    fn sources() -> Vec<TemplateFile> {
        vec![
            TemplateFile {
                path: "README.md".into(),
                body: Body::Text("# {{ name }}".into()),
                executable: false,
                addon: None,
            },
            TemplateFile {
                path: "src/main.ts".into(),
                body: Body::Text("export const n = '{{ name }}'".into()),
                executable: false,
                addon: None,
            },
        ]
    }

    #[test]
    fn renders_contents_into_the_plan() {
        let plan = plan(&sources(), &TemplateManifest::default(), &ctx()).unwrap();
        let readme = plan.files.iter().find(|f| f.path == Path::new("README.md")).unwrap();
        assert_eq!(readme.contents, b"# demo-app");
    }

    #[test]
    fn renders_placeholders_in_paths() {
        let sources = [TemplateFile {
            path: "src/{{ name }}.ts".into(),
            body: Body::Text("x".into()),
            executable: false,
            addon: None,
        }];
        let plan = plan(&sources, &TemplateManifest::default(), &ctx()).unwrap();
        assert_eq!(plan.files[0].path, Path::new("src/demo-app.ts"));
    }

    #[test]
    fn a_verbatim_file_keeps_its_braces() {
        let sources = [TemplateFile {
            path: "keep.md".into(),
            body: Body::Text("{{ name }}".into()),
            executable: false,
            addon: None,
        }];
        let manifest = TemplateManifest {
            verbatim: vec!["keep.md".into()],
            ..Default::default()
        };
        let plan = plan(&sources, &manifest, &ctx()).unwrap();
        assert_eq!(plan.files[0].contents, b"{{ name }}");
    }

    #[test]
    fn an_unknown_placeholder_names_the_file_it_is_in() {
        let sources = [TemplateFile {
            path: "bad.md".into(),
            body: Body::Text("{{ nope }}".into()),
            executable: false,
            addon: None,
        }];
        let err = plan(&sources, &TemplateManifest::default(), &ctx()).unwrap_err();
        match err {
            GenerateError::Placeholder { file, source } => {
                assert_eq!(file, Path::new("bad.md"));
                assert_eq!(source.key, "nope");
            }
            other => panic!("expected a placeholder error, got {other:?}"),
        }
    }

    #[test]
    fn the_plan_lists_the_directories_it_needs() {
        let plan = plan(&sources(), &TemplateManifest::default(), &ctx()).unwrap();
        assert_eq!(plan.directories(), vec![PathBuf::from("src")]);
    }

    #[test]
    fn the_tree_puts_directories_before_files() {
        let plan = plan(&sources(), &TemplateManifest::default(), &ctx()).unwrap();
        assert_eq!(plan.tree(), "├── src/\n│   └── main.ts\n└── README.md");
    }

    /// The connector says whether more follows at that level: a `└──` above
    /// a sibling would draw the directory as closed while it still has
    /// entries, and the eye reads the sibling as belonging to the parent.
    #[test]
    fn the_last_entry_of_each_level_closes_it() {
        let paths = [Path::new("a/b/one.txt"), Path::new("a/two.txt"), Path::new("c/three.txt"), Path::new("top.txt")];
        assert_eq!(
            draw_tree(paths.iter().map(|p| (*p, None))),
            "\
├── a/
│   ├── b/
│   │   └── one.txt
│   └── two.txt
├── c/
│   └── three.txt
└── top.txt"
        );
    }

    #[test]
    fn a_note_follows_its_file() {
        let tree = draw_tree([(Path::new("LICENSE"), Some("kept")), (Path::new("README.md"), None)]);
        assert_eq!(tree, "├── LICENSE  (kept)\n└── README.md");
    }

    /// Windows builds paths with backslashes; the tree is drawn from path
    /// components, so neither separator can end up in a name.
    #[test]
    fn the_tree_is_the_same_whatever_the_separator() {
        let native: PathBuf = ["src", "main.ts"].iter().collect();
        assert_eq!(draw_tree([(native.as_path(), None)]), "└── src/\n    └── main.ts");
    }

    #[test]
    fn writes_the_plan_to_disk() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("demo-app");
        let plan = plan(&sources(), &TemplateManifest::default(), &ctx()).unwrap();
        write(&plan, &root).unwrap();
        assert_eq!(fs::read_to_string(root.join("README.md")).unwrap(), "# demo-app");
        assert_eq!(fs::read_to_string(root.join("src/main.ts")).unwrap(), "export const n = 'demo-app'");
    }

    #[test]
    fn a_file_of_an_unrequested_addon_is_not_written() {
        let sources = [TemplateFile {
            path: "secret.rs".into(),
            body: Body::Text("x".into()),
            executable: false,
            addon: Some("keyring".into()),
        }];
        let plan = plan_with(&sources, &TemplateManifest::default(), &ctx(), &[]).unwrap();
        assert!(plan.files.is_empty());
    }

    #[test]
    fn a_file_of_a_requested_addon_is_written() {
        let sources = [TemplateFile {
            path: "secret.rs".into(),
            body: Body::Text("x".into()),
            executable: false,
            addon: Some("keyring".into()),
        }];
        let plan = plan_with(&sources, &TemplateManifest::default(), &ctx(), &["keyring".to_string()]).unwrap();
        assert_eq!(plan.files.len(), 1);
    }

    #[test]
    fn an_addon_asked_for_does_not_bring_in_another() {
        let sources = [TemplateFile {
            path: "update.rs".into(),
            body: Body::Text("x".into()),
            executable: false,
            addon: Some("self-update".into()),
        }];
        let plan = plan_with(&sources, &TemplateManifest::default(), &ctx(), &["keyring".to_string()]).unwrap();
        assert!(plan.files.is_empty(), "keyring dragged in the self-update file");
    }

    #[test]
    fn a_section_of_an_unrequested_addon_is_cut_out() {
        let text = "keep
{{#keyring}}
secret
{{/keyring}}
tail
";
        assert_eq!(
            apply_sections(text, &[]),
            "keep
tail
"
        );
    }

    #[test]
    fn a_section_of_a_requested_addon_is_unwrapped() {
        let text = "keep
{{#keyring}}
secret
{{/keyring}}
tail
";
        // The markers go with their lines: an enabled section leaves no trace
        // of ever having been conditional.
        assert_eq!(
            apply_sections(text, &["keyring".to_string()]),
            "keep
secret
tail
"
        );
    }

    #[test]
    fn sections_of_different_addons_are_decided_separately() {
        let text = "{{#keyring}}
a
{{/keyring}}
{{#self-update}}
b
{{/self-update}}
";
        assert_eq!(
            apply_sections(text, &["self-update".to_string()]),
            "b
"
        );
    }

    #[test]
    fn an_indented_marker_is_still_a_marker() {
        // A section inside an indented block - a match arm, a TOML table -
        // must not depend on sitting at column zero.
        let text = "    {{#keyring}}
    a
    {{/keyring}}
";
        assert_eq!(
            apply_sections(text, &["keyring".to_string()]),
            "    a
"
        );
    }

    #[test]
    fn an_inverted_section_is_kept_when_the_addon_is_off() {
        let text = "a
{{^i18n}}
plain
{{/i18n}}
b
";
        assert_eq!(
            apply_sections(text, &[]),
            "a
plain
b
"
        );
    }

    #[test]
    fn an_inverted_section_is_cut_when_the_addon_is_on() {
        let text = "a
{{^i18n}}
plain
{{/i18n}}
b
";
        assert_eq!(
            apply_sections(text, &["i18n".to_string()]),
            "a
b
"
        );
    }

    #[test]
    fn the_two_forms_of_a_section_are_exclusive() {
        // The pattern a file uses to say "this line either way, in two
        // shapes": exactly one of the pair survives, never both or neither.
        let text = "{{#i18n}}
with
{{/i18n}}
{{^i18n}}
without
{{/i18n}}
";
        assert_eq!(
            apply_sections(text, &["i18n".to_string()]),
            "with
"
        );
        assert_eq!(
            apply_sections(text, &[]),
            "without
"
        );
    }

    #[test]
    fn sections_left_undecided_keep_their_markers() {
        let text = "{{#pwa}}
spa only
{{/pwa}}
{{^pwa}}
without
{{/pwa}}
{{#i18n}}
desktop's own
{{/i18n}}
";
        assert_eq!(
            decide_sections(text, &[], |name| name == "pwa"),
            "without
{{#i18n}}
desktop's own
{{/i18n}}
"
        );
    }

    #[test]
    fn a_file_without_sections_is_untouched() {
        assert_eq!(
            apply_sections(
                "a
b
",
                &["keyring".to_string()]
            ),
            "a
b
"
        );
    }

    #[test]
    fn a_cut_section_leaves_its_placeholders_unresolved() {
        // A switched-off section may mention variables that only exist with
        // that add-on; resolving them would fail the whole generation.
        let sources = [TemplateFile {
            path: "Cargo.toml".into(),
            body: Body::Text(
                "[deps]
{{#keyring}}
keyring = \"{{ nonexistent }}\"
{{/keyring}}
"
                .into(),
            ),
            executable: false,
            addon: None,
        }];
        let plan = plan_with(&sources, &TemplateManifest::default(), &ctx(), &[]).unwrap();
        assert_eq!(
            plan.files[0].contents,
            b"[deps]
"
        );
    }

    #[test]
    fn a_path_that_climbs_out_is_refused() {
        let sources = [TemplateFile {
            path: "{{ name }}".into(),
            body: Body::Text("x".into()),
            executable: false,
            addon: None,
        }];
        for hostile in ["../outside", "a/../../outside", "/etc/outside", ""] {
            let mut c = Context::new();
            c.set("name", hostile);
            let err = plan(&sources, &TemplateManifest::default(), &c).unwrap_err();
            assert!(matches!(err, GenerateError::OutsideTheProject { .. }), "`{hostile}` was accepted: {err}");
        }
    }

    #[test]
    fn a_path_of_ordinary_names_stays_inside() {
        assert_eq!(inside_the_project("src/app/main.rs"), Some(PathBuf::from("src/app/main.rs")));
        assert_eq!(inside_the_project(".github/workflows/ci.yml"), Some(PathBuf::from(".github/workflows/ci.yml")));
    }

    #[test]
    fn a_missing_destination_is_fine() {
        let dir = tempfile::tempdir().unwrap();
        assert!(check_destination(&dir.path().join("not-there")).is_ok());
    }

    #[test]
    fn an_empty_destination_is_fine() {
        let dir = tempfile::tempdir().unwrap();
        assert!(check_destination(dir.path()).is_ok());
    }

    #[test]
    fn a_populated_destination_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("occupied.txt"), "x").unwrap();
        let err = check_destination(dir.path()).unwrap_err();
        assert!(matches!(err, GenerateError::DestinationNotEmpty(_)));
    }

    fn additions() -> Plan {
        Plan {
            files: vec![
                PlannedFile {
                    path: PathBuf::from("docs/package.json"),
                    contents: b"{}".to_vec(),
                    executable: false,
                },
                PlannedFile {
                    path: PathBuf::from(".github/workflows/docs.yml"),
                    contents: b"name: Docs".to_vec(),
                    executable: false,
                },
            ],
        }
    }

    #[test]
    fn additions_need_a_repository_to_add_to() {
        let dir = tempfile::tempdir().unwrap();
        let err = check_additions(&additions(), &dir.path().join("not-there"), &[]).unwrap_err();
        assert!(matches!(err, GenerateError::DestinationMissing(_)));
    }

    #[test]
    fn additions_beside_unrelated_files_are_fine() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("README.md"), "x").unwrap();
        fs::create_dir_all(dir.path().join("docs/adr")).unwrap();
        fs::write(dir.path().join("docs/adr/0001.md"), "x").unwrap();
        assert!(check_additions(&additions(), dir.path(), &[]).is_ok());
    }

    /// Every file in the way is named, not only the first: a refusal that
    /// reports one conflict at a time turns into a loop of runs.
    #[test]
    fn additions_name_every_file_in_the_way() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("docs")).unwrap();
        fs::create_dir_all(dir.path().join(".github/workflows")).unwrap();
        fs::write(dir.path().join("docs/package.json"), "mine").unwrap();
        fs::write(dir.path().join(".github/workflows/docs.yml"), "mine").unwrap();
        let err = check_additions(&additions(), dir.path(), &[]).unwrap_err();
        let GenerateError::WouldOverwrite { paths, .. } = &err else { panic!("{err}") };
        assert_eq!(paths.len(), 2);
        let text = err.to_string();
        assert!(text.contains("docs/package.json") && text.contains(".github/workflows/docs.yml"), "{text}");
    }

    #[test]
    fn a_site_of_another_kind_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("mkdocs.yml"), "site_name: x").unwrap();
        let err = check_additions(&additions(), dir.path(), &["mkdocs.yml"]).unwrap_err();
        assert!(matches!(err, GenerateError::ForeignSite { marker: "mkdocs.yml", .. }));
    }

    /// The check can be skipped or raced; the write cannot. A file present at
    /// the moment of writing stops the write and keeps its contents.
    #[test]
    fn writing_never_replaces_a_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("docs")).unwrap();
        fs::write(dir.path().join("docs/package.json"), "mine").unwrap();
        assert!(write(&additions(), dir.path()).is_err());
        assert_eq!(fs::read_to_string(dir.path().join("docs/package.json")).unwrap(), "mine");
    }

    /// A file where the project's directory would go is not an empty
    /// destination: only a path with nothing at it is.
    #[test]
    fn a_file_in_place_of_the_destination_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("demo-app");
        fs::write(&file, "mine").unwrap();
        assert!(matches!(check_destination(&file), Err(GenerateError::Io(_))));
        assert!(check_destination(&dir.path().join("nothing-here")).is_ok());
        assert!(matches!(check_destination(dir.path()), Err(GenerateError::DestinationNotEmpty(_))));
    }

    /// A refusal says what gets past it: the way round a command knows, or
    /// moving aside what is in the way - it, or them.
    #[test]
    fn every_refusal_but_a_failed_disk_says_what_to_do() {
        let root = PathBuf::from("demo-app");
        let in_the_way = |paths: &[&str], hint| GenerateError::WouldOverwrite {
            root: root.clone(),
            paths: paths.iter().map(PathBuf::from).collect(),
            hint,
        };
        assert_eq!(in_the_way(&["a"], None).recipe().as_deref(), Some("move it aside and run again"));
        assert_eq!(in_the_way(&["a", "b"], None).recipe().as_deref(), Some("move them aside and run again"));
        assert_eq!(in_the_way(&["a"], Some("run `lyrn upgrade`")).recipe().as_deref(), Some("run `lyrn upgrade`"));
        let not_empty = GenerateError::DestinationNotEmpty(root.clone()).recipe().unwrap();
        assert!(not_empty.contains("--path") && not_empty.contains("lyrn init"), "{not_empty}");
        assert_eq!(GenerateError::Io(io::Error::other("disk full")).recipe(), None);
    }
}
