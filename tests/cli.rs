use std::{fs, io::Read, path::Path, process::Command};
use tempfile::{TempDir, tempdir};
use zip::ZipArchive;

fn execute(dir: &Path, args: &[&str], success: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_lessonforge"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let result = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.success(), success, "{args:?} -> {result}");
    result
}
fn project() -> TempDir {
    let dir = tempdir().unwrap();
    execute(dir.path(), &["new", ".", "--title", "ಪಾಠ & test <1>"], true);
    dir
}
fn run(p: &Path, args: &[&str]) -> String {
    execute(p, args, true)
}
fn reject(p: &Path, args: &[&str]) -> String {
    execute(p, args, false)
}

#[test]
fn import_edit_and_guard_against_overwrite() {
    let d = project();
    let p = d.path();
    reject(p, &["new", "."]);
    reject(p, &["build"]);
    fs::write(
        p.join("notes.md"),
        "\u{feff}# Welcome\nIntro\n## Steps\n- One\n- Two",
    )
    .unwrap();
    run(p, &["import", "notes.md"]);
    run(p, &["slide", "Extra", "--id", "more", "--before", "s2"]);
    reject(p, &["slide", "Not allowed", "--id", "more"]);
    run(p, &["slide", "Revised", "--id", "more", "--replace"]);
    let output = run(p, &["list"]);
    assert!(output.find("Revised").unwrap() < output.find("Steps").unwrap());
    run(p, &["remove", "more"]);
    run(
        p,
        &[
            "set", "--brand", "Studio", "--theme", "plum", "--pass", "60",
        ],
    );
    reject(p, &["set", "--pass", "101"]);
    run(p, &["build", "--format", "web"]);
    let html = fs::read_to_string(p.join("dist/web/index.html")).unwrap();
    assert!(
        html.contains("ಪಾಠ")
            && html.contains("plum")
            && html.contains("- One")
            && !html.contains("Revised")
    );
    assert!(!p.join("dist/scorm.zip").exists());
}

#[test]
fn graded_paths_and_atomic_failure() {
    let d = project();
    let p = d.path();
    run(
        p,
        &[
            "branch", "Choose", "--choice", "A=demo", "--choice", "B=quiz",
        ],
    );
    assert!(reject(p, &["check"]).contains("unknown ID"));
    run(
        p,
        &[
            "reveal",
            "Explore",
            "--item",
            "Hint=Read carefully",
            "--id",
            "demo",
            "--next",
            "end",
        ],
    );
    let before = fs::read(p.join("course.json")).unwrap();
    for bad in ["0", "3", "2,2"] {
        reject(
            p,
            &[
                "quiz",
                "Select",
                "-o",
                "A",
                "-o",
                "B",
                "--correct",
                bad,
                "--id",
                "quiz",
            ],
        );
    }
    assert_eq!(fs::read(p.join("course.json")).unwrap(), before);
    run(
        p,
        &[
            "quiz",
            "Select",
            "-o",
            "A",
            "-o",
            "B",
            "-o",
            "C",
            "--correct",
            "1,3",
            "--id",
            "quiz",
        ],
    );
    assert!(reject(p, &["build"]).contains("skips every quiz"));
    run(
        p,
        &["slide", "Read", "--id", "demo", "--replace", "--next", "s1"],
    );
    assert!(reject(p, &["check"]).contains("later pages"));
    run(
        p,
        &[
            "slide",
            "Read",
            "--id",
            "demo",
            "--replace",
            "--next",
            "quiz",
        ],
    );
    reject(p, &["remove", "quiz"]);
    run(p, &["check"]);
    run(p, &["build", "--format", "scorm"]);
    assert!(!p.join("dist/web").exists());
    let mut zip = ZipArchive::new(fs::File::open(p.join("dist/scorm.zip")).unwrap()).unwrap();
    let mut xml = String::new();
    zip.by_name("imsmanifest.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains("ಪಾಠ &amp; test &lt;1&gt;"));
    assert!(xml.contains("adlcp:scormtype=\"sco\""));
    assert!(zip.by_name("index.html").is_ok());
    assert!(zip.by_name("imscp_rootv1p1p2.xsd").is_ok());
}

#[test]
fn portable_media_and_safe_content() {
    let d = project();
    let p = d.path();
    fs::write(
        p.join("My map.svg"),
        include_bytes!("../examples/trail/media/map.svg"),
    )
    .unwrap();
    let script = "</script><script>alert('test')</script>";
    reject(
        p,
        &[
            "hotspots",
            "Map",
            "--image",
            "My map.svg",
            "--alt",
            "Here",
            "--spot",
            "130,2|A|B",
        ],
    );
    run(
        p,
        &[
            "hotspots",
            script,
            "--image",
            "My map.svg",
            "--alt",
            "Here",
            "--spot",
            "30,2|A|B",
        ],
    );
    fs::remove_file(p.join("My map.svg")).unwrap();
    run(p, &["build"]);
    run(p, &["build", "--format", "single"]);
    let html = fs::read_to_string(p.join("dist/course.html")).unwrap();
    assert!(
        !html.contains(script)
            && html.contains("\\u003c/script>")
            && html.contains("data:image/svg+xml;base64,")
    );
    let mut files = fs::read_dir(p.join("media")).unwrap();
    let media = files.next().unwrap().unwrap().path();
    assert!(files.next().is_none());
    fs::remove_file(media).unwrap();
    assert!(reject(p, &["build"]).contains("missing or invalid media"));
    assert_eq!(
        html,
        fs::read_to_string(p.join("dist/course.html")).unwrap()
    );
}

#[test]
fn demo_from_embedded_assets() {
    let d = tempdir().unwrap();
    let p = d.path();
    run(p, &["demo", "example"]);
    run(p, &["-p", "example", "check"]);
    assert!(p.join("example/dist/web/media/ridge.svg").is_file());
    assert!(p.join("example/dist/scorm.zip").is_file());
    reject(p, &["demo", "example"]);
}

#[test]
fn avoids_broken_routes_and_paths_outside_media() {
    let d = project();
    let p = d.path();
    run(p, &["slide", "First", "--next", "end"]);
    run(p, &["slide", "Unreachable"]);
    assert!(reject(p, &["check"]).contains("cannot be reached"));
    run(p, &["remove", "s2"]);
    let course = p.join("course.json");
    let mut parsed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&course).unwrap()).unwrap();
    parsed["pages"][0]["image"] = "../sensitive.png".into();
    parsed["pages"][0]["alt"] = "A".into();
    fs::write(course, serde_json::to_vec(&parsed).unwrap()).unwrap();
    assert!(reject(p, &["build"]).contains("invalid media file name"));
}
