// [INPUT]: 白名单身份源、SQLite 账号目录、Zstandard/旧 gzip 与认证加密流。
// [OUTPUT]: 不可变归档代次、零磁盘解包流式认证校验（`verify_archive_stream` `Zeroizing` + 64 MiB `top_data_files` 内存上限 / `save_verified`）与有界解包区、`pending_device_id` 复用、单次扫描指纹复用、逐源脱敏暂存进度与压缩落盘进度；实时工作区快照跳过瞬态 .claude/debug/latest 链接与瞬态锁/临时文件并容忍瞬态缓存文件消失与 Windows 短暂共享冲突，归档解包与恢复遍历仍严格拒绝链接；首身份或受控养号转正复用浏览器编号，转正时旧 CLI 归档不消费草稿。
// [POS]: 保险库的数据格式与资源边界，与 store 的工作区切换事务分离，旧 gzip 归档保持可读，认证尾部仍完整验收。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use super::{
    archive_limits::{self, Limits},
    codec, compression,
    database::Record,
    private,
    store::{problem, Store},
    Policy,
};
use crate::{
    cleaner::identity::{self, Source},
    progress::Reporter,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, BufWriter, Write},
    path::{Component, Path, PathBuf},
};
use zeroize::Zeroizing;
#[derive(Serialize, Deserialize)]
pub(super) struct Manifest {
    pub(super) version: u32,
    pub(super) id: String,
    pub(super) home: PathBuf,
    pub(super) platform: String,
    pub(super) policy: Policy,
    pub(super) sources: Vec<Source>,
    pub(super) credentials: Vec<serde_json::Value>,
    pub(super) fingerprints: Vec<Vec<u8>>,
    #[serde(default)]
    pub(super) account_key: Option<String>,
}
pub(super) struct Stage {
    pub(super) path: PathBuf,
    pub(super) manifest: Manifest,
}
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = crate::cleaner::file_io::remove_dir_all_retry(&self.path);
    }
}
fn is_transient_claude_debug_latest_link(debug_pointer: Option<&Path>, path: &Path) -> bool {
    debug_pointer == Some(path)
        && fs::symlink_metadata(path).is_ok_and(|metadata| {
            metadata.file_type().is_symlink() || crate::cleaner::linked(&metadata)
        })
}
pub(super) fn walk(
    path: &Path,
    base: &Path,
    visit: &mut impl FnMut(&Path, &Path, bool) -> Result<(), String>,
) -> Result<(), String> {
    walk_inner(path, base, None, visit)
}
pub(super) fn walk_workspace(
    path: &Path,
    base: &Path,
    debug_pointer: &Path,
    visit: &mut impl FnMut(&Path, &Path, bool) -> Result<(), String>,
) -> Result<(), String> {
    walk_inner(path, base, Some(debug_pointer), visit)
}
fn walk_inner(
    path: &Path,
    base: &Path,
    debug_pointer: Option<&Path>,
    visit: &mut impl FnMut(&Path, &Path, bool) -> Result<(), String>,
) -> Result<(), String> {
    // 仅实时工作区快照跳过 Claude Code 生成的固定 .claude/debug/latest 瞬态链接与锁/临时文件；不跟随目标，通用恢复遍历仍严格拒绝链接。
    if is_transient_claude_debug_latest_link(debug_pointer, path) {
        return Ok(());
    }
    let live_child = debug_pointer.is_some() && path.parent() != Some(base);
    if live_child
        && path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(crate::cleaner::targets::is_transient_workspace_name)
    {
        return Ok(());
    }
    let meta = if debug_pointer.is_some() {
        match crate::cleaner::file_io::retry_io(|| fs::symlink_metadata(path)) {
            Ok(meta) => meta,
            Err(error)
                if live_child
                    && error.kind() == io::ErrorKind::NotFound
                    && crate::cleaner::targets::is_ephemeral_workspace_subpath(path) =>
            {
                return Ok(());
            }
            Err(error) => return Err(problem(error)),
        }
    } else {
        private::safe(path)?;
        fs::symlink_metadata(path).map_err(problem)?
    };
    if debug_pointer.is_some() {
        if let Err(error) = private::safe(path) {
            if live_child
                && !path.exists()
                && !crate::cleaner::linked(&meta)
                && crate::cleaner::targets::is_ephemeral_workspace_subpath(path)
            {
                return Ok(());
            }
            return Err(error);
        }
    }
    visit(
        path,
        path.strip_prefix(base).map_err(problem)?,
        meta.is_dir(),
    )?;
    if meta.is_dir() {
        let mut entries = if debug_pointer.is_some() {
            match crate::cleaner::file_io::retry_io(|| {
                fs::read_dir(path)?.collect::<Result<Vec<_>, _>>()
            }) {
                Ok(entries) => entries,
                Err(error)
                    if live_child
                        && error.kind() == io::ErrorKind::NotFound
                        && crate::cleaner::targets::is_ephemeral_workspace_subpath(path) =>
                {
                    return Ok(());
                }
                Err(error) => return Err(problem(error)),
            }
        } else {
            fs::read_dir(path)
                .map_err(problem)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(problem)?
        };
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            walk_inner(&entry.path(), base, debug_pointer, visit)?;
        }
    }
    Ok(())
}
fn append<W: Write>(
    builder: &mut tar::Builder<W>,
    name: &Path,
    bytes: &[u8],
) -> Result<(), String> {
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o600);
    header.set_cksum();
    builder
        .append_data(&mut header, name, bytes)
        .map_err(problem)
}
impl Store {
    pub(super) fn load(&self, record: &Record) -> Result<Stage, String> {
        self.load_with_limits(record, Limits::default())
    }
    pub(super) fn load_with_limits(
        &self,
        record: &Record,
        limits: Limits,
    ) -> Result<Stage, String> {
        if !super::valid_id(&record.id) || !super::catalog::archive_name(&record.archive) {
            return Err("身份归档编号无效。".into());
        }
        let archive = self.vault.join(&record.archive);
        private::parents(&self.vault)?;
        private::safe(&archive)?;
        let file = crate::cleaner::file_io::open_read_retry(&archive).map_err(problem)?;
        if file.metadata().map_err(problem)?.len() > limits.stream_bytes {
            return Err(archive_limits::ERROR.into());
        }
        let folder = self.vault.join(format!(".stage-{}", super::new_id()?));
        private::directory(&folder)?;
        let result = (|| {
            let input = compression::decode(codec::Open::new(file, &self.key).map_err(problem)?)
                .map_err(problem)?;
            let mut input = archive_limits::TarRead::new(input, limits);
            let mut files = std::collections::HashSet::new();
            {
                let mut tar = tar::Archive::new(&mut input);
                for entry in tar.entries().map_err(archive_limits::problem)? {
                    let mut entry = entry.map_err(archive_limits::problem)?;
                    if files.len() >= limits.members
                        || entry.path_bytes().len() > limits.path_bytes
                        || entry.size() > limits.member_bytes
                    {
                        return Err(archive_limits::ERROR.into());
                    }
                    let path = entry.path().map_err(problem)?.into_owned();
                    if path == Path::new("manifest.json") && entry.size() > limits.manifest_bytes {
                        return Err(archive_limits::ERROR.into());
                    }
                    if path.as_os_str().is_empty()
                        || path
                            .components()
                            .any(|c| !matches!(c, Component::Normal(_)))
                        || !files.insert(path.clone())
                    {
                        return Err("身份归档成员无效。".into());
                    }
                    let kind = entry.header().entry_type();
                    if !kind.is_file() && !kind.is_dir() {
                        return Err("身份归档包含链接或特殊文件。".into());
                    }
                    let destination = folder.join(&path);
                    if kind.is_dir() {
                        private::directory(&destination)?;
                    } else {
                        private::directory(destination.parent().unwrap())?;
                        let mut output = private::create(&destination)?;
                        io::copy(&mut entry, &mut output).map_err(archive_limits::problem)?;
                        // 工作区是可丢弃的；恢复依据是已 fsync 的完整认证归档。
                    }
                }
            }
            // tar 结束不能替代认证结尾；排空压缩和加密流，拒绝截断或附加内容。
            io::copy(&mut input, &mut io::sink()).map_err(archive_limits::problem)?;
            let manifest: Manifest = serde_json::from_slice(&archive_limits::read_file(
                &folder.join("manifest.json"),
                limits.manifest_bytes,
            )?)
            .map_err(problem)?;
            if manifest.sources.len() > limits.members
                || manifest.fingerprints.len() > limits.members
            {
                return Err(archive_limits::ERROR.into());
            }
            if manifest.version != 1
                || manifest.id != record.id
                || manifest.home != self.home
                || manifest.platform != std::env::consts::OS
                || manifest.sources.len() != manifest.fingerprints.len()
            {
                return Err("身份不属于当前电脑或归档版本无效。".into());
            }
            if manifest
                .sources
                .iter()
                .any(|s| !identity::allowed(&self.home, s))
            {
                return Err("身份路径超出允许范围。".into());
            }
            let expected: std::collections::HashSet<_> = manifest
                .sources
                .iter()
                .enumerate()
                .map(|(n, _)| format!("data/{n}"))
                .collect();
            for path in files {
                if path == Path::new("manifest.json") {
                    continue;
                }
                let mut parts = path.components();
                if parts.next() != Some(Component::Normal("data".as_ref())) {
                    return Err("身份归档成员无效。".into());
                }
                let second = parts.next().ok_or("身份归档成员无效。")?;
                let key = format!("data/{}", second.as_os_str().to_string_lossy());
                if !expected.contains(&key) {
                    return Err("身份归档成员无效。".into());
                }
            }
            for (n, source) in manifest.sources.iter().enumerate() {
                let data = folder.join(format!("data/{n}"));
                if !data.exists() {
                    return Err("身份归档不完整。".into());
                }
                if !source.keys.is_empty() {
                    let value: serde_json::Value = serde_json::from_slice(
                        &archive_limits::read_file(&data, limits.config_bytes)?,
                    )
                    .map_err(problem)?;
                    if !value.is_object() {
                        return Err("身份配置不是对象。".into());
                    }
                }
            }
            Ok(manifest)
        })();
        match result {
            Ok(manifest) => Ok(Stage {
                path: folder,
                manifest,
            }),
            Err(e) => {
                let _ = crate::cleaner::file_io::remove_dir_all_retry(&folder);
                Err(e)
            }
        }
    }
}

