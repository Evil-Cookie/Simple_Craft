#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod desktop;
mod minecraft;
mod tunnel;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use futures_util::stream;
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{net::TcpListener, task::JoinSet, time::sleep};
use tunnel::Shared;

struct Control {
    report: Shared,
    jobs: JoinSet<()>,
    last_view: Instant,
}
impl Control {
    fn reset(&mut self) {
        self.jobs.abort_all();
        while self.jobs.try_join_next().is_some() {}
        self.report = Shared::default();
        self.report.lock().unwrap().screen = json!({"state":"idle"});
    }
    fn begin(&mut self, port: Option<u16>, code: String) {
        self.reset();
        let report = self.report.clone();
        report.lock().unwrap().screen = json!({"state":"starting"});
        self.jobs.spawn(async move {
            let result = if let Some(port) = port {
                tunnel::host(report.clone(), port).await
            } else {
                tunnel::join(report.clone(), code).await
            };
            if let Err(message) = result {
                report.lock().unwrap().screen = json!({"state":"error","message":message});
            }
        });
    }
}
struct App {
    origin: String,
    token: String,
    control: Mutex<Control>,
    quit: tokio::sync::Notify,
}
impl App {
    fn authorized(&self, headers: &HeaderMap) -> bool {
        headers.get("origin").is_some_and(|v| v == &self.origin)
            && headers.get("host").is_some_and(|v| v == &self.origin[7..])
            && headers
                .get("x-simlecraft")
                .is_some_and(|v| v == &self.token)
    }
}

async fn command(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(data): Json<Value>,
) -> Response {
    if !app.authorized(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let action = data["action"].as_str().unwrap_or("");
    if action == "events" {
        // Streaming keeps a hidden tab alive without relying on background JS timers.
        let events = stream::unfold(app, |app| async {
            sleep(Duration::from_millis(750)).await;
            let snapshot = {
                let mut control = app.control.lock().unwrap();
                control.last_view = Instant::now();
                let value = control.report.lock().unwrap().snapshot();
                value
            };
            Some((Ok::<_, Infallible>(format!("{snapshot}\n")), app))
        });
        return (
            [
                ("content-type", "application/x-ndjson"),
                ("cache-control", "no-store"),
            ],
            Body::from_stream(events),
        )
            .into_response();
    }
    if action == "find" {
        return Json(json!({"port":minecraft::discover().await})).into_response();
    }
    let mut control = app.control.lock().unwrap();
    match action {
        "host" => {
            let Some(port) = data["port"].as_u64().filter(|n| (1024..=65535).contains(n)) else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            control.begin(Some(port as u16), String::new());
        }
        "join" => {
            let Some(code) = data["code"].as_str() else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            control.begin(None, code.to_owned());
        }
        "stop" => control.reset(),
        "quit" => {
            control.reset();
            app.quit.notify_one();
        }
        _ => return StatusCode::BAD_REQUEST.into_response(),
    }
    StatusCode::NO_CONTENT.into_response()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind((minecraft::LOCAL, 0)).await?;
    let origin = format!("http://{}", listener.local_addr()?);
    let token = format!("{:032x}", rand::random::<u128>());
    let url = format!("{origin}/#{token}");
    let mut control = Control {
        report: Shared::default(),
        jobs: JoinSet::new(),
        last_view: Instant::now(),
    };
    control.reset();
    let app = Arc::new(App {
        origin,
        token,
        control: Mutex::new(control),
        quit: Default::default(),
    });
    let ui = Router::new()
        .route("/",get(||async {
            ([
                ("cache-control","no-store"),
                ("referrer-policy","no-referrer"),
                ("content-security-policy","default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'; object-src 'none'"),
            ],Html(include_str!("../ui/index.html")))
        }))
        .route("/mark.svg",get(||async {([("content-type","image/svg+xml")],include_str!("../ui/mark.svg"))}))
        .route("/plex.ttf",get(||async {([("content-type","font/ttf")],include_bytes!("../ui/plex.ttf").as_slice())}))
        .route("/app.js",get(||async {([("content-type","text/javascript; charset=utf-8")],include_str!("../ui/app.js"))}))
        .route("/style.css",get(||async {([("content-type","text/css; charset=utf-8")],include_str!("../ui/style.css"))}))
        .route("/api",post(command))
        .layer(DefaultBodyLimit::max(2048))
        .with_state(app.clone());
    let headless = std::env::args().any(|a| a == "--no-browser");
    let server = {
        let app = app.clone();
        tokio::spawn(async move {
            let result = axum::serve(listener, ui).await;
            app.quit.notify_one();
            result
        })
    };

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if !headless {
        let result = desktop::run(app.clone(), url);
        app.control.lock().unwrap().reset();
        // Let iroh send the connection close frames before dropping the runtime.
        sleep(Duration::from_millis(250)).await;
        if server.is_finished() {
            server.await??;
        }
        return result;
    }

    if headless {
        println!("{url}");
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    if !headless {
        std::process::Command::new("xdg-open").arg(&url).spawn()?;
    }
    loop {
        tokio::select! {
            _ = app.quit.notified() => break,
            _ = sleep(Duration::from_secs(2)) => {
                if app.control.lock().unwrap().last_view.elapsed() > Duration::from_secs(45) {
                    break;
                }
            }
        }
    }
    app.control.lock().unwrap().reset();
    sleep(Duration::from_millis(250)).await;
    if server.is_finished() {
        server.await??;
    }
    Ok(())
}
