# AGENTS.md

给在此仓库工作的 AI 编程代理的规则。**`docs/design.md` 是唯一事实源**：架构或行为变更先更新其中的决策记录（ADR 表），再写代码。

## 命令

```bash
cargo build                    # 构建全部 crate
cargo test                     # 运行测试（提交前必须通过）
cargo clippy -- -D warnings    # lint，要求零警告
cargo fmt                      # 格式化（提交前运行）
```

环境：开发机 Windows（`x86_64-pc-windows-msvc`，2026-12-10 自 macOS 迁入）。crates.io 依赖走 rsproxy 镜像（`~/.cargo/config.toml`；旧 macOS 环境的 `localhost:7897` 代理不适用，勿搬）。macOS 真机验证与签名构建走 `ssh makara-mac`（Apple Silicon；靶机经 ZeroTier 连接 `10.2.58.173`，ssh config 别名 `makara-mac`，远端为 POSIX shell，命令用 `&&`）；登录钥匙只配 Ed25519（2026-12-22 定调：稳定优先，不配后量子钥匙——`mldsa44-ed25519` 类型 9.x 客户端不认、靶机 sshd 也不接受，配了只会每次连接报 Load key 警告；`scripts/sync-macos.sh` 直接用 PATH 里的 `ssh`/`scp`）；发布构建由 CI 完成，本地 Windows 步骤保留于下方开发循环。

## 项目速览

跨平台的 AI API 凭证（`base_url` + `api_key`）记录与同步工具，加密后经用户自己的 GitHub secret gist 同步多设备（Gist API 直连，**零 git 依赖**，D74）。

- 技术栈：Rust stable、clap（CLI）、dialoguer（CLI 交互组件：菜单/确认/隐藏输入）、Tauri 2（仅 GUI crate）
- 结构：`crates/myapikey-core`（纯逻辑库，无 UI 依赖）· `myapikey-cli`（终端前端）· `myapikey-gui`（Tauri，发布 Windows 与 macOS Apple Silicon）
- 平台策略：GUI 已发布 Windows 与 macOS（仅 Apple Silicon / M 系列，D26，M5 完成）；Linux 仅 CLI

## 代码风格

