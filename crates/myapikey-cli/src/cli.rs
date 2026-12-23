//! 参数定义（clap derive）与子命令分发。
//!
//! 语言分层（AGENTS.md）：**帮助文本用英文**（通过显式 `about` / `help` 属性），
//! 本文件中的中文文档注释面向开发者，两者并存时 clap 以属性为准。

use crate::commands;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// 顶层命令行定义。`makara` 与 `myapikey` 共用。
#[derive(Debug, Parser)]
#[command(
    name = "makara",
    version,
    about = "Record and sync AI API credentials. Encrypted, synced via your own GitHub secret gist",
    disable_help_subcommand = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// 全部子命令（docs/design.md §7）。
#[derive(Debug, Subcommand)]
pub enum Command {
    /// 初始化本机：设主密码，可选绑定 GitHub secret gist。
    ///
    /// 绑定需要用户提供两样东西——GitHub token（`gist` 权限）与 gist
    /// 地址：交互态逐项询问并给出官方文档指引；非交互态用位置参数给
    /// 地址、`--token-stdin` 给令牌。远端有数据 → 下载并与本地合并，
    /// 空 gist → 上传基线。
    #[command(
        about = "Initialize: set the passphrase, optionally bind a GitHub secret gist (token + gist), download or upload the vault"
    )]
    Init {
        /// 同步 gist：gist id 或 gist.github.com URL。缺省 = 交互询问。
        #[arg(help = "The sync gist (id or gist.github.com URL); omit to choose interactively")]
        gist: Option<String>,
        /// 从 stdin 第一行读 GitHub token（不进命令行参数与 shell 历史）。
        #[arg(
            long,
            help = "Read the GitHub token from the first stdin line (needs the `gist` scope)"
        )]
        token_stdin: bool,
    },

    /// 交互式添加一条记录（缺省的参数会逐项询问）。
    #[command(about = "Add a record interactively. Omitted fields are prompted")]
    Add {
        /// 记录名称。
        #[arg(short, long, help = "Record name")]
        name: Option<String>,
        /// 协议标签。
        #[arg(
            short,
            long,
            help = "Protocol label: openai | anthropic | any custom text"
        )]
        protocol: Option<String>,
        /// base URL。
        #[arg(short, long, help = "Base URL")]
        base_url: Option<String>,
        /// API key。
        #[arg(
            short = 'k',
            long,
            help = "API key. Hidden input if omitted, recommended"
        )]
        api_key: Option<String>,
        /// 模型名（可重复；交互时也支持逗号分隔）。
        #[arg(
            long = "model",
            short = 'm',
            help = "Model name (repeatable, or comma-separated when prompted)"
        )]
        models: Vec<String>,
        /// 备注。
        #[arg(long, help = "Notes, optional")]
        notes: Option<String>,
    },

    /// 联网检查新 Release 并提示升级命令。
    #[command(about = "Check for a newer release and print the upgrade command")]
    Update,

    /// 列出全部记录（key 掩码显示）。
    #[command(about = "List all records. Keys are masked")]
    List,

    /// 模糊搜索记录（名称 / Base URL / 备注）。
    #[command(about = "Search records (fuzzy match on name, URL, notes)")]
    Search {
        /// 查询词：模糊匹配名称、Base URL、备注。
        #[arg(help = "Search query")]
        query: String,
    },

    /// 查看单条记录详情（key 永远掩码）。
    #[command(
        about = "Show one record. Key is always masked; use --copy to put it on the clipboard"
    )]
    Show {
        /// 记录的 id（前缀即可）或名称。
        #[arg(help = "Record id, prefix ok, or name")]
        target: String,
        /// 复制 key。
        #[arg(long, help = "Copy the API key to the clipboard")]
        copy: bool,
    },

    /// 复制一条记录的完整 key 到剪贴板（key 永不打印到终端）。
    #[command(about = "Copy a record's API key to the clipboard (the key is never printed)")]
    Key {
        /// 记录的 id（前缀即可）或名称。
        #[arg(help = "Record id, prefix ok, or name")]
        target: String,
    },

    /// 把一条记录的凭证写入 AI 工具的配置文件（D59 生态适配：Claude Code / Codex CLI / OpenCode CLI）。
    // 文档注释保持单段：多段会被 clap 提升为 long_about（中文压过显式
    // 英文 about，违背语言分层）；行为细节见 commands::use_target 的函数注释
    #[command(
        about = "Apply a record's credentials to an AI tool's config (Claude Code, Codex CLI, OpenCode CLI). The plan is shown first; the key lands in the config file, never on screen"
    )]
    Use {
        /// 记录的 id（前缀即可）或名称；缺省在终端里交互选择。
        #[arg(help = "Record id, prefix ok, or name; omit in a terminal to pick interactively")]
        target: Option<String>,
        /// 目标生态 id（claude / codex / opencode；缺省在终端里交互选择）。
        #[arg(
            long,
            help = "Target ecosystem id (claude, codex, opencode); omit to pick in a terminal"
        )]
        into: Option<String>,
        /// 项目级配置（Claude 为 gitignore 的个人变体；OpenCode 需配合 --shared）。
        #[arg(
            long,
            help = "Write the project-level config (Claude: gitignored personal variant; OpenCode: requires --shared)"
        )]
        project: bool,
        /// 项目级共享变体（通常会被提交进 git，需 --project）。
        #[arg(
            long,
            help = "Use the project variant that is usually committed to git; requires --project"
        )]
        shared: bool,
        /// Claude Code：ANTHROPIC_API_KEY 形态（默认 ANTHROPIC_AUTH_TOKEN）。
        #[arg(
            long,
            help = "Claude Code only: use ANTHROPIC_API_KEY (x-api-key) instead of the default ANTHROPIC_AUTH_TOKEN (Bearer)"
        )]
        api_key: bool,
        /// 主模型 / 默认模型（D66/D86：Main / Catalog 型目标，如 Codex / OpenCode；Claude 等逐别名目标不支持）。
        #[arg(
            long,
            conflicts_with_all = ["model_map", "no_model"],
            help = "Default model id (for targets with a single model key or OpenCode); per-alias targets require --model-map instead"
        )]
        model: Option<String>,
        /// 写入目标的模型清单（D86：OpenCode；逗号分隔；缺省在终端里交互勾选）。
        #[arg(
            long,
            conflicts_with_all = ["model_map"],
            help = "Models to write to the target's model list, comma-separated (OpenCode); omit in a terminal to pick interactively"
        )]
        models: Option<String>,
        /// 按别名分派模型（D65 纯逐别名）：给定的别名才写；缺省在终端里逐别名交互映射。
        #[arg(
            long,
            conflicts_with_all = ["model", "models", "no_model"],
            help = "Per-alias model mapping, e.g. opus=X,sonnet=Y,haiku=Z; aliases not mentioned stay untouched; omit in a terminal to map each alias interactively"
        )]
        model_map: Option<String>,
        /// 跳过模型映射 / 默认模型（网关透传模型别名时用）。
        #[arg(
            long,
            conflicts_with_all = ["model", "model_map"],
            help = "Do not touch the model mapping / default model keys"
        )]
        no_model: bool,
        /// 只展示计划，不写盘。
        #[arg(long, help = "Show what would be written; do not touch any file")]
        dry_run: bool,
        /// 跳过全部确认（非交互脚本用）。
        #[arg(long, help = "Skip all confirmations, for scripts")]
        yes: bool,
    },

    /// 编辑一条记录。
    #[command(about = "Edit a record field by field. Enter keeps the current value")]
    Edit {
        /// 记录的 id（前缀即可）或名称。
        #[arg(help = "Record id, prefix ok, or name")]
        target: String,
    },

    /// 删除一条记录（墓碑）。
    #[command(about = "Delete a record. Keeps a tombstone, purged after the grace period")]
    Delete {
        /// 记录的 id（前缀即可）或名称。
        #[arg(help = "Record id, prefix ok, or name")]
        target: String,
    },

    /// 校验 key 有效性。
    #[command(about = "Check key validity via GET /models. Checks all records if no target given")]
    Check {
        /// 记录的 id（前缀即可）或名称。
        #[arg(help = "Record id, prefix ok, or name")]
        target: Option<String>,
    },

    /// 同步。
    #[command(about = "Sync: pull + merge + push")]
    Sync,

    /// 查看同步状态。
    #[command(about = "Show sync status")]
    Status,

    /// 管理同步 gist。
    #[command(about = "Manage the sync gist")]
    Remote {
        #[command(subcommand)]
        action: RemoteAction,
    },

    /// 修改解锁密码（无参）。
    #[command(subcommand_required = false, about = "Change the passphrase")]
    Passwd {
        #[command(subcommand)]
        action: Option<PasswdAction>,
    },

    /// 立即锁定：清除本机记住的解锁密码（vault 不变）。
    #[command(
        about = "Lock now: forget the remembered passphrase on this machine (the vault is untouched)"
    )]
    Lock,

    /// 明文导出。
    #[command(
        about = "Export all records to a JSON file in PLAINTEXT. Asks twice before writing; no argument = the current directory"
    )]
    Export {
        /// 导出文件路径（省略 = 当前目录下 makara-export.json）。
        #[arg(help = "Output file path (default: current directory)")]
        path: Option<PathBuf>,
    },

    /// 导入。
    #[command(about = "Import records from a JSON file")]
    Import {
        /// 导入文件路径。
        #[arg(help = "Input file path")]
        path: PathBuf,
    },
}

