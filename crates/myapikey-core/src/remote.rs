//! 远端同步通道：GitHub 同步存储（D74 起 = secret gist，Gist API 直连）。
//!
//! 远端被抽象为"一个文件 + head 标记"（[`SyncStore`]），合并语义不在此
//! 层——vault 数据层的 LWW+墓碑见 [`crate::merge`]，本模块只负责"读写
//! 远端的那一个文件"。
//!
//! 语义要点（D74 如实声明）：
//! - **GistStore（现行）**：Gist API 无条件写（无 If-Match/409）——
//!   `put_blob` 忽略 `expect_sha`，永不返回 [`Error::RemoteConflict`]；
//!   双设备秒级并发窗口的覆盖由调用方的 LWW+墓碑在各设备下次同步时
//!   自愈（最终收敛）。vault 密文以 **base64 文本**形态存为 gist 文件
//!   （gist 文件是文本，+33% 体积）；API 内联内容上限 1MB，`truncated`
//!   时走 `raw_url` 取全文。head 标记 = `history[0].version`（commit sha），
//!   仅作记账凭据（`last_sync_sha`），不承担 CAS 职责。
//! - **对照（D25 旧 Contents API 实现，D74 已移除）**：曾是单文件 CAS
//!   （旧 sha 上传遇远端已变 → 409）。[`Error::RemoteConflict`] 与 sync
//!   的 409 循环保留在 trait 与 [`MemStore`] 测试里，只为 trait 的一般性
//!   服务，gist 通道不会触发。

use crate::error::{Error, Result};
use crate::github::base64_decode;

/// 远端文件的固定文件名（gist 内的文件名）。
pub(crate) const VAULT_FILE_NAME: &str = "vault.mkv";

/// `Box<dyn SyncStore>` 自动获得 trait 能力（调用方装箱后可直接当
/// SyncStore 用，避免到处 `&*box` 解引用）。
impl SyncStore for Box<dyn SyncStore> {
    fn fetch_head(&self) -> Result<Option<RemoteHead>> {
        (**self).fetch_head()
    }
    fn put_blob(&self, message: &str, bytes: &[u8], expect_sha: Option<&str>) -> Result<String> {
        (**self).put_blob(message, bytes, expect_sha)
    }
    fn download_ref(&self, ref_sha: &str) -> Result<Vec<u8>> {
        (**self).download_ref(ref_sha)
    }
}

/// 远端单文件的当前状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteHead {
    /// 远端当前 blob sha（CAS 凭据；下次上传必须携带它）。
    pub sha: String,
    /// 文件内容（vault 密文）。
    pub bytes: Vec<u8>,
}

/// 同步远端抽象：传输层三操作。合并、加解密、状态记账都在调用方。
pub trait SyncStore {
    /// 远端当前状态；`None` = 远端还没有这个文件（空 gist/首次创建）。
    ///
    /// # Errors
    /// 网络失败、认证失败、gist 不存在等（冲突不可能出现在 GET 上）。
    fn fetch_head(&self) -> Result<Option<RemoteHead>>;

    /// 上传一个版本（CAS）。`expect_sha = None` 创建新文件，
    /// `Some(旧sha)` = 仅当远端当前仍是该 sha 时替换。
    ///
    /// 成功返回**新的 blob sha**。
    ///
    /// # Errors
    /// - [`Error::RemoteConflict`]：远端已变为其他版本（409）——调用方
    ///   应重新 [`SyncStore::fetch_head`] 并走合并流程；
    /// - 网络/认证/权限失败；远端已存在而未带 sha（422）也归此类提示。
    fn put_blob(&self, message: &str, bytes: &[u8], expect_sha: Option<&str>) -> Result<String>;

    /// 取历史版本内容（`?ref=<commit sha>`）。历史列表能力在
    /// GitHub 网页与 commits API，makara 当前只暴露单版本下载。
    ///
    /// # Errors
    /// 网络/认证失败；ref 不存在（404）。
    fn download_ref(&self, ref_sha: &str) -> Result<Vec<u8>>;
}

// ---------------------------------------------------------------------------
// 共享 HTTP 通道（两种 Store 共用）
// ---------------------------------------------------------------------------

