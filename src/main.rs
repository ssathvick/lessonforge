mod course;
mod publish;
use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Parser, Subcommand, ValueEnum};
use course::*;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Parser)]
#[command(
    version,
    about,
    after_help = "Quick start:\n  lessonforge new intro --title \"My course\"\n  lessonforge -p intro slide \"Welcome\" --body \"Let's get started.\"\n  lessonforge -p intro quiz \"Two plus two?\" --option 3 --option 4 --correct 2\n  lessonforge -p intro build\n\nRun lessonforge <command> --help for examples and options."
)]
struct Cli {
    /// Project folder containing course.json
    #[arg(short, long, default_value = ".", global = true)]
    project: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Args, Default)]
struct Settings {
    /// Title shown in the player and the LMS
    #[arg(long)]
    title: Option<String>,
    /// Organization or series name
    #[arg(long)]
    brand: Option<String>,
    /// Passing percentage, from 0 to 100
    #[arg(long)]
    pass: Option<u8>,
    #[arg(long)]
    theme: Option<Theme>,
    /// Language of the content, e.g. en, hi or kn-IN
    #[arg(long)]
    lang: Option<String>,
}

#[derive(Args)]
struct PageArgs {
    /// Heading, question or prompt
    title: String,
    /// Short unique link target. Defaults to s1, s2, ...
    #[arg(long)]
    id: Option<String>,
    /// Body text. Separate paragraphs with blank lines
    #[arg(long, short)]
    body: Option<String>,
    /// Small heading above the title
    #[arg(long)]
    label: Option<String>,
    /// Jump to a later page ID or 'end'
    #[arg(long)]
    next: Option<String>,
    /// Local PNG, JPG, SVG, GIF, AVIF or WebP file
    #[arg(long, requires = "alt", conflicts_with = "video")]
    image: Option<PathBuf>,
    /// Accessible description of the image
    #[arg(long, requires = "image")]
    alt: Option<String>,
    /// Local MP4, WebM or OGV file
    #[arg(long)]
    video: Option<PathBuf>,
    /// Subtitle track in WebVTT format
    #[arg(long, requires = "video")]
    captions: Option<PathBuf>,
    /// Local narration or audio clip
    #[arg(long)]
    audio: Option<PathBuf>,
    /// Replace an entire existing page in place. Requires --id
    #[arg(long, requires = "id", conflicts_with = "before")]
    replace: bool,
    /// Insert before this existing page ID
    #[arg(long)]
    before: Option<String>,
}

#[derive(Copy, Clone, ValueEnum, PartialEq)]
enum Format {
    Web,
    Scorm,
    Single,
    Both,
}

#[derive(Subcommand)]
enum Command {
    /// Create an empty course in a new or existing folder
    #[command(visible_alias = "init")]
    New {
        #[arg(default_value = ".")]
        folder: PathBuf,
        #[command(flatten)]
        options: Settings,
    },
    /// Generate a working sample project, HTML player and SCORM ZIP
    Demo {
        #[arg(default_value = "trail-demo")]
        folder: PathBuf,
    },
    /// Change course title, branding, language, theme or pass mark
    Set {
        #[command(flatten)]
        options: Settings,
    },
    /// Add a lesson page with optional media
    Slide(PageArgs),
    /// Add a single-answer or multiple-answer graded question
    Quiz {
        #[command(flatten)]
        page: PageArgs,
        /// Repeat once per possible answer
        #[arg(long, short = 'o', required = true)]
        option: Vec<String>,
        /// Correct option numbers, starting at 1, e.g. 2 or 1,3
        #[arg(long, required = true, value_delimiter = ',')]
        correct: Vec<usize>,
        /// Explanation shown after submission
        #[arg(long)]
        feedback: Option<String>,
    },
    /// Let the learner choose a path
    Branch {
        #[command(flatten)]
        page: PageArgs,
        /// Repeat "Choice text=target-id" for each path
        #[arg(long, required = true)]
        choice: Vec<String>,
    },
    /// Add expandable panels
    Reveal {
        #[command(flatten)]
        page: PageArgs,
        /// Repeat "Heading=Explanation" for each panel
        #[arg(long, required = true)]
        item: Vec<String>,
    },
    /// Add numbered markers to an image
    Hotspots {
        #[command(flatten)]
        page: PageArgs,
        /// Repeat "X,Y|Heading|Explanation" with percentages from the top left
        #[arg(long, required = true)]
        spot: Vec<String>,
    },
    /// Append slides from a UTF-8 Markdown file. Each # or ## starts a page
    Import { file: PathBuf },
    /// Delete a page by ID, leaving its media files intact
    Remove { id: String },
    /// Print page IDs, types and titles in authoring order
    List,
    /// Check course structure, media and branching paths
    Check,
    /// Build web and SCORM by default, or use --format single for one portable HTML file
    Build {
        #[arg(long, value_enum, default_value = "both")]
        format: Format,
    },
    /// Rebuild the web course and launch it in your default browser
    Preview,
}

