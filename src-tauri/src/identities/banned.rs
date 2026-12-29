// [INPUT]: 私有 identity-vault/banned_identities.json、32 位十六进制身份 ID、封禁状态布尔值、可选原因（<=64 字符）与备注（<=160 字符），以及 Cleaner 与 SmartRelay 跨进程互斥门。
// [OUTPUT]: 独立于 SQLite user_version=3 与 .baga 归档的封禁归档侧车持久化（BannedAccountEntry / BannedIdentitiesFile）、Win32 私有 ACL 原子写入、孤儿记录清理，以及与 SmartRelay（excluded_account_ids / preferred_account_id / no_return_account_id / cooldown_until_sec）和自动续杯目标集的联动同步。
// [POS]: 封禁/归档账号状态真源；隔离 CLI 误切与自动调度池，同时完整保留独立伴生浏览器申诉入口与历史 Token/费用/日志归因。
// [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};

pub const FILE_NAME: &str = "banned_identities.json";
const MAX_STORE_BYTES: u64 = 256 * 1024;
pub const MAX_REASON_CHARS: usize = 64;
pub const MAX_NOTE_CHARS: usize = 160;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BannedAccountEntry {
    pub banned_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BannedIdentitiesFile {
    pub version: u32,
    pub by_id: BTreeMap<String, BannedAccountEntry>,
}

fn sanitize_text_field(raw: &str, max_chars: usize) -> Option<String> {
    let stripped: String = raw.chars().filter(|c| !c.is_control()).collect();
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        return None;
    }
    let truncated: String = trimmed.chars().take(max_chars).collect();
    let final_str = truncated.trim_end();
    (!final_str.is_empty()).then(|| final_str.to_string())
}

pub fn sanitize_reason(raw: &str) -> Option<String> {
    sanitize_text_field(raw, MAX_REASON_CHARS)
}

pub fn sanitize_note(raw: &str) -> Option<String> {
    sanitize_text_field(raw, MAX_NOTE_CHARS)
}

fn sanitize_entry(entry: BannedAccountEntry) -> BannedAccountEntry {
    BannedAccountEntry {
        banned_at: entry.banned_at,
        reason: entry.reason.as_deref().and_then(sanitize_reason),
        note: entry.note.as_deref().and_then(sanitize_note),
    }
}

fn backup_corrupt_store(path: &Path) {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let backup = path.with_file_name(format!("{FILE_NAME}.corrupt.{ts}"));
    if fs::symlink_metadata(&backup).is_err() {
        let _ = fs::copy(path, &backup);
    }
}

pub fn read_store(vault: &Path) -> BannedIdentitiesFile {
    match read_store_strict(vault) {
        Ok(store) => store,
        Err(_) => BannedIdentitiesFile {
            version: 1,
            by_id: BTreeMap::new(),
        },
    }
}

/// Fail-closed read for security-critical gates (switch / slot acquire / write):
/// returns `Ok(empty)` only on `NotFound`; preserves `.corrupt.<ts>` and returns `Err`
/// on malformed JSON, unsupported schema, or transient I/O errors (never silently unbans).
pub fn read_store_strict(vault: &Path) -> Result<BannedIdentitiesFile, String> {
    let path = vault.join(FILE_NAME);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(BannedIdentitiesFile {
                version: 1,
                by_id: BTreeMap::new(),
            })
        }
        Err(_) => return Err("无法读取封禁归档记录。".into()),
        Ok(meta)
            if !meta.is_file()
                || crate::cleaner::linked(&meta)
                || meta.len() > MAX_STORE_BYTES =>
        {
            return Err("封禁归档记录无效。".into())
        }
        Ok(_) => (),
    }
    super::private::safe(&path)?;
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .map_err(|_| "无法读取封禁归档记录。")?
        .take(MAX_STORE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "无法读取封禁归档记录。")?;
    if bytes.len() as u64 > MAX_STORE_BYTES {
        return Err("封禁归档记录无效。".into());
    }
    let parsed = match serde_json::from_slice::<BannedIdentitiesFile>(&bytes) {
        Ok(v) if v.version == 1 => v,
        _ => {
            backup_corrupt_store(&path);
            return Err("封禁归档记录损坏，已备份原文件并拒绝静默解封。".into());
        }
    };
    let mut clean = BannedIdentitiesFile {
        version: 1,
        by_id: BTreeMap::new(),
    };
    for (id, entry) in parsed.by_id {
        if super::valid_id(&id) {
            clean.by_id.insert(id, sanitize_entry(entry));
        }
    }
    Ok(clean)
}

