use std::{
    borrow::Cow,
    collections::HashMap,
    env,
    fs::{self, File},
    hash::{DefaultHasher, Hasher},
    io::BufReader,
    path::{self, PathBuf},
    sync::{Arc, Mutex},
};

use epub::doc::EpubDoc;

#[cfg(target_os = "macos")]
use muda::{Menu, PredefinedMenuItem, Submenu};

use pico_args::Arguments;
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{
    WebViewBuilder,
    http::{Request, Response, StatusCode, header::CONTENT_TYPE},
};
use xmltree::Element;

const DEFAULT_STYLE: &str = include_str!("../css/simple.min.css");

#[derive(Debug)]
enum UserInput {
    PageForward,
    PageBackward,
}

#[derive(Debug)]
enum UserEvent {
    Input(UserInput),
}

fn handle_epub_protocol(
    req: Request<Vec<u8>>,
    protocol_current_epub: &Arc<Mutex<EpubDoc<BufReader<File>>>>,
    custom_css: Option<&str>,
) -> Response<Cow<'static, [u8]>> {
    let resource_id = {
        let guard = protocol_current_epub.lock().unwrap();
        guard
            .resources
            .iter()
            .find(|r| {
                r.1.path.to_str().unwrap() == req.uri().to_string().strip_prefix("epub://").unwrap()
            })
            .map(|f| f.0.clone())
    }; // i have to do this or it will cause a deadlock when reading the file

    if let Some(resource_id) = resource_id {
        let (mut content, mime) = protocol_current_epub
            .lock()
            .unwrap()
            .get_resource(&resource_id)
            .unwrap();

        if mime == "application/xhtml+xml" {
            let mut html = Element::parse(content.as_slice()).unwrap();
            content.clear();
            let mut style = Element::new("style");
            style.children.insert(
                0,
                xmltree::XMLNode::Text(custom_css.unwrap_or(DEFAULT_STYLE).to_string()),
            );
            let head = html.get_mut_child("head").unwrap();
            head.children
                .insert(head.children.len(), xmltree::XMLNode::Element(style));

            html.write(&mut content).unwrap();
        }

        Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, mime)
            .body(content.into())
            .unwrap()
    } else {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap()
    }
}

// this makes copy and quit work on macos
#[cfg(target_os = "macos")]
fn setup_menubar_macos() -> Menu {
    let menu_bar = Menu::new();

    let app_m = Submenu::new("App", true);
    app_m.append(&PredefinedMenuItem::quit(None)).unwrap();
    menu_bar.append(&app_m).unwrap();

    let edit_m = Submenu::new("Edit", true);
    menu_bar.append(&edit_m).unwrap();
    edit_m
        .append_items(&[
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::select_all(None),
        ])
        .unwrap();
    menu_bar.init_for_nsapp();
    menu_bar
}

