# 任务清单

## 1. 范围确认

- [x] 审批 `proposal.md`。
- [x] 审批 `design.md`。
- [x] 确认第一阶段仅做观测和评分，不做记忆回灌。

## 2. 配置与数据结构

- [x] 新增 `prompt_optimizer` 配置结构。
- [x] 增加配置解析、默认值和 schema 更新。
- [x] 定义 prompt optimizer 事件数据结构。

## 3. 采集与上报

- [x] 在 turn 生命周期中采集输入、输出和模型调用元数据。
- [x] 实现异步 reporter。
- [x] 支持本地 Langfuse trace 上报。
- [x] 实现失败不阻塞主流程。

## 4. 评分

- [x] 实现规则版 prompt scorer。
- [x] 输出总分、维度分和原因。
- [x] 将 score 关联到 Langfuse trace。

## 5. 安全

- [x] 实现内容长度上限。
- [x] 实现基础脱敏扩展点。
- [x] 确认默认不采集正文。

## 6. 验证

- [x] 单测覆盖评分、截断和脱敏。
- [x] 集成测试覆盖启用、禁用、上报失败。
- [x] 运行相关 crate 格式化和测试。
- [x] 记录验证结果到 `verification.md`。