pub fn load_ids_strict(vault: &Path) -> Result<BTreeSet<String>, String> {
    Ok(read_store_strict(vault)?.by_id.into_keys().collect())
}

pub(crate) fn read_store_checked(vault: &Path) -> Result<BannedIdentitiesFile, String> {
    let path = vault.join(FILE_NAME);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(BannedIdentitiesFile {
                version: 1,
                by_id: BTreeMap::new(),
            })
        }
        Err(_) => return Err("无法读取封禁归档记录。".into()),
        Ok(meta)
            if !meta.is_file()
                || crate::cleaner::linked(&meta)
                || meta.len() > MAX_STORE_BYTES =>
        {
            return Err("封禁归档记录无效。".into())
        }
        Ok(_) => (),
    }
    super::private::safe(&path)?;
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .map_err(|_| "无法读取封禁归档记录。")?
        .take(MAX_STORE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "无法读取封禁归档记录。")?;
    if bytes.len() as u64 > MAX_STORE_BYTES {
        return Err("封禁归档记录无效。".into());
    }
    let store: BannedIdentitiesFile = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(_) => {
            backup_corrupt_store(&path);
            return Err("封禁归档记录损坏，已备份原文件并拒绝静默解封。".into());
        }
    };
    if store.version != 1
        || store
            .by_id
            .iter()
            .any(|(id, entry)| !super::valid_id(id) || &sanitize_entry(entry.clone()) != entry)
    {
        backup_corrupt_store(&path);
        return Err("封禁归档记录无效。".into());
    }
    Ok(store)
}

pub fn write_store(vault: &Path, store: &BannedIdentitiesFile) -> Result<(), String> {
    super::private::directory(vault)?;
    let mut normalized = BannedIdentitiesFile {
        version: 1,
        by_id: BTreeMap::new(),
    };
    for (id, entry) in &store.by_id {
        if super::valid_id(id) {
            normalized.by_id.insert(id.clone(), sanitize_entry(entry.clone()));
        }
    }
    let mut bytes =
        serde_json::to_vec_pretty(&normalized).map_err(|_| "无法保存封禁归档记录。".to_string())?;
    bytes.push(b'\n');
    super::private::write(&vault.join(FILE_NAME), &bytes)
}

pub fn load_map(vault: &Path) -> BTreeMap<String, BannedAccountEntry> {
    read_store(vault).by_id
}

pub fn load_ids(vault: &Path) -> BTreeSet<String> {
    read_store(vault).by_id.into_keys().collect()
}

pub fn apply_set_banned(
    store: &mut BannedIdentitiesFile,
    id: &str,
    banned: bool,
    reason: Option<&str>,
    note: Option<&str>,
    now_sec: u64,
) {
    if !super::valid_id(id) {
        return;
    }
    if !banned {
        store.by_id.remove(id);
        return;
    }
    let next = if let Some(prev) = store.by_id.get(id) {
        let banned_at = if prev.banned_at > 0 {
            prev.banned_at
        } else {
            now_sec
        };
        let next_reason = match reason {
            None => prev.reason.as_deref().and_then(sanitize_reason),
            Some(raw) => sanitize_reason(raw),
        };
        let next_note = match note {
            None => prev.note.as_deref().and_then(sanitize_note),
            Some(raw) => sanitize_note(raw),
        };
        BannedAccountEntry {
            banned_at,
            reason: next_reason,
            note: next_note,
        }
    } else {
        BannedAccountEntry {
            banned_at: now_sec,
            reason: reason.and_then(sanitize_reason),
            note: note.and_then(sanitize_note),
        }
    };
    store.by_id.insert(id.to_string(), next);
}

pub fn remove_record_entry(vault: &Path, record_id: &str) {
    if !super::valid_id(record_id) || !vault.join(FILE_NAME).exists() {
        return;
    }
    let Ok(mut store) = read_store_strict(vault) else {
        return;
    };
    if store.by_id.remove(record_id).is_some() {
        let _ = write_store(vault, &store);
    }
}

