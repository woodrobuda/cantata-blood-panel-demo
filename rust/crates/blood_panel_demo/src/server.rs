// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Minimal read-only viewer bound to 127.0.0.1 (GET only, no uploads).
//! Serves the existing Python static JS/HTML/CSS front end.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderValue, Method, Request, StatusCode};
use axum::response::Response;
use axum::Router;
use serde_json::Value;

const INDEX: &str = include_str!("../../../../blood_panel_demo/static/index.html");
const APP_JS: &str = include_str!("../../../../blood_panel_demo/static/app.js");
const STYLE: &str = include_str!("../../../../blood_panel_demo/static/style.css");

fn with_security(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    h.insert(
        "Content-Security-Policy",
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self'; style-src 'self'; frame-ancestors 'none'",
        ),
    );
    h.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("Referrer-Policy", HeaderValue::from_static("no-referrer"));
    h.insert("Cache-Control", HeaderValue::from_static("no-store"));
    resp
}

fn send(code: StatusCode, data: Vec<u8>, ctype: &'static str) -> Response {
    let mut resp = Response::new(Body::from(data));
    *resp.status_mut() = code;
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(ctype));
    with_security(resp)
}

async fn handle(State(state): State<Arc<Value>>, req: Request<Body>) -> Response {
    if req.method() != Method::GET {
        return send(
            StatusCode::METHOD_NOT_ALLOWED,
            b"not found".to_vec(),
            "text/plain",
        );
    }
    let path = req.uri().path();
    if path == "/api/state" {
        let body = serde_json::to_vec(state.as_ref()).unwrap_or_else(|_| b"{}".to_vec());
        return send(StatusCode::OK, body, "application/json");
    }
    if path == "/" {
        return send(
            StatusCode::OK,
            INDEX.as_bytes().to_vec(),
            "text/html; charset=utf-8",
        );
    }
    if path == "/app.js" {
        return send(
            StatusCode::OK,
            APP_JS.as_bytes().to_vec(),
            "text/javascript; charset=utf-8",
        );
    }
    if path == "/style.css" {
        return send(
            StatusCode::OK,
            STYLE.as_bytes().to_vec(),
            "text/css; charset=utf-8",
        );
    }
    send(StatusCode::NOT_FOUND, b"not found".to_vec(), "text/plain")
}

pub fn router(state: Value) -> Router {
    Router::new().fallback(handle).with_state(Arc::new(state))
}

pub async fn serve(state: Value, port: u16) -> Result<SocketAddr, String> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|e| e.to_string())?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let app = router(state);
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok(addr)
}

pub fn serve_blocking(state: Value, port: u16) -> Result<(), String> {
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    rt.block_on(async move {
        let addr = serve(state, port).await?;
        println!(
            "viewer: http://127.0.0.1:{}/  (Ctrl-C to stop)",
            addr.port()
        );
        tokio::signal::ctrl_c().await.map_err(|e| e.to_string())?;
        Ok(())
    })
}
