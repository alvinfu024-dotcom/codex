# 验证记录

## 已执行

- `just fmt`
  - 结果：通过。
- `just write-config-schema`
  - 结果：通过，已更新 `codex-rs/core/config.schema.json`。
- `just test -p codex-core prompt_optimizer`
  - 结果：通过，7 个相关测试通过。最新一次验证使用 Langfuse v4 OTLP payload 断言。
- `just test -p codex-core prompt_optimizer_config`
  - 结果：通过，1 个相关测试通过。
- `just fix -p codex-core`
  - 结果：通过。命令自动修复了两个无关测试文件，已手动恢复无关 diff。
- `git diff --check`
  - 结果：通过。
- `curl http://localhost:3000/api/public/health`
  - 结果：通过，返回 `{"status":"OK","version":"4.9.0"}`。
- `curl http://127.0.0.1:4000/v1/models`
  - 结果：通过，返回模型 `qwen3.6:27b-mlx`。
- `curl http://localhost:3000/api/public/ingestion` 旧 `trace-create` smoke
  - 结果：返回 `207`，score 成功，trace 被拒绝；原因是 Langfuse v4 `LANGFUSE_MIGRATION_V4_WRITE_MODE=events_only` 只接受 score/log。
- `curl http://localhost:3000/api/public/otel/v1/traces` OTLP JSON smoke
  - 结果：通过，返回 HTTP `200`。

## 未覆盖

- 已验证本地 Langfuse OTLP trace 接口返回成功，但未通过安装后的 Codex 二进制做完整一轮真实对话联调。
- 未运行完整 `just test -p codex-core` 或完整 workspace 测试。
- HTTP 上报失败路径目前依赖 reporter 失败不传播的代码结构，尚未补集成测试。
