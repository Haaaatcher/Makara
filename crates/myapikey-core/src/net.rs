//! 统一 HTTP 客户端工厂与进程级网络代理（D71）。
//!
//! 职责与边界：
//! - 全部出网流量的 reqwest 客户端都从这里构建（D71 拍板的作用域 = 全部：
//!   GitHub 同步/授权/续期/更新 + AI 平台测活/模型拉取），代理配置一处
//!   装载、处处生效；
//! - 代理存于 `config.toml` 的 `proxy_url`，是设备本地的网络属性，不随
//!   同步走（该文件本就只在本地，见 [`crate::config`]）；
//! - 优先级：**显式配置 > 环境变量 > 直连**——reqwest 的既定语义是显式
//!   `.proxy()` 会关闭环境变量探测，因此未配置时工厂不做任何干预，
//!   `HTTP(S)_PROXY` 等环境变量照常生效，行为与 D71 之前完全一致；
//! - 「跟随系统」档不做（D71）：同步栈未开 reqwest 系统代理特性、GUI
//!   updater 插件自带系统代理特性，机制不一致，做了两套语义；
//! - 支持的 scheme：`http` / `https` / `socks5` / `socks5h`（socks5h =
//!   域名解析也走代理，reqwest 0.12 原生支持，`socks` feature 零新增依赖）。
//!
//! 全局状态说明：core 此前的模式是每处现建客户端（无共享状态），代理需要
//! 进程级生效但不改 10 处调用签名，因此用进程级 `RwLock` 承载当前代理——
//! 与 [`crate::log::set_level`] 的全局原子量先例同型。装载点在二进制入口
//! （CLI 启动、GUI 启动与设置保存），不在 [`crate::config::AppConfig::load`]
//! 内（load 也被测试与临时目录场景调用，隐式全局副作用是惊吓源）。

use std::sync::RwLock;
use std::time::Duration;

use crate::error::{Error, Result};

/// 进程级当前代理（`config.toml` 的 `proxy_url`，已归一化 = 去首尾空白）。
/// `None` = 未配置（环境变量照常生效，直连兜底）。
static PROXY: RwLock<Option<String>> = RwLock::new(None);

/// 连通测试端点：GitHub API 官方**豁免限额计数**的端点（匿名可用、恒返回
/// 200，响应体约 1KB 的限额 JSON），与业务数据完全无关——它只回答「经此
/// 代理能否到达 GitHub」这一个事实。
///
/// 不用 `/zen` 之类的普通端点（D73 ⑦，2026-12-09 用户真机命中）：普通
/// 匿名请求计入 60 次/小时/IP 限额，共享代理出口 IP 的配额常态耗尽，
/// 返回 403 被误报成「代理不可达」——探活的语义边界是代理路径可达性，
/// GitHub 侧限流不是代理的故障。
pub const CONNECTIVITY_PROBE_URL: &str = "https://api.github.com/rate_limit";

/// 校验代理 URL 并返回归一化形式（去首尾空白）。
///
/// 空串（或纯空白）视为「未配置」原样返回空串，调用方据此清除配置；
/// scheme 白名单外的值与无法解析的串一律拒绝——代理格式错误不能静默
/// 接受，否则之后所有出网请求都会以难以理解的方式失败。
///
/// # Errors
/// [`Error::Usage`]：URL 无法解析，或 scheme 不在白名单内（信息中 URL
/// 已经 [`mask_credentials`] 打码，防止内嵌凭据回显）。
pub fn validate(proxy_url: &str) -> Result<String> {
    let trimmed = proxy_url.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let parsed = reqwest::Url::parse(trimmed).map_err(|_| {
        Error::Usage(format!(
            "invalid proxy URL: {} (expected e.g. http://127.0.0.1:7897 or socks5://127.0.0.1:1080)",
            mask_credentials(trimmed)
        ))
    })?;
    match parsed.scheme() {
        "http" | "https" | "socks5" | "socks5h" => Ok(trimmed.to_string()),
        other => Err(Error::Usage(format!(
            "unsupported proxy scheme \"{other}\" in {} (expected http, https, socks5 or socks5h)",
            mask_credentials(trimmed)
        ))),
    }
}

