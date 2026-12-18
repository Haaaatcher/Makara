//! 非敏感配置（`config.toml`）。
//!
//! 只放设备本地的行为开关与状态，**任何敏感信息（解锁密码、api_key）都不许进本文件**。
//! 与 vault 不同，本文件是明文 TOML、不随 git 仓库同步——
//! 每台设备有自己的偏好（例如墓碑保留期）是合理的。

use crate::error::{Error, Result};
use crate::paths::AppDirs;
use serde::{Deserialize, Serialize};

/// 应用配置。
///
/// 兼容性约定（D72）：**不使用 `deny_unknown_fields`**——双二进制（CLI/GUI）
/// 版本可能错位（新版本写入新字段后，旧版解析即失败并触发 `.bad` 备份 +
/// 默认值重置，绑定状态看似丢失），未知字段静默容忍的代价远小于那次破坏；
/// 字段新增时旧文件缺字段由容器级 `default` 补齐。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// 删除墓碑的保留天数。
    ///
    /// 墓碑在合并时被清理的条件是 `deleted_at` 距今超过该天数。
    /// 默认 30 天：足以覆盖“一台设备一个月没开机”的常见场景；
    /// 设置过短会让长期离线设备上的已删记录复活（设计权衡见 docs/design.md §5.3）。
    pub tombstone_days: u32,

    /// 保存记录后是否自动尝试 push（失败只提示不阻塞）。
    ///
    /// 关闭后仅在本机 commit，跨设备同步完全依赖手动 `mak sync`。
    pub auto_push: bool,

    /// 空闲自动锁定分钟数（软锁：销毁内存中的解锁状态；D32 起同时是
    /// 记住副本的唯一时长来源——副本滚动续期至此刻 + N 分钟，0 = 永不
    /// 锁定，副本不过期）。
    ///
    /// 锁定后回到解锁页，需要重新输入解锁密码。
    pub auto_lock_minutes: u32,

    /// 文件日志级别（2026-11-05 用户需求：错误详情落日志而非悬停/弹窗）。
    /// `off` / `error` / `info` / `debug`，默认 `info`；GUI 设置页可控，
    /// 变更即时生效。文件位于 `<config_dir>/logs/`，按天分文件保留 7 天。
    #[serde(default = "default_log_level")]
    pub log_level: String,

    /// 最近一次成功同步的时间（RFC 3339，本机展示用，非精确账本）。
    pub last_sync_at: Option<String>,

    /// 与远端内容一致的最后 blob sha（D25 同步的 CAS 凭据）。
    ///
    /// 成功拉取或上传后更新；`None` = 从未以 D25 语义同步过（首次
    /// 迁移窗口：下一次 sync 会做一次保险 LWW 合并建立基线）。
    pub last_sync_sha: Option<String>,

    /// 本地有未推送的修改（status 的 ahead 语义）。
    ///
    /// 保存置位；上传成功清除。不用内容哈希而用显式标志：避免为
    /// 对比引入哈希依赖，且跨重启语义明确。
    pub push_pending: bool,

    /// 绑定的同步 gist：值为 secret gist 的 id（D74）。输入接受 gist id
    /// 或 `gist.github.com` URL，统一归一为 id（解析见
    /// [`crate::remote::parse_binding`]）；字段名沿用 D25 时期的历史命名。
    ///
    /// 存 id 而非完整 URL：Gist API 只按 id 定位，URL 里的用户名段不参与
    /// 寻址，存 id 可避免把可变的展示信息写进绑定。
    pub remote_repo: Option<String>,

    /// 网络代理 URL（D71，2026-11-27）：全部出网流量走此代理。
    ///
    /// 支持 `http` / `https` / `socks5` / `socks5h`，由
    /// [`crate::net::validate`] 在装载入口校验（这里不做格式约束，容忍
    /// 手改文件出现非法值——非法值在 `net::configure` 处拒绝并保持原样，
    /// 回退为「环境变量 > 直连」的默认路径）。
    /// `None` = 未配置（`HTTP(S)_PROXY` 等环境变量照常生效）。
    /// 设备本地网络属性，不随同步走。
    pub proxy_url: Option<String>,
}

/// [`AppConfig::log_level`] 的默认值（serde default 与 Default 双用）。
fn default_log_level() -> String {
    "info".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            tombstone_days: 30,
            auto_push: true,
            auto_lock_minutes: 10,
            log_level: default_log_level(),
            last_sync_at: None,
            last_sync_sha: None,
            push_pending: false,
            remote_repo: None,
            proxy_url: None,
        }
    }
}

impl AppConfig {
    /// 从 `config.toml` 加载；文件不存在时返回默认值（首次运行前调用是合法场景）。
    ///
    /// # Errors
    /// - [`Error::Io`]：文件存在但读取失败；
    /// - [`Error::Serde`]：TOML 内容非法。损坏时直接报错而不是静默重置——
    ///   用户改过配置，静默丢配置比报错更糟。
    pub fn load(dirs: &AppDirs) -> Result<Self> {
        if !dirs.config_path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(&dirs.config_path)?;
        toml::from_str(&raw).map_err(|e| {
            // 解析失败留档（config.toml.bad）：调用方随后任何 save 都会
            // 以默认值覆盖本文件，没有这份副本用户配置就真丢了
            // （2026-10-31 升级丢绑定事故的防丢加固）
            let bak = dirs.config_path.with_extension("toml.bad");
            let _ = std::fs::copy(&dirs.config_path, &bak);
            crate::log::error(
                "config",
                &format!("config.toml parse failed; saved a copy to config.toml.bad: {e}"),
            );
            Error::Serde(format!("failed to parse config.toml: {e}"))
        })
    }