- Rust 代码遵循官方最佳实践：rustfmt 默认配置零 diff、clippy 零警告、遵循 std 与 Rust API Guidelines 惯例
- **审查基线**（2026-11-05 采纳）：workspace 级 `[workspace.lints]`（根 Cargo.toml）+ 审查规范
  [BeautifulRust](https://github.com/morganlinton/BeautifulRust) 本地副本见 `docs/review/beautiful-rust/`；
  审查产出按 must fix（严重）/ should fix（建议）/ consider（可选）三级，前两级直接修，第三级交决策
- **语言分层**（2026-10-24 决议；2026-10-24 增补 D14）：
  - 面向**用户**的文本：**CLI** 一律**英文**；**GUI** 中/英双语（前端字典 i18n，默认跟随系统语言，设置页可切换——D14）
  - 面向**开发者**的内容（代码注释、docs/ 文档、commit message）保持**中文**；
  - clap 帮助文本用显式 `help = "..."` / `about = "..."` 属性给英文，字段/变体上的文档注释仍写中文（两者并存时 clap 以属性为准）
- **输出排版**：用户可见的提示必须结构化——一行一个要点、短句、`✔`/`⚠` 前缀标状态（成功行一律走 `prompt::ok`：交互态绿色 `✔` 与 dialoguer 同符，非交互态退化为无色 `✓`，禁止手写对勾字符）、辅助说明缩进两空格独立成行、逻辑分组之间空行；禁止长段文字挤在一起让用户找不到重点。**流分离（2026-11-11，clig.dev）**：数据与结果走 stdout，错误与警告走 stderr（错误出口 `eprintln!`、警告一律 `prompt::warn`）——管道重定向时日志不被警告污染
- **提示词禁用括号式补充说明**（2026-10-25 决议，CLI 与 GUI 一致执行，**软规则**）：
  - **禁止**：用圆括号或破折号**夹带补充说明**——"它是什么/为什么"的解释要并入短句，或缩进两空格独立成提示行（GUI 用 hover 提示）
  - **允许且推荐**：用括号**呈现选项与伴随信息**——输入提示的 Enter 语义 `(Enter keeps current)`、示例 `(e.g. OpenAI primary)`、伴随状态 `(HTTP 401)`、默认值/约束标注 `(private)`、`(optional)` 等，这类括号让主信息与伴随信息层次分明，起更好的提示作用
  - 界限：括号内是**同一信息的组成部分**（选项、状态、示例、约束）→ 可用；括号内是**岔开的解释**（原因、后果、指引）→ 改短句或独立行
  - **GUI 占位符规则**（2026-12-19 用户定调，两条）：①占位符的职责是**交代格式**——标签已说明填什么、没有格式要交代的字段**不放占位符**（代理用户名、编辑抽屉的名称 / Base URL / API key / 备注均已去除；去除时以 `aria-label` 保留可访问名称）；②需要放时灰色文本**本身就是提示**，示例值直接写——**不加 `e.g.` / `如`、不加括号**（`(e.g. http://127.0.0.1:7897)` → `http://127.0.0.1:7897`，`e.g. DeepSeek-V4.1, …` → `DeepSeek-V4.1, …`）。上条「示例 `(e.g. OpenAI primary)`」仅适用于 CLI 输入提示的标签（标签即提示本体，没有灰色层可依）
- **提示词简约六则**（2026-10-31 定调"简约是设计风格"，CLI 与 GUI 一致执行）：一句一事（现象一句话，出路/细节缩进下一行）；删可推断的（"successfully""可随时重新绑定"这类用户自己能推断的话不写）；动词开头（指令句动词打头，状态句"名词+状态"）；错误 = 现象 + 出路（第一句短现象，紧跟缩进的出路，不铺原因链）；术语统一（bind/unbind、vault、record 全产品一词）；双语各自成文（中文按中文习惯写，不逐字翻译英文）
- **GUI 文案遵循 Apple HIG Writing/Labels**（2026-11-11 采纳）：英文一律 **sentence case**（禁 ALL CAPS 强调，专有名词除外）；按钮与动作标签**动词开头**、1–3 词、无句末标点（完整句说明可用句号）；**toast 提示一律无句末标点**（2026-11-13 拍板：中英文皆然，短句气泡形态加句号视觉突兀；正文段落不受此限）；**避免行话与实现细节**（tombstone/purge 等内部术语不进用户界面）；术语全产品一致（passphrase、record、bind——D32 语义的延伸执行）。中文侧不受英文大小写规则约束，仍按「双语各自成文」。出处：https://developer.apple.com/design/human-interface-guidelines/writing
- **GUI 表单校验惰性化**（2026-12-19 用户定调）：必填 / 完整性校验在用户**实际使用**该配置的动作上才做——点「测试连接」「应用」「保存」之类；勾选、聚焦、输入、失焦的中间态一律不标红不报错（勾选「需要认证」只展开字段，缺项提示等到点「测试连接」才出现）。自动保存表单里不完整的草稿静默挂起——不落盘、不报错，填全后的下一次提交自然保存；落盘规则本身不放松（残缺配置永远不写盘）
- **注释尽可能详细**（我的明确要求，优先于"少注释"的社区习惯）：
  - 所有公开项（pub 函数/类型/常量）必须有 `///` 文档注释，写清用途、参数、返回值，并按惯例补 `# Errors`、`# Panics`、`# Safety` 章节
  - 每个模块/文件以 `//!` 开头说明该模块的职责与边界
  - 加密、KDF 参数、同步合并、墓碑这类关键逻辑，行内注释解释"为什么这么做"与安全约束，不止是"做了什么"
  - 详细 ≠ 流水账：仍然 NEVER 写对话史、修改说明或给评审看的解释（见下方规则）

## 规则

- ALWAYS 全程中文交流，结论先行
- ALWAYS 严守请求范围：只做被要求的事，不做"顺便"的调研、检查或重构
- ALWAYS 动手前核对任务的理解与边界，有偏差先问，不猜
- ALWAYS 产品设计/用户可见行为变更必须三端同步：**文档**（design.md 决策记录 + 用户文档）、**CLI**、**GUI** 同批完成，交付前自查清单——除非我显式要求只改某一部分（2026-11-10 决议）
- ALWAYS 产品原则（如"用户不感知 X"）拍板后，**全量清点所有用户可见面**——CLI 命令与文案、GUI 界面与文案、文档、测试——一次清干净；只清当下看到的区域等于原则没有落地（2026-11-11 教训：去掉令牌暴露时漏掉了 CLI 的 secret 命令，用户随后点名再犯）
- ALWAYS 给新的 core 行为配测试（vault 加解密、同步合并这类逻辑必须有 roundtrip/边界用例）
- ALWAYS 保证日志、错误信息、panic 消息里不出现 api_key 与主密码（含部分明文）
- NEVER 做协议自动推断、key 前缀识别、base_url 归一化——协议只是用户手填的标签
- NEVER 在任何终端输出中显示明文 key（包括 `show` 命令）——完整 key 只进剪贴板（`--copy`）、双重确认的导出文件（2026-10-24 我明确要求），或用户显式 `use` 写入其 AI 工具配置（D59，2026-11-16：写前备份 + 原子写 + 单次确认；项目级默认 gitignore 变体防误提交）
- NEVER 把明文凭证写入任何会被同步或提交的文件；明文导出必须走显式确认流程
- NEVER 让 `myapikey-core` 依赖 CLI / GUI 或任何 UI 相关 crate
- NEVER 绕过删除墓碑机制物理删除记录
- NEVER 在代码注释里写对话史或"本次修改说明"——为没见过对话的读者写
- PREFER core 中用 `thiserror` 传递错误；AVOID `unwrap()` / `panic!`（测试代码除外）
- PREFER 改动前先跑 `cargo test` 确认基线，改后跑受影响的测试而非全量

## 开发与发布流程

按既有工作方式固化为流水线（2026-10-26 整理）。

### 分支与合并纪律（2026-12-23 决议）

1. **main 随时可发布**：纯文档或小范围单点修复可直接在 main 上做；跨 crate 批次（core + CLI + GUI + docs）、涉及 vault / 加密 / 同步 / 依赖 / CI 配置、或需要 macOS 靶机双端验证的改动，一律走短生命周期分支（`feat/…` / `fix/…` / `docs/…`，按批次或 ADR 命名）。不设 develop / release 长期分支。
2. **合并前验证**：分支上跑完「本地验证」所列命令（测试 + clippy + fmt）并全绿后合入 main；合并用 `--ff-only` 或 `--no-ff`，合完删除分支；批次分支生命周期控制在一次任务内（几小时到一两天），不积压长期分支。重操作需并行时每个 agent 独立分支 / 工作树，不共享工作区。
3. **审批不变**：代码批次的提交 / 合并 / 推送仍按「需要先征得同意」等批准（先在分支上给出 `git diff main...` 供审阅）；纯文档批次按既有例外执行。main 禁止 force push，个人分支可用 `--force-with-lease`。
4. **CI 与靶机注意**：`ci.yml` 只在 `push main` 与 `pull_request` 触发——本地未 push 的分支没有 CI，需要三平台证据时 push 分支或开自审 PR，验证后删分支；`scripts/sync-macos.sh` 同步的是工作区内容而非 git 分支，切分支后上靶机前先确认靶机源码对应哪个分支。
5. **发布**：tag 只从 main 打——`release.yml` 对 `v*` tag 无分支限制，任意分支推 tag 都会触发发布构建；热修从出错 tag 拉 `hotfix/<版本>` 分支，修完合并回 main 后在 main 上打 patch tag。
6. **main 保护**：GitHub branch protection 已开启——禁止 force push 与删除、要求 CI 检查（`test` / `clippy` × 三平台、`fmt`、`skill`）通过；管理员可自行合并，不要求外部评审。

### 每次改动的开发循环

1. **改前**：核对任务理解与边界，有偏差先问；动 core 前跑 `cargo test` 确认基线
2. **改中**：core 新行为必须配测试（roundtrip/边界用例）；Rust 改完只跑受影响 crate 的测试，不做无谓全量
3. **本地验证**：
   - `cargo test`（受影响 crate）+ `cargo clippy --workspace -- -D warnings` 零警告 + `cargo fmt`
   - 前端改动先在浏览器 mock 验证（vite dev `localhost:5300`——5173/5188 在 Windows 落保留端口段不可用，macOS 无此限制，沿用 5300 保持两端一致 + 浏览器自动化），通过后再 `npm run build`
   - **macOS 靶机验证（双端同步工作流）**：改动涉及 cfg 分叉、macOS 专属路径或发版前，跑 `scripts/sync-macos.sh` 同步源码到靶机（一条命令；保留靶机 `target/` 编译缓存与 `node_modules`，增量编译），再统一执行：
     `ssh makara-mac "cd ~/Projects/MyApiKey && cargo test --workspace -- --skip migration_moves_entry --skip lock_clears_remembered_passphrase --skip set_settings_rewrites_remember_ttl_immediately && cargo clippy --workspace -- -D warnings"`
     ——两端的 clippy lint 集有版本差，**cfg 分叉改动双端都要跑**；删除/重命名源文件由脚本的孤儿清理自动处理；改 `ui/package.json` / `package-lock.json` 后靶机重跑 `npm ci`；凭据库 3 测试（core 的 `migration_moves_entry`、GUI 的 `lock_clears_remembered_passphrase` 与 `set_settings_rewrites_remember_ttl_immediately`）读写登录钥匙串，SSH 非交互会话必失败（`User interaction is not allowed`，-25308），属环境限制非缺陷，桌面会话可跑（2026-12-10 实测）；本机交互会话三项全跑；靶机非交互会话的 PATH 不含 `/opt/homebrew/bin`，跑 npm/tauri 前先 `export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"`
4. **交付（涉及 GUI）**：
   - 先 `taskkill //IM myapikey-gui.exe //F`——旧进程占用 exe，不杀会导致构建 os error 5
   - 在 `crates/myapikey-gui` 下执行 `node ui/node_modules/@tauri-apps/cli/tauri.js build`（crate 根有 `tauri.conf.json`，npm scripts 在 ui/ 下）
   - **交付我验证前，再杀一次旧进程**（同上命令）——应用单实例 + 托盘常驻：双击 exe / 点图标只是唤起旧进程窗口（加载的是旧前端），新版改动会「看起来没生效」；杀干净后我打开的才是新构建
   - 产物以链接交付给我：`target/release/myapikey-gui.exe`（免安装）与 `target/release/bundle/nsis/*-setup.exe`（安装包）；提醒我**托盘退出后重开**——点 × 只是隐藏到托盘，直接双击 exe 会由单实例唤起旧进程，跑的还是旧代码
   - **CLI 改动的靶机同步安装**：CLI 或 core 有改动时，靶机的 `makara` 同样要重装（`ssh makara-mac "cd ~/Projects/MyApiKey && cargo install --path crates/myapikey-cli --force"`）——与 GUI 重装同理，否则靶机 CLI 停在旧版，新行为（如登录态警示）无法回归（2026-11-19 实测教训：靶机 CLI 曾停在 v1.1.0 老项目路径的安装，D60–D70 全部改动缺失）
   - **macOS（M5 起）**：
     - macOS GUI 构建在靶机执行（先跑 `scripts/sync-macos.sh` 同步源码）：在 `crates/myapikey-gui` 下执行 `ui/node_modules/.bin/tauri build`；靶机无 `TAURI_SIGNING_PRIVATE_KEY` 时在 updater 签名步报错退出（dmg / .app / 机制件已产出，仅缺 .sig）——快速验证用 `--bundles dmg` 跳过 updater 链；正式签名构建见发布流程
     - **签名密钥在开发机 `%USERPROFILE%\.tauri\`**（三件套：`.pem` 私钥 + `.pub` + README；随仓库迁到 Windows，靶机侧是否就位待首次签名构建时确认）：构建前注入 `TAURI_SIGNING_PRIVATE_KEY=$HOME/.tauri/myapikey-updater.pem` 与 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`（口令在 README 的 `口令:` 行，提取后进环境变量、勿回显），本地即可出完整签名构建（2026-11-12 端到端验证：.sig 经 minisign-verify 权威验证通过）
     - dmg 打包的窗口装饰走 osascript 控制 Finder——首次构建会弹 macOS 自动化授权，点「好」放行（授权持久，仅首次）
     - 产物（仓库 `target/` 下）：`release/bundle/dmg/Makara_<版本>_aarch64.dmg`（人装）、`release/bundle/macos/Makara.app`（免安装）、`release/bundle/macos/Makara.app.tar.gz`（updater 机制件，签名后进 latest.json 的 `darwin-aarch64` 键）
     - 交付提醒：无开发者签名/公证（D81，2026-12-23 用户拍板不买 Apple 开发者账号，不再提议）——浏览器下载的 dmg 首开被 Gatekeeper 以「"Makara.app"已损坏，无法打开」弹框拦截，**没有**「仍要打开」入口；唯一出路 `xattr -rd com.apple.quarantine /Applications/Makara.app`（隔离属性遍布包内每个条目，必须 `-r`；我经 `ditto` 部署的构建不带隔离属性，所以只有用户自己下载 dmg 安装时会遇到）；托盘常驻语义同 Windows，macOS 上 Cmd+Q / 菜单退出才结束进程
5. **交付（涉及 CLI）**：
   - `cargo build --release -p myapikey-cli` 后 `cargo install --path crates/myapikey-cli --force`，即时更新我的 `makara`
   - 交互类改动用管道喂输入冒烟（顺带覆盖非 TTY 降级路径）
6. **测试数据纪律**：一律用 `MYAPIKEY_HOME` 指向临时目录隔离，**绝不碰我的真实数据目录**（Windows `%APPDATA%\myapikey`、macOS `~/Library/Application Support/myapikey`）；需要清我的本地状态时先整目录备份（`myapikey.bak-<日期>`）再动，删完报告清单
7. **文档同步**：行为/架构变更记入 `docs/design.md`（ADR 表或对应章节），规则变更同步本文件；提交与推送按「需要先征得同意」执行

### 发布流程（tag / GitHub Release）

发布属红线动作，除我明确批准外不得进行；且以里程碑功能完整为前提。

1. **版本号**：workspace `Cargo.toml` 与 `crates/myapikey-gui/tauri.conf.json` 的 `version` 同步 bump
1.5. **生态兼容核对（D69 发版红线）**：以各已接入生态（Claude Code / Codex CLI 等）**最新版本**为准核对供给适配行为（键名、协议支持、配置面），核对结果记入 design.md「§10.1 生态适配登记」表（版本 + 日期），并在 Release notes 中说明支持的生态版本；上游有破坏性变更（如 Codex 0.170.0 移除 `wire_api = "chat"`）必须先修适配再发版
2. **签名构建（GUI）**：注入 `TAURI_SIGNING_PRIVATE_KEY`（私钥路径）与 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`（取值见 `%USERPROFILE%\.tauri\myapikey-updater-README.txt`）再构建，产出安装包 + `.sig` 签名
3. **更新清单**：`python scripts/make-latest-json.py <版本> [--breaking]` 生成 `latest.json`；破坏性版本**必须** `--breaking`——应用内守卫靠 notes 首行 `[breaking]` 标记与主版本提升双判定；Release notes **必须提及用户可见行为变化**（如 D50 的 stdout/stderr 分流——既有用户脚本的重定向假设会变），并**保留 macOS 首开指引段**——`release.yml` 的 `body` 让 CI 建的 Release 自动把它预置在更新日志之前（D81），手写说明覆盖自动生成内容时这一段照抄保留
4. **CI 前置（一次性）**：仓库 Settings → Secrets 配置 `TAURI_SIGNING_PRIVATE_KEY`（私钥文件内容）与 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
5. **打 tag**：从 main 打 `v<版本>`（tag 只能来自 main，见分支与合并纪律第 5 条）；push 后 GitHub Actions 自动构建四平台 CLI 与 Windows GUI（签名）并挂 Release 附件
6. **发布核对**：附件齐全（GUI exe + `.sig` + `latest.json` + CLI 四平台压缩包）；破坏性版本确认 notes 首行标记；Release 页顶部有 macOS 首开提示段（D81）；`makara update` 与 GUI"检查更新"都能发现新版本
7. **发布后**：在干净环境装新版走一遍冒烟（init → add → sync 链路）

## 需要先征得同意（⚠️）

- **git 提交与推送**：任何 `git commit` / `git push` 前必须获得我的明确允许。**例外（2026-11-13 授权，2026-11-16 用户重申细化）**：**批次不含任何代码改动**时——文档（README/docs）、脚本、CI 配置、注释与非行为性文件——可自行提交并推送；**批次内只要动了代码**（crates 源码逻辑、前端逻辑），整个批次（含随批文档）都不得自行提交或推送，整体等批准（2026-11-16 实际纠偏：use 命令批次中只推了文档部分被叫停）；发布动作（打 tag / Release）同前不变
- **发布**：打版本标签 / 创建 GitHub Release 属于发布，除明确允许外，**必须等里程碑功能完整后才能进行**（首个发布 = M3 完成后，2026-10-24 决议）
- 修改 `docs/design.md` 中已定的决策（ADR 表）
- 引入新的第三方依赖
- 更改 vault 加密格式或版本号

## 文档约定

- 面向用户的文档用 GitHub 风格：居中徽章头、alerts、折叠块、复选框路线图
- 不虚构未实现的功能，状态如实标注（如"M1 后可用"）
- 文档以第一人称书写（2026-10-26 决议）：指代我本人用「我」，不用「主人」等第三人称
