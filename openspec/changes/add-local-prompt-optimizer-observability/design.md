# 设计：本地 Prompt Optimizer 观测 MVP

## 总体方案

第一阶段以“观测和评分”为边界，不改变模型输入，不做记忆回灌。

推荐实现路径：

1. 在配置层新增 `prompt_optimizer` 配置块。
2. 在核心 turn 生命周期中收集本轮 prompt、最终输出和模型请求元数据。
3. 通过独立 reporter 异步上报到本地 Langfuse v4。
4. 使用本地规则评分器生成 prompt score。
5. 可选启用 LLM 评估器异步分析 prompt，生成 LLM score 和优化建议。未指定 base_url 时复用当前会话 provider；未指定 model 时不传模型名，由远端使用默认模型。鉴权按显式 `api_key_env`、当前主会话、`~/.codex/auth.json` 兼容回退的顺序选择，确保不同入口默认与各自主会话一致。
6. trace 通过 Langfuse OTLP `/api/public/otel/v1/traces` 写入，score 通过 v4 兼容的 `/api/public/scores` 写入。

## 配置

建议配置项：

```toml
[prompt_optimizer]
enabled = false
langfuse_host = "http://localhost:3000"
public_key = ""
secret_key = ""
capture_content = false
redaction_enabled = true
max_input_chars = 12000
max_output_chars = 12000

[prompt_optimizer.local_evaluator]
enabled = false
base_url = "https://ai.shiningspace.com:8090"
model = ""
timeout_ms = 30000
max_input_chars = 12000
max_output_chars = 12000
```

配置原则：

- 默认关闭。
- `capture_content` 默认关闭，避免意外采集正文。
- 密钥不得硬编码到源码或测试快照。
- 所有正文必须经过长度上限控制。

## 数据模型

一次上报事件建议包含：

- `thread_id`
- `turn_id`
- `model`
- `provider`
- `latency_ms`
- `status`
- `error_message`
- `input`
- `output`
- `score`
- `score_reasons`
- `llm_score`
- `llm_score_reasons`
- `llm_suggestions`

输入和输出内容在 `capture_content = false` 时应为空或仅保留摘要元数据。

## 评分器

规则评分始终执行。启用 local_evaluator 后追加 LLM 分：未指定 base_url 时走会话远端 Responses API；显式远端 base_url 也走 Responses API，本机 loopback 走 Chat Completions。未指定 model 时不传模型名，由远端使用默认模型。API Key 优先使用显式 `api_key_env`，否则复用当前主会话鉴权；主会话无凭据时才读取 `~/.codex/auth.json` 兼容回退。

建议维度：

- `clarity`：目标是否明确。
- `specificity`：是否包含范围、约束、目标文件或命令。
- `context_quality`：是否提供错误日志、截图、现象、环境等上下文。
- `actionability`：是否能直接执行。
- `followup_risk`：是否大概率需要追问。

评分结果应可解释，每个低分维度都给出短原因。

## 本地模型分析

LLM 评估默认关闭。启用后，reporter 在主 turn 完成后后台调用评分模型返回结构化 JSON。远端使用 Responses API，本机 loopback 使用 chat completions。

要求：

- 不阻塞主 turn，不影响 Codex 正常回答。
- 超时、非 JSON、HTTP 错误或 Langfuse score 写入失败只记录 warning。
- 复用正文采集、脱敏和长度上限策略。
- 不将 evaluator 请求作为普通 Codex generation 重新采集，避免递归观测污染。
- 保留规则分 `prompt_quality`，额外写入模型分 `prompt_quality_llm`，便于对比两类评分。

## 上报策略

- 上报必须异步执行。
- Langfuse v4 trace 上报必须使用 OTLP 路径；旧 ingestion `trace-create` 和 `score-create` 在 `events_only` 模式下可能被拒绝或不落库。
- score 上报必须使用 `/api/public/scores`，并检查返回体中的 `errors` 字段，避免 HTTP 2xx 但单条事件失败被静默忽略。
- 上报失败不得影响模型请求和 UI 响应。
- 失败应记录 warning，并包含失败阶段和可诊断错误。
- reporter 应具备明确的超时，避免后台任务长期挂起。

## 隐私与安全

- 默认不采集正文。
- 正文采集需显式启用。
- 上报前应提供脱敏扩展点，至少预留密钥、token、邮箱、长路径和超长内容处理。
- 本阶段不将历史 prompt/output 注入模型上下文。

## 后续扩展

后续 change 可新增：

- `prompt_coach_memory` 本地经验记忆。
- 从 Langfuse 高低分样本提炼短规则。
- 将短规则按硬上限注入后续任务上下文。
- Langfuse Dataset/Experiment 自动对比。

## Codex 0.154.0 兼容说明

- 保留提示词优化、本地评分、状态栏、线程标题、自动等待和双入口能力。
- 适配上游会话鉴权、模型信息、TUI 本地设置和工具输出结构变化。
- 内置模型目录随上游升级，支持 `gpt-6-astra`；能否调用仍由账号权限和服务端开放范围决定。
- 原 custom `0051_thread_name_sources` 迁移顺延为 `0055`。启动时仅清理旧版 `0051_thread_name_sources` 和 `0052_thread_title_summary_states` 的迁移登记，再执行对应上游迁移和幂等的 `0055`；旧表及数据保持不变。
- 安装仅替换 `codex` 与匹配的 `codex-code-mode-host`，不覆盖 `~/.codex`、`~/.codex-grok` 的认证、配置和会话数据。
