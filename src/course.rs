use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Seek;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub const PROJECT: &str = "course.json";
pub const END: &str = "end";
pub const IMAGE: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "svg", "avif"];
pub const AUDIO: &[&str] = &["mp3", "wav", "m4a", "ogg", "aac"];
pub const VIDEO: &[&str] = &["mp4", "webm", "ogv"];
pub const TRACK: &[&str] = &["vtt"];

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Course {
    pub title: String,
    pub brand: String,
    pub pass: u8,
    pub theme: Theme,
    pub lang: String,
    pub pages: Vec<Page>,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, Default, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Forest,
    Ocean,
    Plum,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Slide,
    Quiz,
    Branch,
    Reveal,
    Hotspots,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub label: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
}

#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captions: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub correct: Vec<usize>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub feedback: String,
}

pub fn atomic(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let mut tmp = NamedTempFile::new_in(path.parent().context("missing destination folder")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    if replace {
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}

fn extension(path: &Path) -> Result<&str> {
    path.extension()
        .and_then(|x| x.to_str())
        .context("file needs an extension")
}

pub fn media_dir(root: &Path) -> Result<PathBuf> {
    let path = root.join("media");
    ensure!(!path.is_symlink(), "media directory may not be a symlink");
    Ok(path)
}

// Copy once into the project so future builds don't depend on the author's original paths.
pub fn import_asset(root: &Path, src: Option<PathBuf>, allowed: &[&str]) -> Result<Option<String>> {
    let Some(src) = src else { return Ok(None) };
    let ext = extension(&src)?.to_ascii_lowercase();
    ensure!(
        allowed.contains(&ext.as_str()),
        "{}: expected one of {}",
        src.display(),
        allowed.join(", ")
    );
    let dir = media_dir(root)?;
    fs::create_dir_all(&dir)?;
    let mut input = File::open(&src).with_context(|| format!("open {}", src.display()))?;
    let mut tmp = NamedTempFile::new_in(&dir)?;
    ensure!(
        io::copy(&mut input, &mut tmp)? > 0,
        "empty file: {}",
        src.display()
    );
    tmp.as_file_mut().rewind()?;
    let mut hash = Sha256::new();
    io::copy(tmp.as_file_mut(), &mut hash)?;
    let name = format!("asset-{:x}.{ext}", hash.finalize());
    tmp.persist(dir.join(&name))?;
    Ok(Some(name))
}

pub fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s != END
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}

impl Page {
    pub fn assets(&self) -> impl Iterator<Item = (&str, &'static [&'static str])> {
        [
            (&self.image, IMAGE),
            (&self.video, VIDEO),
            (&self.audio, AUDIO),
            (&self.captions, TRACK),
        ]
        .into_iter()
        .filter_map(|(v, types)| v.as_deref().map(|s| (s, types)))
    }

    pub fn check(&self) -> Result<()> {
        ensure!(
            valid_id(&self.id),
            "use 1–64 letters (A-Z), digits, _ or - for an ID, excluding 'end'"
        );
        ensure!(!self.title.trim().is_empty(), "missing title");
        ensure!(
            self.image.is_none() || self.video.is_none(),
            "choose either image or video"
        );
        ensure!(
            self.image.is_none() || !self.alt.trim().is_empty(),
            "describe the image with --alt"
        );
        ensure!(
            self.image.is_some() || self.alt.is_empty(),
            "--alt needs an image"
        );
        ensure!(
            self.video.is_some() || self.captions.is_none(),
            "--captions needs a video"
        );
        if let Some(to) = &self.next {
            ensure!(
                self.kind != Kind::Branch,
                "branches use --choice instead of --next"
            );
            ensure!(valid_id(to) || to == END, "invalid destination {to}");
        }
        if self.kind == Kind::Quiz {
            ensure!(
                (2..=12).contains(&self.options.len()),
                "supply 2–12 options"
            );
            let unique: HashSet<_> = self
                .options
                .iter()
                .map(|s| s.trim().to_lowercase())
                .collect();
            ensure!(
                !unique.contains("") && unique.len() == self.options.len(),
                "use distinct, non-empty options"
            );
            ensure!(
                !self.correct.is_empty()
                    && self
                        .correct
                        .iter()
                        .all(|i| (1..=self.options.len()).contains(i))
                    && self.correct.iter().collect::<HashSet<_>>().len() == self.correct.len(),
                "--correct needs unique numbers from 1 to {}",
                self.options.len()
            );
        } else {
            ensure!(
                self.options.is_empty() && self.correct.is_empty() && self.feedback.is_empty(),
                "only quizzes have options, correct answers and feedback"
            );
        }
        match self.kind {
            Kind::Hotspots => ensure!(
                self.image.is_some() && !self.items.is_empty(),
                "hotspots need --image and --spot"
            ),
            Kind::Branch => ensure!(self.items.len() >= 2, "provide at least two choices"),
            Kind::Reveal => ensure!(!self.items.is_empty(), "provide at least one item"),
            _ => ensure!(self.items.is_empty(), "unexpected items"),
        }
        for item in &self.items {
            ensure!(
                !item.label.trim().is_empty() && !item.value.trim().is_empty(),
                "empty item text"
            );
            if self.kind == Kind::Hotspots {
                ensure!(
                    item.point
                        .is_some_and(|p| p.iter().all(|v| (0.0..=100.0).contains(v))),
                    "coordinates must be percentages from 0 to 100"
                );
            } else {
                ensure!(item.point.is_none(), "only hotspots take coordinates");
            }
            if self.kind == Kind::Branch {
                ensure!(
                    valid_id(&item.value) || item.value == END,
                    "invalid destination {}",
                    item.value
                );
            }
        }
        Ok(())
    }
}