/// Core mutation executed while holding Cleaner gate and `.orchestrate.lock`.
/// Returns the target record's `quota_identity` (if known) so the caller can also
/// notify an in-memory `WakeupOwner` when running inside Tauri.
#[allow(clippy::too_many_arguments)]
pub(crate) fn set_banned_locked(
    app_data_dir: &Path,
    vault: &Path,
    home: Option<&Path>,
    id: &str,
    banned: bool,
    reason: Option<&str>,
    note: Option<&str>,
    now_sec: u64,
) -> Result<Option<String>, String> {
    if !super::valid_id(id) {
        return Err("身份编号无效。".into());
    }
    let db = super::database::Database::open(vault)?;
    if db.get("recovery")?.is_some() {
        return Err("请先恢复未完成的身份切换。".into());
    }
    let records: Vec<_> = db.records()?.into_iter().filter(|r| !r.empty).collect();
    if !records.iter().any(|r| r.id == id) {
        return Err("身份不存在。".into());
    }
    let valid_record_ids: BTreeSet<&str> = records.iter().map(|r| r.id.as_str()).collect();
    let summaries = db.summaries().unwrap_or_default();
    let mut quota_identity = summaries
        .get(id)
        .and_then(|s| s.quota_identity.clone())
        .filter(|qi| super::valid_fingerprint(qi));
    if quota_identity.is_none() {
        if let Some(root) = home {
            if super::catalog::current_id(vault, root, &db)
                .ok()
                .flatten()
                .as_deref()
                == Some(id)
            {
                quota_identity = super::profile::read(root)
                    .quota_identity
                    .filter(|qi| super::valid_fingerprint(qi));
            }
        }
    }

    let mut store = read_store_checked(vault)?;
    store.by_id.retain(|k, _| valid_record_ids.contains(k.as_str()));
    apply_set_banned(&mut store, id, banned, reason, note, now_sec);
    write_store(vault, &store)?;

    sync_smart_relay_for_ban(app_data_dir, id, banned)?;
    Ok(quota_identity)
}

#[cfg(test)]
pub(crate) fn set_banned_in_for_test(
    app_data_dir: &Path,
    vault: &Path,
    home: Option<&Path>,
    id: &str,
    banned: bool,
    reason: Option<&str>,
    note: Option<&str>,
    now_sec: u64,
) -> Result<Option<String>, String> {
    let qi = set_banned_locked(app_data_dir, vault, home, id, banned, reason, note, now_sec)?;
    if banned {
        super::wakeup::remove_banned_target_on_disk(app_data_dir, qi.as_deref());
    }
    Ok(qi)
}

