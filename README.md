<div align="center">

<img src="assets/logo.png" width="140" alt="Makara logo" />

# Makara

**跨平台的 AI API 凭证记录与同步工具**

`base_url` + `api_key` · 加密存储 · GitHub secret gist 同步 · 多设备

![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-informational)
![Release](https://img.shields.io/github/v/release/Haaaatcher/Makara)
![CI](https://github.com/Haaaatcher/Makara/actions/workflows/ci.yml/badge.svg)
![Rust](https://img.shields.io/badge/rust-stable-dea584?logo=rust)
![GUI](https://img.shields.io/badge/GUI-Tauri%202-blue)
![License](https://img.shields.io/badge/license-MITNC--1.0-blue)

[安装](#-安装) · [快速上手](#-快速上手) · [常见问题](#-常见问题) · [CLI 使用指南](docs/cli-guide.md) · [Agent Skill](#-agent-skillai-智能体集成) · [路线图](#️-路线图) · [设计文档](docs/design.md)

</div>

---

> [!IMPORTANT]
> **当前状态**：M0 – M6 已完成并发布。CLI 覆盖 Windows / macOS / Linux；窗口应用（Tauri 2）覆盖 Windows 与 macOS Apple Silicon。获取方式见[安装](#-安装)。

> [!WARNING]
> **同步后端重大变更（2026-12，D74/D75）**：同步从「私有仓库 + OAuth 浏览器授权」改为「**secret gist + 自备 Token**」。v1.3.1 及更早版本仍是旧形态，升级到其后的版本时：
>
> - 旧版的仓库绑定与浏览器授权失效，同步会报错并指引重新绑定
> - **本地数据不受影响**：重新绑定后跑一次 `makara sync`，本地数据会作为基线上传到新 gist
>
> 详见[常见问题](#-常见问题)与[设计文档](docs/design.md) §5.5。

## ✨ 特性

- 🔐 **加密存储** —— 解锁密码经 Argon2id 派生密钥，AES-256-GCM 加密单文件 vault，同步存储里永远只有密文
- 🔄 **GitHub secret gist 同步** —— 你自己的 secret gist 作后端（Gist API 直连，零外部依赖），按 `updated_at` 合并冲突，删除墓碑防止记录复活；不绑定远端也能纯单机使用
- 🔑 **最小权限令牌** —— 同步令牌由你自己在 GitHub 创建，只需 `gist` 权限，碰不到你的仓库
- 🔓 **免输密码** —— 解锁密码输入一次即记住（有效期 = 自动锁定时长，默认 10 分钟，持续使用自动续期），存于系统凭据库；`makara lock` 随时锁定
- 🧩 **凭证直接供给 AI 工具** —— `makara use` 把记录写进 Claude Code、Codex CLI 与 OpenCode CLI 的配置：计划先行、单次确认、写前备份，模型映射一并写入
- 🩺 **key 校验** —— 按协议请求 `GET /models`，有效 / 无效 / 无法验证一目了然，失败不阻塞保存
- 🏷️ **协议即标签** —— OpenAI（Responses）/ OpenAI Chat / Anthropic（Messages）/ Anthropic Complete / 自定义，由你手填，不做自动推断，任意三方平台与网关都能记
- 🔎 **模糊搜索** —— 两端同一套评分（fzf 风格）：名称 / Base URL / 备注可搜，协议类型也可搜；CLI `makara search`，窗口应用逐键即时过滤
- 🖥️ **CLI + 窗口应用** —— 同一套 core 两种形态。CLI 三平台通用，key 在任何输出里都是掩码；窗口应用（Tauri 2）覆盖 Windows 与 macOS Apple Silicon——中英双语、明暗主题、多列卡片、编辑草稿防丢、全字段行内校验、托盘常驻、空闲自动锁，复制的 key 30 秒后自动清除
- 🌐 **网络代理** —— 一条命令让全部出网流量走代理（`http` / `https` / `socks5` / `socks5h`），国内连 GitHub 不再卡壳
- ⬆️ **应用内更新** —— 窗口应用设置页一键更新，Ed25519 验签后静默安装；CLI `makara update` 零依赖自更新，无需 cargo

## 📦 安装

### 预编译包（推荐，零依赖）

到 [Releases](https://github.com/Haaaatcher/Makara/releases/latest) 下载对应平台的文件，每个 CLI 压缩包都附 `.sha256` 校验值：

| 平台 | CLI | 窗口应用 |
|---|---|---|
| Windows x64 | `makara-<版本>-x86_64-pc-windows-msvc.zip` | `Makara_<版本>_x64-setup.exe` |
| macOS Apple Silicon | `makara-<版本>-aarch64-apple-darwin.tar.gz` | `Makara_<版本>_aarch64.dmg` |
| macOS Intel | `makara-<版本>-x86_64-apple-darwin.tar.gz` | — |
| Linux x64 | `makara-<版本>-x86_64-unknown-linux-gnu.tar.gz` | — |

CLI 压缩包里只有一个可执行文件 `makara`，解压后放进 `PATH` 即可，之后的升级可以交给 `makara update`。

> [!WARNING]
> **macOS 首次打开提示「已损坏，无法打开」——应用没有损坏。** macOS 产物没有 Apple 签名与公证，浏览器下载的文件带隔离属性，会被 Gatekeeper 直接拦截，且没有「仍要打开」入口。在终端执行一条命令即可，只需做一次：
>
> ```bash
> xattr -rd com.apple.quarantine /Applications/Makara.app   # 窗口应用
> xattr -rd com.apple.quarantine makara                     # CLI
> ```
>
> 弹框原文与 Makara.app 不在「应用程序」文件夹时的做法见[常见问题](#-常见问题)。

### 从源码安装（需要 Rust 工具链）

```bash
cargo install --git https://github.com/Haaaatcher/Makara myapikey-cli

# 无桌面环境的 Linux 服务器（没有 D-Bus / libdbus 开发库）：
cargo install --git https://github.com/Haaaatcher/Makara --no-default-features myapikey-cli
```

`--no-default-features` 关闭的是 Linux 的 Secret Service 密码记忆后端：这类机器上每次要手动输入解锁密码，其余功能完全一致，桌面 Linux 不需要加。要装已发布的指定版本，再加 `--tag v<版本号>`。

## 🚀 快速上手

```bash
makara init          # 初始化：设置解锁密码；选同步则粘贴 Token 与 secret gist 地址
makara add           # 记录一条 base_url + api_key
makara list          # 列出全部记录，key 掩码显示
makara key 1         # 复制完整 key 到剪贴板
makara use 1         # 把这条凭证写进 Claude Code / Codex CLI / OpenCode CLI 的配置
makara sync          # 多设备同步
makara check         # 校验 key 是否还有效
```

开启同步前，在 GitHub 上准备两样东西，终端里也会给出同样的指引：

1. **Token**：classic token 勾选 `gist` 权限（[官方文档](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens) / [直达新建页](https://github.com/settings/tokens/new?scopes=gist&description=Makara)）
2. **secret gist**：新建一个空 gist 即可（[官方文档](https://docs.github.com/en/get-started/writing-on-github/editing-and-sharing-content-with-gists/creating-gists) / [gist.github.com](https://gist.github.com/)）

另一台设备同样跑 `makara init`，粘贴**同一个 Token 与同一个 gist 地址**，再输入**同一个解锁密码**即可接入。脚本场景用 `makara init <gist-url> --token-stdin`：地址走参数，令牌走 stdin 首行。

> [!WARNING]
> 解锁密码用于加密全部记录，**没有找回功能**——忘记 = 数据丢失，请存入密码管理器。所有设备必须使用同一个解锁密码。

**key 的安全边界**：key 在任何终端输出中都是掩码，完整 key 只进剪贴板；明文导出（`makara export`）需要两次确认，用完即删。CLI 无法自动清除剪贴板，粘贴后请手动清一次。

<details>
<summary>📖 全部命令</summary>

`<目标>` 可以是列表序号、名称或 id 前缀。

| 命令 | 作用 |
|---|---|
| `makara init [gist]` | 初始化：设置解锁密码，可选绑定同步 gist；脚本用 `--token-stdin` 从 stdin 读 Token |
| `makara add` | 交互添加记录，缺省的参数逐项询问 |
| `makara list` | 列出全部记录，key 掩码显示 |
| `makara search <关键词>` | 模糊搜索：名称 / Base URL / 备注 / 协议 |
| `makara show <目标>` | 查看单条详情，key 始终掩码；`--copy` 复制 key |
| `makara key <目标>` | 复制完整 key 到剪贴板，key 永不打印 |
| `makara use [目标]` | 把记录写进 AI 工具配置；`--into claude\|codex\|opencode` 选工具，`--project` 写项目级配置（共享变体加 `--shared`），`--dry-run` 只看计划 |
| `makara edit <目标>` | 逐字段编辑，回车保留原值 |
| `makara delete <目标>` | 删除记录，留墓碑防复活，30 天后清除 |
| `makara check [目标]` | 请求 `GET /models` 校验 key，无参 = 全部 |
| `makara sync` | 同步：拉取 + 合并 + 推送 |
| `makara status` | 查看同步状态 |
| `makara remote set \| show \| unset` | 绑定 / 查看 / 解绑同步 gist |
| `makara remote proxy [URL]` | 查看 / 设置 / 清除网络代理，`--unset` 清除 |
| `makara passwd` | 修改解锁密码 |
| `makara lock` | 立即锁定，忘记本机记住的解锁密码 |
| `makara export [路径]` | 明文导出为 JSON，两次确认；无参 = 当前目录 |
| `makara import <文件>` | 从 JSON 导入记录 |
| `makara update` | 检查新版本；交互终端直接自更新，非交互环境打印下载直链 |

`search` 结果的行首序号与 `list` 不同，后续定位请用名称或 id。

</details>

## 🤖 Agent Skill（AI 智能体集成）

Makara CLI 天然适合 AI 智能体操作：key 在任何输出中都是掩码、完整 key 只进剪贴板、`add` 支持全参数非交互执行、`use` 写入工具配置前先展示计划。仓库提供现成的 [Agent Skill](skills/makara/SKILL.md)——一份教 AI 编程工具（Claude Code、Codex 等）安全使用 `makara` 的说明书，装好后直接对智能体说「查一下我的 OpenAI key 还有没有效」「把主力 key 配到这个项目」即可。

### 安装方式一：npx skills（推荐）

```bash
npx skills add Haaaatcher/Makara -g
```

`-g` 装到用户目录，所有项目可用；命令会列出检测到的 AI 工具，勾选要装给哪些。需要 Node.js ≥ 22.20 和 git，且能访问 GitHub；连不上时先给终端设 `HTTPS_PROXY`，安装走的 clone 会跟随它。

> [!TIP]
> 无交互场景加 `-y` 跳过确认，并用 `-a` 点名工具，例如 `-y -a claude-code`。只给 `-y` 会装进全部受支持的智能体，而不只是检测到的。

### 安装方式二：手动（无 Node 环境）

```bash
mkdir -p ~/.claude/skills/makara
curl -fsSL https://raw.githubusercontent.com/Haaaatcher/Makara/main/skills/makara/SKILL.md \
  -o ~/.claude/skills/makara/SKILL.md
```

各工具的技能目录不同，把上面的目标路径换成下表对应位置即可：

| 工具 | 个人全局（所有项目可用） | 项目级（仅当前仓库） |
|---|---|---|
| Claude Code | `~/.claude/skills/` | `.claude/skills/` |
| Codex | `~/.codex/skills/` | `.codex/skills/` |
| 通用（多家工具共享） | `~/.agents/skills/` | `.agents/skills/` |

> [!NOTE]
> 装在项目级目录并随仓库提交后，团队成员打开仓库即自动获得该 skill。

### 让 AI 智能体来装

把下面这段提示词发给你正在用的 AI 智能体即可：

```text
请执行 npx skills add Haaaatcher/Makara -g -y -a claude-code 安装 Makara 的 agent skill（Codex 把 claude-code 换成 codex），装完告诉我装到了哪里。
```

装好后重开会话生效。

## ❓ 常见问题

<details>
<summary><b>macOS：打开 Makara 提示「已损坏，无法打开」？</b></summary>

<br>

**应用没有损坏，这是 Gatekeeper 的拦截。** macOS 产物没有 Apple 签名与公证，浏览器下载的安装包带隔离属性，系统对这类应用一律弹出：

> “Makara.app”已损坏，无法打开。你应该将它移到废纸篓。

点「取消」，不要移到废纸篓。这个弹框没有放行入口：「系统设置 → 隐私与安全性」里不会出现「仍要打开」，右键「打开」同样无效。去掉隔离属性即可正常使用：

1. 把 Makara.app 拖进「应用程序」文件夹
2. 打开「终端」，粘贴执行：
   ```bash
   xattr -rd com.apple.quarantine /Applications/Makara.app
   ```
3. 双击打开 Makara

Makara.app 放在别的位置：把 Makara.app 拖进终端窗口即可补全实际路径。

提示 `Permission denied`：在命令前加 `sudo`。

只需做这一次，之后的应用内更新不受影响。

用 `curl` 下载的文件不带隔离属性，不受影响。只对从本项目 [Releases](https://github.com/Haaaatcher/Makara/releases/latest) 下载的安装包这样做，不要给来路不明的应用去掉隔离属性。

</details>

<details>
<summary><b>macOS：首次打开弹出钥匙串授权？</b></summary>

<br>

主密码记住副本存在 macOS 钥匙串（条目名 `makara`，D57 起的正式条目——创建它的第一个应用自动获得授权）；GitHub 令牌存本地凭据文件（`github-credentials.json`，0600 权限，不弹窗）。每个新的应用二进制访问钥匙串条目都需要单独授权——应用会在解锁页提示这一点，请点「**始终允许**」（仅 1 个弹窗）。

升级自旧版本（条目名 `myapikey`）：首次读取旧副本/旧令牌时自动迁入新条目，可能多弹一次授权窗，迁移完成后不再弹。未购买 Apple 开发者签名，应用更新后新版本可能需要重新授权一次，属已知限制；旧 `myapikey` 条目迁移后不再被读取，可在「钥匙串访问」中手动删除。

</details>

<details>
<summary><b>从旧版本升级：旧仓库绑定和浏览器授权还能用吗？</b></summary>

<br>

2026-12 起同步后端有两处**破坏性变更**（D74/D75），均**不做旧版迁移**，数据在本机 vault 里完好无损：

1. **存储：私有仓库 → secret gist** —— 升级前绑定的私有仓库在升级后不可用，同步报错并指引重新绑定；旧仓库可自行删除或留档。
2. **授权：OAuth 浏览器授权 → 自备 Token** —— Device Flow 一键授权已整体移除（不再依赖任何 OAuth App），同步需要你在 GitHub 创建的 personal access token（`gist` 权限）。

迁移步骤——按[快速上手](#-快速上手)备好 secret gist 与带 `gist` 权限的 Token，重新绑定后同步一次，本地数据会作为基线自动上传到新 gist：

```bash
makara remote set <gist-url>   # 已初始化的机器走这条重新绑定，粘贴 Token
makara sync
```

</details>

<details>
<summary><b>换设备绑定后数据对不上 / gist 里有旧数据？</b></summary>

<br>

每台设备绑定的是各自的同步 gist。修正：在错误的设备上执行 `makara remote set <正确的 gist 地址>` 后 `makara sync`（数据按 `updated_at` 合并，不会丢）。每次同步都会在 gist 产生修订历史，极端情况下可从历史版本找回数据。

</details>

<details>
<summary><b>国内环境连不上 GitHub（同步 / 校验 / 更新失败）？</b></summary>

<br>

给 Makara 配一个网络代理即可，作用于全部出网流量（同步、key 校验、应用更新）：

```bash
makara remote proxy http://127.0.0.1:7897   # 设置（保存后自动测试连通性）
makara remote proxy                          # 查看当前代理（凭据打码显示）
makara remote proxy --unset                  # 清除，恢复直连
```

GUI 在 **设置 → 网络** 填写并点「测试连接」。支持 `http` / `https` / `socks5` / `socks5h`（Clash 默认混合端口 `http://127.0.0.1:7897`，v2rayN 默认 `socks5://127.0.0.1:10808`，以你的代理软件实际端口为准）。

代理需要认证（公司代理 / 付费代理服务）时，GUI 勾选「需要认证」填写用户名与密码，两者缺一则不保存；CLI 用 `--user` 加 `--password-stdin`（或终端隐藏输入），密码同样必填。凭据会安全组合进保存的代理地址：

```bash
makara remote proxy http://proxy.example.com:8080 --user myname --password-stdin <密码文件
```

优先级：**显式配置 > `HTTP(S)_PROXY` 等环境变量 > 直连**——不填代理时环境变量照常生效。仅开了系统代理的应用级开关对 Makara 的同步与校验不自动生效，请直接把本机代理端口填进来。

</details>

<details>
<summary><b>窗口点了 ×，程序却没有退出？</b></summary>

<br>

窗口应用是托盘常驻：点关闭只是把窗口收进系统托盘，解锁状态保留，随时从托盘图标或其菜单唤回。彻底退出请用托盘菜单的「退出」；macOS 上 Cmd+Q 同样结束进程。

</details>

## 🏗️ 架构

Rust workspace，核心逻辑与界面严格分离，CLI 与 GUI 共用同一个 core：

```
crates/
├── myapikey-core   # 纯逻辑库：数据模型、vault 加解密、Gist 同步、key 校验、凭证供给、网络代理
├── myapikey-cli    # 终端前端（clap + dialoguer 交互组件）
└── myapikey-gui    # 窗口前端（Tauri 2）
```

安全模型：同步存储泄露只拿到密文（secret gist 知道 URL 即可读，勿外传链接）· 解锁密码明文不写入任何文件 · GitHub 令牌仅 `gist` 权限且不参与加密。

## 🛠️ 开发

环境要求：Rust stable（Windows 用 MSVC 工具链）；窗口应用另需 Node.js 与 WebView2 运行时。

```bash
cargo build                                 # 构建全部 crate
cargo test                                  # 运行测试
cargo clippy --workspace -- -D warnings     # lint，零警告
cargo fmt                                   # 格式化
```

设计与决策记录见 [docs/design.md](docs/design.md)，开发约定见 [AGENTS.md](AGENTS.md)。

## 🗺️ 路线图

- [x] M0 workspace 骨架 + vault 加解密核心（含测试）
- [x] M1 CLI 全功能 + 同步 —— 日常可用
- [x] M2 Windows 窗口应用（Tauri 2：解锁 / 列表 / 编辑 / 搜索 / 设置 / 同步状态、空闲自动锁、剪贴板 30 秒清除）
- [x] M3 打磨与首个版本 v1.0.0（导入导出、应用内更新、两端模糊搜索、三平台 CI 产物 + Windows 安装包）
- [x] M4 零外部依赖（2026-10-31）：移除系统 git，同步改 GitHub API 直连
- [x] M5 macOS 窗口应用适配（v1.2.1）：仅 Apple Silicon，dmg 安装 + 应用内更新
- [x] M6 生态适配（v1.3.0）：`makara use` 供给 Claude Code 与 Codex CLI，模型映射
- [x] 追加（v1.4.0）：客户端网络代理与代理认证；同步后端迁移到 secret gist + 自备 Token（D71–D75）
- [ ] OpenCode CLI 接入（D83，适配完成，待下个版本发布）
- [ ] Gemini CLI / 通用 `.env` 文件接入（D59 接入顺序 ③）

## 📄 许可证

[MIT + NO CLAUDE License（MITNC-1.0）](LICENSE)——MIT 式宽松条款：任何人都可以使用、修改、分发、再许可与商用，条件是保留版权与许可声明，再分发与派生作品继续受排除条款约束。

**例外**：Anthropic, PBC 及其关联方、代表其行事的人员，以及其拥有或运营的爬虫、训练 / 评测流水线与产品不获得任何授权；文本与数据挖掘权一并保留，向它们转授无效。

因针对特定主体设限，本协议属于 source-available，不是 OSI 定义的开源协议。v1.3.1 及更早的发布版采用 [PolyForm Noncommercial 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0)，仍按原协议授权。
