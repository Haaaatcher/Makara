//! GitHub 集成：同步令牌（用户提供的 personal access token）的存储与
//! 校验、Gist 访问校验，以及 base64 编解码（gist 文件是文本形态，
//! 二进制密文经 base64 存入）。
//!
//! D75 起授权模型 = **用户提供 Token + Gist ID**（对齐 VS Code Settings
//! Sync 等同类工具）：Device Flow、令牌自动刷新与内嵌 client secret
//! 整体移除——令牌由用户在 GitHub 侧创建与吊销，失效时的唯一出路是
//! 粘贴新令牌重新绑定。认证以 Bearer header 由 [`crate::remote`] 使用。

use crate::error::{Error, Result};
use serde::Serialize;

/// 凭据库中 GitHub token 的 account 名（与解锁密码的 `default` 区分开）。
const KEYCHAIN_ACCOUNT: &str = "github";
/// D75 前的辅助凭据条目（刷新令牌 / 过期时刻 / 调试用 client secret）。
/// 令牌不再轮换后它们已无读写方，仅在此列出供解绑时清理，避免残留。
/// 只在非 macOS 平台编译：macOS 的令牌走凭据文件（D56），解绑不碰
/// 凭据库（见 [`keychain_delete_token`]），那边没有使用方。
#[cfg(not(target_os = "macos"))]
const LEGACY_ACCOUNTS: [&str; 3] = ["github-refresh", "github-expires", "github-client-secret"];

/// GitHub 官方文档：管理 personal access token（创建令牌的指引页）。
pub const DOC_TOKEN_URL: &str =
    "https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens";
/// GitHub 官方文档：创建 gist（准备同步 gist 的指引页）。
pub const DOC_GIST_URL: &str =
    "https://docs.github.com/en/get-started/writing-on-github/editing-and-sharing-content-with-gists/creating-gists";
/// GitHub 的新建令牌页，URL 参数已预勾 `gist` 权限并填好备注——用户
/// 只需确认创建后粘贴。
pub const NEW_TOKEN_URL: &str =
    "https://github.com/settings/tokens/new?scopes=gist&description=Makara";
/// GitHub 的新建 gist 页。
pub const NEW_GIST_URL: &str = "https://gist.github.com/";

/// 同步所需的最小令牌权限：classic token 的 `gist` scope（只碰代码
/// 片段，不碰任何仓库）。细粒度令牌对应账户权限 "Gists" 的读写。
pub const TOKEN_SCOPE: &str = "gist";

/// 绑定指引的链接组（D75）：用户需要准备两样东西——令牌与 gist。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupLinks {
    /// 官方文档：如何创建令牌。
    pub token_doc: &'static str,
    /// 直达新建令牌页（已预勾 `gist` scope）。
    pub token_new: &'static str,
    /// 官方文档：如何创建 gist。
    pub gist_doc: &'static str,
    /// 直达新建 gist 页。
    pub gist_new: &'static str,
}

/// 取绑定指引的链接组，CLI 与 GUI 按各自的界面形态排布。
pub fn setup_links() -> SetupLinks {
    SetupLinks {
        token_doc: DOC_TOKEN_URL,
        token_new: NEW_TOKEN_URL,
        gist_doc: DOC_GIST_URL,
        gist_new: NEW_GIST_URL,
    }
}

/// 用系统默认浏览器打开 URL（零依赖实现：Windows `start` / macOS `open` / Linux `xdg-open`）。
///
/// # Errors
/// - [`Error::Usage`]：没有可用的打开命令（如无头 Linux）。失败不致命——
///   调用方应继续显示链接让用户手动打开。
pub fn open_browser(url: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        // start 的第一个引号参数是窗口标题，必须给一个空标题占位
        c.args(["/c", "start", "", url]);
        // GUI 程序里 cmd 会闪一个控制台黑窗（浏览器本身照常打开），消除它
        crate::subprocess::no_window(&mut c);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    match cmd.status() {
        Ok(st) if st.success() => Ok(()),
        // 无头环境等：给调用方可降级的错误
        _ => Err(Error::Usage(
            "cannot open a browser automatically; please open the link manually".into(),
        )),
    }
}

