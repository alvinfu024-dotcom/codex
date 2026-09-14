use crate::config::PromptOptimizerLocalEvaluatorConfig;
use crate::prompt_optimizer::PromptOptimizerTurnSnapshot;
use crate::prompt_optimizer::capture_text;
use crate::prompt_optimizer::langfuse_span_id;
use anyhow::Context;
use codex_http_client::ClientRouteClass;
use codex_http_client::HttpClient;
use codex_http_client::HttpClientFactory;
use codex_login::AuthCredentialsStoreMode;
use codex_login::AuthKeyringBackendKind;
use codex_login::AuthManager;
use codex_login::load_auth_dot_json;
use http::HeaderMap;
use http::HeaderValue;
use http::header::AUTHORIZATION;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use serde_json::json;
use std::env;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use url::Url;

const LOCAL_EVALUATOR_CHAT_COMPLETIONS_PATH: &str = "/chat/completions";
const SESSION_EVALUATOR_RESPONSES_PATH: &str = "/responses";
const LOCAL_EVALUATOR_SYSTEM_PROMPT: &str = r#"你是一个 Prompt 质量评估器。请只评估用户 prompt 是否足够清晰、具体、可执行，是否提供了必要上下文和验收标准。不要评估 assistant 回答是否正确。必须只返回 JSON。"#;
const LOCAL_EVALUATOR_MAX_COMMENT_CHARS: usize = 1_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct LocalEvaluatorAnalysis {
    pub(crate) score: f64,
    #[serde(default)]
    pub(crate) clarity: Option<f64>,
    #[serde(default)]
    pub(crate) specificity: Option<f64>,
    #[serde(default)]
    pub(crate) context_quality: Option<f64>,
    #[serde(default)]
    pub(crate) actionability: Option<f64>,
    #[serde(default)]
    pub(crate) followup_risk: Option<f64>,
    #[serde(default)]
    pub(crate) reasons: Vec<String>,
    #[serde(default)]
    pub(crate) suggestions: Vec<String>,
    #[serde(default)]
    pub(crate) rewritten_prompt: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvaluatorProtocol {
    ChatCompletions,
    Responses,
}

#[derive(Debug, Clone)]
pub(crate) struct EvaluatorTarget {
    pub(crate) url: String,
    pub(crate) model: String,
    pub(crate) protocol: EvaluatorProtocol,
    pub(crate) auth_headers: HeaderMap,
}

pub(crate) struct EvaluatorRuntime {
    pub http_client_factory: HttpClientFactory,
    pub auth_manager: Option<Arc<AuthManager>>,
    pub session_provider_base_url: Option<String>,
}

/// 调用评分模型并解析 JSON 结果。
///
/// 显式远端 `base_url` 走 Responses API；本机 loopback 走 Chat Completions。
/// 鉴权优先读取 `api_key_env`，否则使用 `~/.codex/auth.json` 的 OPENAI_API_KEY。
/// `model` 为空时不传模型名，由远端使用默认模型。
pub(crate) async fn evaluate_prompt_with_local_model(
    config: &PromptOptimizerLocalEvaluatorConfig,
    snapshot: &PromptOptimizerTurnSnapshot,
    runtime: &EvaluatorRuntime,
) -> anyhow::Result<LocalEvaluatorAnalysis> {
    let target = resolve_evaluator_target(config, snapshot, runtime)?;
    tracing::info!(
        model = %target.model,
        protocol = ?target.protocol,
        "prompt optimizer llm score request"
    );
    let client = runtime
        .http_client_factory
        .build_client_without_request_logging(&target.url, ClientRouteClass::Api)
        .with_context(|| format!("failed to build prompt evaluator client for {}", target.url))?;
    let body = evaluator_request_body(config, snapshot, &target);
    send_evaluator_request(&client, config, &target, &body).await
}

/// 解析评分目标。
///
/// 本机地址走 Chat Completions；远端 URL 或会话 provider 走 Responses API。
pub(crate) fn resolve_evaluator_target(
    config: &PromptOptimizerLocalEvaluatorConfig,
    _snapshot: &PromptOptimizerTurnSnapshot,
    runtime: &EvaluatorRuntime,
) -> anyhow::Result<EvaluatorTarget> {
    let model = resolved_evaluator_model(config);
    let auth_headers = evaluator_auth_headers(config, runtime);
    if !config.base_url.trim().is_empty() {
        if is_loopback_base_url(&config.base_url) {
            return Ok(EvaluatorTarget {
                url: join_url(&config.base_url, LOCAL_EVALUATOR_CHAT_COMPLETIONS_PATH),
                model,
                protocol: EvaluatorProtocol::ChatCompletions,
                auth_headers,
            });
        }
        return Ok(EvaluatorTarget {
            url: join_url(&config.base_url, SESSION_EVALUATOR_RESPONSES_PATH),
            model,
            protocol: EvaluatorProtocol::Responses,
            auth_headers,
        });
    }
    let base_url = runtime
        .session_provider_base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow::anyhow!("session provider base_url is empty"))?;
    Ok(EvaluatorTarget {
        url: join_url(base_url, SESSION_EVALUATOR_RESPONSES_PATH),
        model,
        protocol: EvaluatorProtocol::Responses,
        auth_headers,
    })
}

