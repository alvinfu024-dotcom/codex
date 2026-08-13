# 提案：本地 Prompt Optimizer 观测 MVP

## 背景

用户希望在 Codex 中形成“提问得分、优化建议、对比实验、持续学习”的闭环。该能力需要记录 prompt、回答、模型调用元数据，并将结果呈现在本地 Langfuse 看板中，后续再逐步沉淀为可回灌的提问改进规则。

当前 Codex 核心实现是 Rust，模型请求链路在 `codex-rs/core` 中，仓库已有 OpenTelemetry 和 tracing 基础设施。因此第一阶段不引入 Node.js Langfuse SDK，而是优先复用 Rust/OTEL 或轻量 HTTP 上报链路。

## 目标

- 在默认关闭的前提下，支持将 Codex 每轮交互上报到本地 Langfuse。
- 采集用户 prompt、最终 assistant output、模型、provider、耗时、错误状态、thread/turn 标识等观测数据。
- 为 prompt 生成规则版评分，并将评分原因作为可审查数据保存。
- 上报过程异步执行，失败不影响 Codex 主流程。
- 为后续“持续学习”和“提问改进回灌”保留明确扩展点。

## 非目标

- 不在第一阶段自动改写用户 prompt。
- 不在第一阶段把历史学习结果注入后续模型上下文。
- 不接入云端 Langfuse，默认面向本地 `localhost`。
- 不默认采集敏感正文；正文采集必须由显式配置打开。
- 不实现复杂的 Langfuse Dataset/Experiment 自动编排。
- 不引入本地代理网关，例如 LiteLLM。

## 用户价值

- 可以在 Langfuse Traces 中回看每次 Codex 提问和回答。
- 可以看到 prompt 质量评分和低分原因。
- 可以基于真实样本逐步优化提问模板和工作习惯。
- 后续可将高价值经验压缩为短规则，用于指导后续提问。

## 风险

- prompt/output 可能包含代码、路径、密钥、个人信息或内部资料，必须默认关闭正文采集并提供脱敏边界。
- 模型请求链路是核心路径，上报不得阻塞主流程。
- 若把历史原文回灌到上下文，容易造成上下文膨胀、缓存失效和隐私风险。本阶段不做回灌。
- Langfuse 本地实例不可用时，Codex 必须保持可用。

## 验收标准

- 未启用配置时，Codex 行为和网络请求保持不变。
- 启用配置且 Langfuse 可用时，完成一轮对话后本地 Langfuse 能看到 trace。
- trace 至少包含 input/output、model/provider、latency、thread_id、turn_id 和成功/失败状态。
- 每轮交互产生 prompt score 和原因。
- Langfuse 不可用时，Codex 只记录 warning，不中断用户会话。
- 单测覆盖 prompt 评分和脱敏/截断逻辑；集成测试覆盖启用/禁用和上报失败不影响主流程。

