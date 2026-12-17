mod util;
use anyhow::Context;
use util::*;

mod webview;
use webview::*;

use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{BufReader, ErrorKind},
    path::PathBuf,
    sync::{Arc, Mutex},
};

use epub::doc::EpubDoc;

use pico_args::Arguments;

struct CommandLine {
    selected_chapter: Option<usize>,
    custom_css_path: Option<PathBuf>,
    help: bool,
    list: bool,
    epub_path: Option<PathBuf>,
}

impl CommandLine {
    // TODO: look into extracting this into its own file because it looks ugly here
    const fn get_help() -> &'static str {
        r#"Simple epub reader that uses your system's webview.

Usage: jstrid [OPTIONS] <epub_path>

Options:
    -h, --help           Prints this message.
    -c, --chapter <num>  Sets which chapter to start on.
    -l, --list           Lists all navpoints or "real chapters" in the epub.
    --css <path>         Uses <path> for custom css instead of the config's custom.css"#
    }
}

#[derive(Debug, Default, Clone)]
struct ChapterPathMap {
    path_to_chapter: HashMap<PathBuf, usize>,
    chapter_to_path: HashMap<usize, PathBuf>,
    path_to_mime: HashMap<PathBuf, String>,
}

impl ChapterPathMap {
    fn generate_mappings(epub: &EpubDoc<BufReader<File>>) -> Self {
        let mut mappings = Self::default();

        // FIXME: too much cloning
        for (id, resource) in epub.resources.iter() {
            mappings
                .path_to_mime
                .insert(resource.path.clone(), resource.mime.to_string());

            if let Some((idx, _)) = epub.spine.iter().enumerate().find(|(_, s)| s.idref == *id) {
                mappings.chapter_to_path.insert(idx, resource.path.clone());
                mappings.path_to_chapter.insert(resource.path.clone(), idx);
            }
        }

        mappings
    }
}

fn list_chapters(current_epub: &EpubDoc<BufReader<File>>) {
    println!("chapter - title");
    for item in current_epub.toc.iter() {
        let path = item.content.to_string_lossy();
        let mut path = path.as_ref();

        if let Some(path_without_frag) = path.rsplit_once("#") {
            path = path_without_frag.0;
        }

        println!(
            "{} - {}",
            current_epub
                .resource_uri_to_chapter(&PathBuf::from(path))
                .map_or("Unknown".into(), |chap| chap.to_string()),
            item.label
        );
    }
}

fn main() -> anyhow::Result<()> {
    let mut args = Arguments::from_env();

    let cli_options = CommandLine {
        selected_chapter: args
            .opt_value_from_str("--chapter")?
            .or(args.opt_value_from_str("-c")?),
        custom_css_path: args.opt_value_from_str("--css")?,
        help: args.contains(["-h", "--help"]),
        list: args.contains(["-l", "--list"]),
        epub_path: args.opt_free_from_str()?,
    };

    if cli_options.help {
        println!("{}", CommandLine::get_help());
        return Ok(());
    }

    let epub_path = cli_options
        .epub_path
        .context("the path to the epub is required")?;

    let current_epub = EpubDoc::new(&epub_path)
        .context("the provided file does not exist or is not a epub file")?;

    if cli_options.list {
        list_chapters(&current_epub);
        return Ok(());
    }

    let mappings = ChapterPathMap::generate_mappings(&current_epub);

    let (chapter, chapter_scroll) = match cli_options.selected_chapter {
        Some(chap) => (chap, 0),
        None => load_progress(&epub_path)?.unwrap_or((0, 0)),
    };

    let chapter_path = mappings
        .chapter_to_path
        .get(&chapter)
        .cloned()
        .context("can not find the chapter or epub is broken")?;

    let custom_css_path = match cli_options.custom_css_path {
        Some(path) => path,
        None => env::home_dir()
            .context("home dir not set")?
            .join(".config/jstrid/custom.css"),
    };

    let custom_css = match fs::read_to_string(&custom_css_path) {
        Ok(css) => Some(css),
        Err(err) if err.kind() == ErrorKind::NotFound => {
            println!(
                "custom css not set, it is advised to set it here: {} or pass it in using --css",
                custom_css_path.display()
            );
            None
        }
        Err(err) => {
            return Err(err.into());
        }
    };

    let current_epub = Arc::new(Mutex::new(current_epub));

    open_window(
        current_epub,
        epub_path,
        (chapter_path, chapter_scroll),
        custom_css,
        mappings,
    )?;
}
