/**
 * [INPUT]: 固定 app_data_dir 预览、用户显式输入的备份文件路径/口令与原生加密备份命令、Cromma Input/Button/Switch 控件。
 * [OUTPUT]: 精简单行范围说明、带按钮内联复制确认的产品目录栏、并排双列（导出/检查恢复）使用 Cromma Input 与 htmlFor 无障碍关联的身份保险库加密备份卡片与受控回执；每次操作结束清除口令输入。
 * [POS]: 软件设置的数据管理区；只处理身份索引、主密钥、引用归档与养号/订阅元数据，不自动导出或接管当前身份。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {useEffect, useId, useRef, useState} from 'react';
import {Button, Input, Switch} from 'cromma-ui';
import {CheckTickCircle} from 'cromma-ui/pika';
import {getAppTransport, invokeCommand} from './ipc/client';
import {translate, type Locale} from './i18n';
import {canRestoreInspection, inspectionPresentation, inspectBackupRequest, restoreBackupRequest, type BackupInspection as Inspection, type BackupReceipt as Receipt} from './backup-panel-workflow';
import './backup-panel.css';

type Location = {app_data_dir: string; vault_available: boolean};
type Preview = {valid: boolean; rescue_available: boolean; saved_identities: number; archives: number; estimated_bytes: number; recovery_pending: boolean; diagnostics: string[]};

const copy = {
  title: {zh: '身份备份与恢复', en: 'Identity backup and recovery'},
  intro: {zh: '手动加密导出或检查恢复本机身份保险库，不自动执行，也不会修改当前活动身份。', en: 'Manually encrypt, inspect, or stage copies of your local identity vault without modifying the active identity.'},
  location: {zh: '产品资料目录', en: 'Product data folder'},
  copyLocation: {zh: '复制资料目录', en: 'Copy data folder'},
  openLocation: {zh: '在文件资源管理器中打开', en: 'Open in File Explorer'},
  noVault: {zh: '身份保险库尚未创建。打开身份管理页后会按需建立。', en: 'The identity vault has not been created. Open Identity Management to create it when needed.'},
  preview: {zh: '重新读取预览', en: 'Refresh preview'},
  identities: {zh: '已保存身份', en: 'Saved identities'},
  archives: {zh: '引用归档', en: 'Referenced archives'},
  size: {zh: '大约大小', en: 'Estimated size'},
  pending: {zh: '检测到未完成的身份恢复状态。普通备份暂停；如需保留排障证据，请明确选择加密救援副本。', en: 'An unfinished identity recovery state was detected. Regular backup is paused. Choose an encrypted rescue copy to preserve troubleshooting evidence.'},
  invalid: {zh: '常规备份预检未通过。请先查看诊断标记；可读的保险库文件仍可作为加密救援证据保存。', en: 'The regular backup precheck failed. Review the diagnostic flags. Readable vault files can still be preserved as encrypted rescue evidence.'},
  rescue: {zh: '创建加密救援副本（包含当前恢复状态）', en: 'Create encrypted rescue copy (includes recovery state)'},
  export: {zh: '创建加密备份', en: 'Create encrypted backup'},
  exportPath: {zh: '新备份文件的完整路径', en: 'Full path for the new backup file'},
  pathHelp: {zh: '先在文件资源管理器中选择目标文件夹，再输入一个尚不存在的文件名。应用不会覆盖现有文件。', en: 'Choose a folder in File Explorer, then enter a new filename. The app will not overwrite an existing file.'},
  passphrase: {zh: '备份口令（至少 12 个字符）', en: 'Backup passphrase (at least 12 characters)'},
  confirm: {zh: '再次输入口令', en: 'Confirm passphrase'},
  create: {zh: '加密并保存', en: 'Encrypt and save'},
  restore: {zh: '检查备份并恢复副本', en: 'Inspect backup and restore a copy'},
  inputPath: {zh: '已有加密备份的完整路径', en: 'Full path to an encrypted backup'},
  inspect: {zh: '检查口令与备份完整性', en: 'Check passphrase and backup integrity'},
  inspectPass: {zh: '备份口令', en: 'Backup passphrase'},
  restorePass: {zh: '再次输入口令以恢复', en: 'Re-enter passphrase to restore'},
  restoreConfirmVerified: {zh: '我了解这会创建一份独立的已验证副本，不会替换当前身份库。', en: 'I understand this creates a separate verified copy and does not replace the active identity.'},
  restoreConfirmRescue: {zh: '我了解这只会暂存未验证的救援证据，不会验证、导入或替换当前身份库。', en: 'I understand this only stages unverified rescue evidence; it does not validate, import, or replace the active identity vault.'},
  restoreAction: {zh: '创建新的恢复副本', en: 'Create new recovery copy'},
  rescueRestoreAction: {zh: '暂存救援证据副本', en: 'Stage rescue evidence copy'},
  verified: {zh: '备份已通过口令认证、清单哈希、SQLite 完整性、身份/归档数量和归档认证检查。', en: 'Passphrase authentication, manifest hashes, SQLite integrity, identity/archive counts, and archive authentication all passed.'},
  rescueVerified: {zh: '救援副本已通过口令认证和证据文件哈希检查；SQLite 或主密钥可能未通过常规验证。', en: 'The rescue copy passed passphrase authentication and evidence-file hash checks; SQLite or the master key may not pass regular validation.'},
  recoveryFlag: {zh: '副本保留了未完成恢复标记；请先查看身份管理页的恢复状态。', en: 'The copy preserves an unfinished recovery marker. Review recovery status in Identity Management.'},
  result: {zh: '操作完成', en: 'Operation complete'},
  error: {zh: '操作未完成。原始保险库和备份源会保留。', en: 'The operation did not complete. The original vault and backup source are preserved.'},
  busy: {zh: '正在处理加密备份…', en: 'Processing encrypted backup…'},
  copied: {zh: '已复制资料目录', en: 'Data folder copied'},
  targetResult: {zh: '新副本位置', en: 'New copy location'},
  evidenceOnly: {zh: '这是隔离的救援证据副本，不是已验证身份库，也不会合并为当前身份。', en: 'This is an isolated rescue evidence copy, not a verified identity vault, and it will not be merged into the active identity.'},
  scope: {zh: '包含：身份索引、主密钥、CLI 归档、warming_cards.json、manual_subscriptions.json；排除：未保存 CLI 状态、Claude 设置与 profile/ Cookie/登录态。', en: 'Includes: identity index, master key, CLI archives, warming_cards.json, and manual_subscriptions.json; excludes unsaved CLI state, Claude settings, and profile/ cookies/sessions.'},
  bytes: {zh: '备份文件大小', en: 'Backup file size'},
  noInspection: {zh: '先完成备份检查，再创建恢复副本。', en: 'Inspect the backup before creating a recovery copy.'},
  confirmed: {zh: '请确认恢复范围。', en: 'Confirm the recovery scope.'},
} satisfies Record<string, Record<Locale, string>>;

function formatBytes(value: number, locale: Locale) {
  if (!Number.isFinite(value) || value < 0) return '—';
  const units = locale === 'en' ? ['B', 'KB', 'MB', 'GB', 'TB'] : ['字节', 'KB', 'MB', 'GB', 'TB'];
  let amount = value, index = 0;
  while (amount >= 1024 && index < units.length - 1) { amount /= 1024; index++; }
  return `${index ? amount.toFixed(1) : Math.round(amount)} ${units[index]}`;
}
function flagLabel(flag: string, locale: Locale) {
  const labels: Record<string, [string, string]> = {
    vault_missing: ['身份保险库缺失', 'Vault folder is missing'],
    database_missing: ['SQLite 索引缺失', 'SQLite index is missing'],
    database_unreadable: ['SQLite 索引不可读', 'SQLite index is unreadable'],
    database_unverified: ['SQLite 索引未通过完整性检查', 'SQLite index did not pass integrity checks'],
    catalog_unverified: ['身份索引或归档映射无法验证', 'Identity catalog or archive mapping could not be verified'],
    master_key_missing: ['主密钥缺失', 'Master key is missing'],
    master_key_unreadable: ['主密钥不可读', 'Master key is unreadable'],
    master_key_invalid: ['主密钥长度无效', 'Master key length is invalid'],
    archive_unreadable: ['归档不可读', 'An archive is unreadable'],
    no_readable_evidence: ['没有可读证据文件', 'No readable evidence files'],
    recovery_pending: ['存在未完成恢复标记', 'Unfinished recovery marker is present'],
    database_sidecar_present: ['存在 SQLite sidecar；常规快照会使用 SQLite backup API', 'SQLite sidecars are present; regular snapshots use SQLite’s backup API'],
    staging_cleanup_failed: ['临时备份资料未能完全清理；源保险库未修改。', 'Temporary backup data could not be fully removed; the source vault was not changed.'],
  };
  const label = labels[flag];
  return label ? label[locale === 'en' ? 1 : 0] : (locale === 'en' ? 'Additional integrity issue' : '其他完整性问题');
}

export function BackupPanel({locale}: {locale: Locale}) {
  const text = (key: keyof typeof copy) => copy[key][locale];
  const exportPathId = useId();
  const exportPassId = useId();
  const confirmPassId = useId();
  const rescueSwitchId = useId();
  const inputPathId = useId();
  const inspectPassId = useId();
  const restoreConfirmId = useId();
  const restorePassId = useId();
  const [location, setLocation] = useState<Location | null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [exportPath, setExportPath] = useState('');
  const [inputPath, setInputPath] = useState('');
  const [exportPass, setExportPass] = useState('');
  const [confirmPass, setConfirmPass] = useState('');
  const [inspectPass, setInspectPass] = useState('');
  const [restorePass, setRestorePass] = useState('');
  const [rescueMode, setRescueMode] = useState(false);
  const [restoreConfirmed, setRestoreConfirmed] = useState(false);
  const [inspection, setInspection] = useState<Inspection | null>(null);
  const [inspectionPath, setInspectionPath] = useState('');
  const [receipt, setReceipt] = useState<Receipt | null>(null);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [busy, setBusy] = useState(false);
  const [copiedLocation, setCopiedLocation] = useState(false);
  const copiedTimer = useRef<number | null>(null);
  const inspectionRevision = useRef(0);

  useEffect(() => () => {
    if (copiedTimer.current !== null) window.clearTimeout(copiedTimer.current);
  }, []);

  async function refresh() {
    setError('');
    try {
      const raw = await invokeCommand<'identities_backup_location', Location | string>('identities_backup_location');
      const found: Location = typeof raw === 'string' ? {app_data_dir: raw, vault_available: false} : raw;
      setLocation(found);
      if (found.vault_available) setPreview(await invokeCommand<'identities_backup_preview', Preview>('identities_backup_preview'));
      else setPreview(null);
    } catch (cause) { setError(translate(String(cause), {}, locale)); }
  }
  useEffect(() => { void refresh(); }, []);

  async function exportBackup() {
    if (!exportPath.trim() || exportPass.length < 12 || exportPass !== confirmPass) return;
    setBusy(true); setError(''); setReceipt(null); setNotice('');
    try {
      const saved = await invokeCommand<'identities_backup_export', Receipt>('identities_backup_export', {path: exportPath.trim(), passphrase: exportPass, confirmation: confirmPass, rescueMode});
      setReceipt(saved); setNotice(text('result')); await refresh();
    } catch (cause) { setError(`${text('error')} ${translate(String(cause), {}, locale)}`); }
    finally { setExportPass(''); setConfirmPass(''); setBusy(false); }
  }
  async function inspectBackup() {
    if (!inputPath.trim() || !inspectPass) return;
    const requestedPath = inputPath.trim();
    const revision = ++inspectionRevision.current;
    setBusy(true); setError(''); setInspection(null); setReceipt(null); setNotice(''); setRestoreConfirmed(false);
    setInspectionPath('');
    try {
      const result = await inspectBackupRequest(requestedPath, inspectPass, () => revision === inspectionRevision.current, (cmd, args) => getAppTransport().invoke(cmd, args));
      if (!result) return;
      setInspection(result.inspection); setInspectionPath(result.path); setNotice(text(inspectionPresentation(result.inspection).noticeKey));
    } catch (cause) {
      if (revision === inspectionRevision.current) setError(`${text('error')} ${translate(String(cause), {}, locale)}`);
    } finally {
      if (revision === inspectionRevision.current) {setInspectPass('');setBusy(false);}
    }
  }
  async function restoreCopy() {
    if (!canRestoreInspection(inspection, inspectionPath, inputPath, restoreConfirmed, restorePass)) return;
    setBusy(true); setError(''); setReceipt(null); setNotice('');
    try {
      const restored = await restoreBackupRequest(inspection, inspectionPath, inputPath, restoreConfirmed, restorePass, (cmd, args) => getAppTransport().invoke(cmd, args));
      if (!restored) return;
      setReceipt(restored); setNotice(text('result'));
    } catch (cause) { setError(`${text('error')} ${translate(String(cause), {}, locale)}`); }
    finally { setRestorePass(''); setBusy(false); }
  }
  const presentation = inspectionPresentation(inspection);

  return (
    <section className="settings-group backup-panel">
      <div className="settings-group-heading"><span className="settings-group-bar" aria-hidden="true"/><h2>{text('title')}</h2></div>
      <div className="settings-card backup-card">
        <p>{text('intro')}</p>
        <div className="backup-location">
          <strong>{text('location')}</strong>
          {location ? <code>{location.app_data_dir}</code> : <span>—</span>}
          {location?.vault_available ? null : <span>{text('noVault')}</span>}
          {location && (
            <div className="backup-location-actions">
              <Button
                size="small"
                variant="secondary"
                disabled={busy}
                onClick={() =>
                  void invokeCommand('identities_backup_open_location').catch(cause =>
                    setError(translate(String(cause), {}, locale)),
                  )
                }
              >
                {text('openLocation')}
              </Button>
              <Button
                size="small"
                variant="secondary"
                disabled={busy}
                leftIcon={copiedLocation ? <CheckTickCircle size={14} aria-hidden="true" /> : undefined}
                onClick={() =>
                  void invokeCommand('copy_result', {text: location.app_data_dir})
                    .then(() => {
                      setNotice(text('copied'));
                      setCopiedLocation(true);
                      if (copiedTimer.current !== null) window.clearTimeout(copiedTimer.current);
                      copiedTimer.current = window.setTimeout(() => setCopiedLocation(false), 1600);
                    })
                    .catch(cause => setError(translate(String(cause), {}, locale)))
                }
              >
                {copiedLocation ? text('copied') : text('copyLocation')}
              </Button>
            </div>
          )}
        </div>
        <div className="backup-preview-bar">
          {preview ? (
            <div className="backup-preview" aria-live="polite">
              <span><strong>{preview.saved_identities}</strong>{text('identities')}</span><span><strong>{preview.archives}</strong>{text('archives')}</span><span><strong>{formatBytes(preview.estimated_bytes, locale)}</strong>{text('size')}</span>
            </div>
          ) : <span />}
          <Button size="small" variant="secondary" disabled={busy} onClick={() => void refresh()}>{text('preview')}</Button>
        </div>
        <div className="backup-note">{text('scope')}</div>
        {preview?.recovery_pending && <div className="system-feedback error" role="status">{text('pending')}</div>}
        {preview && !preview.valid && !preview.recovery_pending && <div className="system-feedback error" role="status">{text('invalid')}</div>}
        {preview?.diagnostics.length ? <div className="backup-diagnostics" role="status"><strong>{locale === 'en' ? 'Read-only diagnostic flags' : '只读诊断标记'}</strong><span>{preview.diagnostics.map(flag => flagLabel(flag, locale)).join(' · ')}</span></div> : null}
        <div className="backup-forms-grid">
          <div className="backup-form">
            <h3>{text('export')}</h3>
            <div className="backup-field">
              <label htmlFor={exportPathId}>{text('exportPath')}</label>
              <Input id={exportPathId} size="small" value={exportPath} onChange={event => setExportPath(event.target.value)} autoComplete="off" spellCheck={false} />
            </div>
            <p>{text('pathHelp')}</p>
            <div className="backup-field">
              <label htmlFor={exportPassId}>{text('passphrase')}</label>
              <Input id={exportPassId} size="small" type="password" value={exportPass} onChange={event => setExportPass(event.target.value)} autoComplete="new-password" />
            </div>
            <div className="backup-field">
              <label htmlFor={confirmPassId}>{text('confirm')}</label>
              <Input id={confirmPassId} size="small" type="password" value={confirmPass} onChange={event => setConfirmPass(event.target.value)} autoComplete="new-password" />
            </div>
            {preview && <div className="backup-rescue-toggle"><Switch id={rescueSwitchId} aria-label={text('rescue')} checked={rescueMode} onCheckedChange={setRescueMode} /><label htmlFor={rescueSwitchId}>{text('rescue')}</label></div>}
            <Button variant="secondary" disabled={busy || !preview || !preview.rescue_available || !exportPath.trim() || exportPass.length < 12 || exportPass !== confirmPass || (!preview.valid && !rescueMode)} onClick={() => void exportBackup()}>{busy ? text('busy') : text('create')}</Button>
          </div>
          <div className="backup-form">
            <h3>{text('restore')}</h3>
            <div className="backup-field">
              <label htmlFor={inputPathId}>{text('inputPath')}</label>
              <Input id={inputPathId} size="small" value={inputPath} onChange={event => {inspectionRevision.current++;setInputPath(event.target.value);setInspectPass('');setRestorePass('');setInspection(null);setInspectionPath('');setRestoreConfirmed(false);setReceipt(null);setNotice('');setError('');setBusy(false);}} autoComplete="off" spellCheck={false} />
            </div>
            <div className="backup-field">
              <label htmlFor={inspectPassId}>{text('inspectPass')}</label>
              <Input id={inspectPassId} size="small" type="password" value={inspectPass} onChange={event => setInspectPass(event.target.value)} autoComplete="current-password" />
            </div>
            <Button variant="secondary" disabled={busy || !inputPath.trim() || !inspectPass} onClick={() => void inspectBackup()}>{text('inspect')}</Button>
            {inspection && (inspection.verified || inspection.rescue_copy) && inspectionPath === inputPath.trim() && <div className="backup-inspection" role="status">
              <strong>{inspection.rescue_copy ? text('rescueVerified') : text('verified')}</strong>
              <span>{inspection.saved_identities} {text('identities')} · {inspection.archives} {text('archives')} · {formatBytes(inspection.bytes, locale)}</span>
              {inspection.recovery_pending && <span>{text('recoveryFlag')}</span>}
              {inspection.diagnostics.length > 0 && <span>{inspection.diagnostics.map(flag => flagLabel(flag, locale)).join(' · ')}</span>}
              <div className="backup-rescue-toggle"><Switch id={restoreConfirmId} aria-label={text(presentation.confirmationKey)} checked={restoreConfirmed} onCheckedChange={setRestoreConfirmed} /><label htmlFor={restoreConfirmId}>{text(presentation.confirmationKey)}</label></div>
              <div className="backup-field">
                <label htmlFor={restorePassId}>{text('restorePass')}</label>
                <Input id={restorePassId} size="small" type="password" value={restorePass} onChange={event => setRestorePass(event.target.value)} autoComplete="new-password" />
              </div>
              <Button variant="secondary" disabled={busy || !canRestoreInspection(inspection, inspectionPath, inputPath, restoreConfirmed, restorePass)} onClick={() => void restoreCopy()}>{text(presentation.actionKey)}</Button>
            </div>}
          </div>
        </div>
        {busy && <p role="status">{text('busy')}</p>}
        {error && <p className="system-feedback error" role="alert">{error}</p>}
        {notice && <p className="system-feedback" role="status">{notice}</p>}
        {receipt && <div className="backup-receipt"><strong>{text('targetResult')}</strong><code>{receipt.path}</code>{receipt.bytes !== undefined && <span>{text('bytes')}: {formatBytes(receipt.bytes, locale)}</span>}{receipt.active_vault_changed === false && !receipt.rescue_copy && <strong>{locale === 'en' ? 'Verified copy created; active vault was not changed.' : '已创建已验证副本；当前身份库未更改。'}</strong>}</div>}
        {!!receipt?.diagnostics?.length && <div className="backup-diagnostics" role="status">{receipt.diagnostics.map(flag => <span key={flag}>{flagLabel(flag, locale)}</span>)}</div>}
        {(receipt?.rescue_copy || inspection?.rescue_copy) && <div className="backup-note">{text('evidenceOnly')}</div>}
      </div>
    </section>
  );
}