/// 统一请求通道：JSON 序列化 + Bearer 认证，返回 (状态码, 响应体)。
///
/// **连接类失败自动重试**（DNS/TCP/TLS/超时——间歇性网络抖动的典型形态，
/// 大陆直连 GitHub 的常态）：最多 3 次尝试、指数退避 1s/2s。HTTP 状态码
/// 错误（401/403/404/409/422/5xx）**不重试**——语义失败重试无意义，
/// 交由调用方按状态码处理。
fn http_request(
    token: &str,
    method: &str,
    url: &str,
    body: Option<&serde_json::Value>,
) -> Result<(u16, String)> {
    const MAX_ATTEMPTS: usize = 3;
    let client = crate::net::blocking_client(std::time::Duration::from_secs(30))?;
    let method = reqwest::Method::from_bytes(method.as_bytes())
        .map_err(|_| Error::Usage("internal bug: invalid HTTP method".into()))?;

    let mut last_err = None;
    for attempt in 0..MAX_ATTEMPTS {
        if attempt > 0 {
            // 指数退避：第 2 次前 1s，第 3 次前 2s
            std::thread::sleep(std::time::Duration::from_secs(1 << (attempt - 1)));
        }
        let mut r = client.request(method.clone(), url);
        if let Some(b) = body {
            r = r.json(b);
        }
        match r
            .header(
                "User-Agent",
                concat!("myapikey/", env!("CARGO_PKG_VERSION")),
            )
            .header("Accept", "application/vnd.github+json")
            .bearer_auth(token)
            .send()
        {
            Ok(resp) => {
                let st = resp.status().as_u16();
                let text = resp.text().unwrap_or_default();
                return Ok((st, text));
            }
            Err(e) => last_err = Some(e),
        }
    }
    let e = last_err.expect("loop ran at least once");
    Err(Error::Usage(format!(
        "network error talking to GitHub after {MAX_ATTEMPTS} attempts: {e}"
    )))
}

/// 非 2xx 的通用归类（st == 0 = 网络层失败，reqwest 的错误文本）。
fn api_error(st: u16, body: &str) -> Error {
    if st == 0 {
        // 请求根本没发出去/未收到响应：网络层失败（reqwest 的错误文本）
        return Error::Usage(format!("network error talking to GitHub: {body}"));
    }
    let summary: String = body.chars().take(300).collect();
    Error::Usage(format!("GitHub API returned {st}: {summary}"))
}

/// 401/403 的归类：403 有多种成因（令牌失效 / 限流 / 缺 UA 被拒 /
/// 权限不足），一律归为"过期"会掩盖真实原因——因此透传响应原文
/// （GitHub 的 message 通常自解释，如缺 UA、rate limit、resource
/// not accessible），本函数只做"是否限流"的归类与限量提示。
fn auth_or_limit(st: u16, body: &str) -> Error {
    let lower = body.to_ascii_lowercase();
    if lower.contains("rate limit") {
        return Error::Usage("GitHub API rate limit exceeded; wait a minute and try again".into());
    }
    let summary: String = body.chars().take(200).collect();
    Error::Usage(format!(
        "GitHub rejected the request (HTTP {st}): {summary}\n  Common causes: expired access (re-bind needed), missing User-Agent (client bug), or insufficient permissions."
    ))
}

// ---------------------------------------------------------------------------
// GistStore（D74 现行实现）
// ---------------------------------------------------------------------------

/// GitHub secret gist 实现（D74 现行同步存储）。
///
/// `gist_id` = gist 的 id（32 位十六进制串；绑定解析见 [`parse_binding`]）。
/// 语义要点见模块文档：无条件写、密文 base64 文本形态、head = 最新 revision。
pub struct GistStore {
    /// GitHub token（用户提供，classic token 需带 `gist` scope）。
    pub token: String,
    /// secret gist 的 id。
    pub gist_id: String,
}

/// Gist API 响应中单个文件的形状（只取我们关心的字段）。
#[derive(serde::Deserialize)]
struct GistFile {
    /// 文件内容（文本；我们存的是 vault 密文的 base64）。内联上限
    /// 1MB——超限时 `truncated = true`，全文走 `raw_url`。
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    truncated: bool,
    #[serde(default)]
    raw_url: Option<String>,
}

/// Gist API 响应的整体形状（`GET /gists/{id}` 与 PATCH 响应同构）。
#[derive(serde::Deserialize)]
struct GistResp {
    #[serde(default)]
    files: std::collections::BTreeMap<String, GistFile>,
    /// 修订历史，首项 = 当前版本。
    #[serde(default)]
    history: Vec<GistCommit>,
}

#[derive(serde::Deserialize)]
struct GistCommit {
    version: String,
}

