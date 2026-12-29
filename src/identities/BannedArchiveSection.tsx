/**
 * [INPUT]: 已封禁归档身份列表、身份快照、封禁映射表、槽位代理映射、隐私开关及申诉/编辑备注/恢复/详情/删除回调。
 * [OUTPUT]: <BannedArchiveSection /> 可折叠「已封禁 / 归档」管理区（166×286 红灰态封禁卡横轨，禁切 CLI 并保留申诉浏览器入口）。
 * [POS]: identities.tsx 子模块；保持全部 data-banned-* 与无障碍行为 100% 不变。
 * [PROTOCOL]: 变更时更新此头部，然后检查 src/CLAUDE.md
 */
import type {RefObject} from 'react';
import {Button} from 'cromma-ui';
import {DropdownMenu} from 'radix-ui';
import {useI18n} from '../i18n';
import type {BannedAccountEntry, Identity, IdentityState} from '../identity-model';
import type {QuotaBatchTarget} from '../identity-online-quota';
import {maskDisplayName, maskEmailAddress} from '../settings-model';
import {formatCompactProxyEndpoint} from '../smart-relay-model';
import {formatBannedDateShort, IdentityCard, IdentityName} from './IdentityCardPrimitives';

export interface BannedArchiveSectionProps {
  bannedSectionRef: RefObject<HTMLElement | null>;
  bannedRailRef: RefObject<HTMLDivElement | null>;
  bannedRecords: Identity[];
  bannedMap: Record<string, BannedAccountEntry>;
  state: IdentityState | null;
  slotProxies: Record<string, string>;
  focusedCardId: string | null;
  privacyMask: boolean;
  open: boolean;
  onToggleOpen: () => void;
  busy: boolean;
  blocked: boolean;
  batchBusy: boolean;
  loading: boolean;
  onOpenAppealBrowser: (target: QuotaBatchTarget) => Promise<void>;
  onEditNote: (id: string, name: string, email: string | null) => void;
  onRestore: (id: string) => Promise<void>;
  onOpenQuotaDetails: (target: {id: string; name: string; expectedIdentity: string | null}) => void;
  onConfirmDelete: (row: Identity) => void;
}