fn open_window(
    current_epub: Arc<Mutex<EpubDoc<BufReader<File>>>>,
    epub_path: PathBuf,
    chapter_path: PathBuf,
    custom_css: Option<String>,
    mappings: ChapterPathMap,
) -> ! {
    let event_loop = cfg_select! {
        target_os = "macos" => {
            EventLoopBuilder::<UserEvent>::with_user_event().build()
        }
        _ => {
            EventLoop::new()
        }
    };

    let window = WindowBuilder::new()
        .with_title(
            current_epub
                .lock()
                .unwrap()
                .get_title()
                .unwrap_or("jstrid".to_string()),
        )
        .build(&event_loop)
        .unwrap();

    #[cfg(target_os = "macos")]
    let _menu_bar = setup_menubar_macos();

    let input_proxy = event_loop.create_proxy();

    let protocol_current_epub = current_epub.clone();

    let webview = WebViewBuilder::new()
        .with_initialization_script(include_str!("../js/get_input.js"))
        .with_ipc_handler(move |msg| match msg.into_body().as_str() {
            "ArrowLeft" => input_proxy
                .send_event(UserEvent::Input(UserInput::PageBackward))
                .unwrap(),
            "ArrowRight" => input_proxy
                .send_event(UserEvent::Input(UserInput::PageForward))
                .unwrap(),
            _ => {}
        })
        .with_custom_protocol("epub".into(), move |_, req| {
            // as_deref to make the borrow checker happy
            handle_epub_protocol(req, &protocol_current_epub, custom_css.as_deref())
        })
        .with_url(format!("epub://{}", chapter_path.to_str().unwrap()))
        .with_clipboard(true)
        .build(&window)
        .unwrap();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Input(UserInput::PageForward)) => {
                let current_path = webview.url().unwrap();
                let current_path = current_path.strip_prefix("epub://").unwrap();
                let current_path =
                    PathBuf::from(current_path.rsplit_once("#").map_or(current_path, |p| p.0));

                let current_chap = mappings
                    .path_to_chapter
                    .get(&current_path)
                    .expect("how did you end up at that url??");

                let next_path = mappings
                    .chapter_to_path
                    .get(&(current_chap + 1))
                    .unwrap_or(&current_path);

                webview
                    .load_url(&format!("epub://{}", next_path.to_str().unwrap()))
                    .unwrap();
            }
            Event::UserEvent(UserEvent::Input(UserInput::PageBackward)) => {
                let current_path = webview.url().unwrap();
                let current_path = current_path.strip_prefix("epub://").unwrap();
                let current_path =
                    PathBuf::from(current_path.rsplit_once("#").map_or(current_path, |p| p.0));

                let current_chap = mappings
                    .path_to_chapter
                    .get(&current_path)
                    .expect("how did you end up at that url??");

                let prev_path = mappings
                    .chapter_to_path
                    .get(&current_chap.saturating_sub(1))
                    .unwrap_or(&current_path);

                webview
                    .load_url(&format!("epub://{}", prev_path.to_str().unwrap()))
                    .unwrap();
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::LoopDestroyed => {
                let mut hasher = DefaultHasher::new();
                hasher.write(epub_path.to_str().unwrap().as_bytes());

                let current_path = webview.url().unwrap();
                let current_path = current_path.strip_prefix("epub://").unwrap();
                let current_path =
                    PathBuf::from(current_path.rsplit_once("#").map_or(current_path, |p| p.0));

                let current_chap = mappings
                    .path_to_chapter
                    .get(&current_path)
                    .expect("how did you end up at that url??");

                let resume_dir = env::home_dir().unwrap().join(".config/jstrid/resume");

                if fs::exists(&resume_dir).unwrap() == false {
                    println!(
                        "the config dir and or the resume dir don't exist: make {}",
                        resume_dir.to_str().unwrap()
                    );
                    *control_flow = ControlFlow::Exit;
                    return;
                }

                fs::write(
                    resume_dir.join(hasher.finish().to_string()),
                    current_chap.to_string(),
                )
                .unwrap();
                *control_flow = ControlFlow::Exit
            }
            _ => {}
        }
    })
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

struct CommandLine {
    selected_chapter: Option<usize>,
    custom_css_path: Option<PathBuf>,
    list: bool,
    epub_path: PathBuf,
}

#[derive(Debug)]
struct ChapterPathMap {
    path_to_chapter: HashMap<PathBuf, usize>,
    chapter_to_path: HashMap<usize, PathBuf>,
}

impl ChapterPathMap {
    fn new() -> ChapterPathMap {
        ChapterPathMap {
            path_to_chapter: HashMap::new(),
            chapter_to_path: HashMap::new(),
        }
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
        list: args.contains(["-l", "--list"]),
        epub_path: args.free_from_str().unwrap(),
    };

    let epub_path = path::absolute(cli_options.epub_path).expect("invalid epub path");

    let current_epub = EpubDoc::new(&epub_path).unwrap();
    let mut mappings = ChapterPathMap::new();

    if cli_options.list {
        list_chapters(&current_epub);
        return;
    }

    for (idx, item) in current_epub.spine.iter().enumerate() {
        if let Some(found) = current_epub
            .resources
            .iter()
            .find(|res| res.0 == &item.idref)
        {
            mappings.chapter_to_path.insert(idx, found.1.path.clone());
            mappings.path_to_chapter.insert(found.1.path.clone(), idx);
        }
    }

    let chapter = match cli_options.selected_chapter {
        Some(chap) => chap,
        None => {
            let mut hasher = DefaultHasher::new();
            hasher.write(epub_path.to_str().unwrap().as_bytes());

            let resume_dir = env::home_dir().unwrap().join(".config/jstrid/resume");

            fs::read_to_string(resume_dir.join(hasher.finish().to_string()))
                .map(|val| val.parse::<usize>().unwrap())
                .unwrap_or(0)
        }
    };

    let chapter_path = mappings
        .chapter_to_path
        .get(&chapter)
        .cloned()
        .expect("can not find the chapter or epub is broken");

    let current_epub = Arc::new(Mutex::new(current_epub));

    open_window(
        current_epub,
        epub_path,
        chapter_path,
        cli_options
            .custom_css_path
            .map(|p| fs::read_to_string(p).expect("unable to read css file")),
        mappings,
    );
}
