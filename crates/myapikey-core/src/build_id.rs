//! 构建指纹：识别「运行中的二进制是否为上次记录过的同一构建」。
//!
//! 用途：钥匙串授权引导（GUI 解锁页面板 D57、CLI 控制台预告 D67）——
//! ad-hoc 签名下每次重新构建都是新二进制身份，首次访问钥匙串条目会弹
//! 授权窗（D56/D57 治理的残余弹窗面）。指纹不一致 = 新构建 = 需要向
//! 用户预告授权弹窗并建议点「始终允许」；提示过一次后不再打扰，直到
//! 下次构建。
//!
//! 指纹 = 可执行文件的 `(字节数, 修改时刻)`：重建必然改变二者之一，
//! 而无需引入哈希依赖（语义上「识别新构建」用元数据足够，误报的
//! 代价只是多显示一次提示条，无功能影响）。
//!
//! 两种消费方式，区别在于「何时算提示过」：
//! - **一步式** [`is_new_build`]：判断的同时记录。CLI 用——提示紧挨着
//!   钥匙串读取打印，打印即消费。
//! - **两步式** [`is_unseen_build`] + [`mark_build_seen`]：GUI 用（D79）。
//!   引导面板只在解锁页渲染，启动可能落在初始化页；检测时若就记录，
//!   首次打开不是解锁页的新构建会永远提示不到。所以检测不写，面板
//!   实际显示后再登记。

use std::path::Path;

/// 指纹记录文件（放应用 config 目录，内容两行：字节数 + Unix 秒）。
const BUILD_ID_FILE: &str = "build-id.txt";

/// 当前可执行文件的指纹 `(字节数, 修改时刻)`；元数据读取失败为 `None`。
fn fingerprint(exe: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(exe).ok()?;
    let secs = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Some((meta.len(), secs))
}

/// 指纹与记录是否不一致。记录缺失或格式不符（首次 / 损坏）同样视为
/// 不一致——交给调用方走「新构建」分支。
fn differs(record: &Path, fp: (u64, u64)) -> bool {
    let Ok(prev) = std::fs::read_to_string(record) else {
        return true;
    };
    let mut lines = prev.lines();
    !(lines.next() == Some(&fp.0.to_string()) && lines.next() == Some(&fp.1.to_string()))
}

/// 把指纹写回记录。写回失败静默：下次会再次提示一次（代价可忽略），
/// 不值得为它失败。
fn store(record: &Path, fp: (u64, u64)) {
    let _ = std::fs::write(record, format!("{}\n{}\n", fp.0, fp.1));
}

/// 一步式（CLI，D67）：判断当前可执行文件是否为上次记录过的同一构建
/// （首次运行恒为「新构建」）。新构建时写回当前指纹并返回 `true`；
/// 同一构建返回 `false`。调用方须在**打印提示的同时**调用——检测即消费。
///
/// GUI 不用这个入口：引导面板只在解锁页渲染，请走两步式的
/// [`is_unseen_build`] + [`mark_build_seen`]（D79）。
///
/// `config_dir`：状态文件目录（须已存在）；`exe`：当前可执行文件路径
/// （调用方用 `std::env::current_exe()` 取得，测试可注入任意文件）。
///
/// 降级策略：元数据读取失败一律返回 `false` 且不写记录——引导提示是
/// 锦上添花，绝不因它失败或打扰用户。
pub fn is_new_build(config_dir: &Path, exe: &Path) -> bool {
    consume(config_dir, BUILD_ID_FILE, exe)
}

/// [`is_new_build`] 的独立记录文件版本（D67：CLI 用 `build-id-cli.txt`，
/// 与 GUI 的 [`BUILD_ID_FILE`] 互不干扰——CLI 与 GUI 是两个二进制，各自
/// 独立触发钥匙串弹窗、各自需要一次引导，共享一份记录会互相消费状态，
/// CLI 先跑会把 GUI 的预告吃掉）。
pub fn is_new_build_for(config_dir: &Path, record_name: &str, exe: &Path) -> bool {
    consume(config_dir, record_name, exe)
}

/// 一步式的实现：指纹与记录不一致时写回并报告新构建。
fn consume(config_dir: &Path, record_name: &str, exe: &Path) -> bool {
    let Some(fp) = fingerprint(exe) else {
        return false;
    };
    let record = config_dir.join(record_name);
    if !differs(&record, fp) {
        return false;
    }
    store(&record, fp);
    true
}