pub(crate) fn resolved_evaluator_model(config: &PromptOptimizerLocalEvaluatorConfig) -> String {
    // 未指定时不填 model，由远端网关使用默认模型。
    config.model.trim().to_string()
}

pub(crate) fn local_evaluator_request(
    config: &PromptOptimizerLocalEvaluatorConfig,
    snapshot: &PromptOptimizerTurnSnapshot,
) -> Value {
    chat_completions_request(
        &resolved_evaluator_model(config),
        &local_evaluator_user_prompt(config, snapshot),
    )
}

pub(crate) fn local_evaluator_score_payload(
    snapshot: &PromptOptimizerTurnSnapshot,
    trace_id: &str,
    analysis: &LocalEvaluatorAnalysis,
) -> Value {
    json!({
        "id": format!("{}-llm-score", snapshot.turn_id),
        "traceId": trace_id,
        "observationId": langfuse_span_id(snapshot),
        "name": "prompt_quality_llm",
        "value": clamp_score(analysis.score),
        "dataType": "NUMERIC",
        "comment": evaluator_comment(analysis),
    })
}

pub(crate) fn parse_local_evaluator_response(body: &str) -> anyhow::Result<LocalEvaluatorAnalysis> {
    let response: Value = serde_json::from_str(body)?;
    let content = extract_evaluator_content(&response)
        .ok_or_else(|| anyhow::anyhow!("prompt evaluator response missing message content"))?;
    let analysis: LocalEvaluatorAnalysis = match content {
        Value::String(text) => serde_json::from_str(&strip_json_fences(&text))?,
        Value::Object(_) => serde_json::from_value(content)?,
        other => anyhow::bail!("prompt evaluator content has unsupported type: {other}"),
    };
    Ok(LocalEvaluatorAnalysis {
        score: clamp_score(analysis.score),
        clarity: analysis.clarity.map(clamp_score),
        specificity: analysis.specificity.map(clamp_score),
        context_quality: analysis.context_quality.map(clamp_score),
        actionability: analysis.actionability.map(clamp_score),
        followup_risk: analysis.followup_risk.map(clamp_score),
        reasons: analysis.reasons,
        suggestions: analysis.suggestions,
        rewritten_prompt: analysis.rewritten_prompt,
    })
}

async fn send_evaluator_request(
    client: &HttpClient,
    config: &PromptOptimizerLocalEvaluatorConfig,
    target: &EvaluatorTarget,
    body: &Value,
) -> anyhow::Result<LocalEvaluatorAnalysis> {
    let mut request = client
        .post(&target.url)
        .timeout(Duration::from_millis(config.timeout_ms));
    if !target.auth_headers.is_empty() {
        request = request.headers(target.auth_headers.clone());
    }
    let response = request.json(body).send().await?;
    let status = response.status();
    let response_body = response.text().await?;
    if !status.is_success() {
        anyhow::bail!("prompt evaluator returned {status}: {response_body}");
    }
    parse_local_evaluator_response(&response_body)
}