/// Gist API 响应中 vault 文件的 raw url（`truncated` 时必走这里取全文）。
fn gist_vault_raw_url(body: &str) -> Result<Option<String>> {
    let g: GistResp =
        serde_json::from_str(body).map_err(|e| Error::Usage(format!("bad gist response: {e}")))?;
    Ok(g.files.get(VAULT_FILE_NAME).and_then(|f| f.raw_url.clone()))
}

impl GistStore {
    fn api_url(&self) -> String {
        format!("https://api.github.com/gists/{}", self.gist_id)
    }

    fn request(
        &self,
        method: &str,
        url: Option<&str>,
        body: Option<&serde_json::Value>,
    ) -> Result<(u16, String)> {
        http_request(&self.token, method, url.unwrap_or(&self.api_url()), body)
    }

    /// 从 Gist API 响应解析远端 head（vault 文件缺失 → `None`）。
    ///
    /// 独立成纯函数便于测试；`truncated` 分支（内联超 1MB）返回空 bytes
    /// 占位，由调用方据 `gist_vault_raw_url` 补一次 raw 全文拉取。
    fn parse_head(body: &str) -> Result<Option<RemoteHead>> {
        let g: GistResp = serde_json::from_str(body)
            .map_err(|e| Error::Usage(format!("bad gist response: {e}")))?;
        let sha = g.history.first().map_or_default(|c| c.version.clone());
        let Some(file) = g.files.get(VAULT_FILE_NAME) else {
            return Ok(None);
        };
        let truncated = file.truncated && file.raw_url.is_some();
        let b64: String = if truncated {
            String::new()
        } else {
            file.content.clone().unwrap_or_default()
        };
        let clean: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = if truncated {
            Vec::new()
        } else {
            base64_decode(&clean)?
        };
        Ok(Some(RemoteHead { sha, bytes }))
    }
}

impl SyncStore for GistStore {
    fn fetch_head(&self) -> Result<Option<RemoteHead>> {
        let (st, body) = self.request("GET", None, None)?;
        match st {
            200 => {
                let head = Self::parse_head(&body)?;
                if let (Some(head), true) =
                    (&head, head.as_ref().is_some_and(|h| h.bytes.is_empty()))
                {
                    // 内联截断：走 raw_url 拉全文（认证请求；内容仍是密文的
                    // base64 文本）
                    if let Some(raw) = gist_vault_raw_url(&body)? {
                        let (rst, rbody) = self.request("GET", Some(&raw), None)?;
                        if rst != 200 {
                            return Err(api_error(rst, &rbody));
                        }
                        let clean: String = rbody.chars().filter(|c| !c.is_whitespace()).collect();
                        return Ok(Some(RemoteHead {
                            sha: head.sha.clone(),
                            bytes: base64_decode(&clean)?,
                        }));
                    }
                }
                Ok(head)
            }
            404 => Err(Error::Usage(format!(
                "the bound gist ({}) was not found or is not accessible by this token; \
                 it may have been deleted — re-bind with `makara remote set <gist-url>`",
                self.gist_id
            ))),
            s if s == 401 || s == 403 => {
                crate::log::error("remote", &format!("GET gist rejected (HTTP {s})"));
                Err(auth_or_limit(s, &body))
            }
            s => Err(api_error(s, &body)),
        }
    }

    fn put_blob(&self, _message: &str, bytes: &[u8], _expect_sha: Option<&str>) -> Result<String> {
        // D74 语义：Gist API 无条件写——expect_sha 仅剩记账意义，此处忽略
        //（并发覆盖由调用方 LWW+墓碑在下次同步自愈）；message 同理无处
        // 承载（gist 修订没有 commit message 概念）。
        let body = serde_json::json!({
            "files": {
                VAULT_FILE_NAME: { "content": crate::github::base64_encode(bytes) },
            }
        });
        let (st, resp) = self.request("PATCH", None, Some(&body))?;
        match st {
            200 => {
                let g: GistResp = serde_json::from_str(&resp)
                    .map_err(|e| Error::Usage(format!("bad gist PATCH response: {e}")))?;
                Ok(g.history.first().map_or_default(|c| c.version.clone()))
            }
            404 => {
                let summary: String = resp.chars().take(200).collect();
                Err(Error::Usage(format!(
                    "the bound gist was not found or is not accessible by this token (HTTP 404): {summary}. \
                     It may have been deleted — re-bind with `makara remote set <gist-url>`"
                )))
            }
            s if s == 401 || s == 403 => {
                crate::log::error("remote", &format!("PATCH gist rejected (HTTP {s})"));
                Err(auth_or_limit(s, &resp))
            }
            s => Err(api_error(s, &resp)),
        }
    }

