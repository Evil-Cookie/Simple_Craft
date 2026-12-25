//! The native event loop owns the main thread. Tokio serves the local UI and
//! game traffic on its worker threads even while the window is minimized.
use crate::App;
use std::sync::Arc;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    platform::run_return::EventLoopExtRunReturn,
    window::{Theme, WindowBuilder},
};
use wry::{NewWindowResponse, WebViewBuilder};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[cfg(target_os = "macos")]
fn menu() -> Result<muda::Menu> {
    use muda::{Menu, PredefinedMenuItem as Item, Submenu};
    // WKWebView uses the macOS responder chain for keyboard shortcuts.
    let menu = Menu::with_items(&[
        &Submenu::with_items(
            "Simlecraft",
            true,
            &[
                &Item::hide(Some("Скрыть Simlecraft")),
                &Item::quit(Some("Завершить Simlecraft")),
            ],
        )?,
        &Submenu::with_items(
            "Правка",
            true,
            &[
                &Item::undo(Some("Отменить")),
                &Item::redo(Some("Повторить")),
                &Item::separator(),
                &Item::cut(Some("Вырезать")),
                &Item::copy(Some("Копировать")),
                &Item::paste(Some("Вставить")),
                &Item::select_all(Some("Выделить всё")),
            ],
        )?,
        &Submenu::with_items(
            "Окно",
            true,
            &[
                &Item::minimize(Some("Свернуть")),
                &Item::close_window(Some("Закрыть окно")),
            ],
        )?,
    ])?;
    menu.init_for_nsapp();
    Ok(menu)
}

pub fn run(app: Arc<App>, url: String) -> Result<()> {
    let mut events = EventLoop::new();
    #[cfg(target_os = "macos")]
    let _menu = menu()?;
    let builder = WindowBuilder::new()
        .with_title("Simlecraft")
        .with_theme(Some(Theme::Dark))
        .with_inner_size(LogicalSize::new(1060., 760.))
        .with_min_inner_size(LogicalSize::new(680., 520.))
        .with_visible(false);
    #[cfg(target_os = "windows")]
    let builder = {
        use tao::{platform::windows::IconExtWindows, window::Icon};
        let icon = std::env::current_exe()?.with_file_name("Simlecraft.ico");
        builder.with_window_icon(Icon::from_path(icon, None).ok())
    };
    let window = builder.build(&events)?;
    let root = format!("{}/", app.origin);
    let _view = WebViewBuilder::new()
        .with_url(url.clone())
        .with_incognito(true)
        .with_background_color((11, 12, 10, 255))
        .with_navigation_handler(move |target| target == url || target == root)
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .build(&window)?;
    let proxy = events.create_proxy();
    let quit = tokio::spawn(async move {
        app.quit.notified().await;
        let _ = proxy.send_event(());
    });
    window.set_visible(true);
    window.set_focus();
    events.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(())
            | Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            #[cfg(target_os = "macos")]
            Event::Reopen { .. } => {
                window.set_minimized(false);
                window.set_focus();
            }
            _ => {}
        }
    });
    quit.abort();
    Ok(())
}