/// 装载进程级代理配置（装载点：CLI 启动、GUI 启动与设置保存）。
///
/// 传 `None` 或空串 = 清除（回到「环境变量 > 直连」的默认路径）。
/// 格式非法时整体拒绝并保持原值不变——调用方（如 GUI 设置保存）依赖
/// 这一原子性做「校验失败即整体回滚」。
///
/// # Errors
/// [`Error::Usage`]：格式非法（[`validate`] 的错误透传）。
pub fn configure(proxy_url: Option<&str>) -> Result<()> {
    let normalized = match proxy_url {
        Some(u) => validate(u)?,
        None => String::new(),
    };
    let mut slot = PROXY
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *slot = (!normalized.is_empty()).then_some(normalized);
    Ok(())
}

/// 当前进程代理配置（已归一化）；`None` = 未配置。
///
/// CLI 展示与 probe 客户端缓存键使用；**展示给用户时须经
/// [`mask_credentials`] 打码**。
pub fn current() -> Option<String> {
    PROXY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// 统一构建 blocking 客户端（全库所有 GitHub / 探测请求的单一出口）。
///
/// 代理已配置时显式 `.proxy()`（reqwest 既定语义：显式代理会关闭环境
/// 变量探测，即「显式配置 > 环境变量」）；未配置时不做任何干预（环境
/// 变量照常生效，与 D71 之前的行为一致）。
///
/// # Errors
/// [`Error::Usage`]：客户端构建失败（极端罕见：TLS 后端初始化失败等）
/// 或已装载的代理串无法转为 reqwest 代理（装载时已校验，此为双保险）。
pub fn blocking_client(timeout: Duration) -> Result<reqwest::blocking::Client> {
    let mut builder = reqwest::blocking::Client::builder().timeout(timeout);
    if let Some(proxy) = current() {
        let p = reqwest::Proxy::all(&proxy)
            .map_err(|e| Error::Usage(format!("invalid proxy URL: {e}")))?;
        builder = builder.proxy(p);
    }
    builder
        .build()
        .map_err(|e| Error::Usage(format!("failed to build the HTTP client: {e}")))
}

/// 打码 URL 中的 userinfo（`user:pass@host` → `***@host`）。
///
/// 纯字符串处理而非 `Url` 解析：错误展示场景里 URL 往往是非法的
/// （正是要报错给用户看的原文），解析不成功也必须完成打码。
/// 无 userinfo 的串原样返回（含 scheme 缺失的形态）。
pub fn mask_credentials(url: &str) -> String {
    let s = url.trim();
    let Some(scheme_end) = s.find("://") else {
        return s.to_string();
    };
    let rest = &s[scheme_end + "://".len()..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let Some(at) = authority.rfind('@') else {
        return s.to_string();
    };
    // `&authority[at..]` 以 '@' 开头，连同 host:port 一并拼回
    format!(
        "{}://***{}{}",
        &s[..scheme_end],
        &authority[at..],
        &rest[authority_end..]
    )
}

/// [`split`] 的表单回填视图（D73）：GUI 据此把存储的代理 URL 还原成
/// 地址 / 用户名 / 密码三个输入框的内容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitProxy {
    /// 不含 userinfo 的基础地址（scheme://host[:port][/path]）。
    pub base: String,
    /// 用户名（已 percent-decode）；无认证时 `None`。
    pub username: Option<String>,
    /// 密码（已 percent-decode）；无认证时 `None`。
    pub password: Option<String>,
}

/// 组合带认证的代理 URL（D73）：`base + username/password` → 存储形态
/// `scheme://user:pass@host`。
///
/// 编码单源是 url crate 的 `set_username` / `set_password`（自动
/// percent-encode）——`#` `/` `@` 等特殊字符密码不经此路径手拼必然破坏
/// URL 解析。
///
/// **认证配置必须完整**（D76）：两个凭据皆 `None` = 未请求认证，返回
/// [`validate`] 归一化结果（原样存储，粘贴的完整 URL 形态不受影响）；
/// 只要请求了认证，用户名与密码就必须都有值、地址也必须非空——只给其一、
/// 给了却留空（`Some("")`）、带凭据而地址为空，一律拒绝而非静默降级。
/// 理由：「需要认证」却缺一半，落盘后每个请求都以 407 失败，且界面状态
/// 自相矛盾（勾选了认证、凭据却是空的）。读取路径（[`split`] / [`validate`]）
/// 不收紧——存量值照常解析与装载，由写入入口的拒绝逼出修正。
///
/// 凭据**不做 trim**（空格可能是合法密码字符，前端输入框负责去 accidental
/// 首尾空白）。
///
/// # Errors
/// [`Error::Usage`]：scheme 非法（[`validate`] 透传）、URL 无法解析，或
/// 认证配置不完整（凭据只给其一或留空 / 带凭据而地址为空）。
pub fn compose(base_url: &str, username: Option<&str>, password: Option<&str>) -> Result<String> {
    let normalized = validate(base_url)?;
    let (user, pass) = match (username, password) {
        // 未请求认证：空地址 = 未配置（返回空串），非空 = 归一化地址原样存储
        (None, None) => return Ok(normalized),
        (Some(user), Some(pass)) => (user, pass),
        _ => {
            return Err(Error::Usage(
                "proxy authentication needs both a username and a password".into(),
            ))
        }
    };
    // 用户名按 trim 后判空（首尾空白必是手误；密码不 trim，空格可能是合法
    // 密码字符）——只用于判空，存入的值保持原样
    if user.trim().is_empty() || pass.is_empty() {
        return Err(Error::Usage(
            "proxy authentication needs both a username and a password".into(),
        ));
    }
    if normalized.is_empty() {
        return Err(Error::Usage(
            "proxy authentication needs a proxy URL".into(),
        ));
    }
    let mut parsed = reqwest::Url::parse(&normalized)
        .map_err(|e| Error::Usage(format!("invalid proxy URL: {e}")))?;
    // set_* 只对 cannot-be-a-base URL 返回 Err；scheme 白名单已保证可携带
    // userinfo，Err 分支按内部 bug 处理
    parsed
        .set_username(user)
        .map_err(|()| Error::Usage("internal bug: proxy URL cannot carry credentials".into()))?;
    parsed
        .set_password(Some(pass))
        .map_err(|()| Error::Usage("internal bug: proxy URL cannot carry credentials".into()))?;
    Ok(parsed.to_string())
}

/// 拆解代理 URL 为表单回填视图（D73）：`http://u:p@h:1` →
/// base=`http://h:1/`、`Some("u")`、`Some("p")`。userinfo 的 percent-encoding
/// 在此解码（与 [`compose`] 互为逆操作）；非 UTF-8 字节按 lossy 处理
/// （存储值出自 compose 的合法编码，此分支只兜手改文件的极端值）。
///
/// # Errors
/// [`Error::Usage`]：空串或无法解析。
pub fn split(proxy_url: &str) -> Result<SplitProxy> {
    let trimmed = proxy_url.trim();
    if trimmed.is_empty() {
        return Err(Error::Usage("empty proxy URL".into()));
    }
    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|_| Error::Usage(format!("invalid proxy URL: {}", mask_credentials(trimmed))))?;
    let raw_user = parsed.username();
    let username = (!raw_user.is_empty()).then(|| {
        percent_encoding::percent_decode_str(raw_user)
            .decode_utf8_lossy()
            .into_owned()
    });
    let password = parsed.password().map(|p| {
        percent_encoding::percent_decode_str(p)
            .decode_utf8_lossy()
            .into_owned()
    });
    let mut base = parsed.clone();
    // 与 set_username 同理：scheme 白名单内的 URL 必可清空 userinfo
    base.set_username("")
        .map_err(|()| Error::Usage("internal bug: proxy URL cannot carry credentials".into()))?;
    base.set_password(None)
        .map_err(|()| Error::Usage("internal bug: proxy URL cannot carry credentials".into()))?;
    Ok(SplitProxy {
        base: base.to_string(),
        username,
        password,
    })
}