    fn download_ref(&self, ref_sha: &str) -> Result<Vec<u8>> {
        let url = format!("https://api.github.com/gists/{}/{}", self.gist_id, ref_sha);
        let (st, body) = self.request("GET", Some(&url), None)?;
        match st {
            200 => {
                let head = Self::parse_head(&body)?.ok_or_else(|| {
                    Error::Usage(format!("gist revision {ref_sha} has no vault file"))
                })?;
                Ok(head.bytes)
            }
            s => Err(api_error(s, &body)),
        }
    }
}

// ---------------------------------------------------------------------------
// 绑定地址解析
// ---------------------------------------------------------------------------

/// gist id 的形态判断：十六进制串、长度 ≥ 8（覆盖现代 32 位 hex 与
/// 历史 numeric id）。
fn looks_like_gist_id(s: &str) -> bool {
    s.len() >= 8 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// 从绑定地址解析 gist id（D74：同步存储只接受 gist 形态）。
/// 接受裸 gist id 或 `https://gist.github.com/{user}/{id}`（末段含 id，
/// 兼容 `/revisions` 等尾路径）。
///
/// # Errors
/// SSH 形态显式拒绝（git@… 会解析成垃圾 id，后续 API 全部 404、错误
/// 语焉不详——2026-10-31 审查修复的延续）；非 gist 形态（含遗留
/// `owner/name`——D74 起不做迁移，指引重新绑定）。
pub fn parse_binding(url: &str) -> Result<String> {
    let s = url.trim().trim_end_matches('/').trim_end_matches(".git");
    // SSH 形态（git@github.com:owner/name）显式拒绝
    if (s.contains(':') && !s.starts_with("http")) || s.starts_with("git@") {
        return Err(Error::Usage(format!(
            "`{url}` is not supported: SSH clone URLs are not accepted; \
             use a gist id or a gist.github.com URL"
        )));
    }
    if let Some(rest) = s
        .strip_prefix("https://gist.github.com/")
        .or_else(|| s.strip_prefix("http://gist.github.com/"))
    {
        // gist URL：从末段向前找第一个形似 id 的段（/user/{id} 与
        // /user/{id}/revisions 等形态统一覆盖）
        let id = rest
            .split('/')
            .rev()
            .find(|seg| !seg.is_empty() && looks_like_gist_id(seg));
        if let Some(id) = id {
            return Ok(id.to_string());
        }
        return Err(Error::Usage(format!(
            "`{url}` does not contain a valid gist id (expected a gist.github.com URL ending in the gist id)"
        )));
    }
    if !s.contains('/') && looks_like_gist_id(s) {
        return Ok(s.to_string());
    }
    Err(Error::Usage(format!(
        "`{url}` is not a sync gist address (expected a gist id or a gist.github.com URL).\n  \
         Sync storage is a secret gist since D74; legacy repository bindings are not migrated — \
         re-bind with `makara init <gist-url>` or `makara remote set <gist-url>`"
    )))
}

#[cfg(test)]
mod tests {
    //! 绑定解析与 gist 响应解析矩阵（纯函数，不触网）。
    use super::*;

    const GIST_ID: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn parse_binding_accepts_gist_forms() {
        assert_eq!(parse_binding(GIST_ID).unwrap(), GIST_ID);
        // 前后空白容忍
        assert_eq!(
            parse_binding(format!(" {GIST_ID} ").as_str()).unwrap(),
            GIST_ID
        );
        // gist URL 与带尾路径形态
        assert_eq!(
            parse_binding(&format!("https://gist.github.com/you/{GIST_ID}")).unwrap(),
            GIST_ID
        );
        assert_eq!(
            parse_binding(&format!("https://gist.github.com/you/{GIST_ID}/revisions")).unwrap(),
            GIST_ID
        );
        // 历史 numeric gist id（8 位数字）
        assert_eq!(parse_binding("12345678").unwrap(), "12345678");
    }

    #[test]
    fn parse_binding_rejects_non_gist_and_garbage() {
        // 遗留仓库形态（owner/name / github.com URL）一律拒绝并给重新
        // 绑定出路——D74 修订：不做迁移（用户拍板，已自备份数据）
        let err = parse_binding("you/makara-vault").unwrap_err().to_string();
        assert!(err.contains("not a sync gist address"), "got: {err}");
        assert!(err.contains("re-bind"), "got: {err}");
        let err = parse_binding("https://github.com/you/makara-vault.git")
            .unwrap_err()
            .to_string();
        assert!(err.contains("not a sync gist address"), "got: {err}");
        // 裸非 hex 串（旧「裸仓名」形态不再成立）
        assert!(parse_binding("makara-vault").is_err());
        // SSH 形态
        assert!(parse_binding("git@github.com:you/repo.git").is_err());
        // gist URL 末段不是 id
        assert!(parse_binding("https://gist.github.com/you/notgist").is_err());
        // 双段非 GitHub 前缀的垃圾
        assert!(parse_binding("not a target").is_err());
        // 过短 / 非 hex 不当 gist id
        assert!(parse_binding("abc").is_err());
        assert!(parse_binding("zzzzzzzz").is_err());
    }

    #[test]
    fn parse_head_reads_inline_content() {
        // "AAAA" = 3 个 0x00 字节
        let body = format!(
            r#"{{"files":{{"{VAULT_FILE_NAME}":{{"content":"AAAA","truncated":false}}}},"history":[{{"version":"rev-1"}}]}}"#
        );
        let head = GistStore::parse_head(&body).unwrap().expect("有文件");
        assert_eq!(head.sha, "rev-1");
        assert_eq!(head.bytes, vec![0u8, 0, 0]);
    }

    #[test]
    fn parse_head_missing_file_is_none() {
        let body = r#"{"files":{},"history":[{"version":"rev-1"}]}"#;
        assert_eq!(GistStore::parse_head(body).unwrap(), None);
        // 无 history 时 sha 退化为空串（防御分支）
        let body = r#"{"files":{}}"#;
        assert_eq!(GistStore::parse_head(body).unwrap(), None);
    }

    #[test]
    fn parse_head_truncated_flags_raw_fetch() {
        let body = format!(
            r#"{{"files":{{"{VAULT_FILE_NAME}":{{"content":"","truncated":true,"raw_url":"https://api.github.com/x"}}}},"history":[{{"version":"rev-2"}}]}}"#
        );
        // truncated → 空 bytes 占位，raw_url 交由 fetch_head 补拉（不触网）
        let head = GistStore::parse_head(&body).unwrap().expect("有文件");
        assert_eq!(head.sha, "rev-2");
        assert_eq!(head.bytes, Vec::<u8>::new());
        assert_eq!(
            gist_vault_raw_url(&body).unwrap().as_deref(),
            Some("https://api.github.com/x")
        );
    }
}

#[cfg(test)]
pub(crate) mod mem {
    //! 进程内 `SyncStore` 实现：单文件 CAS 语义的最小模拟，供
    //! sync 全流程测试（双设备收敛、竞态冲突）使用。
    use super::*;
    use std::cell::RefCell;

    /// 可注入竞态的内存远端：`conflict_next` 置位后，下一次上传无视
    /// expect_sha 直接按冲突处理（模拟"另一台设备抢先上传"）。
    #[derive(Default)]
    pub(crate) struct MemStore(pub RefCell<MemState>);

    #[derive(Default)]
    pub(crate) struct MemState {
        pub(crate) sha: String,
        pub(crate) bytes: Vec<u8>,
        pub(crate) history: Vec<(String, Vec<u8>)>,
        pub(crate) conflict_next: bool,
    }

    impl SyncStore for MemStore {
        fn fetch_head(&self) -> Result<Option<RemoteHead>> {
            let st = self.0.borrow();
            Ok(if st.sha.is_empty() {
                None
            } else {
                Some(RemoteHead {
                    sha: st.sha.clone(),
                    bytes: st.bytes.clone(),
                })
            })
        }

        fn put_blob(&self, message: &str, bytes: &[u8], expect: Option<&str>) -> Result<String> {
            let mut st = self.0.borrow_mut();
            let conflict = st.conflict_next
                || match expect {
                    Some(e) => *e != st.sha,
                    None => !st.sha.is_empty(),
                };
            if conflict {
                st.conflict_next = false; // 一次性竞态注入：只在下一次上传生效
                return Err(Error::RemoteConflict);
            }
            let n = st.history.len() + 1;
            let sha = format!("sha-{n:02}-{:02x}", bytes.len());
            st.history.push((message.to_string(), bytes.to_vec()));
            st.sha = sha.clone();
            st.bytes = bytes.to_vec();
            st.conflict_next = false;
            Ok(sha)
        }

        fn download_ref(&self, ref_sha: &str) -> Result<Vec<u8>> {
            let st = self.0.borrow();
            st.history
                .iter()
                .find(|(s, _)| s == ref_sha)
                .map(|(_, b)| b.clone())
                .ok_or_else(|| Error::Usage(format!("ref {ref_sha} not found")))
        }
    }
}
