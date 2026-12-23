# Makara 使用指南

> 加密记录你的 AI API 凭证（`base_url` + `api_key`），并通过你自己的 GitHub secret gist 同步到所有设备（零外部依赖：不需要安装 git）。
> 程序界面为英文，本指南为中文说明。

[快速上手](#快速上手) • [多设备](#在另一台设备上使用) • [日常任务](#日常任务) • [数据与安全](#数据与安全) • [命令参考](#命令参考) • [常见问题](#常见问题) • [安装](#安装)

> [!IMPORTANT]
> **2026-12 重大变更（D74/D75）**：同步存储切换为 **secret gist**，授权改为**自备 Token**（`gist` 权限）+ gist 地址——旧版的私有仓库绑定与浏览器授权在升级后**失效**。本地数据无损：重新绑定后 `makara sync` 一次，本地数据会作为基线自动上传到新 gist（见[常见问题](#常见问题)）。

## 快速上手

一台新设备，从零到用起来，只要一条命令：

```console
$ makara init
Sync via a GitHub gist? [Y/n] Y
Makara syncs through your own GitHub secret gist. Prepare two things:
  1. A token with the `gist` scope
     Guide:  https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens
     Create: https://github.com/settings/tokens/new?scopes=gist&description=Makara
  2. A secret gist
     Guide:  https://docs.github.com/en/get-started/writing-on-github/editing-and-sharing-content-with-gists/creating-gists
     Create: https://gist.github.com/
Gist URL or id: https://gist.github.com/<你>/<gist-id>
GitHub token (gist scope): ********
✓ Sync gist ready: https://gist.github.com/<你>/<gist-id>
Set the passphrase.
  If you forget it, ALL data is unrecoverable.
  Keep it in a password manager.
New passphrase: ********
Confirm passphrase: ********
✓ Initialized with an empty vault.
  Baseline uploaded to: https://gist.github.com/<你>/<gist-id>
  Vault: %APPDATA%\myapikey\repo\vault.mkv
```

流程分两步：先绑定同步 gist——需要两样东西：**GitHub Token**（classic token 勾 `gist` 权限）与 **secret gist 的地址**，两者都在 GitHub 上自行创建，终端会打印官方文档指引与直达新建页；令牌隐藏输入，不进命令行参数——**之后才设置解锁密码**并上传空基线。选否（或 `makara remote unset` 后的机器）则纯单机使用：

```console
$ makara init
Sync via a GitHub gist? [Y/n] n
Set the passphrase.
  If you forget it, ALL data is unrecoverable.
  Keep it in a password manager.
New passphrase: ********
Confirm passphrase: ********
✓ Initialized (standalone).
  Vault: %APPDATA%\myapikey\repo\vault.mkv
  Bind a remote later: makara remote set <gist-url>
```

脚本场景用 `makara init <gist-url> --token-stdin`：地址走参数，令牌走 stdin 首行（`echo $TOKEN | makara init <gist-url> --token-stdin`）。已初始化的机器换绑用 `makara remote set <gist-url>`（同样支持 `--token-stdin`）。注意解锁密码是在**探测远端之后**才要求的：远端已有数据时要求输入解锁密码以接入，空 gist 才设置新密码。

> [!WARNING]
> 解锁密码用于加密全部记录，**没有找回功能**——忘记 = 数据丢失，请存入密码管理器。所有设备必须使用同一个解锁密码。

记录第一条凭证：

```console
$ makara add
Select protocol:
  1) OpenAI Responses (recommended)
  2) OpenAI Chat (widely compatible)
  3) Anthropic Messages (standard)
  4) Anthropic Complete (deprecated)
  5) Custom label
Choice (Enter for 1): Record name (e.g. OpenAI primary): OpenAI 主力号
Base URL (stored as-is, no normalization): https://api.openai.com/v1
API key: sk-proj-********
Models (comma-separated, Enter to skip): Notes (optional, Enter to skip):
✓ Saved locally
  Standalone mode: nothing to sync.
✓ Added "OpenAI 主力号" (id: 01a1683f…)
Key check: invalid (HTTP 401)
```

第一步是上下键选协议（回车取默认 OpenAI Responses；选 Custom label 才追问自定义标签），之后名称与 Base URL 必填、key 隐藏输入。**Base URL 填错不会丢掉已填内容**：格式不合规则原地重问，改对了继续。

```console
Base URL (stored as-is, no normalization): sss
Must start with http:// or https:// followed by a host; try again.
Base URL (stored as-is, no normalization): https://api.openai.com/v1
```

保存分两个阶段分别反馈（`✓ Saved locally` 之后才是 `Syncing to GitHub…`），保存成功后自动校验一次 key（假 key 显示 invalid，不影响保存）。

日常三件套：

```console
$ makara list
#    Name               Protocol     Base URL                           Key                  Models               Check
-----------------------------------------------------------------------------------------------------------------------------
1    OpenAI 主力号      OpenAI       https://api.openai.com/v1          sk-p...0000                               invalid
-----------------------------------------------------------------------------------------------------------------------------
1 record. Use `makara show <name|#index|id>` for full details

$ makara show 1
Name       : OpenAI 主力号
Protocol   : OpenAI
Base URL   : https://api.openai.com/v1
API Key    : sk-p...0000
（……其余字段……）

Use `makara key 1` to copy the full key to the clipboard.

$ makara sync
✓ Up to date
```

`show` 的目标可以是列表序号（`1`）、名称（`OpenAI 主力号`）或 id 前缀，怎么短怎么来。**key 在任何输出里都是掩码**——完整 key 只通过 `--copy` 进剪贴板，不会出现在终端上（防截图/录屏/终端缓冲泄露）。

## 在另一台设备上使用

新设备上跑同一条命令，粘贴**同一个 Token 与同一个 gist 地址**后拉取数据（`makara init <gist-url>` 可跳过地址询问）——**输入与第一台设备相同的解锁密码**：

```console
$ makara init
Sync via a GitHub gist? [Y/n] Y
Gist URL or id: https://gist.github.com/<你>/<gist-id>
GitHub token (gist scope): ********
✓ Sync gist ready: https://gist.github.com/<你>/<gist-id>
Master passphrase: ********
✓ Initialized with 1 record.
  Vault: %APPDATA%\myapikey\repo\vault.mkv
```

之后：改完自动推送，开机 `makara sync` 一次拿最新。两台设备离线各改各的也没关系，`sync` 会按最后修改时间自动合并。

## 日常任务

**复制某个 key**（完整 key 只进剪贴板，终端永远掩码；粘贴后建议手动清一次剪贴板）：

```bash
makara key 1
```

**把凭证配置到 AI 工具**（当前支持 Claude Code、Codex CLI 与 OpenCode CLI；写入前展示计划并确认，原配置自动备份）：

```bash
makara use                         # 无参数：终端里交互引导——选工具 → 选记录 → 选生效范围
                                   #   → 选 token 形态 → 选模型映射 → 确认
makara use 1                       # Claude Code：用户级 ~/.claude/settings.json，全局生效
cd /path/to/myproject
makara use 1 --project             # 项目级：.claude/settings.local.json（个人，gitignore）
makara use 1 --project --shared    # 项目共享变体：会被提交进 git，key 随仓库泄露，慎用
makara use 1 --into codex          # Codex CLI：~/.codex/config.toml（仅用户级，无项目级）
makara use 1 --into opencode       # OpenCode CLI：先选要写入的模型（交互勾选，或 --models a,b；项目级加 --project --shared）
makara use 1 --dry-run             # 只看计划，不写盘
```

显式参数永远优先，交互只补缺省项；脚本（非交互 / `--yes`）全程纯参数语义，不出任何菜单。**未安装的工具**在工具菜单中标注「not detected」且不可选（先装工具再配置）；确有需要可用 `--into <目标> --yes` 强行写入（如装前先配好）。

- 默认写 `ANTHROPIC_AUTH_TOKEN`（Bearer 形态，三方网关/中转）；`--api-key` 切换为 `ANTHROPIC_API_KEY`（x-api-key 形态）；
- **模型映射**（D65/D66 按 target 分派）：**Claude Code**（D65 纯逐别名）——`opus` / `sonnet` / `haiku` 三个别名各自映射到记录的模型（写入 `ANTHROPIC_DEFAULT_*_MODEL`，后台任务走 haiku 档），终端缺省交互逐别名三菜单（每项可选 Leave untouched），脚本用 `--model-map opus=X,sonnet=Y,haiku=Z`（子集合法）或 `--no-model` 跳过；不碰 `model` 主模型键——会话内 `/model` 切换不受影响。**Codex CLI**（D66）——单主模型键，交互单菜单选择（Leave untouched = 不动 `model` 键），脚本用 `--model <名>` 指定（对 Claude 用 `--model` 会报错并引导 `--model-map`）。**OpenCode CLI**（D86）——**模型清单多选 + 默认模型**：先选写入 `providers.makara.models` 的模型（交互为勾选式多选，默认全不选；脚本用 `--models a,b`，必须来自记录模型），再选**默认模型**（`--model <名>` 必须是选中模型之一，写入顶层 `model: "makara/<名>"`；`--no-model` 保持既有默认不动）；选中的既有模型条目保留你的自定义字段，**未选中的既有条目会被移除**。记录没配模型 → 无法供给 OpenCode（先 `makara edit` 补模型）；
- **Codex 专属**（D66/D69，适配基准 **Codex CLI 0.170.0**）：key 写入 `model_providers.makara.experimental_bearer_token`（0600 保护；Codex 自定义 provider 的 key 三条路里唯一不依赖 shell 环境变量的落盘路径），`wire_api` 恒写 `responses`——**Codex 0.170.0 起已移除 chat 支持**，`openai-chat` 标签的记录会被直接拒绝（端点若实际服务 Responses API，把记录协议改回 `openai` 即可）；你手写的其他配置与其他 provider 表原样保留，顶层 `model_provider` 被改指 makara 时计划里会明确提示；
- **OpenCode 专属**（D83/D86，适配基准 **OpenCode CLI 2.6.7**）：写入 `providers.makara`（`name` 用记录名，OpenCode `name` 无长度/字符集约束，展示前做最小规范化：折叠空白/控制字符、超出 48 字符时截为 47 字符 + `…`、空名回退 `Makara`；`package` / `settings.baseURL` / `settings.apiKey` / 只含选中模型的 `models`）与顶层 `model`；`package` 由记录协议标签决定（`openai` → `openai-compatible/responses`、`openai-chat` → `openai-compatible`、`anthropic` → `anthropic-compatible`），旧版 Anthropic Text Completions 与自定义标签直接拒绝。配置按 **JSONC** 改写（注释、尾逗号与既有排版原样保留）；全局优先改写既有 `opencode.jsonc`（其次 `opencode.json`，都没有才新建 `opencode.json`），项目级只支持共享变体（`--project --shared`，优先 `.opencode/` 下的配置）。`base_url` 按原样写入，不以 `/v1` 结尾时计划里给提示（OpenCode 自定义 provider 惯例需要 `/v1`）；若你曾用 `/connect` 或 `opencode auth login` 给名为 `makara` 的 provider 存过账号，该账号会优先于配置文件里的 key——用 `opencode auth logout makara <标签>` 移除后配置即生效；
- Claude Code 只接受 Anthropic 族的记录（OpenAI 族记录直接拒绝），写完重启 Claude Code 会话生效；
- 首次写入自动把原文件备份为同目录 `<原文件名>.bak`（如 `settings.json.bak`、`opencode.jsonc.bak`；只建一次，永久保留接入 Makara 前的原貌）。

**验证 key 是否还有效**（真发一次 `/models` 请求，不消耗 token）：

```bash
makara check              # 全部
makara check OpenAI主力号  # 单条
```

结论对照：`valid` 有效 / `invalid` 无效 / `no permission` 有效但无权限 / `rate limited` 有效但限额 / `unverifiable` 平台不支持探测。

**搜索记录**（fzf 风格模糊匹配：名称 / Base URL / 备注可搜，URL 按斜线分词，协议也可搜——OpenAI / Anthropic / 形态词 / 自定义名，权重最低；结果按相关度排序）：

```bash
makara search openai        # 也试试缩写，如 makara search gtw
```

> [!NOTE]
> `search` 结果里的行首序号是显示序号，与 `list` 的顺序不同——
> 后续 `show` / `delete` 定位请用名称或 id，别用 `#序号`。

**检查新版本**（联网比对 GitHub 最新 Release）：

```bash
makara --version            # 只看当前版本，不联网
makara update               # 有新版：交互终端里直接自更新，下次启动生效
```

自更新从 Release 下载对应平台的压缩包，校验 sha256 后替换自身，不依赖 cargo；管道 / 脚本等非交互环境只打印下载直链，不动二进制。

**模型列表**：`makara add` / `makara edit` 时可填（逗号分隔，回车跳过）。

**修改一条记录**（逐项询问，回车保留原值；把字段清空后回车即清空该字段）：

```bash
makara edit 1
```

**删除一条记录**：

```bash
makara delete 1
```

**换绑同步 gist**：

```bash
makara remote set <gist-url>
```

> [!NOTE]
> 同步存储是 secret gist（D74），**旧版私有仓库绑定不做迁移**：升级后旧绑定会报错指引重新绑定。本机数据完好——重新绑定后 `makara sync` 一次，本地数据自动作为新 gist 的基线上传。

**配置网络代理**（连不上 GitHub 时用；作用于全部出网流量：同步、key 校验、模型拉取、更新检查与下载）：

```bash
makara remote proxy http://127.0.0.1:7897   # 设置：校验格式后保存，并立即测试连通性
makara remote proxy                          # 查看当前代理（凭据打码显示）
makara remote proxy --unset                  # 清除，恢复直连
makara remote proxy http://proxy.example.com:8080 --user myname --password-stdin <密码文件
                                            # 需要认证的代理：密码走 stdin 首行，不进命令行与历史；
                                            # --user 与密码必须成对，缺一即拒绝、不落盘
```

支持 `http` / `https` / `socks5` / `socks5h`；优先级：显式配置 > `HTTP(S)_PROXY` 等环境变量 > 直连。`init` 之前就能设置，窗口应用与 CLI 共用同一份配置。

**改解锁密码**（全部记录重新加密并推送，其他设备下次同步用新密码解锁）：

```bash
makara passwd
```

**备份 / 迁移**（导出含明文 key，两次确认，用完即删）：

```bash
makara export                            # 无参数 = 当前目录 makara-export.json
makara export backup.json
makara export "C:\Users\you\Downloads"   # 目录也行：自动生成 makara-export.json，
                                        # 已存在则 -2/-3 递增，绝不覆盖旧导出
makara import backup.json
```

**锁定本机（借出电脑前）**：

```bash
makara lock                # 立即锁定：清除记住的解锁密码，下次命令重新输入
makara remote unset        # 解绑远端 gist（回到单机）
```

解锁密码默认**输入一次即记住**（存在系统凭据库），有效期与**自动锁定时长**一致（`config.toml` 的 `auto_lock_minutes`，默认 10 分钟），使用期间自动滚动续期；设 0 = 永不锁定（重启也免输）。到期或手动 `makara lock` 后，下次命令要求重新输入。

## 数据与安全

- **本机数据**：`~/.config/myapikey`（macOS 在 `~/Library/Application Support`，Windows 在 `%APPDATA%`）；
- **云端只有密文**：gist 里的 `vault.mkv` 是 Argon2id + AES-256-GCM 加密文件（base64 文本形态），泄露也无法读取；secret gist 按 URL 即读，**勿把 gist 链接分享给他人**；
- **gist 自解释**：占位 README 与 gist 描述由 Makara 自动生成（说明用途、防止误删）；
- **解锁密码**只存系统凭据库；**GitHub 令牌**在 Windows / Linux 存系统凭据库，macOS 存应用数据目录的 `github-credentials.json`（0600 权限）；两者都不参与同步；
- 删除采用墓碑机制：已删记录不会从旧设备复活。

## 命令参考

程序自带完整帮助，以下是 `makara --help` 原文；每个子命令还有 `makara <命令> --help`：

```text
Record and sync AI API credentials. Encrypted, synced via your own GitHub secret gist

Usage: makara <COMMAND>

Commands:
  init    Initialize: set the passphrase, optionally bind a GitHub secret gist (token + gist), download or upload the vault
  add     Add a record interactively. Omitted fields are prompted
  update  Check for a newer release and print the upgrade command
  list    List all records. Keys are masked
  search  Search records (fuzzy match on name, URL, notes)
  show    Show one record. Key is always masked; use --copy to put it on the clipboard
  key     Copy a record's API key to the clipboard (the key is never printed)
  use     Apply a record's credentials to an AI tool's config (Claude Code, Codex CLI, OpenCode CLI). The plan is shown first; the key lands in the config file, never on screen
  edit    Edit a record field by field. Enter keeps the current value
  delete  Delete a record. Keeps a tombstone, purged after the grace period
  check   Check key validity via GET /models. Checks all records if no target given
  sync    Sync: pull + merge + push
  status  Show sync status
  remote  Manage the sync gist
  passwd  Change the passphrase
  lock    Lock now: forget the remembered passphrase on this machine (the vault is untouched)
  export  Export all records to a JSON file in PLAINTEXT. Asks twice before writing; no argument = the current directory
  import  Import records from a JSON file

Options:
  -h, --help     Print help
  -V, --version  Print version
```

## 常见问题

**推送时提示 push failed？** 远端有其他设备的新数据，`makara sync` 一次即可（自动合并后再推）。

**升级后同步报「not a sync gist address」？** 同步存储已切换为 secret gist，**旧版私有仓库绑定不做迁移**。本机数据完好：`makara remote set <gist-url>` 重新绑定（粘贴 Token；已初始化的机器上 `init` 会被拒绝并指向这条），再 `makara sync`——本地数据会自动作为新 gist 的基线上传。

**同步 / 校验 / 更新连不上 GitHub？** 配一个网络代理：`makara remote proxy <URL>`（见[日常任务](#日常任务)），保存后会立即测试连通性。

**旧版本是用浏览器授权的，升级后授权还在吗？** OAuth Device Flow 已整体移除（D75），旧授权不再可用也不再必要——现在同步用的是你自己在 GitHub 创建的 Token（`gist` 权限），重新绑定时粘贴即可（指引与直达新建页见[快速上手](#快速上手)）。

**提示 GitHub rejected the token (HTTP 401)？** Token 被撤销或粘贴有误：在 GitHub 新建一个带 `gist` 权限的 Token，`makara remote set <gist-url>` 重新绑定。

**提示 the token has no gist access？** Token 缺 `gist` 权限：新建 Token 时勾选 `gist` scope，重新绑定。

**解锁密码忘了？** 无法找回。删除本机配置目录与远端 gist，从头 `makara init`。

**提示 not initialized？** 这台设备还没初始化，先跑 `makara init`（按交互提示选择是否绑定 GitHub 同步）。

**之前绑定过，现在显示未绑定（单机模式）？** 本机的 GitHub 访问凭据丢失或被回收——Makara 只呈现「已绑定 / 未绑定」两态，此时按未绑定处理。数据无损：远端 gist 与本地记录都还在，重新绑定即可恢复——GUI 点「绑定 gist」，CLI 跑 `makara remote set <gist-url>`，粘贴新的 Token 即恢复，同步会自动对账。

**macOS 弹出钥匙串授权框（要求登录密码）？** 正常现象：每个新构建的二进制首次读取「记住的密码」时，macOS 要求确认。输入登录密码并点**始终允许**——同一构建内不会再弹（CLI 在弹窗前会在终端预告）。发布新版本后可能再弹一次，同样处理。

**SSH 连到 mac 上用 `makara` 命令卡住 / 提示 SSH session？** macOS 的钥匙串授权框无法通过 SSH 显示，Makara 会**主动跳过**记住的密码（不再挂起）并提示——直接手动输入解锁密码，或用环境变量 `MYAPIKEY_PASSPHRASE` 提供密码（CI/脚本同理）。

## 安装

正常运行零外部依赖（D25 起不需要 git；同步走 GitHub API）。

获取程序：

```bash
# 方式一：下载预编译可执行文件（推荐，零依赖）
# → GitHub Releases: https://github.com/Haaaatcher/Makara/releases
#   四个平台各一个压缩包（Windows x64 / macOS Apple Silicon / macOS Intel / Linux x64），
#   包内只有一个可执行文件 makara，各附 .sha256 校验值

# 方式二：源码安装（需要 Rust 工具链；装 main 分支）
cargo install --git https://github.com/Haaaatcher/Makara myapikey-cli

# 无桌面环境的 Linux 服务器（无 D-Bus / libdbus 开发库）：
cargo install --git https://github.com/Haaaatcher/Makara --no-default-features myapikey-cli
```

安装后得到一个命令 `makara`。要装已发布的指定版本，在源码安装命令上加 `--tag v<版本号>`。

> [!NOTE]
> macOS 产物没有 Apple 签名与公证：浏览器下载的二进制首次运行会被 Gatekeeper 拦截，执行 `xattr -rd com.apple.quarantine makara` 即可；用 `curl` 下载的文件不带隔离属性。窗口应用的 dmg 首开同样被拦，弹框写的是「已损坏」，做法见 [README 常见问题](../README.md#-常见问题)。

> [!NOTE]
> `--no-default-features` 关闭的是 Linux 的 Secret Service 密码记忆后端：
> 代价是这类机器上不记住解锁密码（每次手动输入），其余功能完全一致。
> 桌面 Linux 不需要也不建议加这个参数。