    /// 写回 `config.toml`（原子写：先写临时文件再改名，避免半截文件）。
    ///
    /// D73 起代理凭据（低敏本机网络凭据）可进本文件，写入统一收紧 0600
    /// （unix 门控；与 github-credentials.json 的文件化先例同理由，D56）。
    /// 存量文件随下一次保存自动收紧。
    ///
    /// # Errors
    /// - [`Error::Serde`] / [`Error::Io`]：序列化或写盘失败。
    pub fn save(&self, dirs: &AppDirs) -> Result<()> {
        let raw = toml::to_string_pretty(self)
            .map_err(|e| Error::Serde(format!("failed to serialize config.toml: {e}")))?;
        let tmp = dirs.config_path.with_extension("toml.tmp");
        std::fs::write(&tmp, raw)?;
        // rename 前收紧临时文件权限（unix）：让 0600 与内容同帧生效，不留
        // "宽权限内容已就位"的窗口。设权限失败不阻塞保存（权限是加固项
        // 而非功能项，文件本就位于用户私有数据目录）
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        // 直接 rename 原子覆盖（Windows MoveFileExW REPLACE_EXISTING）——
        // 先删后改名会留下"旧已删新未到"的窗口（2026-10-31 审查修复，
        // 与 atomic_write_vault 同模式）
        std::fs::rename(&tmp, &dirs.config_path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_roundtrip_and_missing_file() {
        let tmp = std::env::temp_dir().join(format!("mak-cfg-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(&tmp).expect("创建临时目录失败");
        let dirs = AppDirs {
            config_dir: tmp.clone(),
            repo_dir: tmp.join("repo"),
            vault_path: tmp.join("repo/vault.mkv"),
            config_path: tmp.join("config.toml"),
            check_cache_path: tmp.join("check_cache.json"),
            lock_path: tmp.join("vault.lock"),
            from_env: false,
        };

        // 文件不存在 → 默认值
        let cfg = AppConfig::load(&dirs).expect("加载失败");
        assert_eq!(cfg.tombstone_days, 30);
        assert!(cfg.auto_push);

        // 保存后回读一致
        let mut cfg = cfg;
        cfg.tombstone_days = 7;
        cfg.last_sync_at = Some("2026-10-23T00:00:00Z".into());
        cfg.save(&dirs).expect("保存失败");
        let back = AppConfig::load(&dirs).expect("回读失败");
        assert_eq!(back.tombstone_days, 7);
        assert_eq!(back.last_sync_at.as_deref(), Some("2026-10-23T00:00:00Z"));
    }

    /// 旧版 config（含 `default_repo_name` 字段——D74 起字段已删）加载
    /// 后静默容忍（D72 未知字段容忍的回归锁）。
    #[test]
    fn legacy_config_with_removed_field_still_loads() {
        let toml_src = "tombstone_days = 30\nauto_push = true\nauto_lock_minutes = 10\ndefault_repo_name = \"makara-vault\"\n";
        let cfg: AppConfig = toml::from_str(toml_src).expect("含已删字段的旧格式解析失败");
        assert_eq!(cfg.tombstone_days, 30);
        assert_eq!(cfg.remote_repo, None);
    }

    /// D71：`proxy_url` 保存回读 roundtrip；旧文件无该字段时补默认 None。
    #[test]
    fn proxy_url_roundtrip_and_legacy_default() {
        // 旧文件（无 proxy_url）→ None
        let cfg: AppConfig =
            toml::from_str("tombstone_days = 30\nauto_push = true\nauto_lock_minutes = 10\n")
                .expect("旧格式解析失败");
        assert_eq!(cfg.proxy_url, None);

        // 写入后回读一致
        let cfg: AppConfig = toml::from_str(
            "tombstone_days = 30\nauto_push = true\nauto_lock_minutes = 10\nproxy_url = \"http://127.0.0.1:7897\"\n",
        )
        .expect("解析失败");
        assert_eq!(cfg.proxy_url.as_deref(), Some("http://127.0.0.1:7897"));
    }

    /// D72：未知字段容忍——新版写入新字段后，旧版二进制不得解析失败
    /// （否则触发 `.bad` 备份 + 默认值重置，绑定状态看似丢失）。
    #[test]
    fn unknown_field_is_tolerated() {
        let toml_src = "tombstone_days = 30\nauto_push = true\nauto_lock_minutes = 10\nsome_future_field = \"whatever\"\n";
        let cfg: AppConfig = toml::from_str(toml_src).expect("未知字段不得导致解析失败");
        assert_eq!(cfg.tombstone_days, 30);
    }

    /// D73：保存后权限 0600（代理凭据可进本文件；与 github-credentials.json
    /// 的文件化加固同款，unix 门控）。
    #[cfg(unix)]
    #[test]
    fn save_tightens_permissions_to_0600() {
        use std::os::unix::fs::PermissionsExt;
        let tmp =
            std::env::temp_dir().join(format!("mak-cfg-perm-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(&tmp).expect("创建临时目录失败");
        let dirs = AppDirs {
            config_dir: tmp.clone(),
            repo_dir: tmp.join("repo"),
            vault_path: tmp.join("repo/vault.mkv"),
            config_path: tmp.join("config.toml"),
            check_cache_path: tmp.join("check_cache.json"),
            lock_path: tmp.join("vault.lock"),
            from_env: false,
        };
        AppConfig::default().save(&dirs).expect("保存失败");
        let mode = std::fs::metadata(&dirs.config_path)
            .expect("配置文件应存在")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "config.toml 必须是 0600");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
