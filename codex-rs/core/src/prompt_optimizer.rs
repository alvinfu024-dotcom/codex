use crate::config::PromptOptimizerConfig;
use crate::prompt_optimizer_local_evaluator::EvaluatorRuntime;
use crate::prompt_optimizer_local_evaluator::evaluate_prompt_with_local_model;
use crate::prompt_optimizer_local_evaluator::local_evaluator_score_payload;
use codex_http_client::ClientRouteClass;
use codex_http_client::HttpClient;
use codex_http_client::HttpClientFactory;
use codex_http_client::HttpResponse;
use codex_http_client::OutboundProxyPolicy;
use codex_login::AuthManager;
use codex_protocol::ThreadId;
use serde::Serialize;
use serde_json::Value;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use uuid::Uuid;

const LANGFUSE_OTLP_TRACES_PATH: &str = "/api/public/otel/v1/traces";
const LANGFUSE_SCORES_PATH: &str = "/api/public/scores";
const MIN_GOOD_PROMPT_WORDS: usize = 8;
const SHORT_PROMPT_WORDS: usize = 4;
const DEFAULT_SCORE_COMMENT_MAX_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PromptOptimizerScore {
    pub(crate) total: u8,
    pub(crate) clarity: u8,
    pub(crate) specificity: u8,
    pub(crate) context_quality: u8,
    pub(crate) actionability: u8,
    pub(crate) followup_risk: u8,
    pub(crate) reasons: Vec<String>,
}

#[derive(Clone)]
pub(crate) struct PromptOptimizerReporter {
    config: Arc<PromptOptimizerConfig>,
    client: Option<HttpClient>,
    outbound_proxy_policy: OutboundProxyPolicy,
    auth_manager: Option<Arc<AuthManager>>,
    session_provider_base_url: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct PromptOptimizerTurnSnapshot {
    pub(crate) thread_id: ThreadId,
    pub(crate) turn_id: String,
    pub(crate) model: String,
    pub(crate) provider: String,
    pub(crate) duration_ms: Option<i64>,
    pub(crate) error_message: Option<String>,
    pub(crate) input: Option<String>,
    pub(crate) output: Option<String>,
    pub(crate) score: PromptOptimizerScore,
}

#[derive(Debug, Clone)]
pub(crate) struct PromptOptimizerTurnFinish {
    pub(crate) thread_id: ThreadId,
    pub(crate) turn_id: String,
    pub(crate) model: String,
    pub(crate) provider: String,
    pub(crate) duration_ms: Option<i64>,
    pub(crate) fallback_output: Option<String>,
    pub(crate) error_message: Option<String>,
}

#[derive(Debug)]
pub(crate) struct PromptOptimizerTurnCollector {
    config: Arc<PromptOptimizerConfig>,
    state: Mutex<PromptOptimizerTurnState>,
}

#[derive(Debug, Default)]
struct PromptOptimizerTurnState {
    input: Option<String>,
    output_parts: Vec<String>,
    error_message: Option<String>,
}

impl PromptOptimizerReporter {
    pub(crate) fn new(
        config: &PromptOptimizerConfig,
        http_client_factory: HttpClientFactory,
        auth_manager: Option<Arc<AuthManager>>,
        session_provider_base_url: Option<String>,
    ) -> Self {
        let config = Arc::new(config.clone());
        let outbound_proxy_policy = http_client_factory.outbound_proxy_policy();
        let client = if config.enabled {
            let url = langfuse_url(&config.langfuse_host, LANGFUSE_OTLP_TRACES_PATH);
            match http_client_factory
                .build_client_without_request_logging(&url, ClientRouteClass::Other)
            {
                Ok(client) => Some(client),
                Err(err) => {
                    tracing::warn!(error = %err, "failed to build prompt optimizer HTTP client");
                    None
                }
            }
        } else {
            None
        };
        Self {
            config,
            client,
            outbound_proxy_policy,
            auth_manager,
            session_provider_base_url,
        }
    }

    #[cfg(test)]
    pub(crate) fn disabled() -> Self {
        Self {
            config: Arc::new(PromptOptimizerConfig::default()),
            client: None,
            outbound_proxy_policy: OutboundProxyPolicy::ReqwestDefault,
            auth_manager: None,
            session_provider_base_url: None,
        }
    }

