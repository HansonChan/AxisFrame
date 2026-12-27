// Stateless Streamable HTTP. Only the UI thread owns grants and the live document.
use super::*;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use tokio::sync::oneshot;

pub(super) const ADDRESS: &str = "127.0.0.1:8765";
pub(super) struct Server {
    pub rx: Receiver<Call>,
    stop: Option<oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
#[derive(Clone)]
struct Queue {
    tx: SyncSender<Call>,
    ctx: Context,
    host: String,
}
pub(super) struct Call {
    pub key: String,
    pub payload: J,
    pub pair: bool,
    pub reply: oneshot::Sender<(u16, J)>,
}
impl Call {
    pub fn send(self, status: u16, body: J) {
        let _ = self.reply.send((status, body));
    }
    pub fn done(self, result: Res<J>) {
        let id = self.payload["id"].clone();
        let body = match result {
            Ok(mut obj) => {
                let image = obj.as_object_mut().and_then(|o| o.remove("png"));
                let mut content = vec![json!({"type":"text","text":obj.to_string()})];
                if let Some(data) = image {
                    content.push(json!({"type":"image","mimeType":"image/png","data":data}));
                }
                json!({"content":content,"structuredContent":obj})
            }
            Err(e) => json!({"isError":true,"content":[{"type":"text","text":e}]}),
        };
        self.send(200, json!({"jsonrpc":"2.0","id":id,"result":body}))
    }
}
pub(super) fn start(ctx: &Context, address: &str) -> Res<Server> {
    let listener = std::net::TcpListener::bind(address).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let host = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .to_string();
    let (tx, rx) = sync_channel(16);
    let queue = Queue {
        tx,
        ctx: ctx.clone(),
        host,
    };
    let router = Router::new()
        .route(
            "/pair",
            post(
                |State(q): State<Queue>, h: HeaderMap, Json(body): Json<J>| {
                    request(q, h, body, true)
                },
            ),
        )
        .route(
            "/mcp",
            post(
                |State(q): State<Queue>, h: HeaderMap, Json(body): Json<J>| {
                    request(q, h, body, false)
                },
            ),
        )
        .layer(DefaultBodyLimit::max(512 * 1024))
        .with_state(queue);
    let (stop, quit) = oneshot::channel();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let thread = std::thread::Builder::new()
        .name("axisframe-mcp".into())
        .spawn(move || {
            runtime.block_on(async move {
                if let Ok(socket) = tokio::net::TcpListener::from_std(listener) {
                    let task = tokio::spawn(async move {
                        let _ = axum::serve(socket, router).await;
                    });
                    let _ = quit.await;
                    task.abort();
                }
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(Server {
        rx,
        stop: Some(stop),
        thread: Some(thread),
    })
}
async fn request(q: Queue, h: HeaderMap, payload: J, pair: bool) -> Response {
    if h.contains_key("origin") || h.get("host").and_then(|x| x.to_str().ok()) != Some(&q.host) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(raw) = h
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    use ring::digest::{SHA256, digest};
    let key = digest(&SHA256, raw.as_bytes())
        .as_ref()
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect();
    let (reply, rx) = oneshot::channel();
    if q.tx
        .try_send(Call {
            key,
            payload,
            pair,
            reply,
        })
        .is_err()
    {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    q.ctx.request_repaint();
    match tokio::time::timeout(Duration::from_secs(125), rx).await {
        Ok(Ok((202, _))) => StatusCode::ACCEPTED.into_response(),
        Ok(Ok((n, j))) => (
            StatusCode::from_u16(n).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(j),
        )
            .into_response(),
        _ => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