fn evaluator_request_body(
    config: &PromptOptimizerLocalEvaluatorConfig,
    snapshot: &PromptOptimizerTurnSnapshot,
    target: &EvaluatorTarget,
) -> Value {
    let user_prompt = local_evaluator_user_prompt(config, snapshot);
    match target.protocol {
        EvaluatorProtocol::ChatCompletions => local_evaluator_request(config, snapshot),
        EvaluatorProtocol::Responses => responses_request(&target.model, &user_prompt),
    }
}

fn chat_completions_request(model: &str, user_prompt: &str) -> Value {
    with_optional_model(
        json!({
            "temperature": 0,
            "response_format": { "type": "json_object" },
            "messages": [
                {
                    "role": "system",
                    "content": LOCAL_EVALUATOR_SYSTEM_PROMPT,
                },
                {
                    "role": "user",
                    "content": user_prompt,
                }
            ]
        }),
        model,
    )
}

pub(crate) fn responses_request(model: &str, user_prompt: &str) -> Value {
    with_optional_model(
        json!({
            "instructions": LOCAL_EVALUATOR_SYSTEM_PROMPT,
            "input": user_prompt,
            "stream": false,
            "store": false,
        }),
        model,
    )
}

fn with_optional_model(mut body: Value, model: &str) -> Value {
    if !model.trim().is_empty() {
        body["model"] = json!(model);
    }
    body
}

fn local_evaluator_user_prompt(
    config: &PromptOptimizerLocalEvaluatorConfig,
    snapshot: &PromptOptimizerTurnSnapshot,
) -> String {
    let input = capture_text(
        snapshot.input.as_deref().unwrap_or_default(),
        /*capture_content*/ true,
        /*redaction_enabled*/ true,
        config.max_input_chars,
    )
    .unwrap_or_default();
    let output = capture_text(
        snapshot.output.as_deref().unwrap_or_default(),
        /*capture_content*/ true,
        /*redaction_enabled*/ true,
        config.max_output_chars,
    )
    .unwrap_or_default();
    format!(
        "请评估下面这个用户 prompt 的质量，并返回 JSON：\
         {{\"score\":0.0到1.0,\"clarity\":0.0到1.0,\"specificity\":0.0到1.0,\
         \"context_quality\":0.0到1.0,\"actionability\":0.0到1.0,\
         \"followup_risk\":0.0到1.0,\"reasons\":[\"...\"],\"suggestions\":[\"...\"],\
         \"rewritten_prompt\":\"...\"}}\n\n\
         用户 prompt:\n{input}\n\n\
         assistant output 仅作为理解任务背景的参考，不评价答案正确性:\n{output}"
    )
}

fn evaluator_auth_headers(
    config: &PromptOptimizerLocalEvaluatorConfig,
    runtime: &EvaluatorRuntime,
) -> HeaderMap {
    let session_auth = session_auth_headers(runtime.auth_manager.as_deref());
    let gpt_auth = auth_headers_from_codex_home(&default_gpt_codex_home());
    select_evaluator_auth_headers(
        configured_api_key(config).as_deref(),
        session_auth,
        gpt_auth,
    )
}

/// 按“显式配置、当前主会话、兼容回退”的顺序选择评分请求鉴权。
///
/// 当前主会话优先于固定 GPT Home，保证不同 `CODEX_HOME` 入口不会串用 API Key；
/// 仅当主会话没有可用鉴权时，才兼容读取 `~/.codex/auth.json`。
fn select_evaluator_auth_headers(
    configured_api_key: Option<&str>,
    session_auth: HeaderMap,
    fallback_auth: HeaderMap,
) -> HeaderMap {
    if let Some(api_key) = configured_api_key.filter(|value| !value.trim().is_empty()) {
        return bearer_auth_headers(api_key.trim());
    }
    if !session_auth.is_empty() {
        return session_auth;
    }
    fallback_auth
}