    pub(crate) fn turn_collector(&self) -> Option<Arc<PromptOptimizerTurnCollector>> {
        if self.config.enabled {
            Some(Arc::new(PromptOptimizerTurnCollector {
                config: Arc::clone(&self.config),
                state: Mutex::new(PromptOptimizerTurnState::default()),
            }))
        } else {
            None
        }
    }

    pub(crate) fn submit(&self, snapshot: PromptOptimizerTurnSnapshot) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let config = Arc::clone(&self.config);
        let runtime = EvaluatorRuntime {
            http_client_factory: HttpClientFactory::new(self.outbound_proxy_policy),
            auth_manager: self.auth_manager.clone(),
            session_provider_base_url: self.session_provider_base_url.clone(),
        };
        tokio::spawn(async move {
            if let Err(err) = send_langfuse_event(&client, &config, snapshot, &runtime).await {
                tracing::warn!(error = %err, "failed to report prompt optimizer event");
            }
        });
    }
}

impl PromptOptimizerTurnCollector {
    pub(crate) async fn record_user_message(&self, message: &str) {
        let mut state = self.state.lock().await;
        if state.input.is_none() {
            state.input = Some(message.to_string());
        }
    }

    pub(crate) async fn record_agent_message(&self, message: &str) {
        self.state
            .lock()
            .await
            .output_parts
            .push(message.to_string());
    }

    pub(crate) async fn record_error(&self, message: &str) {
        self.state
            .lock()
            .await
            .error_message
            .replace(message.to_string());
    }

    pub(crate) async fn finish(
        &self,
        finish: PromptOptimizerTurnFinish,
    ) -> PromptOptimizerTurnSnapshot {
        let state = self.state.lock().await;
        let raw_input = state.input.clone().unwrap_or_default();
        let raw_output = if state.output_parts.is_empty() {
            finish.fallback_output.unwrap_or_default()
        } else {
            state.output_parts.join("\n\n")
        };
        let score = score_prompt(&raw_input);
        PromptOptimizerTurnSnapshot {
            thread_id: finish.thread_id,
            turn_id: finish.turn_id,
            model: finish.model,
            provider: finish.provider,
            duration_ms: finish.duration_ms,
            error_message: finish.error_message.or_else(|| state.error_message.clone()),
            input: capture_text(
                &raw_input,
                self.config.capture_content,
                self.config.redaction_enabled,
                self.config.max_input_chars,
            ),
            output: capture_text(
                &raw_output,
                self.config.capture_content,
                self.config.redaction_enabled,
                self.config.max_output_chars,
            ),
            score,
        }
    }
}

pub(crate) fn score_prompt(prompt: &str) -> PromptOptimizerScore {
    let normalized = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = normalized.split_whitespace().count();
    let has_code_context = contains_any(
        &normalized,
        &[
            "file", "文件", "path", "路径", "error", "错误", "log", "日志",
        ],
    );
    let has_goal = contains_any(
        &normalized,
        &[
            "实现",
            "修复",
            "优化",
            "检查",
            "review",
            "fix",
            "implement",
            "update",
        ],
    );
    let has_acceptance = contains_any(
        &normalized,
        &["验收", "通过", "测试", "期望", "expected", "should", "test"],
    );
    let has_constraints = contains_any(
        &normalized,
        &[
            "不要", "必须", "默认", "限制", "only", "must", "without", "avoid",
        ],
    );

    let clarity = if has_goal || words >= MIN_GOOD_PROMPT_WORDS {
        80
    } else if words <= SHORT_PROMPT_WORDS {
        35
    } else {
        60
    };
    let specificity = if has_code_context && has_constraints {
        85
    } else if has_code_context || has_constraints {
        65
    } else {
        45
    };
    let context_quality = if has_code_context { 80 } else { 45 };
    let actionability = if has_goal && (has_code_context || has_acceptance) {
        85
    } else if has_goal {
        65
    } else {
        45
    };
    let followup_risk = 100 - ((clarity + specificity + context_quality + actionability) / 4);
    let total = ((clarity + specificity + context_quality + actionability) / 4) as u8;

    let mut reasons = Vec::new();
    if words <= SHORT_PROMPT_WORDS {
        reasons.push("prompt is very short; it may require follow-up clarification".to_string());
    }
    if !has_goal {
        reasons.push("missing an explicit goal or action".to_string());
    }
    if !has_code_context {
        reasons.push("missing concrete code, file, error, screenshot, or log context".to_string());
    }
    if !has_acceptance {
        reasons.push("missing expected outcome or validation criteria".to_string());
    }
    if !has_constraints {
        reasons.push("missing constraints or non-goals".to_string());
    }
    if reasons.is_empty() {
        reasons.push("prompt includes enough goal and context for direct action".to_string());
    }

    PromptOptimizerScore {
        total,
        clarity: clarity as u8,
        specificity: specificity as u8,
        context_quality: context_quality as u8,
        actionability: actionability as u8,
        followup_risk: followup_risk as u8,
        reasons,
    }
}

