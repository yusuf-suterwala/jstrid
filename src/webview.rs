use crate::{
    ChapterPathMap,
    util::{get_next_url, get_prev_url, save_progress, url_to_path},
};

use std::{
    borrow::Cow,
    fs::File,
    io::BufReader,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use std::{
    num::ParseIntError,
    sync::mpsc::{self, Receiver, Sender},
};

use epub::doc::EpubDoc;

use muda::{
    Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
    accelerator::{self, Accelerator, Code},
};

use tao::event_loop::EventLoop;
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{
    WebViewBuilder,
    cookie::time::{SignedDuration, ext::InstantExt},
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
    Quit,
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

    let Some(resource_id) = resource_id else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap();
    };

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
}

fn setup_menubar(event_loop: &EventLoop<UserEvent>) -> Menu {
    let menu_bar = Menu::new();

    let proxy = event_loop.create_proxy();

    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        if event.id == "quit" {
            proxy.send_event(UserEvent::Quit).unwrap();
        }
    })));

    let app_m = Submenu::new("App", true);
    app_m
        .append(&MenuItem::with_id(
            "quit",
            "Quit",
            true,
            Some(Accelerator::new(accelerator::CMD_OR_CTRL, Code::KeyQ)),
        ))
        .unwrap();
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

pub(crate) fn open_window(
    current_epub: Arc<Mutex<EpubDoc<BufReader<File>>>>,
    epub_path: PathBuf,
    left_off: (PathBuf, u32),
    custom_css: Option<String>,
    mappings: ChapterPathMap,
) -> ! {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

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

    let _menu_bar = setup_menubar(&event_loop);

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
        .with_url(format!("epub://{}", left_off.0.to_str().unwrap()))
        .with_navigation_handler(|url| url.starts_with("epub://"))
        .with_clipboard(true)
        .build(&window)
        .unwrap();

    let (quit_tx, quit_rx): (
        Sender<Result<u32, ParseIntError>>,
        Receiver<Result<u32, ParseIntError>>,
    ) = mpsc::channel();

    webview
        .evaluate_script(&format!("window.scroll(0, {})", left_off.1))
        .unwrap();

    event_loop.run(move |event, _, control_flow| {
        // this is an *ok* way to stop the try_recv from eating 100% of the cpu
        *control_flow =
            ControlFlow::WaitUntil(Instant::now().add_signed(SignedDuration::milliseconds(250)));

        if let Ok(scroll_y) = quit_rx.try_recv() {
            let current_path = url_to_path(webview.url().unwrap());

            let current_chap = mappings
                .path_to_chapter
                .get(&current_path)
                .expect("how did you end up at that url??");

            save_progress(
                &epub_path,
                *current_chap,
                scroll_y.expect("could not get scroll pos"),
            );

            *control_flow = ControlFlow::Exit
        }

        match event {
            Event::UserEvent(UserEvent::Input(UserInput::PageForward)) => {
                let next_url = get_next_url(webview.url().unwrap(), &mappings);

                webview.load_url(&next_url).unwrap();
            }
            Event::UserEvent(UserEvent::Input(UserInput::PageBackward)) => {
                let prev_url = get_prev_url(webview.url().unwrap(), &mappings);

                webview.load_url(&prev_url).unwrap();
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::UserEvent(UserEvent::Quit) => {
                let callback_tx = quit_tx.clone();

                webview
                    .evaluate_script_with_callback("Math.round(window.scrollY)", move |scroll| {
                        callback_tx.send(scroll.parse::<u32>()).unwrap();
                    })
                    .unwrap();
            }

            _ => {}
        }
    })
}
