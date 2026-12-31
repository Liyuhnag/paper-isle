// The public router only sees a single in-memory session. It has no window,
// project paths, editor commands, agent handles, or access to local storage.
mod tunnel;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use rand::{Rng, rngs::OsRng};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::net::TcpListener;
use uuid::Uuid;

type Shared = Arc<Mutex<Session>>;

pub struct Bridge(Mutex<Shared>);

impl Default for Bridge {
    fn default() -> Self {
        let initial = Session::new(Phase::Off(""));
        Self(Mutex::new(Arc::new(Mutex::new(initial))))
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop();
    }
}

enum Phase {
    Off(&'static str),
    Starting,
    Invite {
        host: String,
        pin: String,
        tries: u8,
    },
    Confirm {
        token: Uuid,
        check: String,
    },
    Paired {
        token: Uuid,
        book: Option<Book>,
        seen: Instant,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    title: String,
    text: String,
}

struct Book {
    id: String,
    draft: Draft,
}

struct Session {
    phase: Phase,
    expires: Instant,
    tunnel: Option<tunnel::Tunnel>,
}

impl Session {
    fn new(phase: Phase) -> Self {
        Self {
            phase,
            expires: Instant::now() + Duration::from_secs(150),
            tunnel: None,
        }
    }

    fn invite(&mut self, host: String) {
        self.phase = Phase::Invite {
            host,
            pin: format!("{:06}", OsRng.gen_range(0..1_000_000)),
            tries: 5,
        };
        self.expires = Instant::now() + Duration::from_secs(300);
    }

    fn stop(&mut self, reason: &'static str) {
        self.phase = Phase::Off(reason);
        self.tunnel = None;
    }

    fn expire(&mut self) {
        if Instant::now() >= self.expires {
            match self.phase {
                Phase::Starting => self.stop("Cloudflare 连接超时，请检查网络后重试。"),
                Phase::Invite { .. } | Phase::Confirm { .. } => {
                    self.stop("连接码已过期，请重新生成。")
                }
                _ => {}
            }
        }
    }

    fn status(&mut self) -> Value {
        self.expire();
        let seconds = self
            .expires
            .saturating_duration_since(Instant::now())
            .as_secs()
            + 1;
        match &self.phase {
            Phase::Off(message) => json!({"phase":"off", "message":message}),
            Phase::Starting => json!({"phase":"starting"}),
            Phase::Invite { host, pin, .. } => json!({
                "phase":"invite", "code":format!("{host}.{pin}"), "seconds":seconds,
            }),
            Phase::Confirm { check, .. } => {
                json!({"phase":"confirm", "check":check, "seconds":seconds})
            }
            Phase::Paired { book, seen, .. } => json!({
                "phase":"paired", "title":book.as_ref().map(|b| &b.draft.title),
                "online":seen.elapsed() < Duration::from_secs(25),
            }),
        }
    }

    fn approve(&mut self, expected: &str) -> Result<(), String> {
        self.expire();
        match &self.phase {
            Phase::Confirm { token, check } if check == expected => {
                self.phase = Phase::Paired {
                    token: *token,
                    book: None,
                    seen: Instant::now(),
                };
                Ok(())
            }
            _ => Err("配对请求已失效，请重新连接。".into()),
        }
    }

    fn share(&mut self, draft: Option<Draft>) -> Result<(), String> {
        let Phase::Paired { book, .. } = &mut self.phase else {
            return Err("请先连接 iPhone。".into());
        };
        if let Some(d) = &draft {
            if d.title.is_empty() || d.title.len() > 512 || d.title.contains(['/', '\\']) {
                return Err("文稿标题无效。".into());
            }
            if d.text.len() > 1024 * 1024 {
                return Err("目前可发送 1 MB 以内的 Markdown 文稿。".into());
            }
        }
        *book = draft.map(|draft| Book {
            id: Uuid::new_v4().to_string(),
            draft,
        });
        Ok(())
    }
}

fn token(headers: &HeaderMap) -> Result<Uuid, StatusCode> {
    let raw = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    Uuid::parse_str(raw)
        .ok()
        .filter(|u| u.get_version_num() == 4)
        .ok_or(StatusCode::UNAUTHORIZED)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    pin: String,
}

async fn pair(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Pair>,
) -> Result<Json<Value>, StatusCode> {
    let token = token(&headers)?;
    let mut session = state.lock().unwrap();
    session.expire();
    let Phase::Invite { pin, tries, .. } = &mut session.phase else {
        return Err(StatusCode::GONE);
    };
    if *pin != body.pin {
        *tries -= 1;
        if *tries == 0 {
            session.stop("连接码错误次数过多，请重新生成。");
        }
        return Err(StatusCode::FORBIDDEN);
    }
    let check = format!("{:04}", OsRng.gen_range(0..10_000));
    session.phase = Phase::Confirm {
        token,
        check: check.clone(),
    };
    Ok(Json(json!({"check":check})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Refresh {
    known: Option<String>,
}

async fn shelf(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Refresh>,
) -> Result<Response, StatusCode> {
    let credential = token(&headers)?;
    let mut session = state.lock().unwrap();
    session.expire();
    match &mut session.phase {
        Phase::Confirm { token, .. } if *token == credential => {
            Ok(StatusCode::ACCEPTED.into_response())
        }
        Phase::Paired { token, book, seen } if *token == credential => {
            *seen = Instant::now();
            let Some(book) = book else {
                return Ok(Json(json!({"book":null})).into_response());
            };
            if body.known.as_ref() == Some(&book.id) {
                return Ok(StatusCode::NO_CONTENT.into_response());
            }
            Ok(Json(json!({"book":{
                "id":book.id, "title":book.draft.title, "text":book.draft.text
            }}))
            .into_response())
        }
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}

async fn leave(State(state): State<Shared>, headers: HeaderMap) -> Result<StatusCode, StatusCode> {
    let device = token(&headers)?;
    let mut session = state.lock().unwrap();
    match &session.phase {
        Phase::Confirm { token, .. } | Phase::Paired { token, .. } if *token == device => {
            // Revoke immediately. The supervisor closes the tunnel after the response.
            session.phase = Phase::Off("iPhone 已断开连接。");
            Ok(StatusCode::NO_CONTENT)
        }
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}

fn router(state: Shared) -> Router {
    Router::new()
        .route("/v1/pair", post(pair))
        .route("/v1/shelf", post(shelf))
        .route("/v1/leave", post(leave))
        .layer(DefaultBodyLimit::max(1024))
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
                response
            },
        ))
        .with_state(state)
}

impl Bridge {
    fn current(&self) -> Shared {
        self.0.lock().unwrap().clone()
    }

    async fn start(&self) -> Result<(), String> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| "无法启动本地连接。")?;
        let port = listener
            .local_addr()
            .map_err(|_| "无法读取本地端口。")?
            .port();
        let mut active = self.0.lock().unwrap();
        if !matches!(active.lock().unwrap().phase, Phase::Off(_)) {
            return Err("已有连接，请先停止。".into());
        }
        // Never let a request from an old listener observe a later pairing.
        let state = Arc::new(Mutex::new(Session::new(Phase::Starting)));
        let child = tunnel::start(port, state.clone())?;
        state.lock().unwrap().tunnel = Some(child);
        *active = state.clone();
        tokio::spawn(async move {
            let server = axum::serve(listener, router(state.clone()));
            tokio::select! {
                _ = server => state.lock().unwrap().stop("本地服务已停止。"),
                _ = async {
                    loop {
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        let mut session = state.lock().unwrap();
                        session.expire();
                        if matches!(session.phase, Phase::Off(_)) {
                            session.tunnel = None;
                            break;
                        }
                    }
                } => {}
            }
        });
        Ok(())
    }

    pub fn stop(&self) {
        self.current().lock().unwrap().stop("");
    }
}

mod settings;
pub use settings::section;

#[cfg(test)]
mod tests;

// Exercise native controls independently of cloudflared and the public network.
#[cfg(feature = "smoke")]
impl Bridge {
    pub fn mock_invitation(&self) {
        self.current()
            .lock()
            .unwrap()
            .invite("paper-isle-test".into());
    }

    pub fn mock_device(&self) {
        self.current().lock().unwrap().phase = Phase::Confirm {
            token: Uuid::new_v4(),
            check: "0123".into(),
        };
    }

    pub fn mock_shared(&self) -> Option<(String, String)> {
        let session = self.current();
        let state = session.lock().unwrap();
        if let Phase::Paired {
            book: Some(book), ..
        } = &state.phase
        {
            Some((book.draft.title.clone(), book.draft.text.clone()))
        } else {
            None
        }
    }

    pub fn mock_status(&self) -> String {
        self.current().lock().unwrap().status()["phase"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}
