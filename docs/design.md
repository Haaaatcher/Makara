# Makara 设计文档

> 版本：v1.4.0
> 日期：2026-12-23
> 状态：v1.4.0 发布（M0–M6 完成；D71–D80：客户端网络代理、secret gist 同步、自备 Token 授权、MITNC-1.0 许可证）；D81–D89 为发布后的决策（macOS 保持未签名，「已损坏」指引统一；开发分支工作流；OpenCode CLI 供给接入；Apply 对话框切换工具原地刷新；主模型单选文案澄清；OpenCode 模型清单多选写入；Apply 对话框提示词按规范优化；OpenCode provider 组名改用记录名；记录名到 provider 展示名的规范化护栏），未随版本发布

---

## 1. 概述

Makara 是一个跨平台（Windows / macOS / Linux）的 AI API 凭证记录与同步工具。用户把成对的 `(base_url, api_key)` 记录进来，工具负责加密存储，并通过用户自己的 GitHub secret gist 在多台设备间同步。同时提供终端（CLI）和窗口（GUI）两种使用形态。

### 1.1 核心场景

1. 用户在某个 AI 平台（OpenAI / Anthropic 官方，或任何兼容两家协议的三方平台/网关）拿到了 base_url 和 api key；
2. 在任意一台设备的 Makara 中记录这条信息（选择协议只是个用户手填的标签，不做自动推断）；
3. 保存时自动加密，并同步到用户的 secret gist；
4. 其他设备拉取后，输入解锁密码即可解密使用；
5. 可选：对记录发起"key 是否有效"的校验（调 `/models` 端点）。

### 1.2 非目标（明确不做）

- ❌ 不做 key 前缀识别 / 协议自动推断（三方平台不守约定，无意义）
- ❌ 不做 key 生命周期管理（创建/轮换/撤销等 Admin API 操作）
- ❌ 不做 AI 请求的代理 / 网关 / 请求转发（数据面转发；客户端访问 GitHub 的**网络代理设置**是另一回事，D71 已做）
- ❌ 不做团队共享、权限管理
- ❌ 不做 TOTP 之类的动态口令
- ❌ 不做 GUI 应用内部存储的凭证供给（Cursor / Cline / Cherry Studio 等的 SQLite / state.vscdb——D59 划定，这类场景降级为剪贴板 + 设置指引）
- ❌ 不做扫描导入与通用配方引擎（扫描磁盘既有配置反向导入、`[[field]]` 字段映射引擎——D17–D23 已删除不复活；D59 恢复的是逐个生态的定向适配，shell 环境变量单项供给也不做）
- ❌ 不做生物识别解锁（Windows Hello / Touch ID——2026-10-30 讨论后否决：增加攻击面与平台耦合，收益不成比例）
- ❌ 不做 Apple 签名与公证（不购买 Apple 开发者账号——2026-12-23 用户拍板，D81；代价是浏览器下载的 macOS 产物首开被 Gatekeeper 以「已损坏」拦截，靠文档指引 `xattr -rd` 化解）

---

## 2. 已定决策记录（ADR 摘要）

