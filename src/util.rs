use std::{
    env, fs,
    hash::{DefaultHasher, Hasher},
    io,
    path::PathBuf,
};

use crate::ChapterPathMap;

pub(crate) fn url_to_path(url: String) -> PathBuf {
    let url = url.strip_prefix("epub://local/").unwrap();
    let url = url.strip_suffix("/").unwrap_or(url);
    PathBuf::from(url.rsplit_once("#").map_or(url, |p| p.0))
}

pub(crate) fn get_next_url(current_url: String, mappings: &ChapterPathMap) -> String {
    let current_path = url_to_path(current_url);

    let current_chap = mappings
        .path_to_chapter
        .get(&current_path)
        .expect("how did you end up at that url??");

    let next_path = mappings
        .chapter_to_path
        .get(&(current_chap + 1))
        .unwrap_or(&current_path);

    format!("epub://local/{}", next_path.to_str().unwrap())
}

pub(crate) fn get_prev_url(current_url: String, mappings: &ChapterPathMap) -> String {
    let current_path = url_to_path(current_url);

    let current_chap = mappings
        .path_to_chapter
        .get(&current_path)
        .expect("how did you end up at that url??");

    let next_path = mappings
        .chapter_to_path
        .get(&(&current_chap.saturating_sub(1)))
        .unwrap_or(&current_path);

    format!("epub://local/{}", next_path.to_str().unwrap())
}

pub(crate) fn save_progress(epub_path: &PathBuf, chapter: usize, scroll: u32) -> bool {
    let mut hasher = DefaultHasher::new();

    let epub_path = epub_path.canonicalize().unwrap();
    hasher.write(epub_path.to_str().unwrap().as_bytes());

    let resume_dir = env::home_dir().unwrap().join(".config/jstrid/resume");

    if fs::exists(&resume_dir).unwrap() == false {
        println!(
            "the config dir and or the resume dir don't exist: make {}",
            resume_dir.to_str().unwrap()
        );
        return false;
    }

    fs::write(
        resume_dir.join(hasher.finish().to_string()),
        format!("{} {}", chapter.to_string(), scroll),
    )
    .unwrap();

    true
}

pub(crate) fn load_progress(epub_path: &PathBuf) -> Option<(usize, u32)> {
    let mut hasher = DefaultHasher::new();

    let epub_path = epub_path.canonicalize().unwrap();
    hasher.write(epub_path.to_str().unwrap().as_bytes());

    let resume_dir = env::home_dir().unwrap().join(".config/jstrid/resume");

    let chapter = fs::read_to_string(resume_dir.join(hasher.finish().to_string())).map(|val| {
        let values = val.split_once(" ").unwrap();
        (values.0.parse().unwrap(), values.1.parse().unwrap())
    });

    match chapter {
        Ok(chap) => Some(chap),
        Err(err) => match err.kind() {
            io::ErrorKind::NotFound => None,
            _ => panic!("{}", err),
        },
    }
}