fn parse_items(values: Vec<String>, hotspots: bool) -> Result<Vec<Item>> {
    values
        .into_iter()
        .map(|s| {
            let (point, label, value) = if hotspots {
                let (xy, rest) = s
                    .split_once('|')
                    .context("expected X,Y|Heading|Explanation")?;
                let (x, y) = xy.split_once(',').context("expected X,Y coordinates")?;
                let (label, value) = rest
                    .split_once('|')
                    .context("missing hotspot explanation")?;
                (Some([x.trim().parse()?, y.trim().parse()?]), label, value)
            } else {
                let (label, value) = s.split_once('=').context("expected Label=Value")?;
                (None, label, value)
            };
            Ok(Item {
                label: label.trim().into(),
                value: value.trim().into(),
                point,
            })
        })
        .collect()
}

fn add(root: &Path, c: &mut Course, a: PageArgs, mut p: Page) -> Result<()> {
    p.title = a.title;
    p.body = a.body.unwrap_or_default();
    p.label = a.label.unwrap_or_default();
    p.id = a.id.unwrap_or_else(|| c.new_id());
    p.next = a.next;
    let found = c.pages.iter().position(|s| s.id == p.id);
    let pos = if a.replace {
        found.with_context(|| format!("nothing to replace for ID '{}'", p.id))?
    } else {
        ensure!(
            found.is_none(),
            "ID '{}' is in use. Choose another or use --replace",
            p.id
        );
        if let Some(before) = a.before {
            c.pages
                .iter()
                .position(|s| s.id == before)
                .with_context(|| format!("no page with ID '{before}'"))?
        } else {
            c.pages.len()
        }
    };
    p.image = import_asset(root, a.image, IMAGE)?;
    p.alt = a.alt.unwrap_or_default();
    p.video = import_asset(root, a.video, VIDEO)?;
    p.audio = import_asset(root, a.audio, AUDIO)?;
    p.captions = import_asset(root, a.captions, TRACK)?;
    p.check()?;
    let desc = format!("{}  {:?}  {}", p.id, p.kind, p.title);
    if a.replace {
        c.pages[pos] = p;
    } else {
        c.pages.insert(pos, p);
    }
    c.save(root, true)?;
    println!("{desc}");
    Ok(())
}

fn from_markdown(c: &mut Course, text: &str) -> Result<usize> {
    let mut slides: Vec<(String, String)> = vec![];
    for line in text.trim_start_matches('\u{feff}').lines() {
        if let Some(heading) = line.strip_prefix("# ").or_else(|| line.strip_prefix("## ")) {
            ensure!(!heading.trim().is_empty(), "page heading needs text");
            slides.push((heading.trim().into(), String::new()));
        } else if let Some((_, body)) = slides.last_mut() {
            body.push_str(line);
            body.push('\n');
        } else if !line.trim().is_empty() {
            bail!("start with a # or ## heading");
        }
    }
    let count = slides.len();
    ensure!(count > 0, "no # or ## headings found");
    for (title, body) in slides {
        c.pages.push(Page {
            id: c.new_id(),
            title,
            body: body.trim().into(),
            ..Default::default()
        });
    }
    Ok(count)
}