pub(crate) fn capture_text(
    text: &str,
    capture_content: bool,
    redaction_enabled: bool,
    max_chars: usize,
) -> Option<String> {
    if !capture_content {
        return None;
    }
    let text = if redaction_enabled {
        redact_sensitive_text(text)
    } else {
        text.to_string()
    };
    Some(truncate_chars(&text, max_chars))
}

fn redact_sensitive_text(text: &str) -> String {
    crate::sensitive_data::redact_sensitive_text(text)
}

pub(crate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut truncated = text.chars().take(max_chars + 1).collect::<String>();
    if truncated.chars().count() <= max_chars {
        return truncated;
    }
    if let Some((idx, _)) = truncated.char_indices().nth(max_chars) {
        truncated.truncate(idx);
    }
    truncated.push('…');
    truncated
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    let lower = text.to_ascii_lowercase();
    needles.iter().any(|needle| lower.contains(needle))
}

async fn send_langfuse_event(
    client: &HttpClient,
    config: &PromptOptimizerConfig,
    snapshot: PromptOptimizerTurnSnapshot,
    runtime: &EvaluatorRuntime,
) -> anyhow::Result<()> {
    let trace_id = langfuse_trace_id(&snapshot);
    let trace_url = langfuse_url(&config.langfuse_host, LANGFUSE_OTLP_TRACES_PATH);
    let trace_response = client
        .post(trace_url)
        .basic_auth(&config.public_key, Some(&config.secret_key))
        .header("x-langfuse-ingestion-version", "4")
        .timeout(Duration::from_millis(config.timeout_ms))
        .json(&langfuse_otlp_trace_payload(&snapshot, &trace_id))
        .send()
        .await?;
    ensure_langfuse_success(trace_response, "OTLP trace").await?;

    let score_url = langfuse_url(&config.langfuse_host, LANGFUSE_SCORES_PATH);
    let score_response = client
        .post(score_url)
        .basic_auth(&config.public_key, Some(&config.secret_key))
        .timeout(Duration::from_millis(config.timeout_ms))
        .json(&langfuse_score_payload(&snapshot, &trace_id))
        .send()
        .await?;
    ensure_langfuse_success(score_response, "score").await?;
    if config.local_evaluator.enabled {
        report_local_evaluator_score(client, config, &snapshot, &trace_id, runtime).await?;
    }
    Ok(())
}

async fn report_local_evaluator_score(
    client: &HttpClient,
    config: &PromptOptimizerConfig,
    snapshot: &PromptOptimizerTurnSnapshot,
    trace_id: &str,
    runtime: &EvaluatorRuntime,
) -> anyhow::Result<()> {
    let analysis =
        evaluate_prompt_with_local_model(&config.local_evaluator, snapshot, runtime).await?;
    let score_url = langfuse_url(&config.langfuse_host, LANGFUSE_SCORES_PATH);
    let response = client
        .post(score_url)
        .basic_auth(&config.public_key, Some(&config.secret_key))
        .timeout(Duration::from_millis(config.timeout_ms))
        .json(&local_evaluator_score_payload(
            snapshot, trace_id, &analysis,
        ))
        .send()
        .await?;
    ensure_langfuse_success(response, "local evaluator score").await
}

async fn ensure_langfuse_success(response: HttpResponse, event_kind: &str) -> anyhow::Result<()> {
    let status = response.status();
    let body = response.text().await?;
    if !status.is_success() {
        anyhow::bail!("Langfuse {event_kind} returned {status}: {body}");
    }
    if body.trim().is_empty() {
        return Ok(());
    }
    let Ok(value) = serde_json::from_str::<Value>(&body) else {
        return Ok(());
    };
    if let Some(message) = langfuse_response_errors_message(&value) {
        anyhow::bail!("Langfuse {event_kind} returned errors: {message}");
    }
    Ok(())
}

