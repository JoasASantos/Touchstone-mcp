//! Touchstone MCP server.
//!
//! A minimal, dependency-light Model Context Protocol server over stdio
//! (newline-delimited JSON-RPC 2.0). It exposes the verification layer as three
//! tools:
//!
//! - `verify.response` — `{ output, sources }` → full verdict report
//! - `verify.claims`   — `{ claims, sources }` → verdicts for given claims
//! - `ground.bind`     — `{ claim, sources }` → bound evidence spans
//!
//! The server wires up the dependency-free [`LexicalVerifier`] so it runs with
//! no external LLM or execution environment. A richer deployment would inject
//! those verifiers and link the crate directly instead.

use std::sync::Arc;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use touchstone::model::{Claim, Source, SpanRef};
use touchstone::verifiers::LexicalVerifier;
use touchstone::VerificationPipeline;

const PROTOCOL_VERSION: &str = "2024-11-05";

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let pipeline = build_pipeline();

    let stdin = tokio::io::stdin();
    let mut reader = BufReader::new(stdin).lines();
    let mut stdout = tokio::io::stdout();

    while let Ok(Some(line)) = reader.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(req) => handle(&pipeline, req).await,
            Err(e) => Some(error_response(Value::Null, -32700, &format!("parse error: {e}"))),
        };
        // Notifications (no id) produce no response.
        if let Some(resp) = response {
            let mut bytes = serde_json::to_vec(&resp).unwrap_or_default();
            bytes.push(b'\n');
            if stdout.write_all(&bytes).await.is_err() {
                break;
            }
            let _ = stdout.flush().await;
        }
    }
}

fn build_pipeline() -> VerificationPipeline {
    VerificationPipeline::builder()
        .verifier(Arc::new(LexicalVerifier::new()))
        .build()
}

/// Dispatch a single JSON-RPC request. Returns `None` for notifications.
async fn handle(pipeline: &VerificationPipeline, req: Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");

    // Notifications have no id; we acknowledge by staying silent.
    let is_notification = id.is_none();

    let result: std::result::Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "touchstone", "version": env!("CARGO_PKG_VERSION") }
        })),
        "notifications/initialized" | "initialized" => return None,
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tools_list()),
        "tools/call" => tools_call(pipeline, req.get("params")).await,
        other => Err((-32601, format!("method not found: {other}"))),
    };

    if is_notification {
        return None;
    }
    let id = id.unwrap_or(Value::Null);
    Some(match result {
        Ok(value) => json!({ "jsonrpc": "2.0", "id": id, "result": value }),
        Err((code, msg)) => error_response(id, code, &msg),
    })
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools_list() -> Value {
    let source_schema = json!({
        "type": "array",
        "items": {
            "type": "object",
            "properties": { "id": {"type": "string"}, "text": {"type": "string"} },
            "required": ["id", "text"]
        }
    });
    json!({
        "tools": [
            {
                "name": "verify.response",
                "description": "Verify a raw LLM output against its sources; returns a per-claim verdict report.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "output": {"type": "string"}, "sources": source_schema },
                    "required": ["output", "sources"]
                }
            },
            {
                "name": "verify.claims",
                "description": "Verify an explicit list of claim strings against sources.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "claims": { "type": "array", "items": {"type": "string"} },
                        "sources": source_schema
                    },
                    "required": ["claims", "sources"]
                }
            },
            {
                "name": "ground.bind",
                "description": "Bind a single claim to evidence spans drawn from the sources.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "claim": {"type": "string"}, "sources": source_schema },
                    "required": ["claim", "sources"]
                }
            }
        ]
    })
}

async fn tools_call(
    pipeline: &VerificationPipeline,
    params: Option<&Value>,
) -> std::result::Result<Value, (i64, String)> {
    let params = params.ok_or((-32602, "missing params".to_string()))?;
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "missing tool name".to_string()))?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));

    let payload = match name {
        "verify.response" => {
            let output = str_field(&args, "output")?;
            let sources = parse_sources(&args)?;
            let report = pipeline
                .verify_response(&output, &sources)
                .await
                .map_err(|e| (-32000, e.to_string()))?;
            serde_json::to_value(report).map_err(|e| (-32603, e.to_string()))?
        }
        "verify.claims" => {
            let claims = parse_claims(&args)?;
            let sources = parse_sources(&args)?;
            let report = pipeline
                .verify_claims(&claims, &sources)
                .await
                .map_err(|e| (-32000, e.to_string()))?;
            serde_json::to_value(report).map_err(|e| (-32603, e.to_string()))?
        }
        "ground.bind" => {
            let claim_text = str_field(&args, "claim")?;
            let sources = parse_sources(&args)?;
            let claim = Claim::new(claim_text, vec![]);
            let evidence = pipeline.bind(&claim, &sources);
            json!({ "claim": claim, "evidence": evidence })
        }
        other => return Err((-32602, format!("unknown tool: {other}"))),
    };

    // MCP tool results wrap content; we return the JSON as text content.
    let text = serde_json::to_string_pretty(&payload).map_err(|e| (-32603, e.to_string()))?;
    Ok(json!({ "content": [ { "type": "text", "text": text } ], "isError": false }))
}

fn str_field(args: &Value, key: &str) -> std::result::Result<String, (i64, String)> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or((-32602, format!("missing string field '{key}'")))
}

fn parse_sources(args: &Value) -> std::result::Result<Vec<Source>, (i64, String)> {
    let arr = args
        .get("sources")
        .and_then(Value::as_array)
        .ok_or((-32602, "missing 'sources' array".to_string()))?;
    let mut out = Vec::with_capacity(arr.len());
    for s in arr {
        let id = s.get("id").and_then(Value::as_str).ok_or((-32602, "source.id required".to_string()))?;
        let text = s.get("text").and_then(Value::as_str).ok_or((-32602, "source.text required".to_string()))?;
        out.push(Source { id: id.to_string(), text: text.to_string() });
    }
    Ok(out)
}

fn parse_claims(args: &Value) -> std::result::Result<Vec<Claim>, (i64, String)> {
    let arr = args
        .get("claims")
        .and_then(Value::as_array)
        .ok_or((-32602, "missing 'claims' array".to_string()))?;
    Ok(arr
        .iter()
        .filter_map(Value::as_str)
        .map(|t| Claim::new(t, vec![SpanRef { start: 0, end: t.chars().count() }]))
        .collect())
}
