# LessonForge

LessonForge is a Rust command-line tool for building interactive e-learning courses. Turn Markdown and local media into lessons with clickable images, branching decisions and graded questions. Publish a single HTML file, a web folder or a SCORM 1.2 package for a learning management system (LMS).

[Windows x64 (Intel and AMD)](https://github.com/ssathvick/lessonforge/releases/download/v0.1.0/LessonForge-Windows-x64.zip) · [Windows ARM64](https://github.com/ssathvick/lessonforge/releases/download/v0.1.0/LessonForge-Windows-ARM64.zip) · [Download a playable lesson](https://github.com/ssathvick/lessonforge/releases/download/v0.1.0/Reading-a-trail-map.html) · [See the build script](examples/build-course.ps1)

![A learner selecting Pine Lake on the interactive map in the included course](docs/trail-map.png)

## Why use LessonForge?

- **Automate repeated work.** Write a PowerShell script once, then reuse it to create courses for different teams or topics.
- **Review changes in Git.** The course is stored as a readable `course.json` file with a separate media folder. Authors can review edits, compare revisions and restore earlier versions.
- **Catch problems before publishing.** The `check` command flags missing assets, invalid answers, broken branches and unreachable pages.
- **Choose how learners access a course.** Share a self-contained file for offline study, host a web folder, or send scores and completion to a SCORM 1.2 LMS.
- **Keep course files local.** Authoring and standalone playback work without a LessonForge account or a hosted service. Learners only need a browser.

## Install

### Windows portable downloads

Choose the ZIP that matches **Settings → System → About → System type** on your PC.

| Processor | Download |
|---|---|
| x64-based processor (Intel or AMD) | [LessonForge-Windows-x64.zip](https://github.com/ssathvick/lessonforge/releases/download/v0.1.0/LessonForge-Windows-x64.zip) |
| ARM-based processor (such as Snapdragon) | [LessonForge-Windows-ARM64.zip](https://github.com/ssathvick/lessonforge/releases/download/v0.1.0/LessonForge-Windows-ARM64.zip) |

1. Download the matching ZIP above and choose **Extract All**.
2. Open the extracted `LessonForge` folder containing `lessonforge.exe`. Open PowerShell in that folder.
3. Run the commands below. The packaged executable needs no Rust installation.

```powershell
.\lessonforge.exe --version
.\lessonforge.exe --help
```

To try a lesson immediately, open `examples\trail\dist\course.html` in a browser. Choose a trail, inspect three map markers and answer two questions. The [editable course](examples/trail/course.json) contains both routes.

### Build from source on Windows, macOS or Linux

The executable in a Git clone is the Windows ARM64 build. For a ready-to-run Intel or AMD build, use the x64 ZIP above. To compile for your own machine, install Git, a [stable Rust toolchain](https://rustup.rs/) with Cargo and your platform's native build tools. Run the following commands in a terminal.

```sh
git clone https://github.com/ssathvick/lessonforge.git
cd lessonforge
cargo install --path . --locked
lessonforge --version
lessonforge demo my-trail
lessonforge -p my-trail preview
```

If the shell cannot find `lessonforge`, put Cargo's binary directory on your PATH or run the binary directly from `~/.cargo/bin` (Windows uses `%USERPROFILE%\.cargo\bin` by default). In the PowerShell examples below, replace `.\lessonforge.exe` with `lessonforge` for a Cargo installation. On macOS and Linux, use forward slashes in paths.

## Build your first course

Open PowerShell in the folder containing `lessonforge.exe`. Run each line in order. The commands use a fresh folder named `intro`.

```powershell
.\lessonforge.exe new intro --title "Better feedback" --brand "Team Skills" --pass 80
.\lessonforge.exe -p intro slide "Make feedback specific" --body "Describe what you saw, explain the effect and suggest one change."
.\lessonforge.exe -p intro quiz "Which comment is more useful?" --option "Make it better." --option "Add units to the chart so readers can compare values." --correct 2 --feedback "Naming a specific edit gives the author a next step."
.\lessonforge.exe -p intro build
.\lessonforge.exe -p intro preview
```

`-p` selects the project. It defaults to your current folder. `new` creates an editable `course.json` without overwriting an existing project. Use `new` once, then add, replace or remove pages and build again whenever you make changes. `preview` rebuilds the web output and opens it in your default browser.

To try a full course with hotspots and branching, run these commands in the same folder.

```powershell
.\lessonforge.exe demo my-trail
.\lessonforge.exe -p my-trail preview
```

In either Windows ZIP, create a second example from Markdown and commands with `.\examples\build-course.ps1 -Folder workshop`. This script uses the bundled executable. If PowerShell blocks local scripts, use the individual commands in this guide.

## Choose an export

| Command following `.\lessonforge.exe -p intro` | Output in the project |
|---|---|
| `build` | Both the web folder and the SCORM ZIP |
| `build --format single` | `dist\course.html` with the player and all media embedded, up to 100 MiB of source media |
| `build --format web` | `dist\web\index.html` and its media. Keep the folder together. Recommended for large videos |
| `build --format scorm` | `dist\scorm.zip` for a SCORM 1.2 LMS. Upload the ZIP intact |
| `preview` | The web folder, then a local browser preview |

Keep `course.json` and `media\` together as your editable source. Reserve `dist\` for generated output. Builds overwrite the selected outputs. If you remove or replace media, an old copy may remain in `dist\web\media`. For a clean web delivery, build from a fresh copy of the project containing just `course.json` and `media\`. The standalone HTML and SCORM ZIP include only currently referenced assets.

## Author by command

These commands assume the `intro` project above. Run `.\lessonforge.exe --help` to list commands and `.\lessonforge.exe quiz --help` to inspect a specific command.

```powershell
.\lessonforge.exe -p intro list
.\lessonforge.exe -p intro set --title "Better feedback" --theme ocean --brand "Team Skills" --pass 70 --lang en
.\lessonforge.exe -p intro slide "Set the scene" --id scene --label "Practice" --body "Read the draft first." --before s2
.\lessonforge.exe -p intro slide "Set the scene" --id scene --replace --body "Read the draft and pick one change."
.\lessonforge.exe -p intro check
.\lessonforge.exe -p intro remove scene
```

- Page IDs default to `s1`, `s2`, and so on. Set an explicit `--id` for a branch destination or to make automation easier. Use letters A–Z, numbers, hyphens and underscores. The ID `end` is reserved.
- `--before ID` inserts a page. `--id ID --replace` replaces the **entire** page in its current position. Include every setting and asset you want to keep.
- Themes are `forest`, `ocean` and `plum`. `--lang` sets the language tag for content and captions. The navigation controls and system messages are in English.
- Text is displayed literally, including HTML tags. Use blank lines for paragraphs and lines starting with `- ` for bullets. In PowerShell, quote text containing spaces, equals signs or vertical bars. Single quotes preserve dollar signs.
- `check` validates IDs, destinations, reachability, answer numbers, pass mark and referenced media. Builds also run these checks. It is fine for a link to point to a page you have yet to add while authoring.

### Write many slides at once

```powershell
.\lessonforge.exe new workshop-notes --title "Workshop notes"
.\lessonforge.exe -p workshop-notes import .\examples\lesson.md
.\lessonforge.exe -p workshop-notes build --format single
```

Use a UTF-8 text file. Start each slide with `# Heading` or `## Heading`. The text until the next heading becomes the body. Import appends slides each time. The importer supports this small Markdown subset, with paragraphs and bullet lists. Use the media commands for images and video.

### Add interactions

```powershell
.\lessonforge.exe -p intro reveal "Compare comments" --item "Vague=This needs work." --item "Useful=Add units to both axes."
.\lessonforge.exe -p intro quiz "Which two comments suggest a change?" -o "Label the axes." -o "Try harder." -o "Add a title." --correct 1,3 --feedback "The first and third name an edit."
.\lessonforge.exe -p intro hotspots "Explore Pine Lake" --image .\examples\trail\media\map.svg --alt "Map of a lake and lookout" --spot "29,54|Lake|The blue area is water." --spot "56,66|Fork|The trail splits here."
```

Quiz numbers start at **1**. Repeat `--option` (or `-o`) two to twelve times. Use `--correct 2` for a single answer or `--correct 1,3` for an exact set of answers. True/false questions use two options. A hotspot is `x,y|Heading|Explanation` in percentages measured from the left and top. The player also offers a keyboard-accessible list of markers.

### Create a branching scenario

```powershell
.\lessonforge.exe new paths --title "Choose a channel"
.\lessonforge.exe -p paths branch "How will you reply?" --choice "Talk in person=meeting" --choice "Send a note=note"
.\lessonforge.exe -p paths slide "In a meeting" --id meeting --body "Pause for a response." --next review
.\lessonforge.exe -p paths slide "In writing" --id note --body "Name the section you mean."
.\lessonforge.exe -p paths quiz "Should feedback name a specific change?" --id review -o "Yes" -o "No" --correct 1
.\lessonforge.exe -p paths build
```

By default, Continue opens the next page. Use `--next ID` to jump forward or `--next end` to finish. Branches use at least two `--choice "Label=ID"` arguments. All jumps go forward. If the course includes quizzes, every complete route must have at least one. Learners can revisit pages from the outline. Changing a route clears answers on the abandoned portion. Once finished, learners can review that attempt or start over.

### Use your own media

Replace the file paths below with files on your computer. Input paths are relative to the shell's working folder. LessonForge copies the media into the project on import.

```powershell
.\lessonforge.exe -p intro slide "The chart" --image "D:\Training\chart.png" --alt "Bar chart showing review times" --audio "D:\Training\voice.mp3"
.\lessonforge.exe -p intro slide "Watch a demonstration" --video "D:\Training\demo.mp4" --captions "D:\Training\demo.vtt"
.\lessonforge.exe -p intro build
```

Supported extensions include PNG, JPEG, GIF, SVG, WebP, AVIF, MP4, WebM, OGV, MP3, WAV, AAC, M4A, OGG and WebVTT. Playback depends on the browser's codec support. Use trusted, self-contained assets. The tool copies media without transcoding or recording it. Use one image or video per page, plus optional audio.

## Scoring, resume and LMS delivery

- Questions count equally. The percentage is rounded to the nearest whole number. The default pass mark is 80. A course without questions reports completion at the end.
- Browser previews use local browser storage where available. A new build with changed course data starts a fresh attempt. Clear the attempt with **Outline → Start over**. Separate exports and devices can have separate progress.
- SCORM exports contain a single SCO, a root manifest, schema files and the course assets. The player writes the location, suspend data, session time, completion status and final score. It preserves a pass already reported in the current LMS attempt. If you launch the SCORM player outside an LMS, a warning explains why results cannot be reported.
- Test a ZIP in your LMS before assigning it. Very large attempts that exceed the SCORM 1.2 suspend-data limit show a warning. Review the [SCORM runtime reference](https://scorm.com/scorm-explained/technical-scorm/run-time/run-time-reference/) for field definitions and limits.
- These are client-side learning checks. The course file contains its answer key. Use a supervised assessment platform for high-stakes testing.

## Project scope and development

LessonForge is an independent tool. Rust handles authoring, validation, file management and publishing. The browser runs HTML, CSS and JavaScript. It does not import or edit proprietary Storyline or Captivate projects. It has no visual timeline editor or screen recorder.

Use these commands at the repository root to compile a local binary and run the Rust tests and linter. The release build is under `target/release/` by default. On Windows, the optional `.\rebuild.ps1` helper can also refresh the bundled executable. It uses a local toolchain under `%LOCALAPPDATA%\LessonForge\tools` when available, otherwise it uses Cargo on PATH.

```powershell
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

The optional browser test uses Node.js, `playwright-core`, Chrome and `tar`. Run `node tests/player.cjs` from this directory with the Windows executable here, or set the `LESSONFORGE` environment variable to a freshly built binary and pass a browser path as the script's first argument. Browser tests cover local resume, both sample routes, single-file playback, quiz results, media and a simulated SCORM API. A live LMS has not been tested.

The four SCORM 1.2 schemas in `schema\` come from the [SCORM schema distribution](https://scorm.com/scorm-explained/technical-scorm/content-packaging/xml-schema-definition-files/). The reserved XML namespace in `ims_xml.xsd` uses the explicit `xml` prefix for compatibility with strict XML parsers. The manifest references the content packaging and ADL schemas it uses. The optional IMS metadata schema is included for packaging compatibility.
