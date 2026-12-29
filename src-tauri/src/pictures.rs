//! `thumb://localhost/<asset>?side=320` answers with a small picture, and
//! `/file-<id>` with that of one texture. `/light-<asset>` is a picture as light.
//!
//! `model://localhost/<root>/<path>` answers with a file as it is, for the viewer.

use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use asset_library_core::formats::{Family, Format};
use asset_library_core::thumbs::{self, Thumb};
use asset_library_core::{assets, database, locate, Error, Result};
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
    Light(i64),
}

impl Of {
    fn parse(path: &str) -> Option<Self> {
        let name = path.trim_matches('/');
        match name.split_once('-') {
            Some(("file", id)) => id.parse().ok().map(Self::File),
            Some(("light", id)) => id.parse().ok().map(Self::Light),
            Some(_) => None,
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
                        let cache = folders.pictures();
                        match wish.of {
                            Of::Asset(id) => thumbs::get(&cache, &assets::source(&db, id)?, wish.side),
                            Of::File(id) => {
                                thumbs::get(&cache, &assets::source_of_file(&db, id)?, wish.side)
                            }
                            Of::Light(id) => {
                                let bytes = thumbs::light(&cache, &assets::source(&db, id)?)?;
                                Ok(Thumb { bytes, mime: "image/vnd.radiance" })
                            }
                        }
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
        // Without it, the viewer may show a picture and not read it. Only this window
        // can ask, no page of the internet.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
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

/// Pictures that the window can open by itself. The others are turned into PNG or JPEG.
const KNOWN_PICTURES: [&str; 4] = ["png", "jpg", "webp", "gif"];

/// A file of a library as it is, and only one that a scan has found.
pub fn answer_file<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let handle = context.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(app) = handle.try_state::<App>() else {
            return responder.respond(response(StatusCode::NOT_FOUND, "text/plain", Vec::new()));
        };
        responder.respond(match read_file(&app, request.uri().path()) {
            Ok((mime, bytes)) => {
                let mut answer = response(StatusCode::OK, mime, bytes);
                // The address does not change with the file.
                let fresh = header::HeaderValue::from_static("no-store");
                answer.headers_mut().insert(header::CACHE_CONTROL, fresh);
                answer
            }
            Err(error) => {
                response(StatusCode::NOT_FOUND, "text/plain", error.to_string().into_bytes())
            }
        });
    });
}

fn read_file(app: &App, path: &str) -> Result<(&'static str, Vec<u8>)> {
    let path = percent_encoding::percent_decode_str(path.trim_start_matches('/')).decode_utf8_lossy();
    let (root, wanted) = path.split_once('/').ok_or_else(|| Error::Invalid("No file was named.".into()))?;
    let root = root.parse().map_err(|_| Error::Invalid("No folder was named.".into()))?;
    let source = locate::find(&app.db(), root, wanted)?;
    if source.in_cloud {
        return Err(Error::File(format!("{} is not on this computer.", source.path.display())));
    }
    let picture = Format::from_id(&source.format).is_some_and(|format| format.family == Family::Picture);
    if picture && !KNOWN_PICTURES.contains(&source.format.as_str()) {
        let thumb = thumbs::get(&app.folders.pictures(), &source, thumbs::SIDES[2])?;
        return Ok((thumb.mime, thumb.bytes));
    }
    let bytes = std::fs::read(&source.path).map_err(|error| Error::file("open", &source.path, error))?;
    Ok(("application/octet-stream", bytes))
}
