use crate::{Format, course::*};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, Write},
    path::Path,
    process::Command,
};
use tempfile::NamedTempFile;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const SCHEMAS: [(&str, &[u8]); 4] = [
    (
        "adlcp_rootv1p2.xsd",
        include_bytes!("../schema/adlcp_rootv1p2.xsd"),
    ),
    ("ims_xml.xsd", include_bytes!("../schema/ims_xml.xsd")),
    (
        "imscp_rootv1p1p2.xsd",
        include_bytes!("../schema/imscp_rootv1p1p2.xsd"),
    ),
    (
        "imsmd_rootv1p2p1.xsd",
        include_bytes!("../schema/imsmd_rootv1p2p1.xsd"),
    ),
];

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn data_url(path: &Path) -> Result<String> {
    let mime = match path.extension().and_then(|x| x.to_str()) {
        Some("svg") => "image/svg+xml",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("avif") => "image/avif",
        Some("webp") => "image/webp",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("m4a") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("wav") => "audio/wav",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("ogv") => "video/ogg",
        Some("vtt") => "text/vtt",
        _ => anyhow::bail!("unknown media type: {}", path.display()),
    };
    Ok(format!(
        "data:{mime};base64,{}",
        STANDARD.encode(fs::read(path)?)
    ))
}

fn html(root: &Path, c: &Course, format: Format, assets: &BTreeSet<String>) -> Result<String> {
    let mut data = serde_json::to_value(c)?;
    // Inline caption tracks for local file previews where cross-origin track loads are blocked.
    let mut bytes = 0;
    for name in assets {
        if format == Format::Single || (format == Format::Web && name.ends_with(".vtt")) {
            let path = media_dir(root)?.join(name);
            bytes += path.metadata()?.len();
            ensure!(
                bytes <= 100 * 1024 * 1024,
                "more than 100 MiB of inline media. Use --format web for large courses"
            );
            data["embedded"][name] = data_url(&path)?.into();
        }
    }
    let json = serde_json::to_string(&data)?.replace('<', "\\u003c");
    let key = format!("{:x}", Sha256::digest(json.as_bytes()));
    // Course text is inert JSON. Substitute it last so it cannot change the template.
    Ok(include_str!("../player/index.html")
        .replace("{{css}}", include_str!("../player/style.css"))
        .replace("{{js}}", include_str!("../player/player.js"))
        .replace("{{key}}", &key[..20])
        .replace(
            "{{mode}}",
            if format == Format::Scorm {
                "scorm"
            } else {
                "web"
            },
        )
        .replace("{{course}}", &json))
}

fn manifest(c: &Course, assets: &BTreeSet<String>) -> String {
    let title = escape(&c.title);
    let id = format!(
        "{:x}",
        Sha256::digest(format!("{}\n{}", c.brand, c.title).as_bytes())
    );
    let files = assets
        .iter()
        .map(|n| format!("      <file href=\"media/{n}\"/>\n"))
        .collect::<String>();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest identifier="LF_{id}" version="1"
 xmlns="http://www.imsproject.org/xsd/imscp_rootv1p1p2"
 xmlns:adlcp="http://www.adlnet.org/xsd/adlcp_rootv1p2"
 xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
 xsi:schemaLocation="http://www.imsproject.org/xsd/imscp_rootv1p1p2 imscp_rootv1p1p2.xsd
 http://www.adlnet.org/xsd/adlcp_rootv1p2 adlcp_rootv1p2.xsd">
  <metadata><schema>ADL SCORM</schema><schemaversion>1.2</schemaversion></metadata>
  <organizations default="course">
    <organization identifier="course">
      <title>{title}</title>
      <item identifier="lesson" identifierref="sco"><title>{title}</title></item>
    </organization>
  </organizations>
  <resources>
    <resource identifier="sco" type="webcontent" adlcp:scormtype="sco" href="index.html">
      <file href="index.html"/>
{files}    </resource>
  </resources>
</manifest>
"#
    )
}

fn folder(path: &Path) -> Result<()> {
    ensure!(
        !path.is_symlink(),
        "refusing to write to symlink {}",
        path.display()
    );
    fs::create_dir_all(path)?;
    Ok(())
}

fn web(root: &Path, c: &Course, dist: &Path, assets: &BTreeSet<String>) -> Result<()> {
    let dir = dist.join("web");
    folder(&dir)?;
    let out = dir.join("media");
    if !assets.is_empty() {
        folder(&out)?;
        for name in assets {
            let src = media_dir(root)?.join(name);
            let mut tmp = NamedTempFile::new_in(&out)?;
            io::copy(&mut File::open(src)?, &mut tmp)?;
            tmp.persist(out.join(name))?;
        }
    }
    let entry = dir.join("index.html");
    atomic(&entry, html(root, c, Format::Web, assets)?.as_bytes(), true)?;
    println!("Web     {}", entry.display());
    Ok(())
}

fn scorm(root: &Path, c: &Course, dist: &Path, assets: &BTreeSet<String>) -> Result<()> {
    let archive = dist.join("scorm.zip");
    let mut zip = ZipWriter::new(NamedTempFile::new_in(dist)?);
    let text = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("imsmanifest.xml", text)?;
    zip.write_all(manifest(c, assets).as_bytes())?;
    for (name, bytes) in SCHEMAS {
        zip.start_file(name, text)?;
        zip.write_all(bytes)?;
    }
    zip.start_file("index.html", text)?;
    zip.write_all(html(root, c, Format::Scorm, assets)?.as_bytes())?;
    for name in assets {
        let mut f = File::open(media_dir(root)?.join(name))?;
        let mut opt = if name.ends_with(".svg") || name.ends_with(".vtt") {
            text
        } else {
            text.compression_method(CompressionMethod::Stored)
        };
        opt = opt.large_file(f.metadata()?.len() >= u32::MAX as u64);
        zip.start_file(format!("media/{name}"), opt)?;
        io::copy(&mut f, &mut zip)?;
    }
    zip.finish()?.persist(&archive)?;
    println!("SCORM   {}", archive.display());
    Ok(())
}

pub fn build(root: &Path, c: &Course, format: Format) -> Result<()> {
    let assets = c.check(root)?;
    let dist = root.join("dist");
    folder(&dist)?;
    if format == Format::Single {
        let entry = dist.join("course.html");
        atomic(&entry, html(root, c, format, &assets)?.as_bytes(), true)?;
        println!("HTML    {}", entry.display());
        return Ok(());
    }
    if format != Format::Scorm {
        web(root, c, &dist, &assets).context("export HTML")?;
    }
    if format != Format::Web {
        scorm(root, c, &dist, &assets).context("export SCORM 1.2")?;
    }
    Ok(())
}

pub fn open(root: &Path) -> Result<()> {
    let path = std::path::absolute(root.join("dist").join("web").join("index.html"))?;
    let launcher = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(launcher)
        .arg(path)
        .spawn()
        .context("open the printed HTML path manually")?;
    Ok(())
}