| # | 决策 | 理由 |
|---|---|---|
| D1 | 数据模型：`name + protocol(用户手填标签) + base_url + api_key` | 三方平台格式不可靠，不推断 |
| D2 | ~~同步载体：git 私有仓库~~ → **被 D25 取代**（M4 起 GitHub Contents API 直连，仓库中只存密文不变） | 明文 key 不能进仓库历史的底线不变 |
| D3 | 加密：用户主密码 → Argon2id 派生 → AES-256-GCM | 密码不随数据走；三要素（仓库/密码/凭据）互为独立防线 |
| D4 | 主密码不可找回，无重置机制 | 忘记 = 数据丢失，应用需明示 |
| D5 | key 校验：按协议调 `GET /models`，结果作状态标签，不阻断保存 | 三方平台未必实现 /models |
| D6 | 冲突策略：按 `updated_at` last-write-wins | 数据量小，简单够用 |
| D7 | 架构：Rust workspace，core 纯逻辑库 + cli 二进制 + Tauri 2 GUI 二进制 | 一套逻辑两种形态；产物小、无运行时依赖 |
| D8 | ~~git 操作直接 shell 调系统 `git`~~ → **随 D25 整体移除** | 应用不再有任何 git 依赖 |
| D9 | ~~主密码输入一次即记住，默认 7 天有效（`remember_days` 可配，0=禁用）~~ → **被 D32 修订**（记住副本保留为实现细节，时长并入自动锁定） | 见 D32 |
| D10 | vault 格式自研（Argon2id + AES-256-GCM + 版本/AAD 头） | 30 行格式换完全可控的演进与防降级 |
| D11 | 命令同时提供长名 `myapikey` 与短名 `makara` | 同一实现，两个 bin 入口 |
| D12 | GUI 首发只做 Windows；Linux/macOS 暂时 CLI-only | 集中火力；Tauri 代码保持跨平台，后续可补齐 |
| D13 | **⚠ 2026-12-10 被 D75 取代（Device Flow 与自动创建均移除）**。GitHub 一键初始化：~~`makara init --github [仓库名]`~~ → **收敛为 `makara init [仓库]` 交互式**（无参询问是否同步、仓库名预填；带参跳过询问），OAuth Device Flow（RFC 8628）鉴权后自动创建/识别私有仓库；token 存 OS 凭据库（account=`github`），以 Bearer 头走 REST API；**poll 表单必带 `scope=repo`（2026-10-30 根因修复：缺失则颁发零权限令牌）** | 免去用户手动建仓库+复制 URL；browser 授权一次即可 |
| D14 | GUI 外观设置：主题（明亮/暗黑/跟随系统，CSS 变量双主题 + `prefers-color-scheme` 监听）与界面语言（中文/英文，前端字典 i18n，默认跟随系统语言）。两项均为**本机 UI 偏好**，存 localStorage（不进 config.toml、不参与同步）。CLI 语言策略不变（默认英文） | 主题/语言是设备级个人偏好，随仓库同步会强加给其他设备；localStorage 零后端改动、零敏感面（2026-10-24 决议） |
| D15 | 窗口与进程策略（2026-10-25 需求）：**托盘常驻**（关闭/最小化均收进系统托盘，会话保活；托盘菜单 显示/退出，显式退出才结束）；**单实例**（tauri-plugin-single-instance，二次启动聚焦已有窗口）；**启动状态跟随上次**：上次未锁定退出且记住的密码在有效期内 → 静默恢复解锁；锁定（手动/自动，会清记忆）或过期 → 必须输入主密码 | 托盘保活让"恢复到上次状态"无需把主密码落盘（明文永不写文件是铁律） |
| D16 | 应用内更新（2026-10-25）：GUI 集成官方 `tauri-plugin-updater`，更新源为 GitHub Releases 的 `latest.json`（`scripts/make-latest-json.py` 生成），安装包 Ed25519 签名；设置页手动检查、下载验签、静默安装、重启。**token 失效自愈闭环（2026-10-26）**：设置页「重新授权 GitHub」走设备流刷新 token（不重建 vault）。**破坏性守卫**：Release notes 首行 `[breaking]` 标记或主版本号提升 → 拒绝自动安装，引导手动升级。CLI 不做自替换：`makara update` 检查后提示 `cargo install --git <repo> --tag <v> myapikey-cli` 升级命令。**⚠ 2026-11-11 被 D40 修订：CLI 改为零依赖自更新（Release 附件下载 + rename 替换），cargo 指引废弃——它要求用户装 Rust 工具链，与大众产品定位背离** | 普通更新零门槛（管 key 的工具要能及时拿到修复）；签名防中间人是凭证管理器的安全底线 |
| D17–D23 | （已删除：导入/供给/配方引擎相关决议，随 D24 整体关闭） | 见 D24 |
| D24 | ~~**生态集成与凭证供给永久关闭**~~（2026-10-29 用户拍板）→ **被 D59 修订**（2026-11-16：定向生态适配回归路线图，逐生态 Target 适配器持续供给；GUI 内部存储 / 扫描导入 / shell 环境变量单项 / 通用配方引擎仍不做） | 原理由：做复杂有成本的事（各家私有 schema/漂移修复），简单替代品不值得做；D59 起漂移成本改由 fixture 快照测试 + 不做清单正面管理 |
| D25 | **M4 零外部依赖（2026-10-29）**：移除系统 git，同步改 **GitHub Contents API 直连**（`SyncStore` trait：`fetch_head` / `put_blob`(CAS) / `download_ref` + GitHub 实现 + 测试用内存实现）；单文件 CAS 语义，409 冲突自动重拉重合并（限 3 轮）；本地状态 = `vault.mkv` + config 的 `last_sync_sha`/`push_pending`/`last_sync_at`/`remote_repo`；远端仅支持 GitHub（`owner/name` 归一化，SSH 形态拒绝）；status 的 ahead/behind 提交数 → `pending` 布尔；老仓库无缝迁移（Contents API 直读现有 `vault.mkv`，历史 commit 全保留） | gitoxide push 至 2026 未实现（fetch ✓/push ✗），libgit2 引入 C 编译链；GitHub Contents API 单文件 ≤1MB 全功能且每次 PUT 自动产生 commit（网页历史无损） |
| D26 | **M5 macOS GUI 适配（2026-10-30 立项）**：窗口应用发布 macOS 版，仅 Apple Silicon（`aarch64-apple-darwin`），不做 Intel/Universal | 里程碑编号沿用 M5（原生态集成 M5 已随 D24 关闭） |
| D27 | **同步状态数据层单一化**（2026-10-31）：**config.toml 是同步状态的唯一数据源，显示一律从数据派生**——① `mark_synced` 记账唯一入口（三件套原子写入），解绑走对称的 `unbind_remote`；② `remote_repo` 恒为归一化 `owner/name`；③ GUI「忘记 GitHub 授权」= 清令牌 + 解绑一次写清 | 状态字段散落多处手写必有遗漏（GUI 接入后显示 never 等全是手写漂移） |
| D28 | **协议五值扩充**（2026-10-30，用户提供主流协议分类表）：`OpenAi`=Responses（默认，官方推荐新接口）/ `OpenAiChat`=Chat Completions / `Anthropic`=Messages / `AnthropicComplete`=Text Completions（legacy）/ `Custom`。命名规则：**无后缀 = 最新协议，带后缀 = 旧协议**。旧 vault 值（openai/anthropic）完全兼容；探测与模型拉取按两大家族分派（新旧 API 共享同一套 /models） | 真实平台同时存在新旧两种 API 形态，单值无法表达 |
| D29 | **搜索协议参与**（2026-10-31 用户需求，推翻 2026-10-25 "协议不参与"决议）：`Protocol::search_terms()`（标签 + 完整形态词）以**权重 3（全字段最低）**参与匹配——兼容服务商全员同协议时仍排在名称/URL 命中之后，旧决议担心的噪音用低权重化解 | 用户预期按协议类型找记录（搜 OpenAI 找到走 openai 协议的千问） |
| D30 | **提示词简约六则**（2026-10-31 用户定调"简约是设计风格"）：一句一事；删可推断；动词开头；错误 = 现象 + 出路；术语统一；双语各自成文。细则见 AGENTS.md「代码风格 · 提示词」 | 啰嗦的提示词让用户找不到重点 |
| D31 | **同步单文件大小护栏**（2026-11-01）：全部上传路径经 `push_one` 唯一收口，put_blob 前检查密文 ≤ `MAX_SYNC_VAULT_BYTES`（1_000_000 字节，十进制取小值，确保先于 GitHub 硬限制触发）；超限报 "vault is too large to sync" + 清理出路；本地保存与下载不受影响 | 1MB 是 GitHub Contents API 的硬约束（D25）；超限时 GitHub 的原始 4xx 语焉不详，护栏把失效模式变成可执行的出路 |
| D32 | **解锁密码语义统一**（2026-11-03 用户定调）：**解锁密码 = 主密码**（英文统一 `passphrase`），用户只感知解锁密码，不感知 vault 加密密钥；「记住密码时长」设置删除，**唯一时间参数 = 自动锁定**（`auto_lock_minutes`，分钟；GUI 以预设档位下拉呈现：5/10/15/30 分钟、1/4/8 小时、永不，存量值就近归档）：解锁成功/持续使用 → 记住副本滚动续期至 `now + N 分钟`（重启时未到期 = 免输恢复解锁，机制保留为实现细节）；空闲到期或手动锁定 = 清会话 + 清副本；**0 = 永不锁定**（副本不过期）；`remember_days` 字段删除（旧 config.toml 字段被 serde 忽略）；`makara passwd unset` 删除，语义并入新命令 `makara lock`；`remember.json` 结构不变；设置保存时若会话解锁中**立即按新时长重写记住副本**（2026-11-04 修复：只改配置不动副本，旧 TTL 过期后重启撞密码要求，「永不」形同虚设）。**长度硬性限制 8–128 字符**（2026-11-04 用户要求，`vault::validate_passphrase` 三层校验） | 「记住密码时长」与「自动锁定」是同一心智的两个参数，并存让用户困惑；主密码不再以可逆副本形式长期驻留（TTL 随使用滚动）；vault 加密机制（Argon2id 派生、多设备同密码、忘记不可恢复）完全不变 |
| D35 | **⚠ 2026-12-10 被 D75 取代（OAuth App 与 Device Flow 整体移除）**。**授权模型定稿：OAuth App + 令牌永不过期**（2026-11-04，GitHub App 迁移路线与「开启过期 + 自动续期」路线均告失败/放弃后用户拍板）。根因链：用户的 OAuth App「MakaraApp」开启令牌过期后，刷新请求被 GitHub 拒绝（`incorrect_client_credentials`，实测探测证实）——**GitHub 对 OAuth App 的刷新要求携带 `client_secret`**（GitHub App 才免 secret），桌面应用保管/传递 secret 不安全也不现实。最终形态：OAuth App **关闭** Expire user authorization tokens → device flow 一次性授权 → 令牌永不过期，无刷新环节；撤销授权/用户手动撤销才需重新授权。`incorrect_client_credentials` 的出现含义即"刷新请求对当前 App 配置不合法"（探测手法：假令牌直打刷新端点）；GitHub App 迁移路线（建 App+配权限+安装+换 client_id）因配置转嫁最终用户而放弃（D34 交付版即可用）。**⚠ 2026-11-10 被 D37 修订：过期实际持续生效，「永不过期」前提不成立，当前形态见 D37** | 一次性授权 + 永久令牌是桌面工具在 OAuth App 模式下的正确形态；授权成本从「建 App+配权限+安装」降回「输一次码」；刷新代码保留闲置（无 secret 场景永不触发，无害） |
| D34 | **密码强度引擎改用 zxcvbn**（2026-11-04 用户要求"用大家都认可的"，推翻 2026-11-03 手写启发式决议）：`@zxcvbn-ts/core@4.2.0` + `language-common`（npm 运行时依赖，bundle +450KB，接受）；评分 0–4 映射四档（0/1→弱、2→中、3→强、4→极强）；**纯 zxcvbn 标准，不注入本地语料**（用户定调）——拼音组合等英文词库覆盖不到的模式按其原判输出（如 woaini1314→强、23571113→中，属标准的客观判断）。`passStrength` 仅做映射，手写规则（黑名单/序列/字符类）全删 | 自己制定规则不如用公认标准：手写启发式实测漏评质数拼接（23571113 评「中」）；长度硬性限制（D32）已保证进入评价的密码长度合法 |
| D33 | **设置页即时保存**（2026-11-04 用户要求）：「保存设置」按钮删除，配置改完即生效——锁定档位/自动推送**变更即写**、远端地址**失焦/回车提交**（输入过程不触发）；清空地址 = 本机停止同步（保留 GitHub 授权），确认框防误触、取消回填原值；锁定/推送保存时远端用「已保存基准」值，避免地址框编辑中的半输入被一并写入；主题/语言维持本机即时生效（D14）；非法地址标错不落库 | 两步操作（改 + 点保存）与单参数改动不成比例；显示从数据派生的原则不变（保存后 toast 反馈、失败 toast 错误） |
| D36 | **绑定/授权原子化：失效折叠为未绑定**（2026-11-10 用户定调「绑定远程仓库和有令牌应该是一个原子，用户只感知绑定远程仓库，不感知令牌」「用户只看到未绑定，不看到授权失效」）：全产品用户可见状态收敛为**「已绑定 / 未绑定」两态**，令牌失效或缺失在一切界面（CLI 文案、GUI 引导条 / 顶栏 chip / toast / 设置页）呈现为未绑定，不出现"授权 / 令牌 / 失效"字样。折叠点在数据层——「绑定」= `config.remote_repo` 有值 **∧** 凭据库令牌条目存在：CLI `remote_of` 无令牌按单机处理（sync 给单机引导；写操作跳过推送、本地照存，重绑后 sync 合并带上，数据无损）；`status` / `remote show` 同折叠；GUI `remote_of` / `status_view` / `diagnose` 同折叠（`settings_view` 刻意不折叠——折叠会让保存动作把 `None` 写回 config 静默解绑，设置页由前端 `bindingBroken()` 折叠渲染）；重新绑定走既有授权流程（`makara remote set <owner/repo>` / GUI「绑定仓库」），错误识别串 `is_auth_error` 收敛为 `GitHub rejected the access` 与 HTTP 状态模式 | 绑定与令牌是同一心智的原子，两态并存呈现（「已绑定」chip +「绑定失效」toast）互相打架且出路互斥；折叠后失效态自然获得未绑定的全部出路，用户零概念负担；诊断层曾谎报（令牌缺失时 `remote_bound` 写死）导致 UI 三处不一致，折叠统一从数据派生 |
| D37 | **⚠ 2026-12-10 被 D75 取代（刷新与内嵌 secret 整体移除）**。**授权模型现状修订：过期令牌 + 内嵌 secret 自动续期**（2026-11-10 以当前状态为准修订 D35——「关闭过期」的前提实测不成立，过期持续生效，自动续期链路修复后闭环）。当前形态：OAuth App「MakaraApp」开启 Expire user authorization tokens（access token 8h 过期）→ 请求 401 → `refresh_access_token` 静默续期 → 重试。刷新端点实测**四要件**：① **client_secret 必须携带**（OAuth App 无 GitHub App 的豁免；取值三级：env `MYAPIKEY_CLIENT_SECRET` > keychain > 编译期内嵌）② `redirect_uri=http://localhost/`（须与 App 注册的 Redirect URI 一致）③ `grant_type=refresh_token`（简单值，非 urn 长形态）④ **刷新后的新 access token 必须写回凭据库**（GitHub 每次刷新轮换令牌，漏写 = 「刷新成功仍 401」）。**secret 内嵌路线**（2026-11-06 用户拍板）：仓库根 `client-secret.txt`（gitignore，永不入库）经 build.rs 注入编译期环境变量，代码侧 `env!()` 常量访问；未注入（他人构建/CI 未配置）编译仍成功，运行时回退 keychain/env。CI 经 GitHub Secrets `MYAPIKEY_CLIENT_SECRET` 注入（AGENTS 发布流程步骤 0）。失效兜底：刷新失败 → 失效条目顺手清除 → 按 D36 折叠为未绑定，重新绑定即恢复（数据无损） | 桌面应用携带 secret 的风险由「内嵌 + gitignore + CI Secrets」控制（业界同法：VS Code / GitHub Desktop），换来无需用户干预的续期闭环；四层根因（缺 secret / redirect_uri / grant_type / 新令牌落库）逐层修复的教训——刷新失败只有「刷新成功仍 401」一类表象，必须逐层实测定位 |
| D38 | **默认同步仓库名 makara-vault + 配置化**（2026-11-10 用户要求，品牌更名收尾）：`DEFAULT_REPO_NAME` 常量 myapikey-vault → **makara-vault**，并从硬编码配置化——config.toml 新增 `default_repo_name` 字段（serde 缺省 = makara-vault，旧 config 无此字段自动补齐，兼容性有测试）；init 无参绑定 / GUI 授权刷新与接管建仓 / 设备授权探测全部改读 config。**已绑定的仓库不受影响**——远端仓库名是用户的 GitHub 资产，不做迁移 | 品牌更名（2026-11-09）遗漏了默认仓名；配置化为后续按需调整留口（用户"暂时放到配置文件中，后面可能有用"） |
| D39 | **同步仓库自动 README 防误删**（2026-11-11 用户提出：仓库只有一个数据文件，用户容易诧异误删）：`api_ensure_repo` 建仓与复用两分支统一经 `ensure_repo_readme` 确保 README.md 存在——已存在（含用户自己写的）尊重不动，缺失则写入双语说明（这是什么软件 / `vault.mkv` 是加密凭证库请勿手动编辑 / 请勿删除仓库，误删后重新绑定即可恢复，数据无损）；任何失败（无权 / 网络）只落日志不阻塞绑定主流程。老用户仓库在下一次授权刷新 / 重新绑定时自动补上 | 仓库孤零零一个 `vault.mkv` 看不出用途，是误删的高危形态；README 让仓库自解释，且不参与 SyncStore 单文件 CAS 对账（README 是仓库级说明，与 vault 同步语义无关） |
| D40 | **CLI 零依赖自更新**（2026-11-11 用户指出 cargo 升级指引违背零依赖出发点；Release 四平台压缩包自 CI 建立起就已存在）：`makara update` 检查到新版**直接自更新，不询问**（2026-11-11 用户拍板的流程）→ 下载 Release 平台附件（`makara-<tag>-<target>.zip/.tar.gz`，行内百分比进度，core `download_asset` 逐块回调）→ 系统 tar 解压（Windows 10 1803+ 内置 bsdtar 支持 zip，POSIX 原生 tar.gz，零新依赖）→ **rename 策略替换自身**——运行中的 exe 不能覆盖但**可重命名**：自身改名 `.update-old` 备份、新二进制从同目录暂存名落位原路径，下次启动生效，落位失败回滚；非交互环境同样直接更新（进度静默、只留状态行）；无预编译包的平台给手动下载出路。配套 **release.yml 打包修复**——旧步骤还在复制已删除的 `mak`/`myapikey` 二进制（发版必失败），改单 bin `makara` 平铺打包 + `makara-` 前缀附件名（update 的 URL 构造与之强耦合，测试锁定形态） | D16「不做自替换」源于 Windows 运行中 exe 自锁，rename 策略正面解决；cargo 指引要求用户装 Rust 工具链与大众产品定位背离；完整性依赖 HTTPS + GitHub 官方源（TLS 传输 + 资产不可变），与 Homebrew 同级保障 |
| D41 | **CLI 模型选择交互定稿：统一勾选式**（2026-11-11 用户定稿「空格选中和取消选中，最后提交」，推翻 D28 时代的双模式分派）：`pick_models` 不再按清单规模分派（小清单 MultiSelect / 大清单 FuzzySelect 循环）——模糊循环选中即加入、无法反悔，用户实测不便；统一 `multiselect_from` 勾选式：↑↓ 移动、空格选中/取消（可反复切换）、回车提交，长列表滚动浏览、勾错一个空格撤回；全不选回车 = 手动输入兜底（清单外私有型号），非交互态保留前 12 项宁多勿缺；拉取失败的降级手填不变（D28） | 可撤销是选择器的底线体验；两套交互模式并存徒增认知负担；列表滚动浏览在 dialoguer 渲染下可用，勾错即撤回的价值大于翻页成本 |
| D42 | **新命令 `makara key <target>`**（2026-11-11 用户提议）：复制完整 key 到剪贴板的直达命令——`show <t> --copy` 的独立形态（复制 key 是高频动作，命令名即意图）。安全红线不变：key 只进剪贴板、永不打印到终端；`show --copy` 保留兼容，show 无参提示改指 `makara key`；测试脚本子命令清单与日常任务文档同步 | `show` 的语义是「查看详情」（掩码），复制只是附带动作——直达入口让高频操作少一层绕行 |
| D43 | **删除 `makara secret` 命令与 GUI secret 粘贴通道**（2026-11-11 用户拍板——「用户不感知令牌/secret」原则的再犯清理：当时只清了 GUI，CLI 命令面残留 `makara secret`）：CLI `makara secret` 删除、GUI `save_client_secret`/`has_client_secret` tauri 命令删除（前端调用早已随 UI 删除）、core `keychain_set_client_secret` 写入函数删除；**读取级保留**——`client_secret()` 仍按 env > 凭据库 > 内嵌取值，历史用户凭据库里调试期存过的 secret 条目继续兼容；`keychain_delete_client_secret` 保留（remote unset 清理四条目路径）；开发者调试场景由 env `MYAPIKEY_CLIENT_SECRET` 覆盖（优先级高于凭据库） | secret 只属于 App 所有者，大众用户根本没有 secret 可填（用户自己也问过「Client secret 是什么」）——写入入口在内嵌路线后无存在意义；「用户不感知内部凭据」的原则必须全量清点所有用户可见面，局部清理等于没清（AGENTS 已固化为 ALWAYS 规则） |
| D44 | **模型胶囊单击复制**（2026-11-11 用户提出：右键菜单只有复制一项，不值得绕一层）：主页卡片模型胶囊单击即复制模型名（copy_text，非敏感不做 30 秒清除），右键同效并压掉 WebView 默认菜单；自绘右键菜单机制（openContextMenu/单例浮层/全局关闭监听/CSS）整体删除——唯一调用点消失后即为死代码；cursor 由 context-menu 改 pointer | 单项菜单是交互绕行；机制随唯一用途一起清掉，不留死代码（AGENTS 全量清点原则的 GUI 侧执行） |
| D45 | **export 无参数默认导出**（2026-11-11 用户要求：不指定路径就导出到当前目录）：`makara export` 无参 = 当前目录，复用目录分支的不冲突命名（`makara-export.json`，已存在 -2/-3 递增绝不覆盖）；顺带修正 D38 漏网的品牌残留——不冲突命名的默认名 `myapikey-export.json` → `makara-export.json`；带路径行为不变 | 高频备份动作不应强迫用户想文件名；目录分支语义天然覆盖无参场景，零新逻辑 |
| D46 | **import 幂等零变化不落盘不推送**（2026-11-11 用户指出：导入刚导出的文件 0 added 0 updated 仍走全套保存+推送）：逐条合并后 added+updated 均为 0 → 早退，只输出 `Import done: 0 added, 0 updated.`——数据未变时重加密落盘会产生不同密文、推送会产生远端空提交，均为无意义噪音；有实际变化（added/updated 任一非零）时行为不变 | 空提交污染 GitHub 历史且让用户误以为有东西变了；「零变化 = 零动作」是幂等操作的应有语义 |
| D47 | **GUI 导入/导出（备份与迁移）**（2026-11-11 用户要求，设置页新增「备份与迁移」区块）：导出 = 两道确认（明文泄露警示，对齐 CLI 双确认）→ 会话存活记录序列化裸数组（与 CLI 同格式可互导）→ 写 Downloads/`makara-export-<时间戳>.json`（固定目录零依赖——官方 dialog 插件属新依赖被排除；时间戳命名防覆盖）+ unix 0600 → toast 呈现完整路径；导入 = WebView 原生文件选择器（`<input type=file>`，零依赖）→ 确认 → 后端按 id LWW 合并。合并逻辑上收 core `merge::import_records`（CLI import 同步 refactor 共用——严格大于覆盖/相等跳过/新 id 时间戳重置为落地时刻），幂等零变化不落盘不推送（D46 语义），GUI 有变化走 delete_record 同编排（实例锁 + sync::save + 认证失败静默续期重试）并回写会话。Mock 浏览器验证：区块渲染/导出确认框/导出 toast 全通过；导入的文件选择器 IAB 不支持自动化，留用户实测 | 备份迁移是 CLI 已有的核心能力，GUI 缺位；合并逻辑上收 core 消除双实现漂移；Downloads 固定目录 + toast 路径在不引插件的前提下给出完整闭环 |
| D48 | **passwd 改密保存走两阶段展示**（2026-11-11 用户指出改密后看不到同步过程）：CLI `passwd` 的保存从静默 `sync::save` 改走 `save_and_report` 共享编排（Saved locally → Syncing/Synced to GitHub，或单机提示）；推送失败语义同步增强——不再硬报错，本地新密文已落盘、pending 补推（与 add/edit/delete 一致）。GUI 改密抽屉本有按钮 busy 与 toast 反馈，无涉 | 改密是关键操作，静默完成让用户无从确认远端是否已更新；共享编排消除 passwd 与其他写命令的输出差异 |
| D49 | **GUI 导出接官方 dialog 插件（用户自选路径）**（2026-11-11 用户要求「导出要支持用户自己选择文件」，AskUserQuestion 批准官方插件方案——零依赖替代 [PowerShell SaveFileDialog spawn] 有 1~2s 启动延迟且非标准仅 Windows）：Rust 加 `tauri-plugin-dialog`（workspace deps，与既有插件同法）+ builder 注册 + capabilities `dialog:default`；前端走 `window.__TAURI__.dialog.save` 全局命名空间——**零 npm 包**（沿用 withGlobalTauri 零运行时依赖架构，bridge.ts 封装 saveDialog helper，mock/浏览器模式返回 defaultPath 让导出流程可继续验证）；流程改为 双重确认 → 另存为对话框（默认名 makara-export-<时间戳>.json，取消=放弃）→ 后端 `export_records(sh, path)` 写入选定路径；后端 Downloads 固定目录方案（D47 的临时形态）删除 | 「用户自己选文件」在 WebView 内无零依赖实现（file input 只读不写）；官方插件是标准做法且 macOS 适配（D26）直接复用；用户经 AskUserQuestion 明确批准依赖 |
| D50 | **错误与警告走 stderr**（2026-11-11 用户拍板采纳 clig.dev 流分离）：数据与结果走 stdout，错误（主出口 `eprintln!` + exit 1，此前已实现）与警告（`prompt::warn` 改 `eprintln!`，check 缓存失败/剪贴板失败两个手写点归一 `warn()`）走 stderr——管道重定向时日志不被警告污染；AGENTS 输出排版规则同步固化 | clig.dev 流分离条目；终端合流显示下用户无感知差异，仅脚本重定向场景受益 |
| D51 | **GUI 文案规范采纳 Apple HIG Writing/Labels**（2026-11-11 用户拍板，首次引入外部文案规范）：英文词条一律 sentence case（禁 ALL CAPS 强调，专有名词除外）、按钮与动作标签动词开头 1–3 词、片段无句末标点、避免行话（tombstone/purge 等内部术语不进用户界面）、术语全产品一致（passphrase/record/bind，D32 语义的延伸执行）；中文侧不受英文大小写规则约束，仍按「双语各自成文」。首轮全量审查（约 200 词条）已修 4 处：exportConfirm PLAINTEXT→plaintext、master passphrase×3 统一为 passphrase、repoUnbound 同义重复删除 | Apple HIG 是桌面应用文案的成熟业界标准，与「简约六则」高度互补（错误=现象+出路、术语一致逐字对应）；sentence case 与术语一致直接消除用户困惑源（「Client secret 是什么」类困惑的预防性治理）；规则已固化进 AGENTS.md 代码风格区 |
| D52 | **中低风险全修**（2026-11-11 用户令「中低风险全修」，覆盖审查报告 6 项）：①`makara update` 非交互（管道/脚本）不再自动替换二进制——降级打印直链（交互终端仍直接更新不询问，拍板语义不变）；②AGENTS 发布流程步骤 3 固化「Release notes 必须提及用户可见行为变化」（stderr 分流等）；③⑤导入恢复快照——core `import_records` 改返回 `ImportReport { added, updated, overwritten }`（overwritten=被覆盖的本地旧版本）+ HashMap 索引替代 O(n²) find；CLI 覆盖发生时写当前目录 `makara-import-backup-<ts>.json`（0600），GUI 写 Downloads 并经 `ImportedView.backup_path` toast 提示；快照是数据保底而非一键回滚（其 updated_at 早于现数据，再导入会被 LWW 跳过）；④自更新临时目录成败都清理（do_upgrade 拆 inner）；⑥Release 附件配 .sha256（unix sha256sum / Windows Get-FileHash）+ `makara update` 下载后用系统工具（certutil/sha256sum）比对——D40 的 checksum 缺口落地；连带修复 release.yml latest.json 的旧品牌 glob `MyApiKey_\<v\>_*.sig`（找签名必落空，发版必崩的第二个定时炸弹）；sha256 解析按行精确提取（certutil 输出的 SHA256 标题含数字，字符级过滤会混入） | 修复方式尊重既有拍板语义（①不加询问只降级非交互；③不做一键回滚做数据保底快照）；零新依赖（哈希用系统工具，与 tar 同哲学） |
| D53 | **v1.2.0 发布**（2026-11-11 用户指令，发布红线获批）：版本 bump 1.2.0、五批逻辑提交、tag v1.2.0。发版过程中实战暴露并修复**两个 CI 层问题**：①runner 对 *.ubuntu.com 域名 DNS 持续故障（ubuntu-latest(26) 与 24.04 均中招，apt 装依赖必败三连）——Linux runner 固定 ubuntu-24.04 + apt 换 mirrors.kernel.org + 最终 libdbus vendored 化使 apt 步骤整步删除（D52 的 vendored 落地）；②latest.json 生成的旧品牌 glob `MyApiKey_\<v\>_*.sig` 找不到新版 `Makara_*.sig`（release job 必崩）——改 `Makara_`。发布附件 12 项齐全（四平台压缩包+各 .sha256+GUI exe/.sig/latest.json）；Release body 写入双语行为变化清单（D52 固化规则首执）；附件机制层验证（下载+sha256 逐字匹配+System32 bsdtar 解 zip 实证 makara.exe）。extract_archive 的 Windows tar 改绝对路径 System32（PATH 里的 Git Bash GNU tar 不支持 zip——本机实测抓到的 PATH 歧义风险）。`makara update` 端到端留待下一个小版本自然验证（本机已 1.2.0，检测分支显示 Up to date ✓） | 红线获批的发布全流程；发版是最佳集成测试——两个 CI 定时炸弹与一个 PATH 歧义风险全部实战暴露并修复 |
| D54 | **M5 macOS GUI 适配方案定稿**（2026-11-12 用户拍板四项）：①**分发形态单一 dmg**（人装 = dmg；updater 机制件 `.app.tar.gz` + `.sig` 由 `createUpdaterArtifacts` 产出，**仅对 updater 启用目标生效——bundle targets 必须含 `app`**，`dmg` 本身不触发，纯 dmg 构建不产机制件且 release job 找不到签名会崩，本机实测抓到后修正）；②**应用内更新纳入**——`latest.json` 增 `darwin-aarch64` 平台键（Windows updater 只读自己的键，纯增量无感知；复用既有 Ed25519 签名密钥，无需 Apple 开发者账号）；③**窗口行为：与 Windows 一致优先 + 兼容 macOS 习惯**——关闭按钮收菜单栏托盘（D15 语义平移）、托盘左键显示主窗口、单实例聚焦已有窗口（三者与 Windows 完全一致）；**最小化走系统默认进 Dock**（唯一实质差异，「兼容 macOS 习惯」的直接推论）；**Dock 图标点击恢复窗口**（`RunEvent::Reopen`，原实现缺失）；**Cmd+Q 退出**（tauri 2 macOS 未设菜单时自动挂默认菜单，自带 Quit——2.12.5 源码核实）；④**Windows 保障条款**（结构性 + 证据性双层）：结构性 = macOS 特化一律 `#[cfg(target_os = "macos")]` 门控（Windows 编译时不存在）、`release.yml` 既有 Windows job 一行不改只新增 macOS job、`tauri.conf.json` 的 dmg target 与 icns 均平台键控（Windows 构建忽略）；证据性 = 新增 `ci.yml` 三平台推送矩阵（2026-11-12 用户拍板：每次 push/PR 自动跑 test + clippy + fmt；Linux 仅 core/CLI——GUI 需 webkit2gtk 系统头文件，会重引 D53 拔掉的 apt 依赖，GUI 证据由 macOS/Windows job 原生覆盖）：Windows 编译与行为问题在改动当时暴露，取代本地 MSVC 交叉检查（Mac 上 ring 的 C build script 需 MSVC 头文件，实测不可行）、共享逻辑测试网锁定双平台同源行为、M5 交付前 workflow_dispatch 手动构建产出 Windows 安装包真机冒烟（init → add → sync → 托盘 → 检查更新）、打 tag 前 Windows 冒烟红线不变 | dmg 单形态不造双份产物；Mac 用户只能手动重装的更新缺口必须补上；行为矩阵以「一致优先」守住双端心智一致，最小化差异是平台习惯的合理让步；Windows 保障 = 让影响不可能发生（门控/纯增量）+ 拿出不变的证据（CI 矩阵/测试网/冒烟） |
| D55 | **接管绑定即对账 + 仓名分叉按历史遗留**（2026-11-12 用户拍板，M5 冒烟真实事件驱动）：事件——Mac GUI 走设置页绑定时的接管分支（`init_device_authorized` 已初始化 arm）**裸绑定**（只 ensure 默认仓名仓库 + 写绑定，不探测不合并），绑定后首次同步走「本地 dirty + 远端无文件」基线分支，把本机 10-23 的冒烟残留推进了**新建的** `makara-vault`；真仓库 `myapikey-vault`（D38 改名前默认名，Windows 绑定、按 D38 设计不迁移）经 GitHub API 核实**零损失**。修复：①接管分支绑定后立即 `reconcile_after_bind`（完整 sync 状态机 + 会话重载，新增私有函数，MemRemote 测试双打覆盖）；无会话（锁定态防御分支，正常入口到不了设置页）或对账失败都不回滚绑定——前者留待解锁后同步，后者下次同步如实暴露（如远端主密码不一致）；②绑定新建默认仓时**不询问**「绑新还是绑旧」——仓名分叉按历史遗留处理，用户 `makara remote set <owner/repo>` 手动修正（README 常见问题已记录，含钥匙串首次授权说明）；③**core `sync` 本地解密延迟化**——干净本地走下载替换/幂等对账分支不再要求本地密码可解（事件第二层根因：sync 曾要求一个密码同时解两端，换绑到主密码不同的远端时，拉取路径被本地旧 vault 堵死，用户实测撞上）；dirty 分支照常解密，本地为主的基线上传分支按需解密取计数（复现测试 `adopt_remote_with_different_passphrase_on_clean_local`）；**CLI 侧配套**——sync 密码解析改 `passphrase_for_sync`（同三级来源、全程不做本地 vault 预校验，事件第三层根因：提示循环拿本地 vault 预校验，Windows 主密码被本地旧 vault 判错、永远到不了远端），TTL 续期移到 sync 成功后（失败时续期等于把错误密码再留一个周期） |
| D56 | （D75 起凭据文件只剩同步令牌一个字段）。**GitHub 凭据改文件存储，主密码副本留钥匙串**（2026-11-12 用户拍板，钥匙串弹窗治理）：macOS 上 GitHub access/refresh token 与过期时间戳从钥匙串（3 条目）改为应用数据目录 `github-credentials.json`（unix 0600 + 临时文件原子替换），**Windows/Linux 保持 keyring 不变**（D54 保障条款：非 macOS 行为零改动，cfg 门控分叉）；主密码记住副本**留钥匙串**（「明文密码不落盘」铁律不破）。动因：钥匙串 ACL 逐条目授权 × ad-hoc 签名（每次构建新身份）= 新二进制首次触碰每条条目弹一次授权窗（用户实测 4 连弹）；gh/aws/docker/ssh 的 0600 文件实践是业界对「无稳定签名身份下的凭据存储」的成熟答案。每二进制弹窗 4 → 1（仅主密码条目）。兼容：读路径文件优先、钥匙串遗留回退（access token 命中即顺手写文件完成迁移）；**遗留钥匙串条目不主动删除**（删除同样触发弹窗，违背治理目标）——残留由用户在「钥匙串访问」手动清理或随 GitHub 侧过期；`client_secret` 遗留读取路径不动（近乎死代码）。凭据文件不参与同步（同步只上传 vault.mkv） | 钥匙串弹窗的根因是 ACL 授权模型叠加无稳定签名身份，无法在免费前提下根治「更新后重弹」；文件存储把 GitHub 凭据的弹窗面清零，主密码副本维持既有安全语义；平台分叉以 cfg 门控守住 Windows 保障条款 | 裸绑定让「绑定成立」与「数据一致」脱钩——绑定后 UI 报告的还是本地旧记录数，用户对远端落了什么毫无感知；逐仓询问打破「绑定不该让用户手动填地址」（2026-11-10 拍板）的零输入承诺；分叉属低频历史遗留且手动修法只有一条命令 |
| D57 | **凭据库条目改名 makara + 回退迁移 + GUI 钥匙串引导**（2026-11-12 用户拍板）：凭据库 service 名 `myapikey` → **`makara`**（产品统一命名；授权弹窗里用户看到的是条目名，旧名 `myapikey` 与产品名割裂造成困惑）。范围：主密码记住副本条目（`makara/default`，全平台）+ 非 macOS 的 GitHub 令牌条目（`makara/github` 等三条；macOS 上 D56 已改文件存储、遗留条目只读回退，回退目标同步改指旧名）。迁移语义（读路径统一）：新名 miss → 旧名 `myapikey` 回退读取 → 命中即迁入新名（写回）+ 日志留痕；**旧条目一律不主动删除**（macOS 删除触发弹窗，D56 治理同款；`forget`/`remote unset` 的清理路径对旧名条目尽力删除、失败静默——读路径授权过则删除自然免弹）。隔离 service 名 `myapikey-isolated` 不变（测试/便携条目无跨版本迁移语义）。配套：①GUI 解锁页**钥匙串引导提示条**（系统授权弹窗文案不可自定义，应用内预告补位）——后端以「当前二进制哈希 vs `build-id.txt` 记录」检测新构建，新构建首次打开时提示「点『始终允许』」，确认一次后不再显示（双语，简约六则）；②D56 缺口修复——`keychain_token_expires` 急切求值改为惰性（文件命中即不碰钥匙串，2026-11-12 弹窗排查中抓到）。证据：迁移路径 macOS 专属测试（自建条目，不碰真实凭据）、build-id 纯逻辑测试 | 新条目一旦创建即获创建者隐式授权（macOS 钥匙串机制），**迁移完成后主密码副本读路径永久免弹**——比旧名条目（历史条目，每个新构建都要重新授权）治理效果更彻底；弹窗显示条目名与产品名一致，减少「myapikey 是什么」的困惑 | 改名让既有用户的旧条目回退读取可能多弹一次（一次性，迁移读完成即终结）；Windows/Linux 令牌条目随改名静默迁移（凭据库无 ACL 弹窗成本）；`myapikey` 旧条目残留由用户手动清理（同 D56 约定） |
| D58 | **时间显示语义统一：存储一律 UTC、展示层本地化**（2026-11-16 用户真机命中）：GUI 卡片相对时间错位 8 小时（东八区）——`RecordView.updated_at` 此前 format 成 naive UTC 串（无时区标记），前端 `new Date` 按 JS 规范把无时区串解析为本地时间，UTC 时刻被当本地钟读出整段时差；改为 RFC3339 毫秒+Z（与前端 mock 的 `toISOString()` 同形态，视图按 `updated_at` 字符串排序的字典序语义不变），附回归测试 `to_view_updated_at_is_rfc3339_utc`。同批：CLI `show` 的 Created/Updated 由无标记 UTC 输出转 `Local` 时区显示；落库 `fetch_models_with_reason`——模型列表拉取失败携带人读原因，CLI 交互降级提示「现象+出路」替代静默 None（D5 降级语义不变，2026-11-13 静默降级反馈的落地） | 跨语言边界的时间戳必须携带时区标记：JS 把 naive 串当本地时间、chrono 存的是 UTC，两侧解析语义不对称是高发坑；产品约定固化为「存储一律 UTC，展示层负责本地化」 |
| D59 | **M6 生态适配立项：修订 D24**（2026-11-16 用户深思熟虑后推翻"永久关闭"）：**凭证供给回归路线图**，模式 = 对每个生态持续适配——core 统一 `Target` 抽象（`detect` / `status` / `apply` / `dry-run`），每生态一个实现单元，CLI 与 GUI 复用同一 core 逻辑（三端同步铁律不变）。接入顺序（最广泛 × 最简单优先）：① **Claude Code**（`~/.claude/settings.json` env 块：`ANTHROPIC_BASE_URL` / `ANTHROPIC_AUTH_TOKEN`，部分网关用 `ANTHROPIC_API_KEY`，token 风格可选）② **Codex**（`~/.codex/config.toml` + `auth.json`）③ Gemini CLI / 通用 `.env` 文件（shell export 形态仍不做，体验依赖 shell 集成）。**协议族门控**：adapter 声明可消费的协议族（D28 五值按族映射，细则实现时划定），Custom 需显式确认——依据用户手填标签，不违反"不推断"铁律。**安全细则**：仅用户显式发起（CLI `makara use <record> [--into <target>]` / GUI 记录详情页按钮；命令名避开已删的 apply/restore）；写前备份原文件 + 原子写（temp+rename）；交互默认单次确认（展示目标文件与字段路径、key 掩码），非交互 `--yes`；key 不进命令行参数 / 日志 / 错误 / 输出；项目级默认写 gitignore 的 local 变体（`.claude/settings.local.json`），写会被提交的共享变体需显式确认。**漂移防线**：每 target fixture 快照测试锁定上游 schema（变更测试先红）；每个生态接入时 ADR 补记字段路径与核对日期。**不做清单**：GUI 应用内部存储（写坏即损用户数据，降级为剪贴板 + 设置指引）、扫描导入、shell 环境变量单项供给；**不复活旧配方引擎**（D17–D23 存档不翻案，适配器是每 target 的具体实现而非通用字段映射）。**落地核对**（2026-11-16，Claude Code 首个接入）：字段路径与本次决策一致，fixture 快照测试随实现落库（core `supply` 模块） | Agent Skill 落地验证了「把 vault 凭证投入使用」的真实需求；记录与使用之间处处手抄是断裂体验；漂移成本以 fixture 测试 + 不做清单正面管理，收窄后的边界可控 |
| D60 | **use 供给增补模型映射**（2026-11-18 用户指出缺口后拍板，方案 A）：Claude Code 适配器写入 `ANTHROPIC_DEFAULT_OPUS_MODEL` / `_SONNET_MODEL` / `_HAIKU_MODEL` **三键同指一个模型**（别名解析层——三键同指是网关单模型场景的标准做法，haiku 别名兼任后台任务模型，不写会导致后台请求打到网关没有的 claude-haiku）；**只动别名层**，不碰 settings `model` 键、不写 `ANTHROPIC_MODEL`（两者优先级压过用户会话内 `/model` 手动切换，接管即打架）。模型来源优先级：`--model <name>` 显式 > `--no-model` 跳过（网关卖 claude 全家桶、别名透传即可）> 缺省按记录——记录 1 个模型自动写入、多个交互选择、非交互多模型拒绝并要求显式、0 个不写映射（计划注明原因）。映射键已存在时照常 Old 值展示后覆盖。键名 2026-11-18 经官方文档核对（`ANTHROPIC_SMALL_FAST_MODEL` 已废弃由 HAIKU 键取代，不使用） | 记录的 `models` 字段本为此用途而存，供给不写映射等于数据白存；别名层映射保留 `/model` 自由切换；单模型自动 + 多模型交互 = 零输入承诺与防误写的平衡 |
| D61 | **use 交互模式：参数与交互双轨**（2026-11-18 用户要求，范式同 `add` 的"缺省项逐项询问"）：**显式参数永远优先，交互只补缺省**；`--yes` 语义收敛为"跳过全部确认与菜单"，非 TTY 全程纯参数语义不变。五处交互点：①记录——无 target 时 TTY 走 `select_record` 选择器（按最近更新倒序与 list 一致），非 TTY 报错要求 id/名称；②范围——`--project` / `--shared` 均未给且 TTY 且非 `--yes` → 三项菜单（用户级/项目个人/项目共享，默认用户级），隐藏知识（共享变体）由此可见可改；③token 形态——未给 `--api-key` 且 TTY 且非 `--yes` → 两项菜单（默认 AUTH_TOKEN）；④模型映射——在 D60 上增补：TTY 且非 `--yes` 时 Auto 出菜单（全部模型 + "跳过映射"项，单模型预选、Enter 即 D60 的自动语义），非交互语义与 D60 完全一致；⑤计划确认——D59 既有。菜单一律 dialoguer 组件 + 行输入兜底（EOF 安全默认） | 零输入承诺只对脚本（非 TTY / `--yes`）生效；人的路径宁可多一次回车也不静默猜 |
| D62 | **use 交互菜单目标驱动化**（2026-11-18 用户指出 D61 的范围菜单写死了 Claude Code 语义，必须为多生态做准备）：CLI 不硬编码任何生态的配置知识——**范围菜单**的选项集合与文案由 `Target::supported_scopes()` 提供（每项 = Scope + 面向用户描述；返回顺序即菜单顺序、**首项即默认**；目标不支持的范围根本不出现在菜单里，flag 显式给了不支持的范围则报错）；**token 形态菜单**由 `Target::credential_styles()` 提供（每项 = api_key_style 取值 + 文案；`None` = 该目标无形态之分、不问）。CLI 只负责"问 + 把选择塞进 ApplyOptions"。Claude Code 的三范围与 AUTH_TOKEN/API_KEY 文案迁入其适配器，用户可见行为不变（菜单内容逐字相同） | "不断适配"的抽象边界：谁的知识谁保管，CLI 是纯交互壳；未来生态接入时自带菜单文案与选项集合，CLI 零改动。Old 值展示的字段标签（如 "opus alias"）暂留 CLI 侧——它绑定 core 的 SuppliedCreds 结构，等第二个生态真正接入时随该结构一并泛化，不做投机抽象 |
| D63 | **目标选择纳入交互首位**（2026-11-18 用户指出 `makara use` 交互流程默认在配 Claude Code 却从未告知——与 D62"菜单目标驱动"原则自相矛盾）：交互流程改为 **target 最先问**（"Which tool should this credential be applied to?"，选项 = 各 target 的 display_name），此后依次记录 → 协议族门控 → 范围 / 形态 / 模型（均 target 驱动）→ 计划确认；`--into` 显式给过则跳过此问；**单目标也出菜单**（默认预选、回车即过）——"正在配什么"始终可见，未来接入第二生态时流程结构零变更；非 TTY 维持单目标静默默认 / 多目标报错的脚本语义 | 目标是后续所有问题的语境（范围与形态菜单都来自它），先问才自洽；静默默认让"配置了什么工具"成为隐藏行为，违背 D61 的可见性原则（人的路径宁可多一次回车也不静默猜） |
| D64 | **模型映射按别名分派 + 菜单文案去行话**（2026-11-18 用户两点反馈）：①映射数据结构 `Option<String>`（三键同指）→ `ModelMapping { opus, sonnet, haiku }`（`None` 的别名本次不动）；交互 Auto 在多模型记录时先问策略——"三别名同指一个模型（recommended，网关单模型主流）"或"逐别名分派"（opus/sonnet/haiku 各出一菜单，选项 = 记录模型列表），单模型记录维持"模型+跳过"菜单（策略菜单无意义）；参数新增 `--model-map opus=X,sonnet=Y,haiku=C`（子集合法、未提及别名不动，与 `--model` / `--no-model` 互斥），`--model` 保留为三键同指简写，非交互多模型语义不变（拒绝并要求显式）；②范围/形态菜单文案去行话——"gitignored" → "never committed to git"、shared 标明 "teammates get the key"、形态项 recommended 前置为选项开头。别名键名与"只动别名层"语义不变（D60 持续成立） | 三别名同指是主流但多模型网关需要 opus/sonnet/haiku 各得其所（如后台 haiku 指到便宜档）；gitignored/Bearer 是行话，菜单文案必须自解释 + 推荐显式标注（用户无法选自己看不懂的项） |
| D65 | **GUI 供给设计 + 模型映射改纯逐别名**（2026-11-18 用户拍板"CLI 与 GUI 都不做统一映射，用户逐别名分别映射"）：①**映射语义修订（覆盖 D60/D64 的统一映射部分）**——`--model` 移除、Auto 不再自动三键同指；映射只有逐别名形态：交互 = opus/sonnet/haiku 三菜单（选项 = 记录模型 + "Leave untouched"项，三问全留空 = 不动映射并注明），参数 = `--model-map`（子集）；**非交互 Auto 拒绝**（要求 `--model-map` 或 `--no-model`，单模型也不自动——映射是逐别名的用户决策）；**无模型兜底**：记录 0 个模型 → 跳过映射 + 计划注明出路（`makara edit` 补模型或 `--model-map` 显式给）。②**GUI 供给设计**（三端同步的 GUI 侧）：入口 = 编辑抽屉 + 记录卡片双入口（锁定态置灰）；Apply 对话框单屏分组——Tool（语境先可见）/ Scope / Credential style / Model mapping（三下拉 + untouched）/ 计划预览（= CLI dry-run 同源）+ Apply 单次确认；选项集合与文案原样渲染 target 提供的英文（D62 生态知识单源，GUI 不复述翻译防漂移），对话框标题/按钮/toast 走双语字典（HIG：toast 无句末标点）；项目范围弹文件夹选择器（复用 D49 dialog 插件，GUI 无 cwd）；shared 选中即内联警告、Apply 点击即确认；后端 4 个薄命令（targets / options / preview / apply）纯转发 core，零业务逻辑（前端不碰密钥红线不破） | 统一映射替用户做了逐别名的决策（哪怕结果相同），违背"映射是逐别名的用户决策"；无模型兜底必须给出现象 + 出路而非静默跳过；GUI 全部语义复用 core（备份/原子写/损坏拒写/掩码已就位），交互壳零业务逻辑 |
| D66 | **第二个生态接入：Codex CLI**（2026-11-19 立项，D59 接入顺序②）：core `supply::Codex` 适配器，配置面（**2026-11-19 经官方文档与多方来源核对**）：`~/.codex/config.toml` 单文件用户级（Codex 无项目级配置 → `supported_scopes` 仅 User，检验 D62 目标差异化；CLI/GUI 单选项时跳过范围菜单）。**写入**（树级合并，其余键原样保留）：顶层 `model_provider = "makara"` + `[model_providers.makara]` 表（`name`/`base_url` ← 记录原样/`wire_api` ← **协议标签映射**：`OpenAi`→`"responses"`、`OpenAiChat`→`"chat"`，D28 命名规则与 Codex 的 wire_api 概念一一对应）。**key 落盘路径的取舍**：Codex 自定义 provider 的 key 只有 env_key（环境变量，D59 不做 shell env 供给）/ `[auth]` command 表（不合场景）/ `experimental_bearer_token`（明文落 config.toml）三条路——选 `experimental_bearer_token`（唯一不依赖 shell env 的写完即生效路径，0600 保护；"experimental" 键名是登记在案的漂移风险点，fixture 快照 + 核对日期管理，上游出正式机制即迁移；auth.json 的 OPENAI_API_KEY 只对 openai 官方 provider 生效，不写）。**模型**：顶层 `model = <选定模型>`（Codex 无别名体系 → Target 新增 `model_kind()`（`Main`，Claude 为 `Aliases`），ApplyOptions 新增 `model` 字段——每 target 读自己认识的维度；交互 = 单菜单选模型 + 保持原状，无模型兜底同 D65）。fit 门控：OpenAi/OpenAiChat → Yes，Custom → Confirm，Anthropic 族 → No。CLI `--into codex`；GUI SupplyOptionsView 增 `model_kind` 前端分支渲染；mock 与浏览器验证同步。零新依赖（toml 0.8 已在 core） | 网关用户在 Codex 上只有手抄 config.toml 一条路，是供给价值的第二大场景；wire_api 与协议标签的映射让 D28 的设计红利直接兑现；experimental 键名风险以登记制度正面管理 |
| D67 | **CLI 钥匙串弹窗可感知性治理**（2026-11-19 用户真机反馈：CLI 触发钥匙串授权框时终端零提示看似卡死，SSH 会话完全看不见弹窗永久挂起）：根因 = 钥匙串条目 ACL 不含当前二进制（ad-hoc 签名无稳定身份，每个新构建必弹）+ `keyring::get_password` 同步阻塞等 GUI 对话框。两项治理：①**控制台预告**（治"无提示"）——CLI unlock / passphrase_for_sync 二级来源（凭据库读取）前，macOS 上按 D57 build-id 机制预告弹窗（"点 Always Allow 同构建不再弹"），CLI 用**独立记录文件 `build-id-cli.txt`**（与 GUI 横幅的 build-id.txt 分离：两个二进制各自独立弹窗、共享记录会互相消费状态）；②**无图形会话跳过**（治"看不见"）——`keychain::headless_session()`（macOS 门控检测 `SSH_CONNECTION`）命中时 core 跳过读取（get_raw 直接 None），CLI 说明原因与出路（手动输入 / `MYAPIKEY_PASSPHRASE`）——**语义取舍（用户拍板）**：SSH 下记住密码主动失效优于无限挂死；写操作（set/delete）不读机密数据不触发授权框，不受影响；GUI 不受影响（永远有图形会话）。**治本选项不做**：主密码副本文件化（按 D56 先例可彻底消灭弹窗）推翻"明文密码不落盘"铁律，安全边界维持 | 挂死比失效糟糕得多；零反馈的同步阻塞是可用性缺陷不是安全特性；弹窗本身是 ad-hoc 签名的固有代价（有稳定签名身份即消失），提示与跳过是免费前提下的最优解 |
| D68 | **工具选择检测前置：未检测目标显示但不可选**（2026-11-19 用户要求，CLI 与 GUI 一致）：工具菜单先做全量 `detect`——**未检测的目标照样显示**（标注 not detected / 未检测到），但**不可选**：CLI 交互菜单选中未检测项即提示"install it first"并回到菜单（登记顺序不变）；GUI 工具下拉未检测项渲染为禁用态（muted、点击无效），无任何已检测目标时 Apply 按钮同样禁用。**显式 `--into` 的软门控保留**（警告 + 确认 / `--yes` 强行）——"先配置后安装"是合法场景，不可选语义只约束选择界面，不没收显式意图。检测依据维持目录级粗检测（`~/.codex` 等，双向不可靠已知），HOME 不可得时降级为"已检测"（不因基础设施失败brick界面） | 把不可用的选项平铺为可选是假选择；可见但不可选既如实呈现生态版图，又避免用户走完全流程才发现装不上 |
| D69 | **Codex 对齐 0.170.0（chat 移除）+ 生态版本登记制度**（2026-11-19 用户实测报错后要求：适配以各生态**最新版**为准，版本写入文档与发布说明）：①上游动态——Codex 自 2026-02 起移除 `wire_api = "chat"`（官方 discussion #7782），当前最新版 **0.170.0** 只说 Responses API，写入 chat 配置**启动即报错**；②适配修订——`wire_api` **恒写 `"responses"`**（协议映射废止），fit 门控修订：`OpenAiChat` → **No**（chat 网关记录写入必败，报错引导改标签为 openai 或换端点——写一个启动即炸的配置比拒绝更伤用户）；③**生态版本登记制度（固化为发版红线）**：每次发版以各已接入生态最新版核对适配行为，版本与核对日期写入 design.md「生态适配登记」表（§10），并在 Release notes 中说明支持的生态版本——登记表：Codex CLI **0.170.0**（2026-11-19，responses-only）· Claude Code **2.1.328**（2026-11-18 核对 env 块键名） | 上游砍协议支持是"不断适配"模式的典型冲击，登记制度让每次发版的兼容边界可查可追溯；写必败配置是对用户时间的浪费，硬拒 + 出路优于静默产出坏配置 |
| D71 | **客户端网络代理**（2026-11-27 用户拍板）：`config.toml` 新增 `proxy_url`（设备本地，不随同步走），作用域**全部出网流量**（GitHub 同步/授权/续期/更新检查下载 + AI 平台测活/模型拉取）；优先级**显式配置 > 环境变量 > 直连**（reqwest 显式 `.proxy()` 自动抑制环境变量探测的既定语义，未配置时行为与现状一致）；支持 `http` / `https` / `socks5`（reqwest `socks` feature，无新增传递依赖）；实现 = core 统一 HTTP 工厂 `net::blocking_client`（10 处构建点归一）+ probe 共享客户端改为**以当前代理配置为键**的缓存（代理变更即重建，保留 2026-10-31 连接池优化）；GUI updater 走 tauri-plugin-updater 2.14.0 原生 `.proxy(Url)`（检查与下载均生效）；CLI `makara remote proxy [URL\|--unset]`（设置后即测连通 `api.github.com/zen`，格式校验通过才落盘）；GUI 设置页单输入框（留空 = 直连）+ 测试按钮。**「跟随系统」档不做**：同步栈（reqwest 未开系统代理特性）与应用内更新（updater 插件自带系统代理特性）机制不一致，做了两套语义——系统代理模式用户（如 Clash）在 README 故障排查引导填本机端口 | 国内直连 GitHub 不通是同步/授权/更新的硬阻断，代理是凭证管理器可用性的基础设施；「全部流量」是用户对 AI 平台也在墙外场景的拍板；设备级网络属性落 config.toml 双端共享；显式 URL + env var 兜底覆盖全部现实场景且简约 |
| D72 | **config 前向兼容**（2026-11-27，随 D71 配套）：移除 `AppConfig` 的 `deny_unknown_fields`——新版二进制写入新字段（如 `proxy_url`）后，同机旧版二进制解析即失败，会把 config.toml 备份为 `.bad` 后以默认值运行（绑定状态看似丢失，2026-10-31 事故同型）；移除后未知字段静默容忍，代价是手改配置的拼写错误不再被拦（容忍行为由测试锁定） | 双二进制版本错位是现实场景（2026-11-19 靶机 CLI 停留旧版的教训）；解析失败触发配置重置的破坏，远大于拼写防护的价值 |
| D73 | **代理认证**（2026-12-09 用户拍板，D71 增补；能力层面 user:pass@ URL 形态首日即支持，本条补输入体验）：①GUI 设置页地址框下「需要认证」勾选框展开**用户名 + 密码掩码框**（眼睛切换与 key 输入同款）；②CLI `remote proxy <URL> --user <U>` + `--password-stdin`，TTY 且给了 `--user` 无密码来源时**隐藏输入提示**（非 TTY 缺来源报错给出路）；密码不进命令行参数/历史；③组合编码单源 = core `net::compose` / `net::split`（url crate `set_username`/`set_password` 自动 percent-encode——`#` `/` `@` 等特殊字符密码安全 roundtrip，手拼 URL 的编码 footgun 消除；split 解码回填表单）；④**存储不变**：仍单字段 `proxy_url`（组合形态），config 格式零变化（D72 兼容面不扩大），显示一律打码（`mask_credentials` 既有）；⑤写入契约：勾选认证 → 字段优先（compose），未勾选 → URL 原样（粘贴带凭据的完整 URL 仍有效）；⑥config.toml 权限收紧 **0600**（unix 门控，存量文件下次保存时收紧，D56 github-credentials.json 文件化同款理由）；⑦**连通探活端点 zen → `/rate_limit`**（2026-12-09 用户真机命中后修订：zen 是匿名请求，计入 60 次/小时/IP 限额——共享代理出口 IP 的配额常态耗尽，测试按钮把「代理通、GitHub 限流」误报成 cannot reach；`/rate_limit` 是官方豁免计数的端点、恒返回 200，专测代理路径可达性而不受出口限流干扰） | 代理密码是现实场景（公司代理 / 付费 HTTP 代理服务），且手拼 user:pass@ 有编码坑；明文可见违背应用内掩码惯例；文件存储避开钥匙串弹窗回潮（D56/D57 治理成果）；单字段存储让 GUI/CLI/env 三通道共享同一 proxy_url 语义，低敏网络凭据不升级为钥匙串条目；探活的语义边界 = 「代理路径是否可达」，GitHub 侧限流不是代理的故障，误报会引导用户去修没坏的东西 |
| D74 | **⚠ 2026-12-10 被 D75 修订（授权模型与「自动建 gist」撤回，其余不变）**。**同步存储迁移到 GitHub Gist**（2026-12-09 用户拍板，修订 D25/D13；动因：配置同步品类业界默认 Gist——VS Code Settings Sync、Atom sync-settings、dotfiles 工具，用户点名对齐）：①**存储 = secret gist**（`public:false`），绑定 = config `remote_repo` 存 **gist id**（接受裸 id 或 `gist.github.com` URL 归一化）；②**令牌 scope `repo` → `gist`**——`repo` 等于全部私有仓库读写（爆炸半径大），`gist` 只碰代码片段，最小权限是安全增强；`X-OAuth-Scopes` 响应头检测存量令牌 scope；③**不做迁移（2026-12-09 用户修订：已自备份数据、允许清空，明确「不做迁移适配」）**：`GitHubStore` 与迁移函数（含早稿的 `migrate_repo_to_gist` / `remote migrate`）整体移除，`parse_binding` 只接受 gist 形态；存量 `owner/name` 绑定升级后同步报错并指引重新绑定（重新绑定后本地 vault 成为新 gist 基线，数据不丢——本地始终是真相源）；④**收敛语义降级（如实声明）**：Gist API 无条件写（无 If-Match/409），SyncStore trait 形状不变、`put_blob` 的 expect_sha 在 Gist 实现中被忽略（永不返回 RemoteConflict，sync 状态机 409 循环保留给 trait 一般性与 MemStore 测试）——双设备秒级并发窗口可能互相覆盖，靠 per-record LWW + 墓碑在各设备**下次同步时自愈**（本地始终是自己数据的真相源，union 单调趋向全集）；⑤**安全叙事（如实声明）**：secret gist 隐藏不列示但「知道 URL/id 即可读」（无需令牌）——防线从「令牌+仓名」变为「URL 单独泄露 = 密文泄露」，Argon2id + AES-256-GCM 的「泄露只拿到密文、passphrase 唯一门槛」底线不变（§9）；⑥**仓库管理面整体删除**：`api_ensure_repo` / `ensure_repo_readme` / `DEFAULT_REPO_NAME` / `default_repo_name` config 字段 / GitHub App 安装流（slug、diagnose installed/repoAccessible 三态、安装引导条）——init 不再建仓起名，首次同步自动建 gist（占位 README 文件 + description "Makara vault"）；⑦vault 密文以 **base64 文本**存 gist（gist 文件是文本形态，+33% 体积）；API 内联内容上限 1MB，超限 `truncated` + `raw_url` 兜底（密文 1MB 上护栏保留）；历史经 `/gists/{id}/commits` 与 `/{sha}` 可回溯 | 业界形态对齐是用户诉求；最小权限令牌是净安全增强；零仓库管理消灭 D55 类仓名分叉问题；无 CAS 的最终收敛在「记录数极小、本地是真相源、墓碑防复活」的产品约束下自愈性成立；URL 即读的暴露面以密文+passphrase 承接，与既有威胁模型兼容；存量用户升级后需重新绑定 gist（不做迁移，用户拍板——本地数据即真相源，重绑后 sync 自动以本地 vault 建基线）；Release notes 如实说明（D52 规则） |
| D75 | **授权模型改为「用户提供 Token + Gist ID」**（2026-12-10 用户拍板，修订 D13/D35/D37/D74 的授权与建 gist 部分；动因：同类工具（VS Code Settings Sync 等）的通行形态——两项信息由用户准备并粘贴，程序附 GitHub 官方文档指引）：①**Token = 用户自建的 personal access token**（classic token 勾 `gist` scope，或细粒度令牌的 Gists 读写权限），存 OS 凭据库（存储层沿用 D56：macOS 凭据文件、其他平台 keyring，account=`github`）；**Device Flow、OAuth App「MakaraApp」、令牌刷新、内嵌 client secret（build.rs 与 CI 注入步骤）整体移除**；②**Gist ID 必填**：secret gist 由用户在 GitHub 上自建，程序不代建（撤回 D74 的自动建 gist）；绑定值仍为归一后的 gist id；③**绑定校验**：`github::check_gist_access` 一次 `GET /gists/{id}` 同验令牌被接受（非 401）与 gist 可见（非 404/403），再判读 `X-OAuth-Scopes`——classic 令牌缺 `gist` 显式拒绝（secret gist 知道 id 即可读，否则「能读不能写」要到首次同步才 403）；头为空（细粒度令牌不带该头）放行；**校验通过前不写任何存储**；④**入口**：CLI `makara init [gist]`（交互询问 gist 地址与令牌并打印指引；非交互 `--token-stdin` 读 stdin 首行，不进命令行参数与 shell 历史）、`makara remote set <gist> [--token-stdin]`（已存令牌能访问该 gist 则复用，零输入）；GUI 初始化页与设置页共用一组「Token + Gist 地址」输入，上方是两份 GitHub 官方文档（令牌 / gist）与两个直达新建页（新建令牌页预勾 `gist` scope）；绑定失效（D36 折叠为未绑定）重走同一表单并预填现有 gist 地址；**遗留 `owner/name` 绑定在视图层（诊断/状态/设置三个视图）一律按 `parse_binding` 折叠为未绑定**——不把仓库地址呈现为 gist 链接（2026-12-18 实测：升级用户设置页出现假 gist 链接），同步路径仍报错给重绑出路；⑤**无自动续期**：令牌被拒即如实报错并指向重新绑定——GUI 启动续期线程、`auth-invalid` 事件、五处写路径的刷新重试全部移除 | 与同类工具形态一致，用户对「同步到哪、用什么身份」有完整知情与控制；不再依赖作者的 OAuth App 与随二进制分发的 secret（发布流程少一个机密，CI 少三步注入）；令牌权限仍是最小 `gist`；代价是首次绑定多两步手动准备——由官方文档指引与预勾权限的直达链接承接 |
| D76 | **代理认证配置必须完整**（2026-12-19 用户指出逻辑缺陷：「勾选了需要认证但没填用户名和密码，依旧放行」——界面显示认证已开，实际落盘的却是不带凭据的地址，状态自相矛盾）：开启认证 = 代理地址、用户名、密码**三者齐备**，缺任一项即拒绝、不落盘。①**规则单源在 core `net::compose`**：凭据双 `None` = 未请求认证（地址原样存储，D73 ⑤ 不变）；只要请求了认证，用户名与密码都必须有值（`Some("")` 不再折叠为「无该段认证」）、地址必须非空——只给其一、留空、带凭据而地址为空一律 `Error::Usage`；读取路径（`split` / `validate`）不收紧，存量「仅用户名」配置照常解析装载；②**GUI**：完整性判断只有一处（未勾选认证视为完整；勾选则地址、用户名、密码皆须有值），保存与测试共用；**校验惰性化**（2026-12-19 用户修订——勾选即标红很奇怪，检查应发生在用户实际使用代理时）：勾选只展开字段、不校验不标红；凭据不全的保存尝试**静默挂起**（不落盘、不报错、不动镜像值，填全后的下一次提交自然保存）；缺项标红并在框下行内提示（沿用「哪个框失败提示贴哪个框」惯例）只在**实际使用**的时刻出现——点「测试连接」，或已落盘的代理态自身残缺导致保存失败时；未填完的认证配置不混进其他设置的即时保存；后端 `set_settings` / `proxy_test` 把空串原样下传，由 compose 兜底；③**CLI**：`--user` 必须配密码——`--password-stdin` 读到空行报错、TTY 空回车说明后原地重问（原「回车 = 仅用户名认证」撤回）、空 `--user` 在问密码之前拒绝 | 「需要认证」却缺一半，落盘后每个请求都以 407 失败，且界面状态与实际生效的配置背离；规则放在 core 让 CLI 与 GUI 不可能再度分叉；GUI 前端闸门让用户看到的是「缺哪一项」而不是后端的英文错误，未完成的子表单不拖累别的设置是即时保存表单的基本语义；校验跟着「使用」走而不是跟着「勾选」走——填写过程中的标红是打扰，惰性化不放松落盘规则（残缺配置照样不写盘）；**存量影响**：存量「仅用户名」配置升级后不再载入即标红——首次保存任何设置失败时才标出缺项，补密码或取消勾选后方可再保存（不做迁移适配，与 D74 同调）；没填完就离开设置页的认证草稿不保留，回来即回到已落盘状态 |
| D77 | **许可证迁移：PolyForm Noncommercial 1.0.0 → MIT + NO CLAUDE License（MITNC-1.0）**（2026-12-20 用户拍板；协议发布方对协议由来的说明：Anthropic 于 2026-12-18 [公告](https://www.anthropic.com/news/expanding-safeguards-ai-research)自下一款 Opus 起限制公开用户的预训练研究并封顶发布模型的 AI R&D 能力，自家内部研究模型不受限）：①**协议全文逐字采用**——原文取自 [`github.com/the-shop/mitnc`](https://github.com/the-shop/mitnc) 的 `LICENSE`（2026-12-20 获取），只把版权行替换为 `Copyright (c) 2026 Hang Luo (Haaaatcher)`，措辞零改写；②**权利变化**——PolyForm-NC 禁止一切商业用途；MITNC-1.0 是 MIT 式宽松条款（使用、复制、修改、合并、发布、分发、再许可、出售），条件是保留版权与许可声明、再分发与派生作品继续受排除条款约束；**被排除方**（Anthropic, PBC 及其关联方、代表其行事的人员、其拥有或运营的爬虫 / 训练 / 评测流水线与产品）不获得任何授权，文本与数据挖掘权一并保留，向其转授无效——原「商业用途另行授权」的双许可模式随之废止；③**生效边界**——许可证随发布版本授予：v1.3.1 及更早的发布版保持 PolyForm-NC，MITNC-1.0 自 v1.4.0 起生效；④**元数据**——MITNC-1.0 尚无 SPDX 清单标识符，按协议官方采用指引，Cargo 的 `license` 改为 `license-file = "LICENSE"`（两者互斥；官方明确不要把裸 `MITNC-1.0` 写进校验 SPDX 表达式的字段；workspace 根声明，三个成员 crate 以 `license-file.workspace = true` 继承）；⑤**清点面**——README 徽章与许可证段落同步；`tauri.conf.json` 与 `ui/package.json` 本就无 license 字段，CLI 与 GUI 界面不展示许可证，安装包许可页只取 `tauri.conf.json` 的 `bundle.licenseFile`（未配置）——均不涉及；⑥**定位不变**——OSD §5 禁止针对特定主体设限，本协议与 PolyForm-NC 一样是 source-available 而非 OSI 开源，GitHub 侧显示为 Other / 自定义许可证（协议发布方说明） | 用户点名迁移；法律文本逐字采用——改写会让仓库偏离协议的已知解释与识别；`license-file` 是官方指引给 Cargo 的写法；历史版本的授权不追溯，是对既有用户的承诺 |
| D78 | **Agent Skill 分发接入 `npx skills`**（2026-12-22 用户提出、方案经用户采纳；动因：此前只能手动 curl 拷贝 SKILL.md，用户得先弄清各家工具的技能目录）：①**推荐入口 = Vercel Labs 的 `skills` CLI**（skills.sh 生态）——`npx skills add Haaaatcher/Makara -g`，README 列为安装方式一，手动 curl 降为方式二（无 Node 环境兜底）；「让 AI 智能体来装」的提示词由三步下载改为执行同一条命令；**命令名纪律**：npm 上 `skill`（单数）是无关的第三方包（`tonglei100/skill`），文档一律写 `skills`；②**仓库布局不变**：`skills/<name>/SKILL.md` 本就在 CLI 的发现目录内（`skills/` 等容器目录扫 3 层），frontmatter 维持必填的 `name` + `description`，**不填 `license`**（MITNC-1.0 无 SPDX 标识，与 D77 ④ 同调；许可声明随仓库 LICENSE，不随单文件 SKILL.md 走——与手动 curl 时一致）；③**非交互语义（2026-12-22 实测）**：`-y` 跳过确认，不配 `-a` 时装进**全部受支持**的智能体（约 50 个，不只检测到的——全新机器上同样如此），所以给智能体的提示词以 `-a` 点名工具（Claude Code `claude-code`、Codex `codex`）；推荐 `-g` 装到用户目录（个人凭证工具，全项目可用；隔离实测——伪造 HOME 下 `-g -y -a claude-code` 落 `~/.claude/skills/makara`，项目目录零写入），项目级安装会在项目根生成 `skills-lock.json`；④**漂移防线**：`skills` CLI 版本登记入 §10.1，纳入 D69 发版核对；CI 新增单平台 `skill` job，以**固定版本**对本地路径跑 `add . --list`——目录被挪出扫描范围或 frontmatter 写坏时先红（找不到有效 skill 退出码非零，2026-12-22 实测），发版核对后同步升级该固定版本；CI 关闭遥测（`DISABLE_TELEMETRY`），不污染 skills.sh 的匿名安装统计；⑤**依赖如实声明**：分发依赖第三方 CLI 与 skills.sh 目录（收录机制未公开、按匿名安装遥测排名；`skills.sh/Haaaatcher/Makara` 页面 2026-12-22 仍 404，待首次真实安装后确认），产品运行时零依赖不受影响（D25）；前置条件 Node ≥ 22.20、git、GitHub 可达——CLI 走 git clone，`makara remote proxy` 不覆盖它，但终端设 `HTTPS_PROXY` 即可让 clone 走代理（实测），README 已提示 | 手动拷贝是「智能体安全使用 makara」落地的门槛；`npx skills` 已是多智能体生态的通行安装方式，仓库无需为接入改动结构；可发现性是上游规则给的契约，固定版本的 CI 检查让它像供给适配一样可回归；许可、遥测与第三方依赖的取舍显式记下，免得日后被当成遗漏 |
| D79 | **钥匙串引导改为「面板显示后才记录」**（2026-12-22 用户验收反馈：Mac 靶机部署新构建后「提示要点始终允许」的引导没出现）：D57 的构建指纹机制在 GUI 侧拆成两步——`build_id::is_unseen_build` 只判断不写记录，启动时 `keychain_hint` 调它；新增 `keychain_hint_ack` 命令，解锁页实际挂上引导面板后调用，经 `build_id::mark_build_seen` 写回指纹（幂等）。CLI 的一步式 `is_new_build_for`（D67）不变——提示紧挨钥匙串读取打印，打印即消费 | 缺口：引导面板只在解锁页渲染，原实现却在启动检测时就写回指纹——首次打开落在初始化页（未初始化的机器、删库重装）时标记被白白消耗，之后同构建永远不再提示；2026-12-22 靶机实测即此路径（21:38 新构建首次打开为初始化页，21:54 完成初始化，解锁页再无引导）。模块本意是「提示过一次后不再打扰」，记录必须跟着显示走；拆成两步后初始化页不消耗标记，同构建的第一次解锁页仍能预告授权弹窗 |
| D80 | **候选面板搜索框内回车不承担动作**（2026-12-22 用户反馈：获取模型后输入检索词再按回车，过滤结果随之消失——回车被绑成「添加所选」，而已选模型会自动预勾选，于是面板立刻被合并关闭；「回车究竟是搜索还是添加存在语义矛盾」）：编辑抽屉候选复选面板的搜索框内 Enter 一律无动作——过滤逐键即时生效，没有「提交搜索」这一步，添加所选只由面板底部的按钮承担。Enter 仍截断冒泡（抽屉的「INPUT 内 Enter=保存」会提前落盘并丢掉未合并的勾选，2026-10-31 审查修复的防线不变），Escape 仍不关闭抽屉。不变项：手输模型框的 Enter = 添加（占位符 `DeepSeek-V4.1, press Enter or +` 明示，语义无歧义）；CLI 的 D41 勾选式（列表内回车即提交，没有第二个提交入口） | 同一按键在同一面板内兼指「确认搜索」与「添加所选」时，用户无法预期后果；预勾选让回车几乎必然命中添加，检索动作被硬性打断且无挽回提示；按钮已是唯一且显式的提交入口，回车让位不损失任何能力 |
| D81 | **macOS 保持未签名、未公证，「已损坏」指引统一**（2026-12-23 用户拍板不买 Apple 开发者账号；动因：用户在 Mac 上用浏览器下载 v1.4.0 的 dmg 安装，首开弹「“Makara.app”已损坏，无法打开。你应该将它移到废纸篓」，而 README 当时把「系统设置 → 隐私与安全性 → 仍要打开」排在第一顺位——那是死路）：①**成因**——CI 的 `build-macos-gui` 没有签名身份，app 只有链接器的 ad-hoc 签名，无证书链、无公证票据；浏览器下载给包内每个条目打上 `com.apple.quarantine`，Gatekeeper 启动时判定即「已损坏」并终止进程（靶机 syspolicyd 日志：`Unable to get certificates array`、-67062/-67056、`Terminating process due to Gatekeeper rejection`）。该类弹框**没有**「仍要打开」入口——设置页放行与右键「打开」只对「无法验证开发者 / Apple 无法检查」类弹框生效，那些要求存在证书链；②**唯一出路 = 去掉隔离属性**：`xattr -rd com.apple.quarantine /Applications/Makara.app`，先装进「应用程序」再执行，只做一次——updater 解包写入的文件不带隔离属性（tauri-plugin-updater 2.14.0 源码无相关处理），应用内更新不受影响；`curl` 下载不带隔离属性。命令形态统一为 `-rd`：隔离属性遍布包内全部条目，单文件同样适用，CLI 与 GUI 一个写法；③**指引落位**（用户要求「写到文档显眼的地方」）：README 安装节紧跟下载表格的 WARNING——弹框文案 + 命令；常见问题首条——弹框原文、三步操作、不在「应用程序」与 `Permission denied` 的出路、只做一次；cli-guide 安装节同步命令写法；AGENTS.md 交付提醒与 release.yml 的限制注释同步；**Release 页**——release.yml 的 `body` 固定正文由 action 预置在自动生成的更新日志之前（softprops/action-gh-release 的既定行为，源码核实），每个版本自动带上，手写说明覆盖自动生成内容时保留该段（AGENTS.md 发布流程第 3、6 条），v1.4.0 的 Release 说明已手工补上（2026-12-23，附件未动）。**不采纳**：购买 Apple 开发者账号做 Developer ID 签名 + 公证（用户决定）；用自签证书换取「仍要打开」入口的折中未经实验，不写进文档 | 没有证书链时系统不给 GUI 放行入口，指引必须指向唯一有效的出路；「已损坏」文案会让用户以为安装包坏了，反复重下甚至弃用——「应用没有损坏」与命令必须放在用户第一眼看到的位置；决策落表，免得日后重复提议买账号 |
| D82 | **开发分支工作流**（2026-12-23 用户拍板采纳）：main 随时可发布——纯文档或小范围单点修复直接在 main 做；跨 crate 批次（core + CLI + GUI + docs）、涉及 vault / 加密 / 同步 / 依赖 / CI 配置或需要 macOS 靶机验证的改动走短生命周期分支（`feat/` / `fix/` / `docs/`，按批次或 ADR 命名），不设 develop / release 长期分支。合并前测试 + clippy + fmt 全绿，合并后删分支；main 禁 force push，个人分支可用 `--force-with-lease`。审批规则不变（代码批次等批准，分支上以 `git diff main...` 供审阅，纯文档批次按既有例外执行）。tag 只从 main 打（`release.yml` 的 `v*` tag 触发不校验分支），热修从 tag 拉 `hotfix/<版本>` 分支、合并回 main 后打 patch tag。CI 仅在 `push main` / `pull_request` 触发，本地分支需 CI 证据时 push 或开自审 PR；`sync-macos.sh` 同步工作区而非 git 分支，切分支后上靶机前核对状态。GitHub main protection 开启：禁 force push 与删除，要求 CI（test / clippy × 三平台、fmt、skill）通过，管理员可自行合并；规则固化入 AGENTS.md「分支与合并纪律」 | 单人仓库此前全部直推 main，半成品与红灯无回退余地；AI 批次大、常跨三端，分支让审阅与合并有明确边界，且避免 design.md 冲突与靶机验证错位；短生命周期 + 不强制 PR 保持单人效率 |
| D83 | **第三个生态接入：OpenCode CLI + JSONC 统一读写路径**（2026-12-23 用户立项并要求先调研后实现；适配基准 **OpenCode CLI 2.6.7**（`@opencode/cli`））：①**配置面**——全局 `~/.config/opencode/opencode.json(c)`（三平台同一路径，不随 Windows AppData 变化；用户级优先改写既有 `opencode.jsonc`，其次 `opencode.json`，都没有才新建 `opencode.json`）；项目级 `opencode.json(c)` 或 `.opencode/opencode.json(c)`（`.opencode/` 目录晚于直接文件加载、同目录 `.jsonc` 晚于 `.json`，取既有文件中优先级最高者，全无则新建根 `opencode.json`）；OpenCode 没有 gitignored 项目个人变体 → `supported_scopes` 仅 `User` + `ProjectShared`（显式 `--project --shared`）。**基线只做 v2**（`providers` 复数 + `package` + `settings`；D69 最新版规则——v1 `opencode-ai` 用旧 `provider`/`npm`/`options` 且忽略 v2 `providers`，不在适配面内）。②**JSONC 依赖（用户明确批准引入）**——新增 `jsonc-parser` 0.34.2（features `cst` + `serde_json`，纯 Rust）：JSON 是 JSONC 子集，**Claude Code `settings.json` 与 OpenCode `opencode.json(c)` 共用同一条解析/改写路径**；解析只允许注释与尾逗号（其余宽松语法关闭）；写入经 CST（`CstRootNode`）只改托管字段、既有注释与排版原样保留；`serde_json` 仍用于结构化数据/计划快照，Codex 的 TOML 仍走 `toml`；原子写抽为 `write_config_atomic` 三适配器共用。③**写入形态**——`providers.makara.{name="Makara", package, settings.baseURL, settings.apiKey, models}` + 顶层 `model: "makara/<model>"`（仅 `ApplyOptions::model` 有值时；`model_kind = Main`，`credential_styles = None`）；`package` 由协议标签映射：`OpenAi` → `@opencode/ai/providers/openai-compatible/responses`、`OpenAiChat` → `@opencode/ai/providers/openai-compatible`、`Anthropic` → `@opencode/ai/providers/anthropic-compatible`；`AnthropicComplete`（无 legacy completions 运行时）与 `Custom`（标签信息不足以选包，不推断）→ `Fit::No` 并给改标签出路；`base_url` 原样写入（不归一化），不以 `/v1` 结尾时计划 `note` 提醒；模型写记录 `models` + `--model` 显式值（去重），既有模型条目保留用户自定义字段，无任何模型时不写 `models` 键并 `note`；**凭据优先级陷阱如实登记**——OpenCode 2 已保存账号（`opencode.db`，`/connect` / `auth login`）优先于环境变量优先于配置 `settings.apiKey`，不读 SQLite（不引额外依赖）、以独立 provider id `makara` 限定碰撞面并在文档给出 `opencode auth logout makara <label>` 出路。④**三端同步**——core fixture 快照与 JSONC 保注释测试；CLI/GUI 由目标驱动链路自动获得 `--into opencode`/菜单项与进度；GUI 双语字典增 `fitOpencodeAnthropicLegacy` / `fitOpencodeCustom`，`applyKeepMainDesc` 去 Codex 专属措辞；mock 增 OpenCode 目标/选项/fit/计划；README、docs/cli-guide、skills/makara/SKILL.md 同步 | 本机用户使用 OpenCode 2.6.7（全局配置已是带尾逗号的 `opencode.jsonc`），官方文档鼓励 JSONC 注释，现有多处手抄配置缺口；统一 JSONC 读写避免 Claude 与 OpenCode 两套 JSON 解析漂移；原样写入 + 提示而非归一化/推断，守住 D1/D28 与「NEVER 自动推断」铁律；不引 SQLite 依赖控制系统复杂度，凭据优先级以文档 + 独立 provider id 管理；只对最新 2.x 适配是 D69 既有口径 |
| D84 | **Apply 对话框切换工具改为原地刷新**（2026-12-23 用户审阅反馈：切换 Harness 时侧滑页消失又瞬间出现）：修订 D66「切换工具 = 重建整个对话框」的实现——保留同一个遮罩与抽屉外壳（标题、工具下拉、底部取消/应用按钮固定），切换工具只重建工具下方的动态选项区（范围/形态/模型/协议门控/提示），不销毁重挂载遮罩与抽屉、不重播入场动画（`overlay-in` / `drawer-in`）；跨工具状态（范围、token 形态、模型映射、主模型、项目目录）切换时重置，异步取选项/协议判定用请求序号防竞态，切换期间的拉取失败在原位警示并禁用应用；初始打开仍只播一次入场动画。行为细节与 clippy 顺手修复（`base.clone()` → `base`）并入 D83 分支 | 重建让用户误以为面板重启/数据丢失，也浪费一次入场动画；原地更新保留 D66「选项集合是 target 专属知识、切换即重取」的语义，同时消除闪烁 |
| D85 | **主模型单选文案澄清**（2026-12-23 用户审阅反馈：OpenCode 模型区是单选，容易误解为只供一个模型）：①`Target` trait 新增带默认实现的 `model_hint()`（键 + 英文回退），OpenCode 返回 `applyModelHintOpencode`，GUI `SupplyOptionsView` 增 `model_hint` 字段并在模型区标题下以灰色小字提示「记录里的模型会全部写入，这里只选默认使用哪一个」；②主模型区标签 `Model` → `Default model`（默认模型），「保持现状」说明改为「不改现有的默认模型」，CLI 交互提问改为 `Which model should be the default?`；③docs/cli-guide 同步澄清 `--model` 只选默认模型、记录模型全部写入；模型清单写入逻辑不变（D83）。mock 补 `model_hint` 字段与浏览器验证 | OpenCode 的 `providers.makara.models` 本来就写入全部记录模型，单选只服务顶层默认 `model`；把语义写在界面上，用户不必猜，也避免误以为漏供了模型 |
| D86 | **OpenCode 模型清单改为显式多选（修订 D85 的只提示不改行为方案）**（2026-12-23 用户审阅反馈「这里就是要选择写入哪些模型的，而不是一股脑全部写入」）：①**core**——`ModelKind` 新增 `Catalog`（OpenCode：模型清单多选 + 默认模型，Codex 仍 `Main`、Claude 仍 `Aliases`）；`ApplyOptions` 新增 `models: Vec<String>`；OpenCode apply 校验：至少选中一个、选中的模型必须来自记录 `models`、`opts.model` 若给出必须属于选中集合（违规返回 `Error::Usage`）；`providers.makara.models` **只保留选中的模型**——选中且既有条目保留用户自定义字段、缺失的补 `{}`、既有但未选中的条目从 CST 移除并列入 `removes`；顶层 `model` 仍仅 `opts.model` 有值时写 `makara/<model>`；`opencode_note` 只保留 `/v1` 缺失提醒；移除 D85 引入的 `model_hint()` trait 方法与 `SupplyHintView`/`model_hint` 字段；②**CLI**——新增 `--models <a,b>`（逗号分隔，仅 `Catalog` 目标可用，其余目标报错；必须为记录内模型、去重保序）；显式/交互双轨（D61）：给定 `--models` 直接使用，交互态缺省用勾选式多选（`multiselect_from`，默认全不勾、空格勾选回车确认，空白即报错要求至少选一个），非交互缺省报错要求 `--models`；`--model <id>` 校验必须在选中集合内、`--no-model` 保持默认不动，Auto 非交互仍要求显式 `--model`/`--no-model`；`--model-map`（Claude）不受影响；③**GUI**——`SupplyRequest` 增 `models: Vec<String>`；Apply 对话框 Catalog 型模型区改为：「写入的模型」复选框列表（复用 `.pick-list`/`.pick-item` 样式，默认全不选，带「全选 / 清空」小按钮）+「默认模型」下拉（只列已选模型 + 保持现状，取消勾选时若当前默认不在选中集合则回退保持现状）；未选中任何模型/记录无模型时「应用」禁用（记录无模型给专门提示）；切换工具/重建选项区时清空选中集（D84 原地刷新保持）；mock 同步；④文档（docs/cli-guide、skills/makara/SKILL.md、README 命令说明）与 §10.1 核对日期同步，`D83` 中「记录模型全部写入」的描述以本条为准 | 用户心智模型是「选哪些模型写进 OpenCode」；只有显式选择才写出新清单与移除意图，避免顺手把全部模型（或已下架模型）塞进配置；既有选中模型的用户自定义参数保留、取消勾选即移除，使配置与选择一一对应；默认模型从选中集合里挑保证引用不悬空；D85 只解释行为不改行为不够直接，故以多选落地并移除多余 hint API |
| D87 | **Apply 对话框提示词按规范优化**（2026-12-23 用户要求按 AGENTS 提示词规范优化 UI 文案）：①**去行话/术语统一**——对话框标题 `Apply to Harness` / `应用到 Harness` → `Apply to tool` / `应用到工具`；模型选择区标签 `Models to write` / `写入的模型` → `Models to include` / `要写入的模型`，与 `默认模型`、`保持现状` 一致；②**HIG 写法**——选项说明 `The current default stays unchanged` / `现有默认模型保持不变`（名词+状态），按钮 `Clear` → `Clear all` / `清空` 与 `Select all` / `全选` 对仗，动词开头、句末无标点；状态/提示句不再用破折号夹带补充（`applyScopeSharedDesc`、`applyNotDetected`、`applySharedWarn`、各 `fit*` 与 `warnCodexChatgptLogin` 文案拆成短句：现象句 + 出路句）；③**双语各自成文**——中文按中文习惯重写（如 `No models on this record. Use Edit record to add models first.` ↔ `这条记录还没有模型。先编辑记录补模型。`），不逐字对译；④覆盖 Apply 对话框内所有用户可见键（标题/范围/形态/模型/协议门控/空态提示），`docs/design.md` 同步。Rust 侧英文 `fit`/warning 文案（CLI 出口）保持原样，后续发版前统一时再对齐 | 文案规范是产品体验的一部分，新功能落地时把对话框内不一致的旧文案一次清干净；无破折号夹带、无多余行话，中英各自自然，减少用户对「Harness」等内部词的困惑 |
| D88 | **OpenCode provider 组名改用记录名**（2026-12-23 用户审阅 OpenCode UI 截图：「Makara / deepseek/...」的组名写死为产品名，无法辨认是哪条记录）：`providers.makara.name` 不再写 `"Makara"`，改为写 `record.name`（去首尾空白；异常空名回退 `"Makara"`），计划里的 `providers.makara.name` 同步展示记录名；provider id 仍固定 `makara`（模型引用仍为 `makara/<model>`，配置引用稳定不随记录改名漂移）。文档、测试与 mock 同步 | 截图里的分组标签是用户定位凭证的唯一线索；产品名对用户没有信息量，记录名才是用户自己起的可读身份。只改展示用 `name`、不动引用用 id，避免改记录名后模型引用悬空 |
| D89 | **记录名 → OpenCode provider name 的规范化护栏**（2026-12-23 用户追问两侧命名规范的差异）：核对 OpenCode schema（`Config.ProviderEncoded.name` 仅 `type: string`，无长度/字符集/非空约束，`name` 仅展示用、模型引用走 provider id `makara`）与 Makara 记录名规则（trim 后非空即可，无长度/字符集限制）——**两侧无硬性规范冲突**；补上产品侧显示护栏：`opencode_provider_name(record)` 去除首尾空白、连续空白/控制字符（换行/制表/NUL）折叠为单个空格、超过 48 个 Unicode 标量截断并加 `…`、规范化后为空回退 `"Makara"`；其余符号（中文、斜杠、引号、反斜杠、emoji）原样保留，由 JSONC 序列化正确转义；只影响展示名，不改记录本身与 `makara/<model>` 引用。单元测试覆盖裁剪/折叠/截断/回退/特殊符号 | 显式回答「是否两套规范打架」：schema 层不分叉，但用户可控记录名可能含换行/超长等极端值，展示前做最小规范化避免撑爆 OpenCode 选择器或破坏分组可读性；不引入 schema 外限制（不拒绝合法符号、不改 vault 数据） |

---

## 3. 总体架构

### 3.1 Workspace 结构

```
myapikey/
├── Cargo.toml            # workspace
├── crates/
│   ├── myapikey-core/    # 纯逻辑库：模型、vault、同步（GitHub API）、校验（无 UI 依赖）
│   ├── myapikey-cli/     # CLI（clap + dialoguer；产出 myapikey 与 makara 两个二进制）
│   └── myapikey-gui/     # Tauri 2 应用（前端 TS，逻辑全部走 Tauri command 进 core）
└── docs/
```

### 3.2 分层规则

```
┌─────────────────── myapikey-core（纯逻辑）───────────────────┐
│  model      记录/元数据结构、协议五值、序列化                  │
│  vault      Argon2id + AES-256-GCM 加解密、格式版本化          │
│  remote     SyncStore trait（fetch_head/put_blob/download）      │
│             + GistStore 实现（无条件写）+ 内存测试实现          │
│  sync       save_local(两阶段) → mark_synced 记账 →           │
│             pull → merge(lww) → push（Gist 无条件写）          │
│  probe      按协议探测 /models（并发批量 probe_all），产出校验状态│
│  search     fzf 风格模糊搜索（名称/URL/备注/协议）             │
│  github     同步令牌存取与校验、Gist 访问校验、base64           │
│  supply     凭证供给：Target 抽象 + 各生态适配器（D59）        │
│  net        统一 HTTP 客户端工厂 + 进程级代理装载（D71）        │
└────────────────────────┬─────────────────────┬───────────────┘
                         │                     │
                  myapikey-cli           myapikey-gui (Tauri)
                  交互、密码采集          原生窗口、密码采集、
                  (dialoguer)           Tauri command 调 core
```

- core 只暴露"给我密码字节，我完成加解密/同步"级别的 API；**密码采集方式完全留给前端**（CLI 用 dialoguer Password，GUI 用原生输入框）。
- GUI 与 core 同进程，通过 Tauri command 调用，不经过任何网络。
- 两个前端不允许同时写 vault：core 内置文件锁（`vault.lock`），第二个实例等待或拒绝。
- **同步状态数据层单一化（D27）**：`mark_synced` 是记账唯一写入口，解绑走 `unbind_remote`；调用方禁止手写状态字段。

### 3.3 本地目录布局

用 `dirs` crate 规范化，core 集中定义：

| OS | 数据目录 |
|---|---|
| Linux | `~/.config/myapikey/` |
| macOS | `~/Library/Application Support/myapikey/` |
| Windows | `%APPDATA%\myapikey\` |

目录内容：

```
<config_dir>/
├── repo/
│   └── vault.mkv      # 加密后的 vault（同步的唯一实质内容，M4 起本地不再是 git 仓库）
├── config.toml        # 非敏感配置：远端地址、同步记账三件套、自动推送、自动锁定分钟数等
├── remember.json      # 记住解锁密码副本的到期时间戳（D32）
└── vault.lock         # 实例锁
```

---

## 4. 数据模型

### 4.1 记录（Record）

```rust
pub struct Record {
    pub id: Uuid,              // UUID v7（时间有序，便于稳定排序）
    pub name: String,          // 用户命名，如 "OpenAI 主力号"
    pub protocol: Protocol,    // 五值，见下（D28）
    pub base_url: String,      // 原样保存，不做归一化
    pub api_key: String,       // 明文仅存在于内存与 vault 解密后
    pub extra_headers: BTreeMap<String, String>,  // 可选
    pub models: Vec<String>,   // 模型清单（GUI 胶囊展示；探测/拉取按协议直连）
    pub notes: Option<String>, // 可选备注
    pub created_at: Timestamp,
    pub updated_at: Timestamp, // 同步冲突裁决依据
    pub deleted_at: Option<Timestamp>,  // 墓碑，见 §5.4
}
```

### 4.2 协议（Protocol，D28）

```rust
pub enum Protocol {
    OpenAi,             // Responses（默认，无后缀 = 最新）
    OpenAiChat,         // "openai-chat"
    Anthropic,          // Messages
    AnthropicComplete,  // "anthropic-complete"（legacy）
    Custom(String),     // 仅作为展示标签 + probe 提示
}
```

- `protocol` 的作用：① 展示（徽章只显示族名，完整形态 hover）；② probe 时决定怎么发请求；③ 搜索匹配词（`search_terms()`，D29）。**不用于任何"推断"**。
- 旧 vault 值（`openai`/`anthropic`）读入后即新默认形态，完全兼容。

### 4.3 Vault 文件格式

单文件、整体加密（文件小，每次保存全量重加密）：

```
magic:   b"MAKV"          4 字节
version: u16              当前 = 1
kdf:     Argon2id 参数编码（m、t、p）
salt:    16 字节随机
nonce:   12 字节随机（每次加密重新生成）
body:    AES-256-GCM(明文 = JSON 序列化的 {records: [...]})
                               AAD = 前面全部头部（防降级/篡改头部）
```

- Argon2id：`m = 64 MiB, t = 3, p = 1`；密码与派生密钥 `zeroize` 及时清零。
- 落盘走 **tmp + rename 原子覆盖**（Windows `MoveFileExW(REPLACE_EXISTING)`）——不得先删旧文件（2026-10-31 审查修复的非原子窗口）。

---

## 5. 同步设计（M4 起 GitHub 直连；D74 起存储 = secret gist）

### 5.1 远端抽象

`SyncStore` trait 三个方法承载全部同步语义（形状不变，实现可替换）：

| 方法 | 语义 |
|---|---|
| `fetch_head()` | 读远端当前 `(sha, bytes)`；无文件返回 `None` |
| `put_blob(message, bytes, expect)` | 上传；**GistStore（D74）= 无条件写**（忽略 expect，永不冲突；`expect` 与 409 语义仅为 trait 一般性保留，旧 Contents API 实现已移除） |
| `download_ref(sha)` | 取任意历史版本（预留给审计/回滚） |

**GistStore（D74 现行实现）**：`GET /gists/{id}` 读 `files["vault.mkv"]`（密文 base64 文本；API 内联上限 1MB，`truncated` 时走 `raw_url` 取全文），head sha 取 `history[0].version`；写 = `PATCH /gists/{id}`；历史 = `/gists/{id}/commits` 与 `/{sha}`。gist 由用户自行创建（D75：程序不代建）；绑定前经 `github::check_gist_access` 校验「令牌 + gist」可用。

**旧 Contents API 实现已移除（D74 修订：不做迁移）**——存量 `owner/name` 绑定升级后 `parse_binding` 拒绝并指引重新绑定；重新绑定后首次 sync 走「本地为真相源」的基线上传分支（状态机分支 3/4），本地数据无损迁入新 gist。

**收敛语义（D74 如实声明）**：Gist API 无条件写，秒级并发窗口内双设备可能互相覆盖；靠 per-record LWW + 墓碑，在各设备**下次同步时自愈**（本地始终是自己数据的真相源，合并结果单调趋向全部设备数据的并集）——从 CAS 强收敛松为最终收敛。

### 5.2 记账（D27）

任何"本地与远端达成一致"的时刻（上传成功 / 下载替换 / 接入完成 / 已是最新）必须经 `mark_synced` 写记账三件套（`last_sync_sha` / `push_pending=false` / `last_sync_at`）并落盘；解绑走对称的 `unbind_remote`（`remote_repo` + 三件套一次归零）。调用方禁止手写字段。

### 5.3 保存与推送（两阶段）

```
save_local(记录变更) → 加密 → 原子写 vault.mkv → 置 push_pending   【阶段 1，毫秒级】
（auto_push 且已绑远端）→ PUT(CAS) → mark_synced                   【阶段 2，网络】
```

- 阶段 1 成功即数据安全；阶段 2 失败（网络/冲突）降级为警告，`push_pending` 保证 `makara sync` 补推。
- CAS 冲突（409，仅 trait 一般性分支；旧 Contents API 实现已移除，gist 通道不触发）：重拉远端 → `merge_vaults` LWW 合并 → 重推，限 3 轮；GistStore 形态无此分支（见 5.1 收敛语义）。

### 5.4 合并与删除

- 合并单位是**记录**（按 `id`），双方都改同一条时 `updated_at` 新者胜。
- **删除走墓碑**（`deleted_at`，保留 30 天），防止"设备 A 删了、设备 B 又复活"。
- 记录数量极小（预期 < 100 条），单文件单 JSON 足够；密文 1MB 上护栏保留（`MAX_SYNC_VAULT_BYTES`），gist 文件形态为其 base64 文本（约 1.34MB，远低于 gist 10MB 上限）。

### 5.5 OAuth → Token + Gist 迁移说明（重大变更，2026-12）

2026-12 的 D74/D75 是一次**破坏性的同步后端更换**，三件事同时发生：

| | 旧（1.3.x 及更早的已发布形态） | 新（D74/D75 起） |
|---|---|---|
| 存储 | 用户私有仓库，Contents API 单文件 CAS | 用户 secret gist，Gist API 无条件写 |
| 授权 | OAuth App「MakaraApp」Device Flow 浏览器授权 + 令牌自动续期 + 内嵌 client secret | 用户自备 personal access token（`gist` scope），粘贴绑定，无自动续期 |
| 建 gist | 程序自动创建（占位文件 + 描述） | gist 由用户自建，程序不代建 |

**对既有用户的影响**（2026-12-09 用户拍板：不做迁移适配，已自备份数据）：

- 旧仓库绑定升级后失效——`sync` 报 `not a sync gist address` 并指引重新绑定；
- 旧浏览器授权（Device Flow 令牌）随 OAuth App 整体移除而作废——新的授权模型不再经过任何 OAuth App，也不再有令牌续期链路；
- **本地 vault 数据无损**：重新绑定后首次 `sync` 走「本地为真相源」分支，把本地数据作为基线上传到新 gist（状态机分支见 `crates/myapikey-core/src/sync.rs`；收敛语义见本节上文）。

**迁移步骤**：① 在 GitHub 自建 secret gist（或复用已有）；② 创建带 `gist` scope 的 Token；③ `makara remote set <gist-url>` 粘贴 Token（脚本用 `--token-stdin`）或 GUI 设置页「绑定 gist」；④ `makara sync`。旧仓库可自行删除或留档。

动机与权衡的完整记录见 ADR D74/D75；本节是面向「从旧版本升级」的汇总视图。

---

## 6. key 校验（probe）

按记录的协议家族发一次请求，10 秒超时（并发批量：`probe_all`，8 路上限）：

| protocol 家族 | 请求 | 判定 |
|---|---|---|
| OpenAi / OpenAiChat | `GET {base_url}/models`，`Authorization: Bearer`；base 不以 `/v1` 结尾则依次尝试 `{base}/models` 与 `{base}/v1/models` | 200→有效；401→无效；403→有效但无权限；429→有效但限额；404/其他→无法验证 |
| Anthropic / AnthropicComplete | `GET {base_url}/v1/models`，`x-api-key` + `anthropic-version: 2023-06-01` | 同上 |
| Custom | 不探测，状态恒为"未校验" | — |

- 校验结果存本地缓存 `{id: {status, checked_at, http_status}}`，**不参与同步**。
- 触发时机：保存新记录自动一次 + 手动单条 / 一键检测全部（GUI 顶栏；CLI `makara check` 无参）。

---

## 7. CLI 设计（myapikey-cli）

```
makara init [gist]              # 交互初始化（D75）：无参询问是否同步（默认 Y），选同步则逐项
                              # 询问 gist 地址与 Token 并打印官方指引；带参 = gist id 或
                              # gist.github.com URL，跳过地址询问；已初始化一律拒绝并
                              # 引导（remote set/sync/unset）
makara add                       # 交互添加：协议五项菜单 → 名称/Base URL/key（隐藏输入，原地重问）
                              # → 模型（逗号分隔可跳过）→ 备注；保存两阶段反馈 + 自动校验一次
makara update                    # 联网检查新 Release：有新版即自更新（D40/D52）——下载平台
                              # 压缩包 + sha256 校验 + rename 替换自身；交互终端直接更新，
                              # 非交互环境只打印下载直链
makara search <query>            # 模糊搜索（名称 / URL / 备注 / 协议）
makara list                      # 列表（key 掩码；含 Models 列与校验状态）
makara show <名|#序号|id>        # 单条详情（--copy 复制 key 到剪贴板）
makara key <名|#序号|id>         # 复制完整 key 到剪贴板（D42，key 永不打印到终端）
makara use [名|#序号|id]        # 供给（D59）：记录写入 AI 工具配置（计划先行 + 单次确认 +
                              # 备份 + 原子写；--into claude|codex|opencode；
                              # --project 项目级变体（Claude 为个人 local 变体，OpenCode 须配合 --shared）
                              # / --shared 共享变体，--api-key 切 ANTHROPIC_API_KEY，--dry-run 只看计划；
                              # D65/D66/D86 模型写入：Claude 逐别名（--model-map 子集），
                              # Codex 主模型（--model），OpenCode 模型清单（--models a,b）+
                              # 默认模型（--model 须在选中集合内），--no-model 跳过；
                              # D61 双轨：显式参数优先，缺省项终端交互引导，--yes/非 TTY 纯参数；
                              # D62/D63 菜单归 target 所有（范围/形态文案自带），工具菜单居首；
                              # D68 检测前置：未检测目标显示但不可选（--into 显式软门控保留）
makara edit <名|#序号|id>        # 逐项修改（所见即所得：回车保留，清空后回车 = 清空）
makara delete <名|#序号|id>      # 删除（墓碑）
makara check [目标]              # 校验（无参 = 全部并发，8 路上限）
makara sync                      # pull + merge + push（Gist 无条件写，无 409 分支，见 §5.1）
makara status                    # 绑定/待推/上次同步/记录数
makara remote set|show|unset     # 绑定或改绑 gist（D75：交互粘贴 Token 或 --token-stdin）/
                              # 查看 / 解绑并清除本机令牌
makara remote proxy [URL|--unset]  # 网络代理（D71/D73）：无参查看（凭据打码）/ 设置（格式校验通过
                              # 才落盘，保存后即测连通）/ 清除；作用域 = 全部出网流量。
                              # 认证：--user <U> + --password-stdin（TTY 无来源时隐藏输入），
                              # 组合 percent-encode 进 proxy_url（D73）；用户名与密码必须
                              # 成对，残缺配置拒绝落盘（D76）
makara passwd                    # 改主密码（验证旧密码 → 全量重加密 → 上传）
makara lock                       # 立即锁定：清记住的解锁密码副本
makara export [路径]             # 明文导出（双重确认 + 0600；无参 = 当前目录，D45）
makara import <file>             # 导入（按 updated_at 新者胜）
```

- 只产出一个二进制 `makara`（D40 起平铺单 bin 打包，长名 `myapikey` 与 `mak` 已移除）。
- 解锁顺序：`MYAPIKEY_PASSPHRASE` 环境变量（CI/容器逃生通道，**错误即退不重试**）> 系统凭据库记住的密码 > 交互输入。
- 代理优先级（D71）：`config.toml` 的 `proxy_url`（`remote proxy` 设置）> `HTTP(S)_PROXY` 等环境变量 > 直连；显式配置时环境变量对该客户端不再生效（reqwest 既定语义）。

---

## 8. GUI 设计（myapikey-gui, Tauri 2）

- **解锁页**：锁定后一律手动输入主密码（D9）；**启动状态跟随上次**（D15）。错误提示统一为"密码错误"。
- **初始化（两阶段，2026-10-31；D75 改绑定形态）**：init 页无密码框（模式选择：通过 GitHub gist 同步 / 单机；同步模式下是「准备指引 + Token + Gist 地址」输入组）→ `init_start` 校验绑定并探测 → 返回 `ProbeDone{has_data}` → **按远端状态**显示对应密码表单（有数据 = 输入主密码接入；空 gist = 设置新密码）→ `init_finish`。设备码页已随 Device Flow 移除。
- **绑定表单（D75）**：初始化页与设置页共用同一输入组——上方是 GitHub 官方文档指引（令牌 / gist 各一份）与直达新建页（新建令牌页预勾 `gist` scope），下方是 Token（隐藏输入）与 Gist 地址两框。设置页的「绑定 gist」进入该表单；绑定失效（D36 折叠为未绑定）走同一表单并预填现有 gist 地址，提交调 `bind_github`（校验 → 落库 → 立即对账）。
- **搜索**（core::search 单一实现）：fzf 风格模糊匹配，子串优先、URL 剥 scheme 分词、协议参与（权重最低，D29）；1-2 字符短查询只做子串。前端带逐键竞态守卫；mock 的 TS 复刻改规则须与 Rust 同步。
- **主列表**：记录卡片瀑布流（贪心分列，横向纵向间隔固定 10px；列数按窗口宽度 1–3 列自适应）；卡片含名称、协议族徽章（hover 显示完整形态）、彩色模型胶囊（按模型名哈希取 6 色板）、notes 引用块、校验状态点、相对时间。顶栏 chips（上次同步相对时间 / 绑定状态 / 记录数）窄窗口分级隐藏，文字永不竖排。
- **「检测全部」**：核心层并发探测（8 路）；点击后全部 chip 进入检测中脉冲态，后端经 Tauri Channel 逐条推送结果（卡片逐个点亮），按钮显示进度计数，完成弹分类统计。
- **编辑抽屉**：协议五项自绘下拉；每字段小标签；key 掩码输入 + 纯图标眼睛按钮（hover 提示）；模型清单彩色胶囊 + 「获取」拉取后进入**候选复选面板**（过滤/全选/清空/按勾选合并，不整表塞入；搜索框内回车无动作，添加只走面板底部按钮——D80）；抽屉草稿误关不丢（保存成功或锁定清除）。
- **表单校验**：保存时全量检查所有字段，错误一次性全部行内标出（红框 + 聚焦 + 提示紧贴出错框下方）。
- **自绘 tooltip**：全部 hover 提示走 `data-tip` 属性 + 事件委托的主题化浮层（原生 title 的黑底白字弃用）。
- **设置页**：远端 gist（绑定态只读展示完整 gist URL + 「解绑」；未绑定或失效折叠态显示「未绑定」+ 「绑定 gist」按钮，D36；D75 改绑定形态）、自动锁定档位（D32）、修改后自动推送、日志级别、网络代理（D71：单输入框留空 = 直连 + 测试连接按钮，即时保存；D73：地址框下「需要认证」勾选框展开用户名 + 密码掩码框，保存时组合 percent-encode 进 proxy_url；D76：勾选认证后地址、用户名、密码皆必填；校验惰性——没填全的保存静默挂起，点「测试连接」时才标红提示）、主题与语言（本机偏好，即时生效）。锁定/推送变更即写（D33）。
- **应用内更新（D16）**：设置页检查更新，非破坏性一键升级，破坏性引导手动；更新链路（检查 + 下载）遵循网络代理设置（D71，插件原生 `.proxy(Url)`）。
- **自动锁（硬锁）**：空闲 N 分钟（默认 10）销毁解密状态并清除记住的密码；初始化中间态（授权/绑定意图）一并作废。
- **跨平台窗口行为（M5，D54）**：关闭收托盘、托盘左键唤起、单实例聚焦与 Windows 完全一致；macOS 分支——最小化走系统默认进 Dock（不藏窗）、Dock 图标点击恢复窗口（`RunEvent::Reopen`）、Cmd+Q 走系统默认菜单退出。
- **提示词简约**：全部用户可见文案遵循简约六则（D30），GUI 中英双语各自成文。
- **保存推送反馈（D67 修复）**：`save_record` 的 `SyncOutcome`（pushed / push_error / 单机）不再被丢弃——toast 四态如实呈现（已保存并推送 / 推送失败含原因与「立即同步」出路 / 单机模式 / 自动推送关闭）。
- **Apply 对话框（D65–D66，D68 检测前置）**：工具下拉**全部目标都显示**，未检测的标注「未检测到」并渲染为禁用态（不可选），默认选第一个已检测目标、无已检测目标时 Apply 按钮同步禁用；未检测到工具时内联软提示（写入仍允许，装好即生效——目录级检测本就双向不可靠）；范围菜单在目标仅一个范围时省略（Codex 无项目级配置）；切工具 = 以新 target 重建对话框（选项集合是 target 专属知识）。**选项文案双语化（2026-11-19 用户反馈修订 D62 的 GUI 单源英文）**：范围/形态选项按枚举（scope 标识 / api_key_style 布尔）走 GUI 双语字典，中文界面全中文；core 结构化字段（枚举值）仍单源，仅文案分层——CLI 维持 core 英文文案。
- **协议族门控 GUI 补齐（D69）**：后端 `supply_preview/apply` 硬拒 `Fit::No`（与 CLI 同源），前端经 `supply_fit` 三态判定——no 禁用 Apply 并展示原因、confirm 出警告 + 勾选「仍要应用」放行（GUI 无 `--yes`，勾选即显式确认）。**计划预览框已按用户决策移除**（Apply 点击即应用；CLI 保留计划展示）。
- **选项/警示文案风格（D70 用户反馈后统一）**：标题 + 逗号式描述两行；无破折号拼接、无实现细节（文件名/机制词）、无句末标点混用；推荐标注用括号。
- **占位符规则（2026-12-19 用户定调，两条）**：①占位符只用于交代格式——标签已说明、没有格式要交代的字段不放（代理用户名与编辑抽屉的名称 / Base URL / API key / 备注占位符已去除，可访问名称改由 aria-label 承担）；②需要放时灰色文本本身就是提示，示例值直接写，不加 `e.g.` / `如` 与括号（代理地址 `http://127.0.0.1:7897`、模型 `DeepSeek-V4.1, press Enter or +`）。保留的占位符三类：格式示例（代理地址、gist 地址）、无标签输入框的名称（解锁密码、搜索框、改密码三框）、操作指引（模型输入、自定义协议名）。
- 前端只做展示与输入，**一切读写通过 Tauri command 走 core**；前端代码里不出现任何密钥处理逻辑。

---

## 9. 安全清单

| 项 | 措施 |
|---|---|
| 远端内容 | 永远只有密文（vault.mkv，D74 起存 secret gist，密文 base64 文本形态）；**gist 的 URL/id 即读（无需令牌）**——URL 泄露 = 密文泄露，passphrase 是唯一门槛；令牌 scope=gist 仅碰 gist 不碰仓库（D74 最小权限）；令牌由用户自建并粘贴，不进命令行参数、不进日志，存 OS 凭据库（D75） |
| 解锁密码 | 明文不写入任何文件；"记住"仅存于 OS 凭据库（§9.1），`makara lock` / GUI 锁定随时清除；内存中 zeroize |
| 内存 | 派生密钥、密码用 `zeroizing` 包裹；承认 JSON 反序列化产生的明文 String 无法完全避免——文档如实声明此限制 |
| 剪贴板 | GUI 复制后 30s 尽力清除（提示自动清除）；CLI 无法自动清除，复制后提示手动清理剪贴板 |
| GitHub 令牌 | macOS 存应用数据目录 `github-credentials.json`（unix 0600、原子写，D56）；Windows/Linux 存系统凭据库；不参与同步，同步只上传 vault.mkv |
| 并发 | 文件锁防双实例写坏 vault；写命令持写闸门互斥 |
| 导出 | 明文导出需二次确认，文件 0600，界面警示 |
| 找回 | 无。首次设置密码时界面显著提示"忘记=丢失全部数据" |
| 网络 | 仅两类出站：用户配置的 base_url 校验/模型拉取请求、GitHub API（同步与更新检查；D75 起无 OAuth 授权流量）。无遥测；全部出网流量可经用户配置的代理（D71） |

### 9.1 主密码记忆机制

**首次输入成功后记住；密码验证失败或用户修改时自动失效。** 存储：OS 凭据库（keyring）——Windows Credential Manager / macOS Keychain / Linux Secret Service（无头环境自动降级为每次手动输入，`--no-default-features` 显式关闭）。

- 条目（D57 起）：service = `makara`（旧名 `myapikey` 条目读路径回退并自动迁入）；account = `default`（主密码本体）。GitHub 令牌：Windows/Linux 为 `makara/github` 条目，macOS 为应用数据目录的 `github-credentials.json`（D56；D75 起只剩同步令牌，无 refresh 条目）。存主密码本体而非派生密钥——KDF 参数可随版本演进。
- 解锁流程：凭据库有密码 → 解密 vault → 成功静默进入；失败删除条目回退手动输入。
- 修改主密码：验证旧密码 → 重加密 vault → 更新凭据库条目。
- **威胁模型变化（如实声明）**：记住密码后，本机防线 = 操作系统登录 + 凭据库权限。防"仓库泄露 / 传输窃听 / 密文离线爆破"不变，但不再防"设备失窃且已登录"。

---

## 10. 分发

- CI（GitHub Actions）三平台矩阵：`ci.yml` 每次 push/PR 跑三平台 `cargo test` + `clippy` + `fmt`（2026-11-12 落地，D54；Linux 仅 core/CLI——GUI 需 webkit2gtk 系统头文件，见 D12），另有单平台 `skill` job 守 Agent Skill 可发现性（D78）；`release.yml` 发版构建带 Rust/npm 缓存。main 分支受保护（D82）：禁止 force push 与删除，要求上述 CI 检查（test / clippy × 三平台、fmt、skill）通过，管理员可自行合并。
- Release 产物：四平台 CLI 压缩包（单 bin `makara`，各附 `.sha256`——Linux x64 / macOS aarch64 / macOS x86_64 / Windows MSVC，D40/D52）；GUI 安装包 **Windows（nsis）+ macOS（dmg，仅 Apple Silicon，D26/D54）**，各带 `.sig` 签名 + `latest.json`（`windows-x86_64` 与 `darwin-aarch64` 双平台键）。
- 更新器产物链（D16）：CI secrets 注入签名密钥；`scripts/make-latest-json.py` 生成清单（带版本一致性断言）；macOS updater 机制件 `.app.tar.gz` 由 `createUpdaterArtifacts` 自动产出（D54）。
- macOS：无 Apple 开发者账号，产物未签名/公证（D81，2026-12-23 用户拍板不买）。浏览器下载的 dmg 首开被 Gatekeeper 以「已损坏，无法打开」弹框拦截并终止进程，CLI 二进制同样被拦截，且没有「仍要打开」入口；唯一出路 `xattr -rd com.apple.quarantine <文件或 .app>`，只做一次——updater 解包写入的文件不带隔离属性，应用内更新链路（验签）不受影响；curl 下载不带隔离属性，无此问题。指引由 README 安装节的 WARNING、常见问题首条与每个 Release 页顶部的固定正文承载。
- 应用图标（2026-11-19 用户反馈背景银色/透明不现代）：全套 icons 由**矢量管线**生成——原 PNG 经 potrace 4x 超采样描摹为双色 SVG（蓝描边 #0077FB + 白填充双层，`ui/public/emblem.svg`，GUI 头部共用此源），rsvg-convert 渲染 2048 位图 → Pillow 合成：macOS 样式 = 纯白（#FFFFFF）圆角矩形（本体 80.4%、圆角 22.5%，Apple 视觉）+ 透明边距；Windows 样式 = 全出血纯白方底（修复 Square 贴片透明；首版珍珠白经用户拍板改纯白）；徽标居中 64%（光学右移 2.5%）。工具链：potrace + librsvg（brew，本机开发工具）；合成脚本临时不入仓库，图标产物入库。
- 托盘图标（D70 分策略）：独立 `icons/tray-icon.png` = 透明底品牌徽标（菜单栏深浅色协调）；应用图标维持纯白打底。`main.rs` 托盘以 `include_bytes!` 内嵌该 PNG（tauri 启用 `image-png` 特性解码），不再复用 `default_window_icon`。
- 窗口运行时图标（2026-11-20 用户反馈定稿）：`main.rs` setup 对主窗口 `set_icon` 内嵌 `icons/window-icon.png`——Windows 语义里窗口图标同时决定**标题栏 + 任务栏**，与开始菜单同源白底圆角；透明底**只留给托盘**。Windows 任务栏不做 macOS 式遮罩留边（用户截图对比 Telegram 等满幅图标拍板）：护板**满幅 96%**、圆角 **17%**（Fluent 风格）、徽标占护板 **76%**——首版沿用 macOS 的 80.4% 护板在任务栏明显偏小。`icon.ico` 同参数重新生成（桌面快捷方式/开始菜单/任务管理器同源）。
- 渠道：GitHub Releases（更新通道只认正式 Release）与源码安装 `cargo install --git <repo> myapikey-cli`；scoop/winget/homebrew 后续按需。
- Agent Skill 分发（D78）：`npx skills add Haaaatcher/Makara -g`（Vercel Labs `skills` CLI，skills.sh 生态）为推荐入口，手动 curl 兜底；可发现性由 CI `skill` job 以固定版本守住，版本与 §10.1 登记同步。
- CLI 更新检查（`latest_release_tag`）：端点常量 `SOURCE_RELEASES_API` 指向源码仓库现名（2026-11-20 随仓库改名同步——旧名 API 调用 301 可用，但携带失效令牌时 GitHub 直接 401 拒绝且不走重定向）；带凭据请求被 401 拒绝时**自动降级匿名重试**——版本检查是公开端点，本机令牌状态不应影响更新检查可用性。匿名限额 60 次/小时/IP 依然存在（走共享代理出口时可能 403，`NO_PROXY` 直连可绕）。

### 10.1 生态适配登记（D69 发版红线：每次发版以各生态最新版核对，版本与日期记入下表并写入 Release notes）

| 生态 | 适配基准版本 | 核对日期 | 关键事实 |
|---|---|---|---|
| Claude Code | 2.1.355 | 2026-12-22 | `settings.json` env 块：`ANTHROPIC_BASE_URL` / `ANTHROPIC_AUTH_TOKEN`（或 `ANTHROPIC_API_KEY`）；模型别名键 `ANTHROPIC_DEFAULT_{OPUS,SONNET,HAIKU}_MODEL`（`ANTHROPIC_SMALL_FAST_MODEL` 已废弃）；base_url 非官方时 Remote Control 禁用；**2.1.353 起两种形态各对应单一请求头**——`ANTHROPIC_AUTH_TOKEN` + 自定义 base_url 只发 Bearer、不再附带 `x-api-key`，要 `x-api-key` 的网关须选 `ANTHROPIC_API_KEY` 形态，与两种形态的既有说明一致，适配无需改动 |
| Codex CLI | 0.179.0（2026-12-17） | 2026-12-22 | `config.toml`：顶层 `model` / `model_provider` + `[model_providers.<id>]`（name/base_url/wire_api）；**`wire_api = "chat"` 已移除（discussion #7782），responses-only**；key 经 `experimental_bearer_token` 落 config（env_key 是另一条路，本产品不做）；0.171.0–0.179.0 逐版核对，写入面无变化 |
| OpenCode CLI | 2.6.7（`@opencode/cli`，2026-12-23） | 2026-12-23 | v2 schema：全局 `~/.config/opencode/opencode.json(c)`、项目 `opencode.json(c)` / `.opencode/opencode.json(c)`（JSONC 注释+尾逗号；同目录 `.jsonc` 晚于 `.json`，`.opencode/` 晚于直接文件）；写入 `providers.makara`（`name` / `package` / `settings.baseURL` / `settings.apiKey` / 只含选中模型的 `models`，未选中的既有条目移除）+ 顶层 `model`（默认模型须在选中集合内；`--models` 多选，`--model`/`--no-model` 默认模型）；package：`@opencode/ai/providers/openai-compatible`、`/openai-compatible/responses`、`/anthropic-compatible`；已保存账号（`opencode.db`，`/connect` / `auth login`）优先于配置 `apiKey`；v1（`opencode-ai` 1.x）不认 `providers`，不在适配面内 |
| `npx skills`（vercel-labs/skills，Agent Skill 分发） | 1.12.2（CI 固定同版本） | 2026-12-22 | 发现规则：仓库布局 `skills/<name>/SKILL.md` 须在容器目录扫描范围内（3 层）；frontmatter 必填 `name`（小写，可用连字符）+ `description`；Node ≥ 22.20；`-y` 不配 `-a` 装进全部受支持的智能体 |

`npx skills` 一行核对的是可发现性而非供给适配：Agent Skill 随仓库 main 即时生效、不随发版，核对后更新本表与 `ci.yml` 的固定版本即可，不进 Release notes。

---

## 11. 里程碑

| 阶段 | 内容 | 状态 |
|---|---|---|
| M0 | workspace 骨架 + core：模型、vault 加解密（含 roundtrip/篡改测试）、文件锁 | ✅ |
| M1 | CLI 全命令 + 同步 + probe | ✅ 日常可用 |
| M2 | Tauri GUI（解锁/列表/编辑/搜索/设置/同步状态、空闲自动锁、剪贴板清除），仅发布 Windows | ✅ |
| M3 | 导入导出、应用内更新（D16）、两端模糊搜索、dialoguer 交互菜单、三批代码审查 | ✅ v1.0.0 发布（2026-10-26） |
| M4 | 零外部依赖（D25，2026-10-29）：移除系统 git，GitHub Contents API 直连 | ✅ 2026-10-31 完成 |
| M5 | macOS GUI 适配（D26/D54）：仅 Apple Silicon | ✅ 随 v1.2.1 发布（D54–D57 全绿） |
| M6 | 生态适配（D59）：Target 框架；Claude Code（D59–D65）与 Codex CLI（D66–D69）已接入，Gemini CLI / 通用 .env 后续按接入顺序逐个接 | ✅ 随 v1.3.0 发布（2026-11-19） |
| 追加 | 客户端网络代理与代理认证（D71–D73；D76 认证配置完整性）；同步存储迁移到 secret gist 与自备 Token 授权（D74/D75）；OpenCode CLI 供给接入（D83，适配基准 2.6.7，JSONC 统一读写） | ✅ 前两项随 v1.4.0 发布（2026-12-22）；OpenCode 分支实现完成，待下个版本发布 |

---

## 12. 历史决议存档

- **D17–D23**（导入/供给/配方引擎相关，2026-10-27~28）：已随 D24 于 2026-10-29 整体删除，相关代码（apply/restore/配方引擎/`[[field]]` 字段模型）一并移除。
- **生物识别解锁**（Windows Hello / Touch ID）：2026-10-30 讨论后否决，勿再提议（见 §1.2 非目标）。
- **Codex model_catalog_json**：2026-10-29 决议不做。