// ---------------------------------------------------------------------------
// GitHub token 存储（D56）：macOS 存凭据文件（0600 JSON，无钥匙串授权
// 弹窗），其他平台存凭据库；主密码记住副本不受影响（keychain.rs）
// ---------------------------------------------------------------------------

/// GitHub 凭据文件内容（D56）：`github-credentials.json`，存同步令牌。
/// 同步只上传 vault.mkv，此文件永不外发。
#[cfg(target_os = "macos")]
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct StoredGithubCredentials {
    /// 同步令牌（未绑定时缺失）。旧版文件的 refresh/expires 字段反序列化
    /// 时被忽略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    access_token: Option<String>,
}

#[cfg(target_os = "macos")]
fn github_credentials_path(dirs: &crate::paths::AppDirs) -> std::path::PathBuf {
    dirs.config_dir.join("github-credentials.json")
}

/// 读取凭据文件（不存在/损坏一律按空处理——字段缺失只会让对应能力
/// 降级为未授权，由调用方的分支语义兜底）。
#[cfg(target_os = "macos")]
fn github_credentials_load(dirs: &crate::paths::AppDirs) -> StoredGithubCredentials {
    std::fs::read(github_credentials_path(dirs))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// 写凭据文件：0600 + 临时文件原子替换（防撕裂；绑定/解绑由命令
/// 流程的实例锁串行化）。
#[cfg(target_os = "macos")]
fn github_credentials_save(
    dirs: &crate::paths::AppDirs,
    creds: &StoredGithubCredentials,
) -> Result<()> {
    use std::io::Write as _;
    let path = github_credentials_path(dirs);
    let body = serde_json::to_vec_pretty(creds)
        .map_err(|e| Error::Usage(format!("failed to serialize github credentials: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        f.write_all(&body)?;
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
    }
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

/// 清空凭据文件（macOS 的「清除令牌」：写成空结构，不留敏感残留）。
#[cfg(target_os = "macos")]
fn github_credentials_clear(dirs: &crate::paths::AppDirs) -> Result<()> {
    github_credentials_save(dirs, &StoredGithubCredentials::default())
}

/// 凭据库读取 access token（**遗留条目**：旧 service 名 `myapikey` 下，
/// D56 前的历史数据）。macOS 专属：仅作凭据文件缺失时的回退读取（见
/// [`keychain_token`]）；非 macOS 平台的遗留语义由迁移式读取
/// （[`keyring_token_migrated`]）承载。
#[cfg(target_os = "macos")]
fn keyring_legacy_token() -> Option<String> {
    let Ok(entry) = keyring::Entry::new(crate::keychain::SERVICE_LEGACY, KEYCHAIN_ACCOUNT) else {
        // 凭据库打不开 = 记不住,降级手动输入
        return None;
    };
    // 没记住与后端异常同语义:一律 None,不因凭据库失败阻塞解锁路径
    entry.get_password().ok()
}

/// 非 macOS 主路径的迁移式 access token 读取：新 service 名 miss → 旧名
/// 回退 + 写回（D57 条目改名后，Windows/Linux 用户的既有令牌经此无缝
/// 过渡；凭据库无授权弹窗，迁移零成本）。
#[cfg(not(target_os = "macos"))]
fn keyring_token_migrated(dirs: &crate::paths::AppDirs) -> Option<String> {
    crate::keychain::get_with_migration(
        crate::keychain::SERVICE,
        Some(crate::keychain::SERVICE_LEGACY),
        KEYCHAIN_ACCOUNT,
        &dirs.config_dir,
    )
}

/// 读取已存的 GitHub token（没有则 `None`）。
///
/// macOS（D56）：凭据文件优先；文件缺失时回退读取**遗留凭据库条目**
/// 并顺手写入文件完成迁移（遗留条目不删除——删除同样触发钥匙串授权
/// 弹窗，违背 D56 治理目标，残留由用户手动清理）。
///
/// # Errors
/// - [`Error::Keyring`]：凭据库本身异常（非 macOS 路径；读不到条目不算
///   异常，返回 `None`）。
pub fn keychain_token(dirs: &crate::paths::AppDirs) -> Result<Option<String>> {
    #[cfg(target_os = "macos")]
    {
        let file = github_credentials_load(dirs);
        if let Some(t) = file.access_token {
            return Ok(Some(t));
        }
        // 遗留回退：旧版本把 token 存在凭据库
        if let Some(t) = keyring_legacy_token() {
            crate::log::info(
                "github",
                "legacy keychain token hit (credentials file missing); migrating token to file",
            );
            let _ = github_credentials_save(
                dirs,
                &StoredGithubCredentials {
                    access_token: Some(t.clone()),
                },
            );
            return Ok(Some(t));
        }
        Ok(None)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(keyring_token_migrated(dirs))
    }
}

/// 保存 GitHub token（绑定成功后调用；首尾空白被去除）。
///
/// # Errors
/// - macOS：[`Error::Io`] / [`Error::Usage`]（凭据文件写入失败）；
/// - 其他平台：[`Error::Keyring`]（凭据库写入失败）。
pub fn keychain_set_token(dirs: &crate::paths::AppDirs, token: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        github_credentials_save(
            dirs,
            &StoredGithubCredentials {
                access_token: Some(token.trim().to_string()),
            },
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = dirs;
        let entry =
            keyring::Entry::new(crate::keychain::SERVICE, KEYCHAIN_ACCOUNT).map_err(|e| {
                Error::Keyring(format!("failed to open the credential store entry: {e}"))
            })?;
        entry
            .set_password(token.trim())
            .map_err(|e| Error::Keyring(format!("failed to write to the credential store: {e}")))
    }
}

/// 清除 GitHub token（解绑时调用）。
///
/// macOS（D56）：清空凭据文件即可；**遗留凭据库条目不主动删除**——
/// 删除同样触发钥匙串授权弹窗（违背 D56 治理目标），残留由用户手动
/// 清理。其他平台把 [`LEGACY_ACCOUNTS`] 的新旧 service 条目一并尽力
/// 清理（无弹窗成本，解绑承诺的「干净状态」应覆盖历史条目）。
///
/// # Errors
/// - macOS：[`Error::Io`] / [`Error::Usage`]（凭据文件写入失败）；
/// - 其他平台：[`Error::Keyring`]：条目存在但删除失败。
pub fn keychain_delete_token(dirs: &crate::paths::AppDirs) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        github_credentials_clear(dirs)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = dirs;
        for account in std::iter::once(KEYCHAIN_ACCOUNT).chain(LEGACY_ACCOUNTS) {
            for service in [crate::keychain::SERVICE, crate::keychain::SERVICE_LEGACY] {
                let Ok(entry) = keyring::Entry::new(service, account) else {
                    continue;
                };
                match entry.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => {}
                    Err(e) => {
                        return Err(Error::Keyring(format!(
                            "failed to delete the credential store entry: {e}"
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

/// 授权诊断视图：只回答「令牌是否仍被 GitHub 接受」——失效的唯一出路是
/// 粘贴新令牌重新绑定。
#[derive(Debug, Clone, Serialize)]
pub struct GhAuthDiag {
    /// 令牌对 GET /user 有效（未被撤销、未过期）。
    pub token_valid: bool,
}

/// 诊断令牌有效性。
///
/// 网络失败与令牌失效严格区分：断网时 GET /user 同样失败，把它判成
/// 「令牌失效」会诱导用户做一次毫无意义的重新绑定（2026-11-05 审查
/// 修复）——网络类未知一律返回 `Err`，调用方保留既有诊断。
///
/// # Errors
/// - 网络请求失败 / 无法判定令牌状态（诊断失败不等于授权失效，
///   调用方按需展示）。
pub fn diagnose_github_auth(token: &str) -> Result<GhAuthDiag> {
    match token_is_valid(token) {
        Some(true) => Ok(GhAuthDiag { token_valid: true }),
        Some(false) => Ok(GhAuthDiag { token_valid: false }),
        None => Err(Error::Usage(
            "cannot reach GitHub to verify the token (network); diagnosis skipped".into(),
        )),
    }
}

/// 探测 token 当前是否有效（GET /user，只关心 HTTP 状态码）。
/// - `Some(true)`：有效；
/// - `Some(false)`：401，token 已失效（被撤销 / 过期）；
/// - `None`：网络等未知错误——不能断定失效，调用方应保留 token 不动作。
fn token_is_valid(token: &str) -> Option<bool> {
    // 构建失败（极端罕见）与网络失败同语义：None = 未知，不断定失效
    let client = crate::net::blocking_client(std::time::Duration::from_secs(15)).ok()?;
    let resp = client
        .get("https://api.github.com/user")
        .header("Authorization", format!("Bearer {token}"))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Makara")
        .send()
        .ok()?;
    match resp.status().as_u16() {
        200 => Some(true),
        401 => Some(false),
        _ => None,
    }
}

/// 取"确认仍有效"的 GitHub token。
///
/// 与 [`keychain_token`] 的差别：读出后先验证。已存的 token 失效（401）时
/// **顺手清除存储**并返回 `None`，让调用方回落到「粘贴新令牌」——否则
/// 每次都带着坏 token 撞 401。网络异常等无法判定的情况按"有效"处理，不误删。
///
/// # Errors
/// - [`Error::Keyring`]：凭据库本身异常。
pub fn valid_keychain_token(dirs: &crate::paths::AppDirs) -> Result<Option<String>> {
    let Some(token) = keychain_token(dirs)? else {
        return Ok(None);
    };
    match token_is_valid(&token) {
        Some(false) => {
            let _ = keychain_delete_token(dirs);
            Ok(None)
        }
        // 有效，或网络原因无法判定：交给调用方使用
        _ => Ok(Some(token)),
    }
}

// ---------------------------------------------------------------------------
// 绑定校验（D75）
// ---------------------------------------------------------------------------

/// 把 `X-OAuth-Scopes` 响应头的值判读为「是否含 gist 权限」。
///
/// 头为空按**允许**处理：细粒度（fine-grained）令牌的响应不带该头，
/// 其权限划分不在 OAuth scope 体系内，无法由此判读——此时上一步的
/// `GET /gists/{id}` 成功已证明令牌可读该 gist，写权限留给同步时
/// 如实报错。
fn scope_header_allows_gist(scopes: &str) -> bool {
    let trimmed = scopes.trim();
    trimmed.is_empty()
        || trimmed
            .split(',')
            .any(|s| s.trim().eq_ignore_ascii_case(TOKEN_SCOPE))
}

/// `GET /gists/{id}` 的失败状态码 → 给用户的出路文案；2xx 返回 `None`。
///
/// 文案遵循「现象 + 出路」：第一句短现象，紧跟缩进的出路。不含令牌、
/// 不含响应体（响应体可能回显请求细节）。
fn gist_access_error(status: u16, gist_id: &str) -> Option<Error> {
    match status {
        401 => Some(Error::Usage(
            "GitHub rejected the token (HTTP 401).\n  Paste a valid token, or create a new one"
                .into(),
        )),
        403 => Some(Error::Usage(
            "the token cannot access this gist (HTTP 403).\n  Use a token with the `gist` scope"
                .into(),
        )),
        404 => Some(Error::Usage(format!(
            "the gist ({gist_id}) was not found (HTTP 404).\n  Check the gist URL"
        ))),
        s if !(200..300).contains(&s) => Some(Error::Usage(format!(
            "GitHub returned HTTP {s} for the gist.\n  Try again, or check the gist URL"
        ))),
        _ => None,
    }
}

/// 校验「令牌 + gist」这对绑定是否可用（D75：绑定前的必经步骤，CLI 与
/// GUI 共用）。
///
/// 一次 `GET /gists/{id}` 同时回答两件事——令牌被 GitHub 接受（非 401）、
/// gist 存在且令牌看得到（非 404/403）。随后判读 `X-OAuth-Scopes`：classic
/// 令牌缺 `gist` scope 时显式拒绝——secret gist 知道 id 即可读，单看
/// 请求成功会把「能读不能写」的令牌放过去，用户要到首次同步才撞 403。
///
/// 不写任何内容（gist 由用户自建，程序不代建）。
///
/// # Errors
/// - [`Error::Usage`]：令牌无效 / 令牌无 gist 权限 / gist 不存在 /
///   网络失败。文案自带出路，调用方原样展示即可。
pub fn check_gist_access(token: &str, gist_id: &str) -> Result<()> {
    let url = format!("https://api.github.com/gists/{gist_id}");
    let client = crate::net::blocking_client(std::time::Duration::from_secs(15))?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token.trim()))
        .header("Accept", "application/vnd.github+json")
        // GitHub API 强制要求 User-Agent
        .header("User-Agent", "Makara")
        .send()
        .map_err(|e| Error::Usage(format!("cannot reach GitHub: {e}")))?;
    let status = resp.status().as_u16();
    if let Some(e) = gist_access_error(status, gist_id) {
        return Err(e);
    }
    let scopes = resp
        .headers()
        .get("x-oauth-scopes")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !scope_header_allows_gist(scopes) {
        return Err(Error::Usage(
            "the token has no gist access.\n  Use a token with the `gist` scope".into(),
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 内部小工具
// ---------------------------------------------------------------------------

/// 标准 base64 编码（含填充，RFC 4648）。
///
/// 自实现而非引入 base64 crate：全项目只为这一处 26 行逻辑，
/// 不值得新增一个依赖（AGENTS.md：新依赖需征得同意）。
pub fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// 标准 base64 解码（含填充；容忍换行折行，GitHub API 返回的
/// content 字段按 60 字符折行）。非法字符/长度报错。
///
/// 自实现理由同 [`base64_encode`]：不引入 base64 crate。
///
/// # Panics
/// 不 panic：输入字节按 6-bit 表值重组，掩码后必落在 u8 域——
/// `try_from` 的 `expect` 只表达该不可失败不变式（见函数体内的注释）。
///
/// # Errors
/// 非法 base64（非表字符、长度不对齐、padding 位置错误）。
pub fn base64_decode(s: &str) -> Result<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = s
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
        .collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() == 1 {
            return Err(Error::Usage("invalid base64: dangling single char".into()));
        }
        let mut n: u32 = 0;
        for (i, &c) in chunk.iter().enumerate() {
            let v = val(c).ok_or_else(|| {
                Error::Usage(format!("invalid base64 character: {:?}", c as char))
            })?;
            n |= u32::from(v) << (18 - 6 * i);
        }
        // n 由至多 3 个 6-bit 段拼成(≤18 bit),掩码后必在 u8 域——
        // try_from 表达不可失败的不变式
        out.push(u8::try_from((n >> 16) & 0xFF).expect("18-bit 值低 8 位必在 u8 范围"));
        if chunk.len() > 2 {
            out.push(u8::try_from((n >> 8) & 0xFF).expect("同上"));
        }
        if chunk.len() > 3 {
            out.push(u8::try_from(n & 0xFF).expect("同上"));
        }
    }
    Ok(out)
}

/// 源码仓库的 Releases API（版本检查用，公开端点无需认证）。
/// 2026-11-20 随仓库改名 MyApiKey → Makara 同步：旧名 API 调用虽 301
/// 可用，但携带失效令牌时 GitHub 直接 401 拒绝（不走重定向），
/// 版本检查被堵死——端点必须指向现名。
pub const SOURCE_RELEASES_API: &str =
    "https://api.github.com/repos/Haaaatcher/Makara/releases/latest";

/// 查询源码仓库的最新 Release tag（如 `v0.2.0`）。
///
/// 匿名调用 GitHub API 的限额是 60 次/小时/IP——频繁检查很快耗尽
/// （2026-11-10 用户白天实测 403 rate limit）；传入令牌则升到
/// 5000/小时（用户的授权令牌本来就在凭据库里）。
///
/// 返回 `Ok(None)` = 还没有发布过任何 Release（404）。CLI 的 `makara version`
/// 用它提示新版本；查询失败由调用方降级为"无法检查"，不阻塞命令本身。
///
/// # Errors
/// 网络 / 超时（15 秒）/ 响应解析失败。
pub fn latest_release_tag(token: Option<&str>) -> Result<Option<String>> {
    let client = crate::net::blocking_client(std::time::Duration::from_secs(15))?;
    // 闭包包请求构造：带凭据被拒（401）后降级匿名重试——版本检查是
    // 公开端点，本机令牌被吊销/过期不应堵死更新检查（2026-11-20
    // v1.3.0 发布核对实测：失效令牌下 update 直接 401 报错）
    let send = |with_auth: bool| {
        let mut req = client
            .get(SOURCE_RELEASES_API)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "Makara-CLI");
        // 有令牌就带上：匿名限额对版本检查太紧
        if with_auth {
            if let Some(t) = token {
                req = req.header("Authorization", format!("Bearer {t}"));
            }
        }
        req.send()
    };
    let mut resp =
        send(true).map_err(|e| Error::Usage(format!("release check request failed: {e}")))?;
    if resp.status().as_u16() == 401 {
        resp =
            send(false).map_err(|e| Error::Usage(format!("release check request failed: {e}")))?;
    }
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    let text = resp
        .error_for_status()
        .map_err(|e| Error::Usage(e.to_string()))?
        .text()
        .map_err(|e| Error::Usage(format!("failed to read the release info: {e}")))?;
    let tag = serde_json::from_str::<serde_json::Value>(&text)
        .map_err(|e| Error::Usage(format!("failed to parse the release info: {e}")))?
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    Ok(tag)
}

/// 下载 Release 附件（直链）到本地文件：逐块落盘并把进度回调出去
/// （`(已下载字节, 总字节)`，总长未知时为 0）——CLI 据此打印行内
/// 百分比，core 不做任何输出。带令牌时私有仓库也可下载。
///
/// # Errors
/// 网络 / 超时（120 秒总量，包体积远小于 API 响应）/ 写盘失败。
pub fn download_asset(
    token: Option<&str>,
    url: &str,
    dest: &std::path::Path,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<()> {
    use std::io::{Read as _, Write};
    let client = crate::net::blocking_client(std::time::Duration::from_secs(120))?;
    let mut req = client.get(url).header("User-Agent", "Makara-CLI");
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    let mut resp = req
        .send()
        .map_err(|e| Error::Usage(format!("download failed: {e}")))?
        .error_for_status()
        .map_err(|e| Error::Usage(format!("download failed: {e}")))?;
    let total = resp.content_length();
    let mut file = std::io::BufWriter::new(
        std::fs::File::create(dest)
            .map_err(|e| Error::Usage(format!("cannot create {}: {e}", dest.display())))?,
    );
    // blocking Response 自带 io::Read 实现——固定块循环读取即可逐块
    // 回调进度，无需 reqwest 的 `stream` feature（feature 开关同样是
    // 依赖面变化，能不用就不用）。16KB 块对进度回调粒度足够平滑。
    let mut done: u64 = 0;
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| Error::Usage(format!("download interrupted: {e}")))?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut file, &buf[..n])?;
        done += n as u64;
        on_progress(done, total);
    }
    file.flush()
        .map_err(|e| Error::Usage(format!("cannot write the downloaded file: {e}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    //! 纯函数测试：base64 向量（RFC 4648）、gist 访问校验的判读逻辑。
    //! 真实 GitHub 请求无法在单测中覆盖，由手动冒烟验证。

    use super::*;

    #[test]
    fn base64_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    /// scope 判读：classic 令牌带 `gist` 即放行（大小写与空白不敏感）；
    /// 缺 `gist`（如只有 `repo`）拒绝——`repo` 不含 gist 权限。
    #[test]
    fn scope_header_requires_gist_for_classic_tokens() {
        assert!(scope_header_allows_gist("gist"));
        assert!(scope_header_allows_gist(" GIST "));
        assert!(scope_header_allows_gist("repo, gist, read:user"));
        assert!(!scope_header_allows_gist("repo"));
        assert!(!scope_header_allows_gist("repo, read:user"));
    }

    /// scope 判读：头为空 = 细粒度令牌（不带该头），交由请求结果裁决。
    #[test]
    fn scope_header_empty_is_allowed() {
        assert!(scope_header_allows_gist(""));
        assert!(scope_header_allows_gist("   "));
    }

    /// 状态码映射：每种失败给出现象与出路，2xx 不产生错误；文案不含
    /// 响应体，且出路各不相同（不能全是同一句泛泛提示）。
    #[test]
    fn gist_access_error_maps_status_to_hint() {
        assert!(gist_access_error(200, "abc").is_none());
        let e401 = gist_access_error(401, "abc")
            .expect("401 应报错")
            .to_string();
        assert!(e401.contains("HTTP 401") && e401.contains("token"));
        let e403 = gist_access_error(403, "abc")
            .expect("403 应报错")
            .to_string();
        assert!(e403.contains("`gist` scope"));
        let e404 = gist_access_error(404, "abc")
            .expect("404 应报错")
            .to_string();
        assert!(e404.contains("abc") && e404.contains("gist URL"));
        let e500 = gist_access_error(500, "abc")
            .expect("5xx 应报错")
            .to_string();
        assert!(e500.contains("HTTP 500"));
        assert_ne!(e401, e403);
        assert_ne!(e403, e404);
    }

    /// 指引链接齐全：两份官方文档 + 两个直达新建页。
    #[test]
    fn setup_links_cover_token_and_gist() {
        let l = setup_links();
        assert!(l.token_doc.starts_with("https://docs.github.com/"));
        assert!(l.gist_doc.starts_with("https://docs.github.com/"));
        assert!(l.token_new.contains("scopes=gist"));
        assert!(l.gist_new.starts_with("https://gist.github.com/"));
    }

    /// D56：GitHub 凭据文件 roundtrip——令牌写入/读回一致，清除后
    /// 为空；旧版三件套文件（含 refresh/expires 字段）的多余字段被忽略；文件权限 0600（仅 macOS 文件路径，不触碰系统凭据库）。
    #[cfg(target_os = "macos")]
    #[test]
    fn github_credentials_file_roundtrip() {
        use crate::paths::AppDirs;
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("mak-github-cred-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let dirs = AppDirs {
            config_dir: root.clone(),
            repo_dir: root.join("repo"),
            vault_path: root.join("repo/vault.mkv"),
            config_path: root.join("config.toml"),
            check_cache_path: root.join("check_cache.json"),
            lock_path: root.join("vault.lock"),
            from_env: true,
        };

        // 只打文件层：pub 的 keychain_* 读路径带钥匙串遗留回退，会读
        // 本机真实凭据库，无法在测试里构造干净环境（D56）

        // 空起点：读不到任何凭据
        assert!(github_credentials_load(&dirs).access_token.is_none());

        // 三件套写入 → 读回一致
        let creds = StoredGithubCredentials {
            access_token: Some("ghp_test".into()),
        };
        github_credentials_save(&dirs, &creds).unwrap();
        let read = github_credentials_load(&dirs);
        assert_eq!(read.access_token.as_deref(), Some("ghp_test"));

        // 旧版三件套文件（D75 前的形态）：多余字段不破坏读取
        std::fs::write(
            github_credentials_path(&dirs),
            r#"{"access_token":"ghp_old","refresh_token":"ghr_x","expires_at":"2026-01-01T00:00:00Z"}"#,
        )
        .unwrap();
        assert_eq!(
            github_credentials_load(&dirs).access_token.as_deref(),
            Some("ghp_old")
        );

        // 文件权限 0600
        let mode = std::fs::metadata(github_credentials_path(&dirs))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "凭据文件必须是 0600");

        // 清除后全空
        github_credentials_clear(&dirs).unwrap();
        assert!(github_credentials_load(&dirs).access_token.is_none());

        let _ = std::fs::remove_dir_all(&root);
    }
}