pub(super) struct VerifiedOutgoing {
    pub record: Record,
    pub manifest: Manifest,
}

fn source_archive_label(source: &Source) -> String {
    if let Some(name) = source.path.file_name().and_then(|n| n.to_str()) {
        if matches!(
            name,
            ".claude.json"
                | ".credentials.json"
                | "settings.json"
                | "settings.local.json"
                | "CLAUDE.md"
                | "remote-settings.json"
                | "history.jsonl"
                | "stats-cache.json"
                | "projects"
                | "sessions"
                | "jobs"
                | "todos"
                | "plugins"
                | "skills"
                | "commands"
                | "agents"
                | "rules"
                | "hooks"
                | "telemetry"
                | "cache"
                | "statsig"
                | "ide"
                | "downloads"
                | "debug"
        ) {
            return name.to_string();
        }
    }
    source.category.clone()
}

impl Store {
    pub(super) fn verify_archive_stream(
        &self,
        record: &Record,
        limits: Limits,
    ) -> Result<Manifest, String> {
        if !super::valid_id(&record.id) || !super::catalog::archive_name(&record.archive) {
            return Err("身份归档编号无效。".into());
        }
        let archive = self.vault.join(&record.archive);
        private::parents(&self.vault)?;
        private::safe(&archive)?;
        let file = crate::cleaner::file_io::open_read_retry(&archive).map_err(problem)?;
        if file.metadata().map_err(problem)?.len() > limits.stream_bytes {
            return Err(archive_limits::ERROR.into());
        }
        let input = compression::decode(codec::Open::new(file, &self.key).map_err(problem)?)
            .map_err(problem)?;
        let mut input = archive_limits::TarRead::new(input, limits);
        let mut files = std::collections::HashSet::new();
        let mut manifest_bytes: Option<Zeroizing<Vec<u8>>> = None;
        let mut top_data_files: std::collections::HashMap<PathBuf, Zeroizing<Vec<u8>>> =
            std::collections::HashMap::new();
        let mut spilled_top_files: std::collections::HashMap<PathBuf, PathBuf> =
            std::collections::HashMap::new();
        struct SpillDir(Option<PathBuf>);
        impl Drop for SpillDir {
            fn drop(&mut self) {
                if let Some(ref dir) = self.0 {
                    let _ = fs::remove_dir_all(dir);
                }
            }
        }
        let mut spill_dir = SpillDir(None);
        const TOP_DATA_RAM_CAP: u64 = 64 * 1024 * 1024;
        let mut top_data_ram_used: u64 = 0;
        {
            let mut tar = tar::Archive::new(&mut input);
            for entry in tar.entries().map_err(archive_limits::problem)? {
                let mut entry = entry.map_err(archive_limits::problem)?;
                if files.len() >= limits.members
                    || entry.path_bytes().len() > limits.path_bytes
                    || entry.size() > limits.member_bytes
                {
                    return Err(archive_limits::ERROR.into());
                }
                let path = entry.path().map_err(problem)?.into_owned();
                if path == Path::new("manifest.json") && entry.size() > limits.manifest_bytes {
                    return Err(archive_limits::ERROR.into());
                }
                if path.as_os_str().is_empty()
                    || path
                        .components()
                        .any(|c| !matches!(c, Component::Normal(_)))
                    || !files.insert(path.clone())
                {
                    return Err("身份归档成员无效。".into());
                }
                let kind = entry.header().entry_type();
                if !kind.is_file() && !kind.is_dir() {
                    return Err("身份归档包含链接或特殊文件。".into());
                }
                if kind.is_file() {
                    if path == Path::new("manifest.json") {
                        let mut buf = Zeroizing::new(Vec::with_capacity(
                            entry.size().min(limits.manifest_bytes) as usize,
                        ));
                        io::copy(&mut entry, &mut *buf).map_err(archive_limits::problem)?;
                        if buf.len() as u64 > limits.manifest_bytes {
                            return Err(archive_limits::ERROR.into());
                        }
                        manifest_bytes = Some(buf);
                    } else if path.components().count() == 2
                        && path.starts_with("data")
                        && entry.size() <= limits.config_bytes
                    {
                        if top_data_ram_used.saturating_add(entry.size()) <= TOP_DATA_RAM_CAP {
                            let mut buf = Zeroizing::new(Vec::with_capacity(entry.size() as usize));
                            io::copy(&mut entry, &mut *buf).map_err(archive_limits::problem)?;
                            if buf.len() as u64 > limits.config_bytes
                                || top_data_ram_used.saturating_add(buf.len() as u64)
                                    > TOP_DATA_RAM_CAP
                            {
                                return Err(archive_limits::ERROR.into());
                            }
                            top_data_ram_used = top_data_ram_used.saturating_add(buf.len() as u64);
                            top_data_files.insert(path, buf);
                        } else {
                            // Legacy archives with large top-level history.jsonl before keyed configs:
                            // spill bounded config-sized candidates into a private auto-cleaned temp dir.
                            let dir = match spill_dir.0 {
                                Some(ref existing) => existing.clone(),
                                None => {
                                    let created = self
                                        .vault
                                        .join(format!(".verify-spill-{}", super::new_id()?));
                                    private::directory(&created)?;
                                    spill_dir.0 = Some(created.clone());
                                    created
                                }
                            };
                            let spill_name = format!(
                                "entry-{}",
                                spilled_top_files.len()
                            );
                            let spill_path = dir.join(spill_name);
                            let mut out = private::create(&spill_path)?;
                            let copied =
                                io::copy(&mut entry, &mut out).map_err(archive_limits::problem)?;
                            if copied > limits.config_bytes {
                                return Err(archive_limits::ERROR.into());
                            }
                            spilled_top_files.insert(path, spill_path);
                        }
                    } else {
                        io::copy(&mut entry, &mut io::sink()).map_err(archive_limits::problem)?;
                    }
                }
            }
        }
        // tar 结束不能替代认证结尾；排空压缩和加密流，拒绝截断或附加内容。
        io::copy(&mut input, &mut io::sink()).map_err(archive_limits::problem)?;
        let raw_manifest = manifest_bytes.ok_or("身份归档不完整。")?;
        let manifest: Manifest = serde_json::from_slice(&raw_manifest).map_err(problem)?;
        if manifest.sources.len() > limits.members
            || manifest.fingerprints.len() > limits.members
        {
            return Err(archive_limits::ERROR.into());
        }
        if manifest.version != 1
            || manifest.id != record.id
            || manifest.home != self.home
            || manifest.platform != std::env::consts::OS
            || manifest.sources.len() != manifest.fingerprints.len()
        {
            return Err("身份不属于当前电脑或归档版本无效。".into());
        }
        if manifest
            .sources
            .iter()
            .any(|s| !identity::allowed(&self.home, s))
        {
            return Err("身份路径超出允许范围。".into());
        }
        let expected: std::collections::HashSet<_> = manifest
            .sources
            .iter()
            .enumerate()
            .map(|(n, _)| format!("data/{n}"))
            .collect();
        let mut present_top: std::collections::HashSet<String> = std::collections::HashSet::new();
        for path in &files {
            if path == Path::new("manifest.json") {
                continue;
            }
            let mut parts = path.components();
            if parts.next() != Some(Component::Normal("data".as_ref())) {
                return Err("身份归档成员无效。".into());
            }
            let second = parts.next().ok_or("身份归档成员无效。")?;
            let key = format!("data/{}", second.as_os_str().to_string_lossy());
            if !expected.contains(&key) {
                return Err("身份归档成员无效。".into());
            }
            present_top.insert(key);
        }
        for (n, source) in manifest.sources.iter().enumerate() {
            let key = format!("data/{n}");
            if !present_top.contains(&key) {
                return Err("身份归档不完整。".into());
            }
            if !source.keys.is_empty() {
                let path_key = PathBuf::from(&key);
                let value: serde_json::Value = if let Some(bytes) = top_data_files.get(&path_key) {
                    serde_json::from_slice(bytes).map_err(problem)?
                } else if let Some(spill_path) = spilled_top_files.get(&path_key) {
                    let bytes = Zeroizing::new(fs::read(spill_path).map_err(problem)?);
                    serde_json::from_slice(&bytes).map_err(problem)?
                } else {
                    return Err(archive_limits::ERROR.into());
                };
                if !value.is_object() {
                    return Err("身份配置不是对象。".into());
                }
            }
        }
        Ok(manifest)
    }
    pub(super) fn save(
        &self,
        name: &str,
        policy: &Policy,
        reporter: &Reporter,
    ) -> Result<(Record, Stage), String> {
        let verified = self.save_inner_verified(name, policy, reporter, true)?;
        let stage = self.load(&verified.record)?;
        Ok((verified.record, stage))
    }
    pub(super) fn save_verified(
        &self,
        name: &str,
        policy: &Policy,
        reporter: &Reporter,
    ) -> Result<VerifiedOutgoing, String> {
        self.save_inner_verified(name, policy, reporter, true)
    }
    pub(super) fn save_checkpoint(
        &self,
        name: &str,
        policy: &Policy,
        reporter: &Reporter,
    ) -> Result<(Record, Stage), String> {
        let verified = self.save_inner_verified(name, policy, reporter, false)?;
        let stage = self.load(&verified.record)?;
        Ok((verified.record, stage))
    }
    fn save_inner_verified(
        &self,
        name: &str,
        policy: &Policy,
        reporter: &Reporter,
        reuse: bool,
    ) -> Result<VerifiedOutgoing, String> {
        self.stopped()?;
        reporter.log("validate", "running", "正在检查当前身份文件。", 0, None);
        let (mut sources, mut fingerprints) = identity::sources_with_fingerprints(&self.home, policy)?;
        // Pack small keyed JSON configs before bulk files (e.g., history.jsonl) while keeping
        // manifest.json last for 100% BAGAID01 backward compatibility.
        let mut indexed: Vec<_> = sources.into_iter().zip(fingerprints).collect();
        indexed.sort_by_key(|(s, _)| s.keys.is_empty());
        let (sorted_sources, sorted_fingerprints): (Vec<_>, Vec<_>) = indexed.into_iter().unzip();
        sources = sorted_sources;
        fingerprints = sorted_fingerprints;
        reporter.log(
            "validate",
            "ok",
            "当前身份文件快照已完整检查。",
            sources.len(),
            Some(sources.len()),
        );
        let credentials = self.snapshot_keys()?;
        if cfg!(target_os = "macos") || !credentials.is_empty() {
            reporter.log(
                "credentials",
                "running",
                "正在保存所选本地登录凭据。",
                0,
                None,
            );
            super::credentials::clear(&credentials, policy)?;
            reporter.log(
                "credentials",
                "ok",
                "本地登录凭据已读取并核验。",
                1,
                Some(1),
            );
        } else {
            super::credentials::clear(&credentials, policy)?;
        }
        let account_key = if reuse {
            super::catalog::live_key(&self.home, &self.key)?
        } else {
            None
        };
        let has_live_identity = account_key.is_some()
            || !credentials.is_empty()
            || super::profile::read(&self.home).present;
        let previous = account_key
            .as_deref()
            .map(|key| self.db.by_account(key))
            .transpose()?
            .flatten();
        // 空资料的随机编号预留给首次保存的身份，避免登录后第一次暂存又改变种子。
        let draft = if reuse && has_live_identity && !self.suppress_browser_draft {
            self.db.browser_draft()?
        } else {
            None
        };
        let pending_device_id = if reuse && has_live_identity && previous.is_none() && draft.is_none()
        {
            self.db.get("pending_device_id")?.filter(|pid| {
                super::valid_id(pid)
                    && self
                        .db
                        .records()
                        .ok()
                        .is_none_or(|rs| rs.iter().all(|r| r.id != *pid))
            })
        } else {
            None
        };
        let id = previous
            .as_ref()
            .map(|r| r.id.clone())
            .or(draft)
            .or(pending_device_id)
            .unwrap_or(super::new_id()?);
        let generation = super::new_id()?;
        let manifest = Manifest {
            version: 1,
            id: id.clone(),
            home: self.home.clone(),
            platform: std::env::consts::OS.into(),
            policy: policy.clone(),
            sources,
            credentials,
            fingerprints,
            account_key: account_key.clone(),
        };
        let pending = self.vault.join(format!(".pending-{generation}"));
        let destination = self.vault.join(format!("{generation}.baga"));
        let result = (|| {
            let output =
                codec::Seal::new(private::create(&pending)?, &self.key).map_err(problem)?;
            let buffered = BufWriter::with_capacity(64 * 1024, output);
            let mut tar = tar::Builder::new(compression::encode(buffered).map_err(problem)?);
            reporter.log(
                "archive",
                "running",
                "正在压缩暂存身份文件。",
                0,
                Some(manifest.sources.len()),
            );
            for (n, source) in manifest.sources.iter().enumerate() {
                self.during_io()?;
                let archive_path = PathBuf::from(format!("data/{n}"));
                if !source.keys.is_empty() {
                    let text = crate::cleaner::file_io::read_to_string_retry(&source.path)
                        .map_err(problem)?;
                    let bytes =
                        serde_json::to_vec(&identity::extract(source, &text)?).map_err(problem)?;
                    append(&mut tar, &archive_path, &bytes)?;
                } else if source.path.is_dir() {
                    let parent = source.path.parent().ok_or("身份路径无效。")?;
                    let debug_latest = self.home.join(".claude/debug/latest");
                    walk_workspace(
                        &source.path,
                        parent,
                        debug_latest.as_path(),
                        &mut |path, relative, directory| {
                            self.during_io()?;
                            let suffix = relative
                                .strip_prefix(source.path.file_name().unwrap())
                                .map_err(problem)?;
                            let target = archive_path.join(suffix);
                            if directory {
                                tar.append_dir(target, path).map_err(problem)
                            } else {
                                match crate::cleaner::file_io::open_read_retry(path) {
                                    Ok(mut file) => {
                                        tar.append_file(target, &mut file).map_err(problem)
                                    }
                                    Err(error)
                                        if error.kind() == io::ErrorKind::NotFound
                                            && crate::cleaner::targets::is_ephemeral_workspace_subpath(
                                                path,
                                            ) =>
                                    {
                                        Ok(())
                                    }
                                    Err(error) => Err(problem(error)),
                                }
                            }
                        },
                    )?;
                } else {
                    let mut file =
                        crate::cleaner::file_io::open_read_retry(&source.path).map_err(problem)?;
                    tar.append_file(archive_path, &mut file).map_err(problem)?;
                }
                let label = source_archive_label(source);
                reporter.log(
                    "archive",
                    "running",
                    &format!("已暂存 {label}。"),
                    n + 1,
                    Some(manifest.sources.len()),
                );
            }
            append(
                &mut tar,
                Path::new("manifest.json"),
                &serde_json::to_vec(&manifest).map_err(problem)?,
            )?;
            reporter.log(
                "archive",
                "ok",
                "身份文件已写入压缩流。",
                manifest.sources.len(),
                Some(manifest.sources.len()),
            );
            reporter.log(
                "compress",
                "running",
                "正在完成压缩、认证加密与落盘。",
                0,
                None,
            );
            let encoder = tar.into_inner().map_err(problem)?;
            let buffered = encoder.finish().map_err(problem)?;
            let seal = buffered.into_inner().map_err(problem)?;
            let file = seal.finish().map_err(problem)?;
            file.sync_all().map_err(problem)?;
            drop(file);
            for (source, stamp) in manifest.sources.iter().zip(&manifest.fingerprints) {
                if source.category != "cache" && identity::fingerprint(&source.path)? != *stamp {
                    return Err("身份数据发生变化；未切换身份。".into());
                }
            }
            reporter.log(
                "compress",
                "running",
                "身份源文件已完整复核，正在落盘归档。",
                0,
                None,
            );
            self.stopped()?;
            crate::cleaner::file_io::rename_retry(&pending, &destination).map_err(problem)?;
            private::sync_parent(&destination);
            reporter.log("compress", "ok", "压缩归档已完整落盘。", 1, Some(1));
            let record = Record {
                id,
                name: previous
                    .as_ref()
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| name.into()),
                archive: destination
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                saved_at: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(problem)?
                    .as_millis() as u64,
                bytes: fs::metadata(&destination).map_err(problem)?.len(),
                policy: policy.clone(),
                empty: (reuse && !has_live_identity)
                    || (manifest.sources.is_empty() && manifest.credentials.is_empty()),
                account_key: Some(account_key.unwrap_or_default()),
            };
            reporter.log(
                "verify_archive",
                "running",
                "正在流式校验已加密身份归档。",
                0,
                None,
            );
            let verified_manifest = self.verify_archive_stream(&record, Limits::default())?;
            reporter.log(
                "verify_archive",
                "ok",
                "已通过流式校验，身份归档完整可用。",
                1,
                Some(1),
            );
            Ok(VerifiedOutgoing {
                record,
                manifest: verified_manifest,
            })
        })();
        if result.is_err() {
            let _ = crate::cleaner::file_io::remove_file_retry(&pending);
            let _ = crate::cleaner::file_io::remove_file_retry(&destination);
        }
        result
    }
    pub(super) fn repack_stage(
        &self,
        stage: &Stage,
        record: &Record,
    ) -> Result<(Record, Stage), String> {
        let generation = super::new_id()?;
        let pending = self.vault.join(format!(".pending-{generation}"));
        let destination = self.vault.join(format!("{generation}.baga"));
        let result = (|| {
            let output =
                codec::Seal::new(private::create(&pending)?, &self.key).map_err(problem)?;
            let buffered = BufWriter::with_capacity(64 * 1024, output);
            let mut tar = tar::Builder::new(compression::encode(buffered).map_err(problem)?);
            for (n, _source) in stage.manifest.sources.iter().enumerate() {
                let data_path = stage.path.join(format!("data/{n}"));
                let archive_path = PathBuf::from(format!("data/{n}"));
                private::safe(&data_path)?;
                if data_path.is_dir() {
                    walk(&data_path, &data_path, &mut |path, relative, directory| {
                        let target = if relative.as_os_str().is_empty() {
                            archive_path.clone()
                        } else {
                            archive_path.join(relative)
                        };
                        if directory {
                            tar.append_dir(target, path).map_err(problem)
                        } else {
                            let mut file =
                                crate::cleaner::file_io::open_read_retry(path).map_err(problem)?;
                            tar.append_file(target, &mut file).map_err(problem)
                        }
                    })?;
                } else {
                    let mut file =
                        crate::cleaner::file_io::open_read_retry(&data_path).map_err(problem)?;
                    tar.append_file(archive_path, &mut file).map_err(problem)?;
                }
            }
            append(
                &mut tar,
                Path::new("manifest.json"),
                &serde_json::to_vec(&stage.manifest).map_err(problem)?,
            )?;
            let encoder = tar.into_inner().map_err(problem)?;
            let buffered = encoder.finish().map_err(problem)?;
            let seal = buffered.into_inner().map_err(problem)?;
            let file = seal.finish().map_err(problem)?;
            file.sync_all().map_err(problem)?;
            drop(file);
            crate::cleaner::file_io::rename_retry(&pending, &destination).map_err(problem)?;
            private::sync_parent(&destination);
            let updated_record = Record {
                id: record.id.clone(),
                name: record.name.clone(),
                archive: destination
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                saved_at: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(problem)?
                    .as_millis() as u64,
                bytes: fs::metadata(&destination).map_err(problem)?.len(),
                policy: stage.manifest.policy.clone(),
                empty: record.empty,
                account_key: record.account_key.clone(),
            };
            let reloaded = self.load(&updated_record)?;
            Ok((updated_record, reloaded))
        })();
        if result.is_err() {
            let _ = crate::cleaner::file_io::remove_file_retry(&pending);
            let _ = crate::cleaner::file_io::remove_file_retry(&destination);
        }
        result
    }
}
