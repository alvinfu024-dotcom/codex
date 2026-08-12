# Alvin 团队定制版 Codex 安装指南

本文档用于帮助团队成员安装 Alvin 团队定制版 Codex。安装过程由 Codex 自动完成，使用者只需将本文档中的“可直接粘贴给 Codex 的安装指令”完整复制到 Codex。

## 定制功能

该版本在 Codex 状态栏中展示以下信息：

- 当前模型、推理等级和上下文窗口大小；
- 当前工作目录；
- Context 已使用和剩余比例；
- 5 小时限额和每周限额；
- 当前 Token、总输入 Token 和总输出 Token；
- Context 使用率超过 60% 时，通过颜色变化提醒用户及时清理上下文。

## 安装来源

- GitHub 仓库：<https://github.com/alvinfu024-dotcom/codex>
- 安装分支：`feat/native-status-dashboard-v147`
- 安装 Skill：`.agents/skills/install-alvin-codex`
- Skill 页面：<https://github.com/alvinfu024-dotcom/codex/tree/feat/native-status-dashboard-v147/.agents/skills/install-alvin-codex>

安装程序始终获取上述分支的最新 HEAD，不绑定固定 commit。每次安装结束后，Codex 都会报告实际使用的 commit SHA。

该仓库是公开仓库。团队成员通过 HTTPS 即可下载，不需要 Alvin 的 SSH 公钥。

## 支持的平台

| 平台 | 支持情况 | 安装方式 |
| --- | --- | --- |
| macOS | 支持 | 直接粘贴安装指令 |
| Linux | 支持 | 直接粘贴安装指令 |
| Windows WSL2 | 支持 | 在 WSL2 的 Ubuntu 中粘贴安装指令 |
| 原生 Windows PowerShell/CMD | 当前不支持安装脚本 | 先安装 WSL2，再进入 Ubuntu 安装 |

当前安装脚本使用 Bash、`install` 和 `mktemp` 等 Linux/macOS 工具，因此不能直接在原生 PowerShell 中运行。OpenAI 官方说明，当工作流需要 Linux 原生工具链时可以使用 WSL：<https://learn.chatgpt.com/docs/windows/wsl>。

## 使用前准备

使用者需要满足以下条件：

1. 已经安装并能够启动官方 Codex；
2. 可以访问 GitHub；
3. 允许 Codex在执行过程中申请联网、安装依赖和写入用户目录的权限；
4. 建议预留数 GB 磁盘空间；
5. 源码 release 编译通常需要 10～20 分钟，实际时间取决于电脑性能。

## Windows 首次准备

Windows 用户应以管理员身份打开 PowerShell，执行：

```powershell
wsl --install -d Ubuntu
```

完成后重启 Windows，打开 Ubuntu，并完成 Linux 用户名和密码设置。之后在 WSL/Ubuntu 中安装并启动官方 Codex，再粘贴下方安装指令。

需要注意：PowerShell 中的 `codex` 与 WSL 中的 `codex` 是两套独立程序。定制版需要从 WSL/Ubuntu 终端启动。

## 可直接粘贴给 Codex 的安装指令

复制下面代码块中的全部内容，粘贴到 Codex：