fn langfuse_response_errors_message(value: &Value) -> Option<String> {
    let errors = value.get("errors")?.as_array()?;
    if errors.is_empty() {
        return None;
    }
    Some(
        errors
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("; "),
    )
}

fn langfuse_url(host: &str, path: &str) -> String {
    format!(
        "{}/{}",
        host.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn langfuse_trace_id(snapshot: &PromptOptimizerTurnSnapshot) -> String {
    Uuid::new_v5(
        &Uuid::NAMESPACE_URL,
        format!("{}:{}", snapshot.thread_id, snapshot.turn_id).as_bytes(),
    )
    .simple()
    .to_string()
}

pub(crate) fn langfuse_span_id(snapshot: &PromptOptimizerTurnSnapshot) -> String {
    Uuid::new_v5(
        &Uuid::NAMESPACE_URL,
        format!("{}:{}:span", snapshot.thread_id, snapshot.turn_id).as_bytes(),
    )
    .simple()
    .to_string()
    .chars()
    .take(16)
    .collect()
}

pub(crate) fn langfuse_otlp_trace_payload(
    snapshot: &PromptOptimizerTurnSnapshot,
    trace_id: &str,
) -> serde_json::Value {
    let status = if snapshot.error_message.is_some() {
        "error"
    } else {
        "success"
    };
    let now_unix_nano = chrono::Utc::now()
        .timestamp_nanos_opt()
        .unwrap_or_default()
        .to_string();
    json!({
        "resourceSpans": [{
            "resource": {
                "attributes": [
                    otlp_string_attr("service.name", "codex"),
                    otlp_string_attr("service.version", env!("CARGO_PKG_VERSION")),
                ]
            },
            "scopeSpans": [{
                "scope": { "name": "codex-prompt-optimizer" },
                "spans": [{
                    "traceId": trace_id,
                    "spanId": langfuse_span_id(snapshot),
                    "name": "codex-generation",
                    "kind": 2,
                    "startTimeUnixNano": now_unix_nano,
                    "endTimeUnixNano": now_unix_nano,
                    "attributes": [
                        otlp_string_attr("langfuse.observation.type", "generation"),
                        otlp_string_attr("langfuse.observation.input", snapshot.input.as_deref().unwrap_or("")),
                        otlp_string_attr("langfuse.observation.output", snapshot.output.as_deref().unwrap_or("")),
                        otlp_string_attr("langfuse.observation.metadata.thread_id", &snapshot.thread_id.to_string()),
                        otlp_string_attr("langfuse.observation.metadata.turn_id", &snapshot.turn_id),
                        otlp_string_attr("langfuse.observation.metadata.provider", &snapshot.provider),
                        otlp_string_attr("langfuse.observation.metadata.status", status),
                        otlp_string_attr("langfuse.observation.metadata.error_message", snapshot.error_message.as_deref().unwrap_or("")),
                        otlp_string_attr("gen_ai.request.model", &snapshot.model),
                        otlp_int_attr("gen_ai.response.duration_ms", snapshot.duration_ms.unwrap_or_default()),
                    ]
                }]
            }]
        }]
    })
}

pub(crate) fn langfuse_score_payload(
    snapshot: &PromptOptimizerTurnSnapshot,
    trace_id: &str,
) -> serde_json::Value {
    let score_comment = truncate_chars(
        &snapshot.score.reasons.join("; "),
        DEFAULT_SCORE_COMMENT_MAX_CHARS,
    );
    json!({
        "id": format!("{}-score", snapshot.turn_id),
        "traceId": trace_id,
        "observationId": langfuse_span_id(snapshot),
        "name": "prompt_quality",
        "value": f64::from(snapshot.score.total) / 100.0,
        "dataType": "NUMERIC",
        "comment": score_comment
    })
}

fn otlp_string_attr(key: &str, value: &str) -> serde_json::Value {
    json!({
        "key": key,
        "value": { "stringValue": value },
    })
}

fn otlp_int_attr(key: &str, value: i64) -> serde_json::Value {
    json!({
        "key": key,
        "value": { "intValue": value },
    })
}

#[cfg(test)]
#[path = "prompt_optimizer_tests.rs"]
mod tests;