fn sync_smart_relay_for_ban(app_data_dir: &Path, id: &str, banned: bool) -> Result<(), String> {
    let relay_path = app_data_dir.join(super::orchestrator::config::SMART_RELAY_FILE);
    let relay_exists = relay_path.exists();
    let mut cfg = super::orchestrator::load_config(app_data_dir);
    let before = cfg.clone();
    if banned {
        if !cfg.excluded_account_ids.iter().any(|x| x == id) {
            cfg.excluded_account_ids.push(id.to_string());
        }
        if cfg.preferred_account_id.as_deref() == Some(id) {
            cfg.preferred_account_id = None;
        }
        if cfg.no_return_account_id.as_deref() == Some(id) {
            cfg.no_return_account_id = None;
            cfg.no_return_until_sec = 0;
        }
    } else {
        cfg.excluded_account_ids.retain(|x| x != id);
        cfg.cooldown_until_sec.remove(id);
        cfg.cooldown_until_sec.remove("current");
        if cfg.no_return_account_id.as_deref() == Some(id) {
            cfg.no_return_account_id = None;
            cfg.no_return_until_sec = 0;
        }
    }
    if relay_exists || banned || cfg != before {
        let next_tick = cfg
            .rotation_tick
            .values()
            .copied()
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        cfg.rotation_tick.insert(id.to_string(), next_tick);
        super::orchestrator::save_config(app_data_dir, &cfg)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempVault(std::path::PathBuf);
    impl TempVault {
        fn new() -> Self {
            static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "claude-local-banned-test-{}-{}-{}",
                std::process::id(),
                ts,
                SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            super::super::private::directory(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TempVault {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn sanitize_and_update_semantics_preserve_timestamp_and_clear_empty_fields() {
        let vault = TempVault::new();
        let id = "a".repeat(32);

        // Control chars stripped and lengths bounded (reason <= 64, note <= 160).
        let noisy_reason = format!("  manual\x00\n{}  ", "r".repeat(80));
        let noisy_note = format!("\t申诉中\r\n{} ", "备".repeat(200));
        let mut store = read_store(&vault.0);
        apply_set_banned(
            &mut store,
            &id,
            true,
            Some(&noisy_reason),
            Some(&noisy_note),
            1_700_000_100,
        );
        write_store(&vault.0, &store).unwrap();

        let loaded = read_store_checked(&vault.0).unwrap();
        let entry = loaded.by_id.get(&id).expect("banned entry");
        assert_eq!(entry.banned_at, 1_700_000_100);
        assert_eq!(entry.reason.as_ref().unwrap().chars().count(), 64);
        assert!(!entry.reason.as_ref().unwrap().chars().any(char::is_control));
        assert_eq!(entry.note.as_ref().unwrap().chars().count(), 160);
        assert!(!entry.note.as_ref().unwrap().chars().any(char::is_control));

        // Updating note with reason=None preserves banned_at and reason.
        let mut store = loaded;
        apply_set_banned(
            &mut store,
            &id,
            true,
            None,
            Some("已提交工单等待回复"),
            1_700_000_999,
        );
        let entry = store.by_id.get(&id).unwrap();
        assert_eq!(entry.banned_at, 1_700_000_100);
        assert!(entry.reason.as_ref().unwrap().starts_with("manual"));
        assert_eq!(entry.note.as_deref(), Some("已提交工单等待回复"));

        // Passing Some("") clears note while None preserves reason; banned_at=0 backfills now_sec.
        store.by_id.get_mut(&id).unwrap().banned_at = 0;
        apply_set_banned(&mut store, &id, true, None, Some("   \n\t "), 1_700_001_500);
        let entry = store.by_id.get(&id).unwrap();
        assert_eq!(entry.banned_at, 1_700_001_500);
        assert!(entry.reason.is_some());
        assert_eq!(entry.note, None);

        // Passing Some("") for reason clears reason while None preserves note.
        apply_set_banned(&mut store, &id, true, Some(""), Some("保留备注"), 1_700_002_000);
        let entry = store.by_id.get(&id).unwrap();
        assert_eq!(entry.banned_at, 1_700_001_500);
        assert_eq!(entry.reason, None);
        assert_eq!(entry.note.as_deref(), Some("保留备注"));

        // Unban removes id from by_id.
        apply_set_banned(&mut store, &id, false, None, None, 1_700_003_000);
        assert!(!store.by_id.contains_key(&id));
        write_store(&vault.0, &store).unwrap();
        assert!(load_ids(&vault.0).is_empty());
    }

    #[test]
    fn checked_reader_rejects_invalid_ids_bad_version_and_unsanitized_control_chars() {
        let vault = TempVault::new();
        let path = vault.0.join(FILE_NAME);

        super::super::private::write(&path, br#"{"version":2,"by_id":{}}"#).unwrap();
        assert!(read_store_checked(&vault.0).is_err());
        assert!(read_store(&vault.0).by_id.is_empty());

        super::super::private::write(
            &path,
            br#"{"version":1,"by_id":{"NOT_32_HEX":{"banned_at":1}}}"#,
        )
        .unwrap();
        assert!(read_store_checked(&vault.0).is_err());
        assert!(read_store(&vault.0).by_id.is_empty());

        let valid_id = "b".repeat(32);
        let raw_bad_note = format!(
            r#"{{"version":1,"by_id":{{"{valid_id}":{{"banned_at":10,"note":""}}}}}}"#
        );
        super::super::private::write(&path, raw_bad_note.as_bytes()).unwrap();
        assert!(read_store_checked(&vault.0).is_err());
        let passive = read_store(&vault.0);
        assert_eq!(passive.by_id.get(&valid_id).unwrap().note, None);
    }
}
