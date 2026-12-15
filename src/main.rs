mod util;
use util::*;

mod webview;
use webview::*;

use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{BufReader, ErrorKind},
    panic,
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
    epub_path: PathBuf,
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
        let mut mappings = ChapterPathMap::default();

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
        let mut path = item.content.to_str().unwrap();
        if let Some(path_without_frag) = path.rsplit_once("#") {
            path = path_without_frag.0
        }

        println!(
            "{} - {}",
            current_epub
                .resource_uri_to_chapter(&PathBuf::from(path))
                .map(|chap| chap.to_string())
                .unwrap_or("Unknown".into()),
            item.label
        );
    }
}

fn main() {
    let mut args = Arguments::from_env();

    let cli_options = CommandLine {
        selected_chapter: args
            .opt_value_from_str("--chapter")
            .unwrap()
            .or(args.opt_value_from_str("-c").unwrap()),
        custom_css_path: args.opt_value_from_str("--css").unwrap(),
        help: args.contains(["-h", "--help"]),
        list: args.contains(["-l", "--list"]),
        epub_path: args.free_from_str().unwrap(),
    };

    let current_epub = EpubDoc::new(&cli_options.epub_path).unwrap();

    if cli_options.help {
        println!("{}", CommandLine::get_help());
        return;
    }

    if cli_options.list {
        list_chapters(&current_epub);
        return;
    }

    let mappings = ChapterPathMap::generate_mappings(&current_epub);

    let (chapter, chapter_scroll) = match cli_options.selected_chapter {
        Some(chap) => (chap, 0),
        None => load_progress(&cli_options.epub_path).unwrap_or((0, 0)),
    };

    let chapter_path = mappings
        .chapter_to_path
        .get(&chapter)
        .cloned()
        .expect("can not find the chapter or epub is broken");

    let custom_css = match cli_options.custom_css_path {
        Some(p) => Some(fs::read_to_string(p).expect("can not read custom css")),
        None => {
            let global_css_path = env::home_dir().unwrap().join(".config/jstrid/custom.css");
            match fs::read_to_string(&global_css_path) {
                Ok(css) => Some(css),
                Err(err) => {
                    if err.kind() == ErrorKind::NotFound {
                        println!(
                            "custom.css not set, it is advised to set it here: {}",
                            global_css_path.into_string().unwrap()
                        );
                        None
                    } else {
                        panic!("{}", err)
                    }
                }
            }
        }
    };

    let current_epub = Arc::new(Mutex::new(current_epub));

    open_window(
        current_epub,
        cli_options.epub_path,
        (chapter_path, chapter_scroll),
        custom_css,
        mappings,
    );
}