```text
请帮我安装 Alvin 团队定制版 Codex，并自动判断当前操作系统。

安装来源：
- GitHub 仓库：https://github.com/alvinfu024-dotcom/codex
- repo：alvinfu024-dotcom/codex
- ref：feat/native-status-dashboard-v147
- Skill 路径：.agents/skills/install-alvin-codex

重要要求：
- 始终使用 feat/native-status-dashboard-v147 分支的最新 HEAD。
- 不要固定、锁定或硬编码 commit。
- 安装完成后报告实际使用的 commit SHA。
- 仓库是公开仓库，优先通过 HTTPS 下载，不要求 SSH 公钥。

请按照以下流程执行：

一、判断运行环境

1. 检查当前是 macOS、Linux、Windows WSL2，还是原生 Windows PowerShell/CMD。
2. 如果是 macOS、Linux 或 Windows WSL2，继续执行后续安装。
3. 如果是原生 Windows：
   - 当前安装脚本不能直接在 PowerShell 中运行。
   - 不要尝试直接执行 install.sh。
   - 检查 WSL2 和 Ubuntu 是否已安装。
   - 如果未安装，指导我以管理员身份执行：wsl --install -d Ubuntu
   - 提醒我重启 Windows、进入 Ubuntu，并在 WSL 中启动 Codex。
   - WSL 配置完成后，让我在 WSL 中重新粘贴本指令。
   - 不要在原生 Windows 中继续编译。

二、安装 Skill

1. 使用 $skill-installer，从以下来源安装 install-alvin-codex Skill：
   - repo：alvinfu024-dotcom/codex
   - ref：feat/native-status-dashboard-v147
   - path：.agents/skills/install-alvin-codex
2. 完整读取安装后的 SKILL.md，并严格遵循其中的安装步骤。
3. 如果当前会话不能自动识别刚安装的 Skill：
   - 直接读取安装目录中的 SKILL.md；
   - 继续执行 scripts/install.sh；
   - 不要仅仅因为需要重启 Codex 就停止安装。

三、安装前检查

检查以下内容：
- 操作系统和 CPU 架构；
- git、cargo、rustc、python3、install 和 mktemp；
- command -v codex；
- type -a codex；
- 当前交互式 shell 中是否存在 codex alias 或 function；
- ~/.local/bin 是否在 PATH 中。

如果缺少 Rust、Cargo 或其他必要依赖：
- 说明缺少什么；
- 向我申请安装授权；
- 得到授权后自动安装并继续；
- 不要让我手动重复执行可以由你完成的步骤。

四、编译和安装

1. 获取 feat/native-status-dashboard-v147 分支的最新 HEAD。
2. 记录实际使用的 commit SHA。
3. 编译 release 版本的 codex。
4. 将定制版安装为 ~/.local/bin/codex。
5. 不要覆盖 Homebrew、npm 或系统目录中的 Codex。
6. 如果 ~/.local/bin/codex 已存在，先创建带时间戳的备份。
7. 如果编译或安装失败，读取完整错误日志并继续诊断，不要根据截断日志猜测。

五、配置处理

1. 修改 ~/.codex/config.toml 前，创建带时间戳的备份。
2. 保留用户原来的模型、MCP、权限和其他配置。
3. 只合并定制状态栏需要的配置，不要覆盖整个 config.toml。
4. 启用状态栏颜色。
5. 验证 Context 使用率超过 60% 时会产生明显的颜色提醒。

六、安全要求

- 不读取、复制、打印或上传 auth.json。
- 不显示 API Key、Token 或其他认证信息。
- 不复制其他电脑的登录凭据。
- 安装完成后只检查登录状态；如果尚未登录，再提示我自行运行 codex login。
- 修改 .zshrc、.bashrc 或其他 shell 启动文件前必须先征求我的同意。
- 如果发现 codex alias、function 或 PATH 冲突，先报告冲突位置和建议修改方案。

七、安装验证

安装完成后验证：
- ~/.local/bin/codex --version；
- command -v codex；
- type -a codex；
- 实际执行的 Codex 是否为 ~/.local/bin/codex；
- Codex 登录状态；
- 状态栏配置和颜色是否启用；
- 实际使用的源码 commit SHA；
- 旧 Codex 的备份路径；
- config.toml 的备份路径。

最后输出简短报告，包括：
- 操作系统和架构；
- 安装是否成功；
- Codex 版本；
- 实际 commit SHA；
- Codex 命令位置；
- 备份文件位置；
- 是否存在 PATH 或 alias 冲突；
- 是否需要重启终端或 Codex。

安装成功后提醒我关闭当前 Codex 会话，然后重新打开终端并运行：

type -a codex
codex --version
codex
```

## 安装结果判断

安装成功后，`type -a codex` 或 `command -v codex` 应优先显示：

```text
~/.local/bin/codex
```

然后执行：

```bash
codex --version
codex
```

如果启动的仍是旧版本，通常是 PATH、alias 或 shell function 冲突。将检查结果交给 Codex，并允许它在说明具体修改内容后进行最小范围修复。

## 备份与回退

安装程序不会直接删除旧版本：

- 原有 `~/.local/bin/codex` 会被移动为带时间戳的 `codex.backup-*`；
- 原有 `~/.codex/config.toml` 会复制为带时间戳的 `config.toml.backup-*`；
- Homebrew、npm 和系统目录中的 Codex 不会被覆盖。

需要回退时，将安装报告中的备份文件恢复到原位置即可。执行恢复前，应先退出正在运行的 Codex 会话。

## 测试状态

- 已在 Apple Silicon macOS 上完成源码编译、备份、配置合并、安装和启动验证；
- 最新 HEAD 获取逻辑已完成检查，不会固定 commit；
- Linux 和 Windows WSL2 尚未在真实目标电脑上完成端到端验证；
- 原生 Windows PowerShell 安装当前不受支持。
