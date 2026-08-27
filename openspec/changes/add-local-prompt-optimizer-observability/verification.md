# 验证记录

## 已执行

- `just fmt`
  - 结果：通过。
- `just write-config-schema`
  - 结果：通过，已更新 `codex-rs/core/config.schema.json`。
- `just test -p codex-core prompt_optimizer`
  - 结果：通过，17 个相关测试通过。最新验证覆盖禁用不上报、启用后 Langfuse v4 OTLP trace + `/api/public/scores` score 上报、返回体 `errors` 检查、本地模型 evaluator 成功写入 `prompt_quality_llm`、evaluator 失败不影响 turn。
- `just test -p codex-core prompt_optimizer_config`
  - 结果：通过，1 个相关测试通过。
- `just fix -p codex-core`
  - 结果：通过。命令自动修复了两个无关测试文件，已手动恢复无关 diff；保留本次相关 clippy 修复。
- `git diff --check`
  - 结果：通过。
- `curl http://localhost:3000/api/public/health`
  - 结果：通过，返回 `{"status":"OK","version":"4.9.0"}`。
- `curl http://127.0.0.1:4000/v1/models`
  - 结果：通过，返回模型 `qwen3.6:27b-mlx`。
- `curl http://localhost:3000/api/public/ingestion` 旧 ingestion smoke
  - 结果：本地 Langfuse v4 `events_only` 模式对旧 ingestion 兼容性不可靠；容器日志显示旧 `/api/public/ingestion` 事件曾被拒绝。
- `curl http://localhost:3000/api/public/scores` score smoke
  - 结果：通过，返回 HTTP `201`，用于验证 v4 兼容 score 写入通道。
- `curl http://localhost:3000/api/public/otel/v1/traces` OTLP JSON smoke
  - 结果：通过，返回 HTTP `200`。

## 未覆盖

- 已验证本地 Langfuse OTLP trace 接口返回成功，但未通过安装后的 Codex 二进制做完整一轮真实对话联调。
- 未运行完整 `just test -p codex-core` 或完整 workspace 测试。
- 已补 HTTP 上报失败集成测试；当前未覆盖真实安装后二进制对本地 Langfuse 的完整一轮对话联调。
