use std::{
    env, fs,
    hash::{DefaultHasher, Hasher},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use anyhow::{self, Context};

use crate::ChapterPathMap;

pub fn url_to_path(url: String) -> anyhow::Result<PathBuf> {
    let url = url
        .strip_prefix("epub://local/")
        .context(format!("invalid url: {}", url))?;
    let url = url.strip_suffix("/").unwrap_or(url);
    Ok(PathBuf::from(url.rsplit_once("#").map_or(url, |p| p.0)))
}

pub fn get_next_url(current_url: String, mappings: &ChapterPathMap) -> anyhow::Result<String> {
    let current_path = url_to_path(current_url)?;

    let current_chap = mappings
        .path_to_chapter
        .get(&current_path)
        .context(format!(
            "chapter not found from url when navigating, path: {}",
            current_path.display()
        ))?;

    let next_path = mappings
        .chapter_to_path
        .get(&(current_chap + 1))
        .unwrap_or(&current_path);

    Ok(format!("epub://local/{}", next_path.display()))
}

pub fn get_prev_url(current_url: String, mappings: &ChapterPathMap) -> anyhow::Result<String> {
    let current_path = url_to_path(current_url)?;

    let current_chap = mappings
        .path_to_chapter
        .get(&current_path)
        .context(format!(
            "chapter not found from url when navigating, path: {}",
            current_path.display()
        ))?;

    let next_path = mappings
        .chapter_to_path
        .get(&current_chap.saturating_sub(1))
        .unwrap_or(&current_path);

    Ok(format!("epub://local/{}", next_path.to_str().unwrap()))
}

pub fn save_progress(epub_path: &Path, chapter: usize, scroll: u32) -> anyhow::Result<bool> {
    let mut hasher = DefaultHasher::new();

    let epub_path = epub_path.canonicalize()?;
    hasher.write(epub_path.to_string_lossy().as_bytes());

    let resume_dir = env::home_dir()
        .context("home dir not found")?
        .join(".config/jstrid/resume");

    if !fs::exists(&resume_dir).unwrap() {
        println!(
            "the config dir and or the resume dir don't exist: make {}",
            resume_dir.to_string_lossy()
        );
        return Ok(false);
    }

    fs::write(
        resume_dir.join(hasher.finish().to_string()),
        format!("{} {}", chapter, scroll),
    )?;

    Ok(true)
}

pub fn load_progress(epub_path: &Path) -> anyhow::Result<Option<(usize, u32)>> {
    let mut hasher = DefaultHasher::new();

    let epub_path = epub_path.canonicalize()?;
    hasher.write(epub_path.to_string_lossy().as_bytes());

    let resume_dir = env::home_dir()
        .context("home dir not found")?
        .join(".config/jstrid/resume");

    let chapter = fs::read_to_string(resume_dir.join(hasher.finish().to_string())).map(|val| {
        let values = val
            .split_once(" ")
            .context(format!("malformed resume item content: {}", val))?;
        anyhow::Ok((values.0.parse()?, values.1.parse()?))
    })?;

    match chapter {
        Ok(chap) => Ok(Some(chap)),
        Err(err) => match err.downcast_ref::<io::Error>() {
            Some(err) if err.kind() == ErrorKind::NotFound => Ok(None),
            _ => Err(err),
        },
    }
}
