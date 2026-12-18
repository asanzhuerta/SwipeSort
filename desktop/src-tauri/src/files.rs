//! The files of the cards, for `<img>`, `<video>` and `<audio>`. The page asks
//! for a card by its number, never for a path: `swipesort://localhost/card/12`
//! for its file, `/card/12/3` for its fourth picture. On Windows the address
//! is `http://swipesort.localhost/card/12`.

use swipesort_app::{CardId, mime_type, read_piece};
use tauri::http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_SECURITY_POLICY,
    CONTENT_TYPE, RANGE, X_CONTENT_TYPE_OPTIONS,
};
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Manager, Runtime, UriSchemeContext, UriSchemeResponder};

use crate::shared::Shared;

/// The name of the protocol.
pub(crate) const SCHEME: &str = "swipesort";

/// What the page asks for.
#[derive(Debug, PartialEq, Eq)]
struct Wanted {
    card: CardId,
    picture: Option<usize>,
}

/// Answers on another thread, so that reading a big file does not hold the window.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri hands the protocol its request by value"
)]
pub(crate) fn serve<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let wanted = wanted(request.uri().path());
    let range = request
        .headers()
        .get(RANGE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    tauri::async_runtime::spawn_blocking(move || {
        responder.respond(answer(&app, wanted, range.as_deref()));
    });
}

fn wanted(path: &str) -> Option<Wanted> {
    let mut parts = path.trim_matches('/').split('/');
    if parts.next()? != "card" {
        return None;
    }
    let card = CardId(parts.next()?.parse().ok()?);
    let picture = match parts.next() {
        Some(number) => Some(number.parse().ok()?),
        None => None,
    };
    parts.next().is_none().then_some(Wanted { card, picture })
}

fn answer<R: Runtime>(
    app: &AppHandle<R>,
    wanted: Option<Wanted>,
    range: Option<&str>,
) -> Response<Vec<u8>> {
    let Some(wanted) = wanted else {
        return empty(StatusCode::NOT_FOUND);
    };
    let shared = app.state::<Shared>();
    let Ok(path) = shared.with(|app| app.file_of(wanted.card, wanted.picture)) else {
        return empty(StatusCode::NOT_FOUND);
    };
    let piece = match read_piece(&path, range) {
        Ok(Some(piece)) => piece,
        Ok(None) => return empty(StatusCode::RANGE_NOT_SATISFIABLE),
        Err(_) => return empty(StatusCode::NOT_FOUND),
    };
    let length = piece.bytes.len() as u64;
    let mut response = guarded(Response::builder())
        .header(CONTENT_TYPE, mime_type(&path))
        .header(ACCEPT_RANGES, "bytes")
        .header(CONTENT_LENGTH, length);
    if piece.partial {
        let last = (piece.start + length).saturating_sub(1);
        response = response.status(StatusCode::PARTIAL_CONTENT).header(
            CONTENT_RANGE,
            format!("bytes {}-{last}/{}", piece.start, piece.total),
        );
    }
    response
        .body(piece.bytes)
        .unwrap_or_else(|_| empty(StatusCode::INTERNAL_SERVER_ERROR))
}

/// What every answer carries: the bytes are only data, never a page or a
/// script, and nothing is kept, as the file may change.
fn guarded(builder: tauri::http::response::Builder) -> tauri::http::response::Builder {
    builder
        .header(X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(CONTENT_SECURITY_POLICY, "sandbox; default-src 'none'")
        .header(CACHE_CONTROL, "no-store")
}

fn empty(status: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = status;
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cards_and_their_pictures_can_be_asked_for() {
        let card = CardId(12);
        assert_eq!(
            wanted("/card/12"),
            Some(Wanted {
                card,
                picture: None
            })
        );
        assert_eq!(
            wanted("/card/12/3"),
            Some(Wanted {
                card,
                picture: Some(3)
            })
        );
        for path in [
            "/",
            "/card",
            "/card/x",
            "/card/12/3/4",
            "/C:/Windows",
            "/card/12/../13",
        ] {
            assert_eq!(wanted(path), None, "{path}");
        }
    }
}