/// 连通测试（CLI `remote proxy` 设置后即测、GUI 设置页测试按钮共用）。
///
/// 用**候选代理**（而非进程当前配置）请求 [`CONNECTIVITY_PROBE_URL`]，
/// 成功返回耗时毫秒——先测后存的设计让「填好了还没保存」的表单值也能测；
/// `None` 或空白 = 按默认路径（环境变量/直连）测。
///
/// # Errors
/// [`Error::Usage`]：候选 URL 格式非法（不发请求，[`validate`] 透传），
/// 或请求失败/非 2xx（信息拼接 reqwest 完整错误链，含代理连接失败的具体
/// 原因——现象给足，出路由调用方按场景给出）。
pub fn check_connectivity(proxy: Option<&str>, timeout: Duration) -> Result<u128> {
    let mut builder = reqwest::blocking::Client::builder().timeout(timeout);
    if let Some(candidate) = proxy.map(str::trim).filter(|s| !s.is_empty()) {
        let normalized = validate(candidate)?;
        let p = reqwest::Proxy::all(&normalized)
            .map_err(|e| Error::Usage(format!("invalid proxy URL: {e}")))?;
        builder = builder.proxy(p);
    }
    let client = builder
        .build()
        .map_err(|e| Error::Usage(format!("failed to build the HTTP client: {e}")))?;
    let start = std::time::Instant::now();
    client
        .get(CONNECTIVITY_PROBE_URL)
        // GitHub API 无 User-Agent 直接拒绝（4xx），与 github.rs 各请求同约定
        .header("User-Agent", "Makara")
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| {
            Error::Usage(format!(
                "cannot reach {CONNECTIVITY_PROBE_URL}: {}",
                error_chain(&e)
            ))
        })?;
    Ok(start.elapsed().as_millis())
}

