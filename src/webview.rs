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
};

use anyhow::Context;
use epub::doc::EpubDoc;

use muda::{
    Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
    accelerator::{self, Accelerator, Code},
};

#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;

#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;

#[cfg(target_os = "linux")]
use wry::WebViewBuilderExtUnix;

use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use tao::{event_loop::EventLoop, window::Window};
use wry::{
    PageLoadEvent, WebViewBuilder,
    http::{Request, Response, StatusCode, header::CONTENT_TYPE},
};
use xmltree::Element;

#[derive(Debug)]
enum UserInput {
    PageForward,
    PageBackward,
}

#[derive(Debug)]
enum UserEvent {
    Input(UserInput),
    StartQuit,
    Quit(u32),
}

fn handle_epub_protocol(
    req: Request<Vec<u8>>,
    mappings: &ChapterPathMap,
    protocol_current_epub: &Arc<Mutex<EpubDoc<BufReader<File>>>>,
    custom_css: Option<&str>,
) -> Response<Cow<'static, [u8]>> {
    let resource_path = url_to_path(req.uri().to_string()).unwrap();

    let resource_mime = mappings.path_to_mime.get(&resource_path);

    let Some(resource_mime) = resource_mime else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new().into())
            .unwrap();
    };

    let mut content = protocol_current_epub
        .lock()
        .unwrap()
        .get_resource_by_path(resource_path)
        .unwrap();

    // TODO: maybe make this a split and join before </head>
    if let Some(custom_css) = custom_css
        && resource_mime == "application/xhtml+xml"
    {
        let mut html = Element::parse(content.as_slice()).unwrap();
        content.clear();
        let mut style = Element::new("style");
        style
            .children
            .insert(0, xmltree::XMLNode::Text(custom_css.to_string()));
        let head = html.get_mut_child("head").unwrap();
        head.children
            .insert(head.children.len(), xmltree::XMLNode::Element(style));

        html.write(&mut content).unwrap();
    }

    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, resource_mime)
        .body(content.into())
        .unwrap()
}

#[allow(unused_variables)]
fn setup_menubar(event_loop: &EventLoop<UserEvent>, window: &Window) -> anyhow::Result<Menu> {
    let menu_bar = Menu::new();

    let proxy = event_loop.create_proxy();

    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        if event.id == "quit" {
            proxy.send_event(UserEvent::StartQuit).unwrap();
        }
    })));

    let app_m = Submenu::new("App", true);
    app_m.append(&MenuItem::with_id(
        "quit",
        "Quit",
        true,
        Some(Accelerator::new(accelerator::CMD_OR_CTRL, Code::KeyQ)),
    ))?;
    menu_bar.append(&app_m)?;

    let edit_m = Submenu::new("Edit", true);
    menu_bar.append(&edit_m)?;
    edit_m
        .append_items(&[
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::select_all(None),
        ])
        .unwrap();

    #[cfg(target_os = "windows")]
    unsafe {
        menu_bar.init_for_hwnd(window.hwnd());
    }

    #[cfg(target_os = "macos")]
    menu_bar.init_for_nsapp();

    #[cfg(target_os = "linux")]
    menu_bar.init_for_gtk_window(window.gtk_window(), window.default_vbox());

    Ok(menu_bar)
}

pub fn open_window(
    current_epub: Arc<Mutex<EpubDoc<BufReader<File>>>>,
    epub_path: PathBuf,
    left_off: (PathBuf, u32),
    custom_css: Option<String>,
    mappings: ChapterPathMap,
) -> anyhow::Result<!> /* this is cursed */ {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

    let window = WindowBuilder::new()
        .with_title(
            current_epub
                .lock()
                .unwrap()
                .get_title()
                .unwrap_or("jstrid".to_string()),
        )
        .build(&event_loop)?;

    let _menu_bar = setup_menubar(&event_loop, &window)?;

    let input_proxy = event_loop.create_proxy();
    let quit_proxy = event_loop.create_proxy();

    let protocol_mappings = mappings.clone();

    let webview_builder = WebViewBuilder::new()
        .with_initialization_script(format!(
            r#"window.addEventListener('load', () => {{
                window.scroll(0, {scroll_pos});
            }});
            {input_script}"#,
            scroll_pos = left_off.1,
            input_script = include_str!("../js/get_input.js")
        ))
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
            handle_epub_protocol(
                req,
                &protocol_mappings,
                &current_epub,
                custom_css.as_deref(),
            )
        })
        .with_url(format!("epub://local/{}", left_off.0.to_str().unwrap()))
        .with_navigation_handler(|url| url.starts_with("epub://"))
        .with_clipboard(true);

    #[cfg(not(target_os = "linux"))]
    let webview = webview_builder.build(&window)?;

    #[cfg(target_os = "linux")]
    let webview = webview_builder.build_gtk(window.gtk_window())?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Input(UserInput::PageForward)) => {
                let next_url = get_next_url(webview.url().unwrap(), &mappings).unwrap();

                webview.load_url(&next_url).unwrap();
            }
            Event::UserEvent(UserEvent::Input(UserInput::PageBackward)) => {
                let prev_url = get_prev_url(webview.url().unwrap(), &mappings).unwrap();

                webview.load_url(&prev_url).unwrap();
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::UserEvent(UserEvent::StartQuit) => {
                let quit_proxy = quit_proxy.clone();
                webview
                    .evaluate_script_with_callback("Math.round(window.scrollY)", move |scroll| {
                        quit_proxy
                            .send_event(UserEvent::Quit(
                                scroll
                                    .parse::<u32>()
                                    .context("could not get window scroll pos while saving")
                                    .unwrap(),
                            ))
                            .unwrap();
                    })
                    .unwrap();
            }

            Event::UserEvent(UserEvent::Quit(scroll_y)) => {
                let current_path = url_to_path(webview.url().unwrap()).unwrap();

                let current_chap = mappings
                    .path_to_chapter
                    .get(&current_path)
                    .context(format!(
                        "no chapter found for url while saving, path: {}",
                        current_path.display()
                    ))
                    .unwrap();

                save_progress(&epub_path, *current_chap, scroll_y).unwrap();

                *control_flow = ControlFlow::Exit;
            }

            _ => {}
        }
    })
}
