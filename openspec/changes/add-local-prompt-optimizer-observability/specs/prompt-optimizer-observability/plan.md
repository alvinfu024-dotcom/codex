# 实施计划：Prompt Optimizer Observability MVP

## 阶段 A：配置和纯逻辑

1. 新增 `PromptOptimizerConfigToml` 与运行期配置。
2. 实现 prompt/output 截断、正文采集开关和基础脱敏占位。
3. 实现规则版 prompt scorer。
4. 为纯逻辑增加单元测试。

## 阶段 B：上报边界

1. 新增 prompt optimizer reporter 模块。
2. reporter 默认 no-op，启用后构造 Langfuse 兼容 payload。
3. 上报超时和错误只记录 warning，不影响主流程。
4. 为启用/禁用和失败路径增加测试。

## 阶段 C：turn 生命周期接入

1. 在 turn 开始时捕获用户输入摘要。
2. 在 turn 完成或失败时捕获最终输出、耗时和状态。
3. 通过后台任务异步上报。
4. 不改变模型输入和上下文。

## 阶段 D：验证和文档回写

1. 运行 `just fmt`。
2. 若修改 `ConfigToml`，运行 `just write-config-schema`。
3. 运行相关 crate 测试。
4. 更新 `verification.md` 和 `state.md`。

