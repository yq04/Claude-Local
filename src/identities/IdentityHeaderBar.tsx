/**
 * [INPUT]: 自动续杯状态、智能接力配置、悬浮窗状态（useMonitorWindowState）、本地额度同步态与更多菜单回调。
 * [OUTPUT]: <IdentityHeaderBar /> 身份管理页顶部标题与操作栏（续杯/接力胶囊、悬浮窗开关、本地同步与溢出菜单）。
 * [POS]: identities.tsx 子模块；保持全部 data-*、aria-label 与按键焦点语义 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import {Button} from 'cromma-ui';
import {CheckTickCircle, Refresh} from 'cromma-ui/pika';
import {DropdownMenu} from 'radix-ui';
import {useI18n} from '../i18n';
import {formatMinuteOfDay, type AutoWakeupConfig, type NativeWakeupSnapshot} from '../identity-online-quota';
import {RELAY_STRATEGY_KEYS} from '../shared/i18n-maps';
import {updateSmartRelayConfig, type SmartRelayConfig} from '../smart-relay-model';

export interface IdentityHeaderBarProps {
  autoWakeConfig: AutoWakeupConfig;
  autoWakeSaving: boolean;
  nativeWakeupStatus: NativeWakeupSnapshot['status'];
  onUpdateAutoWakeConfig: (patch: Partial<AutoWakeupConfig>) => Promise<unknown>;
  onOpenOnlinePanel: () => void;
  smartRelay: SmartRelayConfig;
  blocked: boolean;
  onOpenRelayPanel: () => void;
  monitorOpen: boolean;
  monitorClickThrough: boolean;
  onToggleMonitorWindow: () => Promise<void>;
  actionLocked: boolean;
  loading: boolean;
  manualSyncing: boolean;
  syncedFeedback: boolean;
  onManualSyncLocalQuota: () => Promise<void>;
  batchBusy: boolean;
  browserEnabled: boolean;
  quotaTargetsCount: number;
  onOpenAllAccountUsagePages: () => Promise<void>;
  hasCustomOrder: boolean;
  onResetCardOrder: () => void;
}

export function IdentityHeaderBar(props: IdentityHeaderBarProps) {
  const {
    autoWakeConfig,
    autoWakeSaving,
    nativeWakeupStatus,
    onUpdateAutoWakeConfig,
    onOpenOnlinePanel,
    smartRelay,
    blocked,
    onOpenRelayPanel,
    monitorOpen,
    monitorClickThrough,
    onToggleMonitorWindow,
    actionLocked,
    loading,
    manualSyncing,
    syncedFeedback,
    onManualSyncLocalQuota,
    batchBusy,
    browserEnabled,
    quotaTargetsCount,
    onOpenAllAccountUsagePages,
    hasCustomOrder,
    onResetCardOrder,
  } = props;
  const {t} = useI18n();

  return (
    <header className="cleanup-title">
      <h1>{t('身份管理')}</h1>
      <div className="identity-header-actions">
        <div className="identity-header-group identity-header-primary">
          <div className={`wakeup-header-pill${autoWakeConfig.enabled ? ' is-enabled' : ''}`}>
            <Button
              variant="secondary"
              size="small"
              className={`monitor-toggle-btn wakeup-toggle-btn${autoWakeConfig.enabled ? ' is-enabled' : ''}`}
              title={t('wakeup.toggleHint')}
              disabled={autoWakeSaving || nativeWakeupStatus === 'loading' || nativeWakeupStatus === 'storage_error'}
              onClick={() => void onUpdateAutoWakeConfig({enabled: !autoWakeConfig.enabled})}
            >
              <span className={`monitor-toggle-dot${autoWakeConfig.enabled ? ' is-open' : ''}`} aria-hidden="true" />
              {t(autoWakeConfig.enabled ? 'wakeup.toggleOn' : 'wakeup.toggleOff')}
            </Button>
            <button
              type="button"
              className="wakeup-config-trigger"
              title={t('wakeup.configureWindow')}
              aria-label={t('wakeup.configureWindow')}
              onClick={onOpenOnlinePanel}
            >
              {autoWakeConfig.useTimeWindow
                ? `${formatMinuteOfDay(autoWakeConfig.startMinute)}-${formatMinuteOfDay(autoWakeConfig.endMinute)}`
                : t('wakeup.presetAllDay')}
            </button>
          </div>
          <div className={`relay-header-pill${smartRelay.enabled ? ' is-enabled' : ''}`} data-smart-relay-pill>
            <Button
              variant="secondary"
              size="small"
              className={`monitor-toggle-btn relay-toggle-btn${smartRelay.enabled ? ' is-enabled' : ''}`}
              title={t('relay.toggleHint')}
              disabled={blocked}
              onClick={() => updateSmartRelayConfig({enabled: !smartRelay.enabled})}
            >
              <span className={`monitor-toggle-dot${smartRelay.enabled ? ' is-open' : ''}`} aria-hidden="true" />
              {t(smartRelay.enabled ? 'relay.toggleOn' : 'relay.toggleOff')}
            </Button>
            <button
              type="button"
              className="relay-config-trigger"
              data-smart-relay-trigger
              title={t('relay.configureButton')}
              aria-label={t('relay.configureButton')}
              onClick={onOpenRelayPanel}
            >
              {t(RELAY_STRATEGY_KEYS[smartRelay.strategy])}
            </button>
          </div>
        </div>
        <div className="identity-header-group identity-header-secondary">
          <Button
            variant="secondary"
            size="small"
            className={`monitor-toggle-btn${monitorOpen && monitorClickThrough ? ' is-click-through' : ''}`}
            title={monitorOpen && monitorClickThrough ? t('monitor.toggleGhostHint') : t('monitor.toggleHint')}
            onClick={() => void onToggleMonitorWindow()}
          >
            <span
              className={`monitor-toggle-dot${monitorOpen ? (monitorClickThrough ? ' is-click-through' : ' is-open') : ''}`}
              aria-hidden="true"
            />
            {monitorOpen && monitorClickThrough
              ? t('monitor.toggleButtonGhost')
              : t(monitorOpen ? 'monitor.toggleButtonOpen' : 'monitor.toggleButton')}
          </Button>
          <Button
            variant="secondary"
            size="small"
            data-quota-sync
            aria-label={t('identityCard.localQuotaSync')}
            disabled={actionLocked || loading || manualSyncing}
            loading={loading || manualSyncing}
            leftIcon={
              syncedFeedback && !loading && !manualSyncing ? (
                <CheckTickCircle aria-hidden="true" size={15} />
              ) : (
                <Refresh aria-hidden size={16} className={loading || manualSyncing ? 'spin' : ''} />
              )
            }
            title={t('identityCard.localQuotaSync')}
            onClick={() => void onManualSyncLocalQuota()}
          >
            {syncedFeedback && !loading && !manualSyncing ? t('identityCard.localQuotaSynced') : t('identityCard.localQuotaSync')}
          </Button>
          <DropdownMenu.Root>
            <DropdownMenu.Trigger asChild>
              <button
                type="button"
                className="identity-menu-trigger identity-header-menu-trigger"
                aria-label={t('identityCard.quotaMoreActions')}
                title={t('identityCard.quotaMoreActions')}
              >
                ⋯
              </button>
            </DropdownMenu.Trigger>
            <DropdownMenu.Portal>
              <DropdownMenu.Content className="identity-menu-content" sideOffset={5} align="end">
                <DropdownMenu.Item className="identity-menu-item" onSelect={onOpenRelayPanel}>
                  {t('relay.dialogTitle')}
                </DropdownMenu.Item>
                <DropdownMenu.Item className="identity-menu-item" onSelect={onOpenOnlinePanel}>
                  {t('identityCard.onlineQuery')}
                </DropdownMenu.Item>
                <DropdownMenu.Item
                  className="identity-menu-item"
                  disabled={actionLocked || batchBusy || loading || !browserEnabled || quotaTargetsCount === 0}
                  onSelect={() => void onOpenAllAccountUsagePages()}
                >
                  {t('browser.openAllAccountUsage')}
                </DropdownMenu.Item>
                {hasCustomOrder && (
                  <>
                    <DropdownMenu.Separator className="identity-menu-separator" />
                    <DropdownMenu.Item className="identity-menu-item" onSelect={onResetCardOrder}>
                      {t('identityCard.resetCardOrder')}
                    </DropdownMenu.Item>
                  </>
                )}
              </DropdownMenu.Content>
            </DropdownMenu.Portal>
          </DropdownMenu.Root>
        </div>
      </div>
    </header>
  );
}