fn initialize(root: &Path, options: Settings, demo: bool) -> Result<()> {
    ensure!(
        !root.join(PROJECT).try_exists()?,
        "{} already contains a course",
        root.display()
    );
    fs::create_dir_all(root)?;
    if demo {
        let media = media_dir(root)?;
        ensure!(
            !root.join("dist").try_exists()? && !media.try_exists()?,
            "use a folder without media or dist for the demo"
        );
        fs::create_dir_all(&media)?;
        for (name, data) in [
            (
                "ridge.svg",
                include_bytes!("../examples/trail/media/ridge.svg").as_slice(),
            ),
            (
                "map.svg",
                include_bytes!("../examples/trail/media/map.svg").as_slice(),
            ),
        ] {
            atomic(&media.join(name), data, false)?;
        }
        let c: Course = serde_json::from_str(include_str!("../examples/trail/course.json"))?;
        c.save(root, false)?;
        publish::build(root, &c, Format::Both)?;
    } else {
        let c = Course {
            title: options.title.unwrap_or_else(|| "My course".into()),
            brand: options.brand.unwrap_or_else(|| "LessonForge".into()),
            pass: options.pass.unwrap_or(80),
            theme: options.theme.unwrap_or_default(),
            lang: options.lang.unwrap_or_else(|| "en".into()),
            pages: vec![],
        };
        c.save(root, false)?;
    }
    println!("Project ready at {}", root.join(PROJECT).display());
    Ok(())
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let root = cli.project.as_path();
    match cli.command {
        Command::New { folder, options } => return initialize(&root.join(folder), options, false),
        Command::Demo { folder } => {
            return initialize(&root.join(folder), Settings::default(), true);
        }
        _ => {}
    }
    let mut c = Course::load(root)?;
    match cli.command {
        Command::New { .. } | Command::Demo { .. } => unreachable!(),
        Command::Set { options: o } => {
            if let Some(x) = o.title {
                c.title = x;
            }
            if let Some(x) = o.brand {
                c.brand = x;
            }
            if let Some(x) = o.pass {
                c.pass = x;
            }
            if let Some(x) = o.theme {
                c.theme = x;
            }
            if let Some(x) = o.lang {
                c.lang = x;
            }
            c.save(root, true)?;
            println!("Updated {}", c.title);
        }
        Command::Slide(page) => add(root, &mut c, page, Page::default())?,
        Command::Quiz {
            page,
            option,
            correct,
            feedback,
        } => add(
            root,
            &mut c,
            page,
            Page {
                kind: Kind::Quiz,
                options: option,
                correct,
                feedback: feedback.unwrap_or_default(),
                ..Default::default()
            },
        )?,
        Command::Reveal { page, item } => add(
            root,
            &mut c,
            page,
            Page {
                kind: Kind::Reveal,
                items: parse_items(item, false)?,
                ..Default::default()
            },
        )?,
        Command::Branch { page, choice } => add(
            root,
            &mut c,
            page,
            Page {
                kind: Kind::Branch,
                items: parse_items(choice, false)?,
                ..Default::default()
            },
        )?,
        Command::Hotspots { page, spot } => add(
            root,
            &mut c,
            page,
            Page {
                kind: Kind::Hotspots,
                items: parse_items(spot, true)?,
                ..Default::default()
            },
        )?,
        Command::Import { file } => {
            let text =
                fs::read_to_string(&file).with_context(|| format!("open {}", file.display()))?;
            let n = from_markdown(&mut c, &text)?;
            c.save(root, true)?;
            println!("Imported {n} slides");
        }
        Command::Remove { id } => {
            let pos = c
                .pages
                .iter()
                .position(|p| p.id == id)
                .context("no such page")?;
            for page in &c.pages {
                ensure!(
                    page.next.as_ref() != Some(&id)
                        && !(page.kind == Kind::Branch && page.items.iter().any(|i| i.value == id)),
                    "{} links to {id}. Change its destination first",
                    page.id
                );
            }
            c.pages.remove(pos);
            c.save(root, true)?;
            println!("Removed {id}");
        }
        Command::List => {
            println!("{} | {} | {}% to pass", c.title, c.brand, c.pass);
            for p in &c.pages {
                println!("{:16} {:10} {}", p.id, format!("{:?}", p.kind), p.title);
            }
        }
        Command::Check => {
            let assets = c.check(root)?;
            println!(
                "Ready to build. {} pages, {} media files.",
                c.pages.len(),
                assets.len()
            );
        }
        Command::Build { format } => publish::build(root, &c, format)?,
        Command::Preview => {
            publish::build(root, &c, Format::Web)?;
            publish::open(root)?;
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}
