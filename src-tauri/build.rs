// [INPUT]: 目标平台、macOS Objective-C 原生/身份凭据桥、Tauri 配置与 custom-protocol 前端构建产物（../dist/{index,browser}.html vs ../src/**/*.{ts,tsx,css,yaml}）。
// [OUTPUT]: 仅 macOS 编译链接系统桥；Linux/Windows 使用 Rust 平台边界；custom-protocol 构建前强制核验 dist/ 新鲜度防止陈旧前端打包（支持 CARGO_LOCAL_SKIP_DIST_FRESHNESS=1 紧急逃生阀）。
// [POS]: 原生宿主的构建边界。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

fn is_watched_frontend_source(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    ext.eq_ignore_ascii_case("ts")
        || ext.eq_ignore_ascii_case("tsx")
        || ext.eq_ignore_ascii_case("css")
        || ext.eq_ignore_ascii_case("yaml")
}

fn max_source_mtime(dir: &Path, best: &mut Option<(SystemTime, PathBuf)>) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("无法遍历前端源码目录 {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("读取目录项失败 {}: {e}", dir.display()))?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("读取元数据失败 {}: {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            max_source_mtime(&path, best)?;
        } else if meta.is_file() && is_watched_frontend_source(&path) {
            let modified = meta
                .modified()
                .map_err(|e| format!("读取修改时间失败 {}: {e}", path.display()))?;
            if best.as_ref().is_none_or(|(prev, _)| modified > *prev) {
                *best = Some((modified, path));
            }
        }
    }
    Ok(())
}

fn check_dist_freshness() {
    if std::env::var_os("CARGO_FEATURE_CUSTOM_PROTOCOL").is_none() {
        return;
    }
    println!("cargo:rerun-if-env-changed=CARGO_LOCAL_SKIP_DIST_FRESHNESS");
    println!("cargo:rerun-if-changed=../dist/index.html");
    println!("cargo:rerun-if-changed=../dist/browser.html");
    // 绝不对 ../src 发递归 cargo:rerun-if-changed，避免拖慢日常增量编译。
    if std::env::var("CARGO_LOCAL_SKIP_DIST_FRESHNESS")
        .ok()
        .as_deref()
        == Some("1")
    {
        return;
    }

    let manifest_dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| ".".into()),
    );
    let dist_targets = [
        manifest_dir.join("../dist/index.html"),
        manifest_dir.join("../dist/browser.html"),
    ];
    let mut dist_mtimes: Vec<(&Path, SystemTime)> = Vec::with_capacity(dist_targets.len());
    for target in &dist_targets {
        let meta = fs::metadata(target).unwrap_or_else(|e| {
            panic!(
                "缺少前端构建产物 {} ({e})；先运行 bun run build 再编译 custom-protocol（紧急测试可设置 CARGO_LOCAL_SKIP_DIST_FRESHNESS=1）。",
                target.display()
            )
        });
        if !meta.is_file() {
            panic!(
                "前端构建产物不是常规文件 {}；先运行 bun run build 再编译 custom-protocol（紧急测试可设置 CARGO_LOCAL_SKIP_DIST_FRESHNESS=1）。",
                target.display()
            );
        }
        let mtime = meta.modified().unwrap_or_else(|e| {
            panic!(
                "无法读取 {} 修改时间 ({e})；先运行 bun run build 再编译 custom-protocol。",
                target.display()
            )
        });
        dist_mtimes.push((target.as_path(), mtime));
    }

    let src_dir = manifest_dir.join("../src");
    if !src_dir.is_dir() {
        return;
    }
    let mut newest_src: Option<(SystemTime, PathBuf)> = None;
    if let Err(err) = max_source_mtime(&src_dir, &mut newest_src) {
        panic!(
            "检查 ../src 新鲜度失败 ({err})；先运行 bun run build 再编译 custom-protocol。"
        );
    }
    if let Some((max_src_mtime, ref newest_path)) = newest_src {
        for (dist_path, dist_mtime) in dist_mtimes {
            if dist_mtime < max_src_mtime {
                panic!(
                    "检测到陈旧前端产物：{} 早于源码 {}；先运行 bun run build 再编译 custom-protocol（紧急测试可设置 CARGO_LOCAL_SKIP_DIST_FRESHNESS=1）。",
                    dist_path.display(),
                    newest_path.display()
                );
            }
        }
    }
}

fn main() {
    check_dist_freshness();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("native/Clipboard.m")
            .file("native/Cleanup.m")
            .file("native/Keychain.m")
            .file("native/Identity.m")
            .file("native/System.m")
            .file("native/Browser.m")
            .flag("-fobjc-arc")
            .compile("selection");
        for framework in [
            "AppKit",
            "UniformTypeIdentifiers",
            "ApplicationServices",
            "Security",
            "LocalAuthentication",
            "CoreLocation",
            "SystemConfiguration",
            "CoreServices",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        println!("cargo:rerun-if-changed=native/Clipboard.m");
        println!("cargo:rerun-if-changed=native/Cleanup.m");
        println!("cargo:rerun-if-changed=native/Keychain.m");
        println!("cargo:rerun-if-changed=native/Identity.m");
        println!("cargo:rerun-if-changed=native/System.m");
        println!("cargo:rerun-if-changed=native/Browser.m");
    }
    tauri_build::build();
}
