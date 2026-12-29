/**
 * [INPUT]: 局域网/独立移动端桥接模式、目标客户端、临时内存凭证、RFC1918 IPv4/端口状态、Shadowrocket 链式配置与复制/下载回调。
 * [OUTPUT]: <MobileBridgeCard /> 模块三移动端 KYC 住宅代理扫码桥接卡片（支持 LAN 桥接与独立 Shadowrocket 静态住宅双跳二维码，零落盘口令）。
 * [POS]: risk-verification.tsx 子模块；保持全部 tab/role/aria 与隐私打码语义 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {Button, Input} from 'cromma-ui';
import {CheckTickCircle} from 'cromma-ui/pika';
import {useId} from 'react';
import {useI18n, type I18nKeyNoParams} from '../i18n';
import {
  maskIpAddress,
  type LocalRiskSnapshot,
  type MobileBridgeMode,
  type MobileClientId,
} from '../risk-model';

const MOBILE_CLIENTS: readonly {id: MobileClientId; label: string}[] = [
  {id: 'shadowrocket', label: 'Shadowrocket (iOS)'},
  {id: 'clash-mi', label: 'Clash Mi / FlClash'},
  {id: 'stash', label: 'Stash (iOS)'},
  {id: 'sing-box', label: 'sing-box / NekoBox'},
];

const MOBILE_SR_STEP_TITLE_KEYS: Record<'srStep1' | 'srStep2' | 'srStep3' | 'srStep4', I18nKeyNoParams> = {
  srStep1: 'risk.mobile.srStep1Title',
  srStep2: 'risk.mobile.srStep2Title',
  srStep3: 'risk.mobile.srStep3Title',
  srStep4: 'risk.mobile.srStep4Title',
};

const MOBILE_SR_STEP_DESC_KEYS: Record<'srStep1' | 'srStep2' | 'srStep3' | 'srStep4', I18nKeyNoParams> = {
  srStep1: 'risk.mobile.srStep1Desc',
  srStep2: 'risk.mobile.srStep2Desc',
  srStep3: 'risk.mobile.srStep3Desc',
  srStep4: 'risk.mobile.srStep4Desc',
};

export interface MobileBridgeCardProps {
  local: LocalRiskSnapshot | null;
  privacyMask: boolean;
  bridgeMode: MobileBridgeMode;
  onSelectMode: (mode: MobileBridgeMode) => void;
  client: MobileClientId;
  onSelectClient: (client: MobileClientId) => void;
  publicOrNoLan: boolean;
  lanIp: string;
  onChangeLanIp: (value: string) => void;
  validLanIp: boolean;
  portInput: string;
  onChangePortInput: (value: string) => void;
  validPort: boolean;
  creds: {username: string; password: string} | null;
  onRotateCreds: () => void;
  bridgeArtifact: {qrUri: string; configText: string; filename: string} | null;
  qrSvg: {viewBoxSize: number; path: string} | null;
  openLanBridgePrompt: string;
  closeLanBridgePrompt: string;
  standaloneMobilePrompt: string;
  srHost: string;
  srPort: string;
  srUser: string;
  srPass: string;
  onChangeSrHost: (value: string) => void;
  onChangeSrPort: (value: string) => void;
  onChangeSrUser: (value: string) => void;
  onChangeSrPass: (value: string) => void;
  onClearSrInputs: () => void;
  srStandaloneQrSvg: {viewBoxSize: number; path: string} | null;
  showSrConfText: boolean;
  onToggleSrConfText: () => void;
  srAntiLeakConf: {filename: string; configText: string};
  copiedId: string;
  copyingId: string;
  showMobileFeedback: boolean;
  copyError: boolean;
  onCopyText: (id: string, value: string) => Promise<void>;
  onDownloadTextFile: (filename: string, content: string) => void;
}

export function MobileBridgeCard(props: MobileBridgeCardProps) {
  const {
    local,
    privacyMask,
    bridgeMode,
    onSelectMode,
    client,
    onSelectClient,
    publicOrNoLan,
    lanIp,
    onChangeLanIp,
    validLanIp,
    portInput,
    onChangePortInput,
    validPort,
    creds,
    onRotateCreds,
    bridgeArtifact,
    qrSvg,
    openLanBridgePrompt,
    closeLanBridgePrompt,
    standaloneMobilePrompt,
    srHost,
    srPort,
    srUser,
    srPass,
    onChangeSrHost,
    onChangeSrPort,
    onChangeSrUser,
    onChangeSrPass,
    onClearSrInputs,
    srStandaloneQrSvg,
    showSrConfText,
    onToggleSrConfText,
    srAntiLeakConf,
    copiedId,
    copyingId,
    showMobileFeedback,
    copyError,
    onCopyText,
    onDownloadTextFile,
  } = props;
  const {t} = useI18n();
  const ipInputId = useId();
  const portInputId = useId();
  const srHostId = useId();
  const srPortId = useId();
  const srUserId = useId();
  const srPassId = useId();

  return (
    <section className="settings-card risk-mobile-card">
      <div className="risk-mobile-head">
        <p className="risk-mobile-intro">{t('risk.mobile.whenWhyDesc')}</p>
        <div className="risk-toolbar-row">
          <div className="risk-pill-tabs" role="tablist" aria-label={t('risk.mobile.modeLabel')}>
            <button
              type="button"
              role="tab"
              className="risk-pill-tab"
              aria-selected={bridgeMode === 'lan'}
              onClick={() => onSelectMode('lan')}
            >
              {t('risk.mobile.modeLan')}
            </button>
            <button
              type="button"
              role="tab"
              className="risk-pill-tab"
              aria-selected={bridgeMode === 'standalone'}
              onClick={() => onSelectMode('standalone')}
            >
              {t('risk.mobile.modeStandalone')}
            </button>
          </div>

          <div className="risk-pill-tabs" role="tablist" aria-label={t('risk.mobile.clientLabel')}>
            {MOBILE_CLIENTS.map(item => (
              <button
                key={item.id}
                type="button"
                role="tab"
                className="risk-pill-tab"
                aria-selected={client === item.id}
                onClick={() => onSelectClient(item.id)}
              >
                {item.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {publicOrNoLan && (
        <div className="risk-callout risk-callout-flush" role="note">
          <strong>{t('risk.mobile.publicWanBadge')}</strong>
          <span>{t('risk.mobile.publicWanNotice')}</span>
        </div>
      )}

      {bridgeMode === 'lan' ? (
        <div className="risk-bridge-grid">
          <div className="risk-bridge-form">
            <div className="risk-field-row">
              <div className="risk-field">
                <label htmlFor={ipInputId}>{t('risk.mobile.lanIpLabel')}</label>
                <Input
                  id={ipInputId}
                  value={lanIp}
                  placeholder="192.168.1.10"
                  autoComplete="off"
                  onChange={event => onChangeLanIp(event.target.value)}
                />
                {local && local.system.lan_ipv4_candidates.length > 0 && (
                  <div className="risk-ip-candidates">
                    {local.system.lan_ipv4_candidates.map(candidate => (
                      <button
                        key={candidate}
                        type="button"
                        className="risk-ip-chip"
                        data-active={lanIp.trim() === candidate}
                        onClick={() => onChangeLanIp(candidate)}
                      >
                        {maskIpAddress(candidate, privacyMask)}
                      </button>
                    ))}
                  </div>
                )}
                {!validLanIp && (
                  <span className="risk-field-error">{t('risk.mobile.invalidRfc1918')}</span>
                )}
              </div>

              <div className="risk-field">
                <label htmlFor={portInputId}>{t('risk.mobile.portLabel')}</label>
                <Input
                  id={portInputId}
                  value={portInput}
                  placeholder="7899"
                  autoComplete="off"
                  onChange={event => onChangePortInput(event.target.value)}
                />
                {!validPort && (
                  <span className="risk-field-error">{t('risk.mobile.invalidPort')}</span>
                )}
              </div>
            </div>

            <div className="risk-cred-box">
              <div className="risk-cred-tokens">
                <span>{t('risk.mobile.ephemeralCreds')}</span>
                <code>{creds?.username || '—'}</code>
                <code>{creds ? (privacyMask ? '••••••••••••' : creds.password) : '—'}</code>
              </div>
              <Button variant="secondary" size="small" onClick={onRotateCreds}>
                {t('risk.action.rotateCreds')}
              </Button>
            </div>

            {!creds && <p className="risk-field-error" role="alert">{t('risk_secure_random_unavailable')}</p>}

            <div className="risk-step-actions">
              <div className="risk-step-line">
                <span className="risk-step-label">
                  <span>{t('risk.mobile.lanStep1')}</span>
                </span>
                <Button
                  variant="secondary"
                  size="small"
                  disabled={copyingId !== '' || !validPort || !creds}
                  leftIcon={copiedId === 'open-bridge' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
                  onClick={() => void onCopyText('open-bridge', openLanBridgePrompt)}
                >
                  {t('risk.action.copyOpenBridgePrompt')}
                </Button>
              </div>

              <div className="risk-step-line">
                <span className="risk-step-label">
                  <span>{t('risk.mobile.lanStep2')}</span>
                </span>
                <div className="risk-action-group">
                  <Button
                    variant="secondary"
                    size="small"
                    disabled={!bridgeArtifact || copyingId !== ''}
                    leftIcon={copiedId === 'socks-uri' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
                    onClick={() => bridgeArtifact && void onCopyText('socks-uri', bridgeArtifact.qrUri)}
                  >
                    {t('risk.action.copySocksUri')}
                  </Button>
                  <Button
                    variant="secondary"
                    size="small"
                    disabled={!bridgeArtifact || copyingId !== ''}
                    leftIcon={copiedId === 'mobile-cfg' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
                    onClick={() => bridgeArtifact && void onCopyText('mobile-cfg', bridgeArtifact.configText)}
                  >
                    {t('risk.action.copyMobileConfig')}
                  </Button>
                  <Button
                    variant="secondary"
                    size="small"
                    disabled={!bridgeArtifact}
                    onClick={() =>
                      bridgeArtifact &&
                      onDownloadTextFile(bridgeArtifact.filename, bridgeArtifact.configText)
                    }
                  >
                    {t('risk.action.downloadMobileConfig')}
                  </Button>
                </div>
              </div>

              <div className="risk-step-line">
                <span className="risk-step-label">
                  <span>{t('risk.mobile.lanStep3')}</span>
                </span>
                <Button
                  variant="secondary"
                  size="small"
                  disabled={copyingId !== ''}
                  leftIcon={copiedId === 'close-bridge' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
                  onClick={() => void onCopyText('close-bridge', closeLanBridgePrompt)}
                >
                  {t('risk.action.copyCloseBridgePrompt')}
                </Button>
              </div>
            </div>
          </div>

          <aside className="risk-qr-panel" aria-label={t('risk.mobile.qrPanelLabel')}>
            {qrSvg ? (
              <div className="risk-qr-frame">
                <svg
                  viewBox={`0 0 ${qrSvg.viewBoxSize} ${qrSvg.viewBoxSize}`}
                  shapeRendering="crispEdges"
                  role="img"
                  aria-label={t('risk.mobile.qrAlt')}
                >
                  <rect width={qrSvg.viewBoxSize} height={qrSvg.viewBoxSize} fill="#ffffff" />
                  <path d={qrSvg.path} fill="#141413" />
                </svg>
              </div>
            ) : (
              <div className="risk-qr-empty">{t('risk.mobile.qrNeedValidLan')}</div>
            )}
            <div className="settings-meta-pills risk-qr-pills">
              <span className="settings-meta-pill">{t('risk.security.pillMemoryToken')}</span>
              <span className="settings-meta-pill">{t('risk.security.pillOfflineQr')}</span>
            </div>
            <p className="risk-qr-caption">
              {t(
                client === 'shadowrocket'
                  ? 'risk.mobile.qrHintShadowrocket'
                  : 'risk.mobile.qrHintTunProfile',
              )}
            </p>
          </aside>
        </div>
      ) : client === 'shadowrocket' ? (
        <div className="risk-standalone-box">
          <p className="risk-standalone-intro">{t('risk.mobile.srChainIntro')}</p>
          <div className="risk-standalone-grid">
            <div className="risk-standalone-steps">
              <ol className="risk-sr-guide-list">
                {(['srStep1', 'srStep2', 'srStep3', 'srStep4'] as const).map(key => (
                  <li key={key} className="risk-sr-guide-step">
                    <div className="risk-sr-guide-copy">
                      <strong>{t(MOBILE_SR_STEP_TITLE_KEYS[key])}</strong>
                      <span>{t(MOBILE_SR_STEP_DESC_KEYS[key])}</span>
                    </div>
                  </li>
                ))}
              </ol>
              <div className="risk-callout risk-callout-inline risk-standalone-note" role="note">
                <strong>{t('risk.mobile.srSwitchModeBadge')}</strong>
                <span>{t('risk.mobile.srSwitchModeNote')}</span>
              </div>
            </div>

            <aside className="risk-ephemeral-qr-card" aria-label={t('risk.mobile.srQrTitle')}>
              <div className="risk-ephemeral-qr-head">
                <strong>{t('risk.mobile.srQrTitle')}</strong>
                {(srHost || srPort || srUser || srPass) && (
                  <Button variant="secondary" size="small" onClick={onClearSrInputs}>
                    {t('risk.action.clearMemoryInput')}
                  </Button>
                )}
              </div>
              <div className="risk-mini-fields">
                <div className="risk-field">
                  <label htmlFor={srHostId}>{t('risk.mobile.srHostLabel')}</label>
                  <Input
                    id={srHostId}
                    value={srHost}
                    placeholder="us.example.net"
                    autoComplete="off"
                    onChange={e => {
                      const raw = e.target.value.trim();
                      const urlMatch = raw.match(/^(?:socks5h?:\/\/)?([^:@\s]+):([^@\s]+)@([^:\s/]+):(\d{1,5})$/i);
                      if (urlMatch) {
                        onChangeSrUser(urlMatch[1]);
                        onChangeSrPass(urlMatch[2]);
                        onChangeSrHost(urlMatch[3]);
                        onChangeSrPort(urlMatch[4]);
                        return;
                      }
                      const quadMatch = raw.match(/^([^:\s]+):(\d{1,5}):([^:\s]+):(\S+)$/);
                      if (quadMatch) {
                        onChangeSrHost(quadMatch[1]);
                        onChangeSrPort(quadMatch[2]);
                        onChangeSrUser(quadMatch[3]);
                        onChangeSrPass(quadMatch[4]);
                        return;
                      }
                      const hostPortMatch = raw.match(/^([^:\s]+):(\d{1,5})$/);
                      if (hostPortMatch) {
                        onChangeSrHost(hostPortMatch[1]);
                        onChangeSrPort(hostPortMatch[2]);
                        return;
                      }
                      onChangeSrHost(e.target.value);
                    }}
                  />
                </div>
                <div className="risk-field">
                  <label htmlFor={srPortId}>{t('risk.mobile.srPortLabel')}</label>
                  <Input
                    id={srPortId}
                    value={srPort}
                    placeholder="1080"
                    autoComplete="off"
                    onChange={e => onChangeSrPort(e.target.value)}
                  />
                </div>
              </div>
              <div className="risk-mini-fields">
                <div className="risk-field">
                  <label htmlFor={srUserId}>{t('risk.mobile.srUserLabel')}</label>
                  <Input
                    id={srUserId}
                    value={srUser}
                    placeholder="username"
                    autoComplete="off"
                    onChange={e => onChangeSrUser(e.target.value)}
                  />
                </div>
                <div className="risk-field">
                  <label htmlFor={srPassId}>{t('risk.mobile.srPassLabel')}</label>
                  <Input
                    id={srPassId}
                    type={privacyMask ? 'password' : 'text'}
                    value={srPass}
                    placeholder="password"
                    autoComplete="off"
                    onChange={e => onChangeSrPass(e.target.value)}
                  />
                </div>
              </div>
              <div className="risk-qr-center">
                {srStandaloneQrSvg ? (
                  <div className="risk-qr-frame">
                    <svg
                      viewBox={`0 0 ${srStandaloneQrSvg.viewBoxSize} ${srStandaloneQrSvg.viewBoxSize}`}
                      shapeRendering="crispEdges"
                      role="img"
                      aria-label={t('risk.mobile.qrAlt')}
                    >
                      <rect
                        width={srStandaloneQrSvg.viewBoxSize}
                        height={srStandaloneQrSvg.viewBoxSize}
                        fill="#ffffff"
                      />
                      <path d={srStandaloneQrSvg.path} fill="#141413" />
                    </svg>
                  </div>
                ) : (
                  <div className="risk-qr-empty">{t('risk.mobile.srQrPlaceholder')}</div>
                )}
                <div className="settings-meta-pills risk-qr-pills">
                  <span className="settings-meta-pill">{t('risk.security.pillOfflineQr')}</span>
                </div>
                <p className="risk-qr-caption">{t('risk.mobile.srQrPrivacyHint')}</p>
              </div>
            </aside>
          </div>

          <div className="risk-standalone-footer">
            <div className="risk-standalone-footer-bar">
              <div className="risk-action-group">
                <Button
                  variant="secondary"
                  size="small"
                  aria-expanded={showSrConfText}
                  onClick={onToggleSrConfText}
                >
                  {showSrConfText ? t('risk.action.hideSrConfText') : t('risk.action.showSrConfText')}
                </Button>
                <Button
                  variant="secondary"
                  size="small"
                  disabled={copyingId !== ''}
                  leftIcon={
                    copiedId === 'standalone-mobile' ? <CheckTickCircle size={14} aria-hidden /> : undefined
                  }
                  onClick={() => void onCopyText('standalone-mobile', standaloneMobilePrompt)}
                >
                  {t('risk.action.copyStandalonePrompt')}
                </Button>
              </div>
            </div>
            {showSrConfText && (
              <div className="risk-conf-preview-wrap">
                <div className="risk-conf-preview-head">
                  <span>{srAntiLeakConf.filename}</span>
                  <Button
                    variant="secondary"
                    size="small"
                    disabled={copyingId !== ''}
                    leftIcon={copiedId === 'sr-antileak' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
                    onClick={() => void onCopyText('sr-antileak', srAntiLeakConf.configText)}
                  >
                    {t('risk.action.copySrAntiLeakConf')}
                  </Button>
                </div>
                <pre className="risk-conf-preview" tabIndex={0}>
                  {srAntiLeakConf.configText}
                </pre>
              </div>
            )}
          </div>
        </div>
      ) : (
        <div className="risk-standalone-box is-compact">
          <p>{t('risk.mobile.standaloneDesc')}</p>
          <div className="risk-standalone-compact-bar">
            <p>{t('risk.mobile.standaloneRuleSummary')}</p>
            <Button
              variant="secondary"
              size="small"
              disabled={copyingId !== ''}
              leftIcon={copiedId === 'standalone-mobile' ? <CheckTickCircle size={14} aria-hidden /> : undefined}
              onClick={() => void onCopyText('standalone-mobile', standaloneMobilePrompt)}
            >
              {t('risk.action.copyStandalonePrompt')}
            </Button>
          </div>
        </div>
      )}

      {showMobileFeedback && (
        <p className={`risk-copy-feedback${copyError ? ' error' : ''}`} role={copyError ? 'alert' : 'status'}>
          {copyError ? t('network.copyFailed') : t('risk.feedback.copied')}
        </p>
      )}
    </section>
  );
}
