# Spec：Prompt Optimizer Observability

## 需求

### Requirement: 默认关闭

系统 SHALL 默认关闭 prompt optimizer 能力，未显式启用时不得新增外部上报请求。

#### Scenario: 未配置 prompt optimizer

- GIVEN 用户未启用 `prompt_optimizer.enabled`
- WHEN 用户正常发起 Codex turn
- THEN Codex SHALL 不向 Langfuse 或其他观测端点发送 prompt optimizer 数据
- AND 用户可见行为保持不变

### Requirement: 本地 Langfuse 上报

系统 SHALL 在启用后将每轮交互的观测数据上报到配置的本地 Langfuse 实例。

#### Scenario: Langfuse 可用

- GIVEN 用户启用 prompt optimizer 并配置本地 Langfuse host 和凭证
- WHEN Codex 完成一轮 turn
- THEN Langfuse SHALL 收到包含 thread、turn、model、provider、latency、status 的 trace
- AND 当 `capture_content = true` 时 trace SHALL 包含经过上限控制的 input 和 output

### Requirement: 上报失败不影响主流程

系统 SHALL 保证 prompt optimizer 上报失败不会中断 Codex 对话。

#### Scenario: Langfuse 不可用

- GIVEN 用户启用 prompt optimizer
- AND 配置的 Langfuse host 不可达
- WHEN Codex 完成一轮 turn
- THEN Codex SHALL 正常返回 assistant 输出
- AND 系统 SHALL 记录 warning
- AND 系统 SHALL NOT 向用户暴露非必要错误

### Requirement: Prompt 规则评分

系统 SHALL 为每轮用户输入生成可解释的 prompt 质量评分。

#### Scenario: 用户问题缺少上下文

- GIVEN 用户输入一个过短或缺少目标上下文的问题
- WHEN prompt optimizer 对该输入评分
- THEN score SHALL 反映较高的 followup risk
- AND score reasons SHALL 说明缺少的关键信息

#### Scenario: 用户问题信息完整

- GIVEN 用户输入包含目标、约束、上下文和验收方式的问题
- WHEN prompt optimizer 对该输入评分
- THEN score SHALL 反映较好的 clarity、specificity 和 actionability

### Requirement: 内容安全边界

系统 SHALL 对采集正文设置显式开关和长度上限。

#### Scenario: 未启用正文采集

- GIVEN `capture_content = false`
- WHEN Codex 完成一轮 turn
- THEN 上报事件 SHALL 不包含完整 prompt 和完整 output 正文

#### Scenario: 正文超过长度上限

- GIVEN `capture_content = true`
- AND prompt 或 output 超过配置的最大字符数
- WHEN 系统构造上报事件
- THEN 正文 SHALL 被截断
- AND metadata SHALL 标记截断状态