/// 读取 GPT 入口 `~/.codex/auth.json` 中的 API Key，仅作为无会话鉴权时的兼容回退。
pub(crate) fn auth_headers_from_codex_home(codex_home: &Path) -> HeaderMap {
    let auth = load_auth_dot_json(
        codex_home,
        AuthCredentialsStoreMode::File,
        AuthKeyringBackendKind::Direct,
    )
    .ok()
    .flatten();
    let Some(api_key) = auth
        .and_then(|auth| auth.openai_api_key)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return HeaderMap::new();
    };
    bearer_auth_headers(&api_key)
}

fn default_gpt_codex_home() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("/"))
        .join(".codex")
}

fn configured_api_key(config: &PromptOptimizerLocalEvaluatorConfig) -> Option<String> {
    let env_name = config.api_key_env.trim();
    if env_name.is_empty() {
        return None;
    }
    env::var(env_name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn bearer_auth_headers(api_key: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let Ok(value) = HeaderValue::from_str(&format!("Bearer {api_key}")) else {
        return headers;
    };
    headers.insert(AUTHORIZATION, value);
    headers
}

fn session_auth_headers(auth_manager: Option<&AuthManager>) -> HeaderMap {
    let Some(auth) = auth_manager.and_then(AuthManager::auth_cached) else {
        return HeaderMap::new();
    };
    codex_model_provider::auth_provider_from_auth(&auth).to_auth_headers()
}

fn is_loopback_base_url(base_url: &str) -> bool {
    let Ok(url) = Url::parse(base_url.trim()) else {
        return false;
    };
    matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "::1"))
}

fn extract_evaluator_content(response: &Value) -> Option<Value> {
    if let Some(content) = response
        .pointer("/choices/0/message/content")
        .cloned()
        .filter(|value| !value.is_null())
    {
        return Some(content);
    }
    if let Some(output_text) = response.get("output_text").cloned().filter(|value| {
        value.as_str().is_some_and(|text| !text.trim().is_empty()) || value.is_object()
    }) {
        return Some(output_text);
    }
    extract_responses_output_text(response)
}

fn extract_responses_output_text(response: &Value) -> Option<Value> {
    let output = response.get("output")?.as_array()?;
    for item in output {
        if let Some(text) = item.get("text").cloned().filter(|value| {
            value.as_str().is_some_and(|text| !text.trim().is_empty()) || value.is_object()
        }) {
            return Some(text);
        }
        let Some(content) = item.get("content") else {
            continue;
        };
        if let Some(text) = content.as_str().filter(|text| !text.trim().is_empty()) {
            return Some(Value::String(text.to_string()));
        }
        let Some(parts) = content.as_array() else {
            continue;
        };
        for part in parts {
            if let Some(text) = part.get("text").cloned().filter(|value| {
                value.as_str().is_some_and(|text| !text.trim().is_empty()) || value.is_object()
            }) {
                return Some(text);
            }
        }
    }
    None
}

fn strip_json_fences(text: &str) -> String {
    let trimmed = text.trim();
    let Some(rest) = trimmed.strip_prefix("```") else {
        return trimmed.to_string();
    };
    let rest = rest
        .strip_prefix("json")
        .unwrap_or(rest)
        .trim_start_matches('\n');
    rest.strip_suffix("```").unwrap_or(rest).trim().to_string()
}

fn join_url(base_url: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base_url.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn evaluator_comment(analysis: &LocalEvaluatorAnalysis) -> String {
    let mut parts = Vec::new();
    if !analysis.reasons.is_empty() {
        parts.push(format!("reasons: {}", analysis.reasons.join("; ")));
    }
    if !analysis.suggestions.is_empty() {
        parts.push(format!("suggestions: {}", analysis.suggestions.join("; ")));
    }
    if let Some(rewritten_prompt) = &analysis.rewritten_prompt {
        parts.push(format!("rewritten_prompt: {rewritten_prompt}"));
    }
    let comment = parts.join("\n");
    crate::prompt_optimizer::truncate_chars(&comment, LOCAL_EVALUATOR_MAX_COMMENT_CHARS)
}

fn clamp_score(score: f64) -> f64 {
    if score.is_finite() {
        score.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
#[path = "prompt_optimizer_local_evaluator_tests.rs"]
mod tests;