/// `remote` 子命令。
#[derive(Debug, Subcommand)]
pub enum RemoteAction {
    /// 设置或更换同步 gist（gist id 或 gist.github.com URL）。
    #[command(about = "Set or replace the sync gist (a gist id or gist.github.com URL)")]
    Set {
        /// gist id 或 gist.github.com URL。
        url: String,
        /// 从 stdin 第一行读 GitHub token（不进命令行参数与 shell 历史）。
        #[arg(
            long,
            help = "Read the GitHub token from the first stdin line (needs the `gist` scope)"
        )]
        token_stdin: bool,
    },
    /// 查看当前远端配置。
    #[command(about = "Show the current remote")]
    Show,
    /// 撤销绑定：解绑远端并清除本机的 GitHub 授权（回到单机；vault 不动）。
    #[command(
        about = "Unbind the remote and forget the GitHub authorization on this machine (the vault is untouched)"
    )]
    Unset,
    /// 网络代理（D71/D73）：无参查看（凭据打码）；带 URL 设置（格式校验通过才落盘，
    /// 保存后即测连通）；--unset 清除。作用于全部出网流量（同步/授权/校验/更新）。
    /// 认证用 --user（+ --password-stdin），组合 percent-encode 进代理地址；
    /// 用户名与密码必须成对（D76）。
    #[command(
        about = "Show, set or clear the network proxy used for all outbound traffic",
        long_about = "Show, set or clear the network proxy used for all outbound traffic\n\nWith no argument, shows the current proxy (credentials masked).\nWith a URL, validates it, saves it and immediately tests connectivity through it.\n--unset clears the proxy (falls back to HTTP(S)_PROXY env vars, then direct).\n\nFor authenticated proxies pass --user (and --password-stdin, or you will be\nprompted for the password in a terminal); both are required and are\npercent-encoded into the saved URL."
    )]
    Proxy {
        /// 代理 URL（http/https/socks5/socks5h，e.g. http://127.0.0.1:7897；省略 = 查看）。
        #[arg(help = "Proxy URL (http, https, socks5 or socks5h); omit to show the current proxy")]
        url: Option<String>,
        /// 清除代理设置。
        #[arg(long, conflicts_with = "url", help = "Clear the proxy setting")]
        unset: bool,
        /// 代理认证用户名（D73；与 --password-stdin 组合，TTY 下密码走隐藏输入）。
        #[arg(
            long,
            help = "Username for proxy authentication (combined into the saved proxy URL)"
        )]
        user: Option<String>,
        /// 从 stdin 第一行读代理密码（不进命令行参数与 shell 历史；需 --user）。
        #[arg(
            long,
            requires = "user",
            help = "Read the proxy password from the first stdin line (requires --user)"
        )]
        password_stdin: bool,
    },
}