/// 把错误与其 source 链平铺成一行（reqwest 顶层 Display 只说"发送失败"，
/// 代理连不通的具体原因在 source 里，必须拼出来才有诊断价值）。
fn error_chain(e: &(impl std::error::Error + ?Sized)) -> String {
    let mut msg = e.to_string();
    let mut src = std::error::Error::source(e);
    while let Some(err) = src {
        msg.push_str(": ");
        msg.push_str(&err.to_string());
        src = err.source();
    }
    msg
}

#[cfg(test)]
mod tests {
    //! 纯逻辑矩阵：校验、打码、装载原子性。不发任何真实网络请求。
    use std::sync::{Mutex, MutexGuard};

    use super::*;

    /// 配置是进程级全局：改状态的用例串行持锁，结束后复位，
    /// 避免与并行用例（以及探测工厂）互相踩踏。
    static STATE_LOCK: Mutex<()> = Mutex::new(());

    fn lock() -> MutexGuard<'static, ()> {
        STATE_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn validate_accepts_supported_schemes_and_trims() {
        assert_eq!(
            validate(" http://127.0.0.1:7897 ").unwrap(),
            "http://127.0.0.1:7897"
        );
        assert_eq!(
            validate("https://proxy.example.com").unwrap(),
            "https://proxy.example.com"
        );
        assert_eq!(
            validate("socks5://127.0.0.1:1080").unwrap(),
            "socks5://127.0.0.1:1080"
        );
        // socks5h = 域名解析也走代理，reqwest 原生支持
        assert_eq!(
            validate("socks5h://127.0.0.1:1080").unwrap(),
            "socks5h://127.0.0.1:1080"
        );
        // 带 userinfo 的合法形态原样保留（展示层负责打码）
        assert_eq!(
            validate("http://user:pass@10.0.0.1:8080").unwrap(),
            "http://user:pass@10.0.0.1:8080"
        );
    }