export function BannedArchiveSection(props: BannedArchiveSectionProps) {
  const {
    bannedSectionRef,
    bannedRailRef,
    bannedRecords,
    bannedMap,
    state,
    slotProxies,
    focusedCardId,
    privacyMask,
    open,
    onToggleOpen,
    busy,
    blocked,
    batchBusy,
    loading,
    onOpenAppealBrowser,
    onEditNote,
    onRestore,
    onOpenQuotaDetails,
    onConfirmDelete,
  } = props;
  const {t, locale} = useI18n();

  if (bannedRecords.length === 0) return null;

  return (
    <section
      ref={bannedSectionRef}
      className={`identity-banned-archive${open ? ' is-open' : ''}`}
      data-banned-identities-section
      data-open={open ? 'true' : 'false'}
      aria-label={t('identities.ban.sectionTitle', {count: bannedRecords.length})}
    >
      <button
        type="button"
        className="identity-banned-trigger"
        data-banned-section-toggle
        aria-expanded={open}
        onClick={onToggleOpen}
      >
        <span className="identity-banned-trigger-main">
          <span className="identity-banned-chevron" aria-hidden="true">
            {open ? '▾' : '▸'}
          </span>
          <strong>{t('identities.ban.sectionTitle', {count: bannedRecords.length})}</strong>
          <span className="identity-banned-subtitle">{t('identities.ban.sectionSubtitle')}</span>
        </span>
        <span className="identity-policy-mode identity-banned-count-pill" data-banned-card-count={bannedRecords.length}>
          {bannedRecords.length}
        </span>
      </button>
      {open && (
        <div
          className="identity-card-rail identity-banned-rail"
          ref={bannedRailRef}
          tabIndex={0}
          role="region"
          aria-label={t('identities.ban.sectionTitle', {count: bannedRecords.length})}
        >
          {bannedRecords.map(row => {
            const summary = state?.summaries?.[row.id];
            const banEntry = bannedMap[row.id];
            const isFocusHighlighted = focusedCardId === row.id;
            const isBrowserBound = Boolean(
              state?.browser.bound_ids.includes(row.id) || state?.slot_browser_proxies?.[row.id],
            );
            const canOpenAppealBrowser = Boolean(
              state?.browser.enabled && isBrowserBound && summary?.quota_identity,
            );
            const boundProxyRaw =
              slotProxies[row.id] ||
              state?.slot_browser_proxies?.[row.id]?.proxy ||
              summary?.proxy ||
              '';
            const shownProxy = boundProxyRaw
              ? privacyMask
                ? t('identities.ban.proxyMasked')
                : formatCompactProxyEndpoint(boundProxyRaw) || boundProxyRaw
              : t('identities.ban.proxyDefault');
            const proxyTitle = boundProxyRaw && !privacyMask ? boundProxyRaw : undefined;
            const reasonLabel = t(
              banEntry?.reason === 'auth_failure'
                ? 'identities.ban.reasonAuth'
                : 'identities.ban.reasonManual',
            );
            const bannedDateText = formatBannedDateShort(banEntry?.banned_at, locale);
            const rawNote = banEntry?.note?.trim() || '';
            const noteText = rawNote
              ? privacyMask
                ? t('warming.hiddenNote')
                : rawNote
              : t('identities.ban.noNote');
            const noteTitle = rawNote && !privacyMask ? rawNote : undefined;
            return (
              <IdentityCard
                key={row.id}
                className={`identity-card identity-card-banned${isFocusHighlighted ? ' is-focus-highlight' : ''}`}
                label={`${maskDisplayName(row.name, summary?.email, privacyMask)} · ${t('identities.ban.badge')}`}
              >
                <div
                  className="identity-banned-card-inner"
                  data-reorder-card-id={row.id}
                  data-banned-card-id={row.id}
                >
                  <div className="identity-card-head">
                    <div className="identity-avatar" aria-hidden="true">
                      {Array.from(row.name)[0]?.toUpperCase()}
                    </div>
                    <span className="identity-live-badge is-banned" data-banned-badge>
                      {t('identities.ban.badge')}
                    </span>
                    <DropdownMenu.Root>
                      <DropdownMenu.Trigger asChild>
                        <button
                          type="button"
                          className="identity-menu-trigger"
                          aria-label={t('identityCard.moreActions')}
                          disabled={busy}
                        >
                          ⋯
                        </button>
                      </DropdownMenu.Trigger>
                      <DropdownMenu.Portal>
                        <DropdownMenu.Content className="identity-menu-content" sideOffset={5} align="end">
                          {isBrowserBound && (
                            <DropdownMenu.Item
                              className="identity-menu-item"
                              data-banned-menu-appeal={row.id}
                              disabled={busy || batchBusy || loading || !canOpenAppealBrowser || !!state?.recovery}
                              onSelect={() => {
                                if (summary?.quota_identity) {
                                  void onOpenAppealBrowser({
                                    account_id: row.id,
                                    expected_identity: summary.quota_identity,
                                  });
                                }
                              }}
                            >
                              {t('identities.ban.openAppealBrowserMenu')}
                            </DropdownMenu.Item>
                          )}
                          <DropdownMenu.Item
                            className="identity-menu-item"
                            data-banned-menu-edit-note={row.id}
                            disabled={blocked}
                            onSelect={() => onEditNote(row.id, row.name, summary?.email ?? null)}
                          >
                            {t('identities.ban.editNoteMenu')}
                          </DropdownMenu.Item>
                          <DropdownMenu.Item
                            className="identity-menu-item"
                            data-banned-menu-restore={row.id}
                            disabled={blocked}
                            onSelect={() => void onRestore(row.id)}
                          >
                            {t('identities.ban.restoreMenu')}
                          </DropdownMenu.Item>
                          <DropdownMenu.Item
                            className="identity-menu-item"
                            data-banned-menu-details={row.id}
                            disabled={busy || loading}
                            onSelect={() =>
                              onOpenQuotaDetails({
                                id: row.id,
                                name: row.name,
                                expectedIdentity: summary?.quota_identity || null,
                              })
                            }
                          >
                            {t('identities.ban.quotaDetailsMenu')}
                          </DropdownMenu.Item>
                          <DropdownMenu.Separator className="identity-menu-separator" />
                          <DropdownMenu.Item
                            className="identity-menu-item danger"
                            data-banned-menu-delete={row.id}
                            disabled={blocked}
                            onSelect={() => onConfirmDelete(row)}
                          >
                            {t('identities.ban.deletePermanentlyMenu')}
                          </DropdownMenu.Item>
                        </DropdownMenu.Content>
                      </DropdownMenu.Portal>
                    </DropdownMenu.Root>
                  </div>
                  <IdentityName
                    name={row.name}
                    email={summary?.email}
                    accountName={summary?.display_name}
                    plan={summary?.plan}
                    privacyMask={privacyMask}
                    saved
                    t={t}
                  />
                  <div className="identity-account identity-email-line saved">
                    {summary?.email ? (
                      <span className="identity-email" title={maskEmailAddress(summary.email, privacyMask)}>
                        {maskEmailAddress(summary.email, privacyMask)}
                      </span>
                    ) : (
                      <span className="identity-account-unknown">{t('identityCard.emailUnavailable')}</span>
                    )}
                  </div>
                  <div className="identity-quota-stack identity-banned-stack">
                    <div className="identity-quota-window identity-banned-info-window">
                      <div className="identity-quota-copy">
                        <strong>{reasonLabel}</strong>
                        <span className="identity-quota-value">{bannedDateText}</span>
                      </div>
                      <span className="identity-banned-note" title={noteTitle}>
                        {noteText}
                      </span>
                    </div>
                    <div className="identity-quota-window identity-banned-route-window">
                      <div className="identity-quota-copy">
                        <strong>{t('identities.ban.proxyLabel')}</strong>
                        <span className="identity-quota-value" title={proxyTitle}>
                          {shownProxy}
                        </span>
                      </div>
                      <span className="identity-banned-isolation">
                        {t(isBrowserBound ? 'identities.ban.appealProfileReady' : 'identities.ban.cliSwitchBlocked')}
                      </span>
                    </div>
                  </div>
                  <div className="identity-card-footer">
                    {canOpenAppealBrowser ? (
                      <Button
                        variant="secondary"
                        size="small"
                        data-banned-appeal-browser={row.id}
                        disabled={busy || batchBusy || loading || !!state?.recovery}
                        onClick={() => {
                          if (summary?.quota_identity) {
                            void onOpenAppealBrowser({
                              account_id: row.id,
                              expected_identity: summary.quota_identity,
                            });
                          }
                        }}
                      >
                        {t('identities.ban.appealBrowserBtn')}
                      </Button>
                    ) : (
                      <Button
                        variant="secondary"
                        size="small"
                        data-banned-restore={row.id}
                        disabled={blocked}
                        onClick={() => void onRestore(row.id)}
                      >
                        {t('identities.ban.restoreShortBtn')}
                      </Button>
                    )}
                  </div>
                </div>
              </IdentityCard>
            );
          })}
        </div>
      )}
    </section>
  );
}