/// 两步式第一步（GUI，D79）：当前构建是否尚未提示过。**只判断不记录**，
/// 可重复调用；引导面板实际显示后由调用方用 [`mark_build_seen`] 登记。
/// 记录缺失或格式不符同样返回 `true`（视为未提示过）。
///
/// 降级同 [`is_new_build`]：元数据读取失败返回 `false`，且不写记录。
pub fn is_unseen_build(config_dir: &Path, exe: &Path) -> bool {
    fingerprint(exe).is_some_and(|fp| differs(&config_dir.join(BUILD_ID_FILE), fp))
}

/// 两步式第二步（GUI，D79）：把当前构建登记为「已提示」，之后
/// [`is_unseen_build`] / [`is_new_build`] 对同一构建都返回 `false`。
///
/// 幂等：解锁页因语言切换等重复渲染而重复调用是安全的。元数据读取
/// 失败时不写任何东西（下次仍会提示）。
pub fn mark_build_seen(config_dir: &Path, exe: &Path) {
    if let Some(fp) = fingerprint(exe) {
        store(&config_dir.join(BUILD_ID_FILE), fp);
    }
}

#[cfg(test)]
mod tests {
    //! 纯逻辑测试：注入临时目录与任意文件，不碰真实可执行文件。

    use super::*;

    /// 建一个本测试独占的临时目录（并行测试互不干扰）。
    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mak-buildid-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or_default(|d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 同一文件第二次查询应返回 false（指纹已记录）；文件变化后应返回
    /// true（识别为新构建）。
    #[test]
    fn fingerprint_stable_until_file_changes() {
        let dir = temp_dir("stable");
        let exe = dir.join("fake-exe");
        std::fs::write(&exe, b"binary-v1").unwrap();

        assert!(is_new_build(&dir, &exe), "首次应为新构建");
        assert!(!is_new_build(&dir, &exe), "同一构建第二次查询不应提示");

        // 重建：内容变化带动 mtime/size 变化
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&exe, b"binary-v2-with-different-size").unwrap();
        assert!(is_new_build(&dir, &exe), "文件变化应识别为新构建");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// exe 不存在（读取失败）应降级为 false，不 panic 也不写记录——
    /// 一步式与两步式的每个入口都如此。
    #[test]
    fn missing_exe_degrades_to_false() {
        let dir = temp_dir("miss");
        let exe = dir.join("no-such-exe");
        assert!(!is_new_build(&dir, &exe));
        assert!(!is_unseen_build(&dir, &exe));
        mark_build_seen(&dir, &exe);
        assert!(!dir.join(BUILD_ID_FILE).exists(), "失败路径不应写记录");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GUI 两步式：检测不消耗「新构建」标记——首次打开落在初始化页
    /// （只检测、面板没渲染）之后，同一构建的后续启动仍是新构建；直到
    /// 解锁页显示面板并登记，才算提示过（D79）。
    #[test]
    fn peek_does_not_consume_until_marked_seen() {
        let dir = temp_dir("peek");
        let exe = dir.join("fake-exe");
        std::fs::write(&exe, b"binary-v1").unwrap();

        // 启动两次都落在初始化页：每次检测都是新构建，且始终没有记录
        assert!(is_unseen_build(&dir, &exe), "首次打开应为新构建");
        assert!(is_unseen_build(&dir, &exe), "未登记时第二次启动仍是新构建");
        assert!(
            !dir.join(BUILD_ID_FILE).exists(),
            "只检测不登记：初始化页不应消耗标记"
        );

        // 解锁页显示了面板 → 登记
        mark_build_seen(&dir, &exe);
        assert!(!is_unseen_build(&dir, &exe), "登记后同构建不再提示");
        assert!(
            !is_new_build(&dir, &exe),
            "一步式入口读到同一条记录，两个入口对同构建的判断一致"
        );

        // 重建后重新视为新构建
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&exe, b"binary-v2-with-different-size").unwrap();
        assert!(is_unseen_build(&dir, &exe), "文件变化应识别为新构建");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 登记可重复调用（解锁页因语言切换等重复渲染）：结果幂等。
    #[test]
    fn marking_twice_is_idempotent() {
        let dir = temp_dir("idem");
        let exe = dir.join("fake-exe");
        std::fs::write(&exe, b"binary-v1").unwrap();

        mark_build_seen(&dir, &exe);
        let first = std::fs::read_to_string(dir.join(BUILD_ID_FILE)).unwrap();
        mark_build_seen(&dir, &exe);
        assert_eq!(
            first,
            std::fs::read_to_string(dir.join(BUILD_ID_FILE)).unwrap(),
            "重复登记不应改变记录内容"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