    #[test]
    fn validate_empty_means_unset() {
        assert_eq!(validate("").unwrap(), "");
        assert_eq!(validate("   ").unwrap(), "");
    }

    #[test]
    fn validate_rejects_unsupported_scheme_and_garbage() {
        let err = validate("ftp://127.0.0.1:21").unwrap_err().to_string();
        assert!(
            err.contains("unsupported proxy scheme \"ftp\""),
            "got: {err}"
        );
        // 非法串报错里打码 userinfo（rfind('@') 取最后一个 @，userinfo
        // 整段折叠为 ***）
        let err = validate("http://user:secret@@bad host")
            .unwrap_err()
            .to_string();
        assert!(err.contains("***@bad host"), "got: {err}");
        assert!(!err.contains("secret"), "got: {err}");
        let err = validate("not a proxy").unwrap_err().to_string();
        assert!(err.contains("invalid proxy URL"), "got: {err}");
    }

    #[test]
    fn mask_credentials_redacts_userinfo_only() {
        assert_eq!(
            mask_credentials("http://user:pass@10.0.0.1:8080"),
            "http://***@10.0.0.1:8080"
        );
        // 只有用户名没有密码也打码（userinfo 整段视为敏感）
        assert_eq!(
            mask_credentials("http://user@10.0.0.1:8080"),
            "http://***@10.0.0.1:8080"
        );
        // 无 userinfo 原样返回
        assert_eq!(
            mask_credentials("http://127.0.0.1:7897"),
            "http://127.0.0.1:7897"
        );
        // 非法串（解析必败的形态）也要能打码
        assert_eq!(mask_credentials("http://u:p@@bad"), "http://***@bad");
        assert_eq!(mask_credentials("nonsense"), "nonsense");
        // path/query 不受影响
        assert_eq!(
            mask_credentials("http://u:p@h:1/a/b?c=d"),
            "http://***@h:1/a/b?c=d"
        );
    }

    #[test]
    fn compose_without_credentials_keeps_base() {
        // 未请求认证 = 原样（validate 归一化），粘贴的完整 URL 不被改写
        assert_eq!(
            compose("http://127.0.0.1:7897", None, None).unwrap(),
            "http://127.0.0.1:7897"
        );
        // 空地址 + 无认证 = 未配置（空串）
        assert_eq!(compose("", None, None).unwrap(), "");
        // 非法 scheme 拒绝（validate 透传）
        assert!(compose("ftp://h", Some("u"), Some("p")).is_err());
    }

    #[test]
    fn compose_rejects_incomplete_authentication() {
        // D76：认证配置必须完整——只给其一、给了却留空，都是残缺配置，
        // 拒绝而非静默降级为「无认证」
        let incomplete = [
            compose("http://10.0.0.1:8080", Some("bob"), None),
            compose("http://10.0.0.1:8080", None, Some("s3cret")),
            compose("http://10.0.0.1:8080", Some("bob"), Some("")),
            compose("http://10.0.0.1:8080", Some(""), Some("s3cret")),
            compose("http://10.0.0.1:8080", Some(""), Some("")),
            compose("http://10.0.0.1:8080", Some("  "), Some("s3cret")),
        ];
        for res in incomplete {
            let err = res.expect_err("残缺凭据必须被拒绝").to_string();
            assert!(
                err.contains("needs both a username and a password"),
                "got: {err}"
            );
            // 错误信息不得回显凭据
            assert!(!err.contains("s3cret"), "got: {err}");
        }

        // 带凭据而地址为空 / 纯空白：认证无处可挂，同样拒绝（不得静默丢弃凭据）
        for base in ["", "   "] {
            let err = compose(base, Some("bob"), Some("s3cret"))
                .expect_err("空地址必须被拒绝")
                .to_string();
            assert!(err.contains("needs a proxy URL"), "got: {err}");
        }
    }