impl Course {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join(PROJECT);
        let raw = fs::read_to_string(&path).with_context(|| {
            format!(
                "cannot read {}. Run 'lessonforge new <folder> --title <title>' or use -p <folder>",
                path.display()
            )
        })?;
        let course: Self = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
            .context("parse course.json")?;
        Ok(course)
    }

    pub fn save(&self, root: &Path, replace: bool) -> Result<()> {
        self.check_settings()?;
        let mut data = serde_json::to_vec_pretty(&self)?;
        data.push(b'\n');
        atomic(&root.join(PROJECT), &data, replace).context("save course.json")
    }

    pub fn new_id(&self) -> String {
        let mut n = self.pages.len() + 1;
        loop {
            let id = format!("s{n}");
            if !self.pages.iter().any(|p| p.id == id) {
                return id;
            }
            n += 1;
        }
    }

    fn check_settings(&self) -> Result<()> {
        ensure!(
            !self.title.trim().is_empty() && !self.brand.trim().is_empty(),
            "title and brand must have text"
        );
        ensure!(
            !self
                .title
                .chars()
                .any(|x| x.is_control() || matches!(x, '\u{fffe}' | '\u{ffff}')),
            "invalid character in course title"
        );
        ensure!(self.pass <= 100, "pass mark must be 0–100");
        ensure!(
            !self.lang.is_empty()
                && self
                    .lang
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "use a language code such as en or kn-IN"
        );
        Ok(())
    }

    // Forward edges keep navigation finite and allow an exact progress calculation.
    pub fn check(&self, root: &Path) -> Result<BTreeSet<String>> {
        self.check_settings()?;
        let len = self.pages.len();
        ensure!(
            len > 0,
            "add a page first with 'slide', 'quiz', 'branch', 'reveal', 'hotspots' or 'import'"
        );
        let mut assets = BTreeSet::new();
        let mut index = HashMap::new();
        for (i, p) in self.pages.iter().enumerate() {
            p.check().with_context(|| format!("page {}", p.id))?;
            ensure!(index.insert(&p.id, i).is_none(), "duplicate ID {}", p.id);
            for (name, types) in p.assets() {
                ensure!(
                    name.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                        && types.contains(&extension(Path::new(name))?),
                    "{}: invalid media file name {name}",
                    p.id
                );
                let path = media_dir(root)?.join(name);
                ensure!(
                    !path.is_symlink() && path.is_file() && path.metadata()?.len() > 0,
                    "{}: missing or invalid media file {}",
                    p.id,
                    path.display()
                );
                assets.insert(name.to_owned());
            }
        }
        let mut reachable = vec![false; len + 1];
        let mut ungraded = vec![false; len + 1];
        reachable[0] = true;
        ungraded[0] = true;
        for (i, p) in self.pages.iter().enumerate() {
            ensure!(
                reachable[i],
                "{} cannot be reached. Check earlier choices or --next links",
                p.id
            );
            let mut link = |to: Option<&String>| -> Result<()> {
                let j = match to {
                    None => i + 1,
                    Some(id) if id == END => len,
                    Some(id) => *index
                        .get(id)
                        .with_context(|| format!("{} points to unknown ID '{id}'", p.id))?,
                };
                ensure!(j > i, "{}: targets must be later pages or 'end'", p.id);
                reachable[j] = true;
                ungraded[j] |= ungraded[i] && p.kind != Kind::Quiz;
                Ok(())
            };
            if p.kind == Kind::Branch {
                for choice in &p.items {
                    link(Some(&choice.value))?;
                }
            } else {
                link(p.next.as_ref())?;
            }
        }
        if ungraded[len] && self.pages.iter().any(|p| p.kind == Kind::Quiz) {
            bail!("a path skips every quiz. Route all paths through at least one question");
        }
        Ok(assets)
    }
}
