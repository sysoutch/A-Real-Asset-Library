//! `thumb://localhost/<asset>?side=320` answers with a small picture, and
//! `/file-<id>` with that of one texture.

use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use quarry_core::{assets, database, thumbs};
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

use crate::folders::Folders;
use crate::state::App;

/// Large pictures take much memory while they are opened, so only a few at once.
const MOST_WORKERS: usize = 4;

/// `/12` is the main file of asset 12, `/file-34` is file 34 itself.
#[derive(Clone, Copy)]
enum Of {
    Asset(i64),
    File(i64),
}

impl Of {
    fn parse(path: &str) -> Option<Self> {
        let name = path.trim_matches('/');
        match name.strip_prefix("file-") {
            Some(id) => id.parse().ok().map(Self::File),
            None => name.parse().ok().map(Self::Asset),
        }
    }
}

struct Wish {
    of: Of,
    side: u32,
    responder: UriSchemeResponder,
}

pub struct Workers(Mutex<Sender<Wish>>);

impl Workers {
    pub fn start(folders: Folders) -> Self {
        let (sender, receiver) = channel::<Wish>();
        let receiver = Arc::new(Mutex::new(receiver));
        let cores = std::thread::available_parallelism().map_or(1, |all| all.get());
        for _ in 0..(cores / 2).clamp(1, MOST_WORKERS) {
            let (receiver, folders) = (receiver.clone(), folders.clone());
            std::thread::spawn(move || {
                let Ok(db) = database::open(&folders.database()) else {
                    return;
                };
                loop {
                    let wish = receiver.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(wish) = wish else {
                        return;
                    };
                    let make = || {
                        let source = match wish.of {
                            Of::Asset(id) => assets::source(&db, id)?,
                            Of::File(id) => assets::source_of_file(&db, id)?,
                        };
                        thumbs::get(&folders.pictures(), &source, wish.side)
                    };
                    // A strange file may bring a decoder down, not the app.
                    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make));
                    wish.responder.respond(match made {
                        Ok(Ok(thumb)) => response(StatusCode::OK, thumb.mime, thumb.bytes),
                        Ok(Err(error)) => {
                            let text = error.to_string().into_bytes();
                            response(StatusCode::UNPROCESSABLE_ENTITY, "text/plain", text)
                        }
                        Err(_) => response(
                            StatusCode::UNPROCESSABLE_ENTITY,
                            "text/plain",
                            b"This picture is damaged.".to_vec(),
                        ),
                    });
                }
            });
        }
        Self(Mutex::new(sender))
    }
}

fn response(status: StatusCode, mime: &str, bytes: Vec<u8>) -> Response<Vec<u8>> {
    // The address has the time of change in it, so a picture never gets old.
    let keep = if status == StatusCode::OK { "max-age=31536000, immutable" } else { "no-store" };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, keep)
        .body(bytes)
        .expect("all parts of the answer are valid")
}

pub fn answer<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let uri = request.uri();
    let of = Of::parse(uri.path());
    let side = uri.query().into_iter().flat_map(|query| query.split('&'));
    let side = side.filter_map(|pair| pair.strip_prefix("side=")).find_map(|side| side.parse().ok());
    let (Some(of), Some(app)) = (of, context.app_handle().try_state::<App>()) else {
        return responder.respond(response(StatusCode::NOT_FOUND, "text/plain", Vec::new()));
    };
    let wish = Wish { of, side: side.unwrap_or(thumbs::SIDES[0]), responder };
    let sender = app.workers.0.lock().unwrap_or_else(PoisonError::into_inner);
    // If no worker is left, dropping the wish ends the request.
    sender.send(wish).ok();
}