    #[test]
    fn compose_split_roundtrip_including_special_chars() {
        // 特殊字符密码（# / @ : 空格 中文）——手拼 URL 必坏，组合必须安全
        let tricky = "p#/@: ss@中";
        let stored = compose("http://10.0.0.1:8080", Some("user"), Some(tricky)).unwrap();
        assert!(
            !stored.contains(tricky),
            "编码后不得含明文特殊字符: {stored}"
        );
        assert!(stored.contains('@'), "存储形态应含 userinfo: {stored}");
        let view = split(&stored).unwrap();
        assert_eq!(view.base, "http://10.0.0.1:8080/");
        assert_eq!(view.username.as_deref(), Some("user"));
        assert_eq!(view.password.as_deref(), Some(tricky));
    }

    #[test]
    fn split_reads_legacy_username_only_and_plain() {
        // 存量「仅用户名」存储形态（D76 之前 compose 允许产出）：读取路径
        // 不收紧，照常拆解回填，缺项由界面标出
        let view = split("socks5://bob@127.0.0.1:1080").unwrap();
        assert_eq!(view.username.as_deref(), Some("bob"));
        assert_eq!(view.password, None);

        // 无认证 URL：base 剥离 + 双 None
        let view = split("http://127.0.0.1:7897").unwrap();
        assert_eq!(view.base, "http://127.0.0.1:7897/");
        assert_eq!(view.username, None);
        assert_eq!(view.password, None);

        // 用户粘贴的带凭据完整 URL 同样可拆（写入契约：未勾选认证时原样存储）
        let view = split("http://alice:s3cret@10.0.0.1:8080").unwrap();
        assert_eq!(view.base, "http://10.0.0.1:8080/");
        assert_eq!(view.username.as_deref(), Some("alice"));
        assert_eq!(view.password.as_deref(), Some("s3cret"));

        // 空串 / 非法串拒绝
        assert!(split("").is_err());
        assert!(split("nonsense").is_err());
    }

    #[test]
    fn configure_roundtrip_and_clear() {
        let _g = lock();
        configure(None).unwrap();
        assert_eq!(current(), None);

        configure(Some(" http://127.0.0.1:7897 ")).unwrap();
        assert_eq!(current(), Some("http://127.0.0.1:7897".to_string()));

        // 空串 = 清除
        configure(Some("  ")).unwrap();
        assert_eq!(current(), None);

        // 非法值整体拒绝且保持原值（原子性：调用方据此回滚）
        configure(Some("socks5://127.0.0.1:1080")).unwrap();
        assert!(configure(Some("ftp://x")).is_err());
        assert_eq!(current(), Some("socks5://127.0.0.1:1080".to_string()));

        configure(None).unwrap();
        assert_eq!(current(), None);
    }

    #[test]
    fn blocking_client_builds_with_and_without_proxy() {
        let _g = lock();
        // 未配置：照常构建（行为与 D71 之前一致）
        configure(None).unwrap();
        blocking_client(Duration::from_secs(5)).unwrap();
        // 已配置：仅验证构建成功（不发起连接），坏值在装载层已拦截
        configure(Some("socks5://127.0.0.1:1080")).unwrap();
        blocking_client(Duration::from_secs(5)).unwrap();
        configure(None).unwrap();
    }

    #[test]
    fn check_connectivity_rejects_bad_proxy_before_any_network() {
        // 格式校验先于发请求：非法候选值立即报错，不触网
        let err = check_connectivity(Some("ftp://127.0.0.1:21"), Duration::from_secs(1))
            .unwrap_err()
            .to_string();
        assert!(err.contains("unsupported proxy scheme"), "got: {err}");
    }
}