/// `makara passwd` 的子命令。
#[derive(Debug, clap::Subcommand)]
pub enum PasswdAction {
    /// 修改解锁密码（`makara passwd` 无参的等价显式形式）。
    #[command(about = "Change the passphrase")]
    Set,
}

/// 入口：控制台编码守卫 → 解析 + 分发。
///
/// 守卫必须在任何输出之前建立、存活到 run 结束（Drop 时恢复代码页），
/// 因此放在函数体第一行。
///
/// # Errors
/// 子命令的任何错误原样上抛。
pub fn run() -> myapikey_core::Result<()> {
    let _console_guard = crate::console::enter_utf8();
    // 文件日志:静默动作(自动续期/迁移抢救/降级)落文件可查;目录来自
    // AppDirs(尊重 MYAPIKEY_HOME 隔离)。init 失败(目录建不了)降级无日志
    if let Ok(dirs) = myapikey_core::paths::AppDirs::load() {
        myapikey_core::log::init(&dirs.config_dir);
        if let Ok(cfg) = myapikey_core::config::AppConfig::load(&dirs) {
            myapikey_core::log::set_level(&cfg.log_level);
            // 代理装载（D71）：任何命令的出网请求都经 net 工厂取此配置。
            // 手改文件出现非法值时保持原值降级默认路径并留日志——命令本身
            // 不因配置坏而中断（remote proxy 会给出修正入口）
            if let Err(e) = myapikey_core::net::configure(cfg.proxy_url.as_deref()) {
                myapikey_core::log::error("cli", &format!("proxy config ignored: {e}"));
            }
        }
        myapikey_core::log::info("cli", "command started");
    }
    let cli = Cli::parse();
    match cli.command {
        Command::Init { gist, token_stdin } => commands::init(gist.as_deref(), token_stdin),
        Command::Add {
            name,
            protocol,
            base_url,
            api_key,
            models,
            notes,
        } => commands::add(name, protocol, base_url, api_key, models, notes),
        Command::Update => commands::update(),
        Command::List => commands::list(None),
        Command::Search { query } => commands::list(Some(&query)),
        Command::Show { target, copy } => commands::show(&target, copy),
        Command::Key { target } => commands::key(&target),
        Command::Use {
            target,
            into,
            project,
            shared,
            api_key,
            model,
            models,
            model_map,
            no_model,
            dry_run,
            yes,
        } => {
            let scope = commands::UseScope::new(project, shared)?;
            let model = if let Some(m) = model {
                commands::ModelArg::MainModel(m)
            } else if let Some(spec) = model_map {
                commands::ModelArg::PerAlias(commands::parse_model_map(&spec)?)
            } else if no_model {
                commands::ModelArg::Skip
            } else {
                commands::ModelArg::Auto
            };
            commands::use_target(
                target.as_deref(),
                into.as_deref(),
                &commands::UseFlags {
                    scope,
                    model,
                    models,
                    api_key_style: api_key,
                    dry_run,
                    yes,
                },
            )
        }
        Command::Edit { target } => commands::edit(&target),
        Command::Delete { target } => commands::delete(&target),
        Command::Check { target } => commands::check(target.as_deref()),
        Command::Sync => commands::sync(),
        Command::Status => commands::status(),
        Command::Remote { action } => commands::remote(action),
        Command::Passwd { action } => commands::passwd(action.as_ref()),
        Command::Lock => commands::lock_now(),
        Command::Export { path } => commands::export(path.as_deref()),
        Command::Import { path } => commands::import(&path),
    }
}
