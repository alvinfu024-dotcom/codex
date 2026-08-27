use crate::config::PromptOptimizerLocalEvaluatorConfig;
use crate::prompt_optimizer::PromptOptimizerTurnSnapshot;
use crate::prompt_optimizer::capture_text;
use crate::prompt_optimizer::langfuse_span_id;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use serde_json::json;
use std::time::Duration;

const LOCAL_EVALUATOR_CHAT_COMPLETIONS_PATH: &str = "/chat/completions";
const LOCAL_EVALUATOR_SYSTEM_PROMPT: &str = r#"你是一个本地 Prompt 质量评估器。请只评估用户 prompt 是否足够清晰、具体、可执行，是否提供了必要上下文和验收标准。不要评估 assistant 回答是否正确。必须只返回 JSON。"#;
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

pub(crate) async fn evaluate_prompt_with_local_model(
    client: &codex_http_client::HttpClient,
    config: &PromptOptimizerLocalEvaluatorConfig,
    snapshot: &PromptOptimizerTurnSnapshot,
) -> anyhow::Result<LocalEvaluatorAnalysis> {
    let url = local_evaluator_url(&config.base_url);
    let response = client
        .post(url)
        .timeout(Duration::from_millis(config.timeout_ms))
        .json(&local_evaluator_request(config, snapshot))
        .send()
        .await?;
    let status = response.status();
    let body = response.text().await?;
    if !status.is_success() {
        anyhow::bail!("local prompt evaluator returned {status}: {body}");
    }
    parse_local_evaluator_response(&body)
}

pub(crate) fn local_evaluator_request(
    config: &PromptOptimizerLocalEvaluatorConfig,
    snapshot: &PromptOptimizerTurnSnapshot,
) -> Value {
    json!({
        "model": config.model,
        "temperature": 0,
        "response_format": { "type": "json_object" },
        "messages": [
            {
                "role": "system",
                "content": LOCAL_EVALUATOR_SYSTEM_PROMPT,
            },
            {
                "role": "user",
                "content": local_evaluator_user_prompt(config, snapshot),
            }
        ]
    })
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

fn local_evaluator_url(base_url: &str) -> String {
    format!(
        "{}/{}",
        base_url.trim_end_matches('/'),
        LOCAL_EVALUATOR_CHAT_COMPLETIONS_PATH.trim_start_matches('/')
    )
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
        "请评估下面这个用户 prompt 的质量，并返回 JSON：\n\
         {{\"score\":0.0到1.0,\"clarity\":0.0到1.0,\"specificity\":0.0到1.0,\
         \"context_quality\":0.0到1.0,\"actionability\":0.0到1.0,\
         \"followup_risk\":0.0到1.0,\"reasons\":[\"...\"],\"suggestions\":[\"...\"],\
         \"rewritten_prompt\":\"...\"}}\n\n\
         用户 prompt:\n{input}\n\n\
         assistant output 仅作为理解任务背景的参考，不评价答案正确性:\n{output}"
    )
}

pub(crate) fn parse_local_evaluator_response(body: &str) -> anyhow::Result<LocalEvaluatorAnalysis> {
    let response: Value = serde_json::from_str(body)?;
    let content = response["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("local evaluator response missing message content"))?;
    let analysis: LocalEvaluatorAnalysis = serde_json::from_str(content)?;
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
