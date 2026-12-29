// AUTO-GENERATED FROM src-tauri/src/main.rs & #[tauri::command] — DO NOT EDIT
// IPC_BINDINGS_SHA256: 436ecb13a4c384721004598f056ede4be7c1f72768f48be7f5ba1e91b523772a
// Regenerate with: python scripts/gen_ipc_bindings.py
/**
 * [INPUT]: src-tauri/src/main.rs generate_handler![] (112 commands) and Rust #[tauri::command] signatures.
 * [OUTPUT]: Compile-time TauriCommandName union, TauriCommandArgs parameter map, ORPHAN_DEPRECATED_COMMANDS list, and IPC_BINDINGS_SHA256.
 * [POS]: L3 generated IPC contract consumed by src/ipc/client.ts AppTransport.
 * [PROTOCOL]: Run `python scripts/gen_ipc_bindings.py` after adding or changing any #[tauri::command].
 */

export const IPC_BINDINGS_SHA256 = "436ecb13a4c384721004598f056ede4be7c1f72768f48be7f5ba1e91b523772a" as const;
export const TAURI_COMMAND_COUNT = 112 as const;

export const TAURI_COMMANDS = [
  "ui_language_read",
  "ui_language_write",
  "ui_privacy_read",
  "ui_privacy_write",
  "ui_appearance_read",
  "ui_appearance_write",
  "ui_wallpaper_read",
  "ui_wallpaper_write",
  "ui_wallpaper_clear",
  "monitor_window_state",
  "monitor_window_set_open",
  "monitor_window_set_always_on_top",
  "monitor_window_set_compact",
  "monitor_window_set_locked",
  "monitor_window_set_click_through",
  "monitor_window_set_auto_hide",
  "monitor_window_set_collapsed",
  "monitor_window_snap_edge",
  "monitor_window_start_drag",
  "monitor_live_telemetry",
  "quota_setup_status",
  "runtime_platform",
  "open_permissions",
  "unlock_keychain",
  "copy_result",
  "cleaner_scan",
  "cleaner_stop",
  "cleaner_processes",
  "claude_residue_scan",
  "claude_residue_clean",
  "identities_read",
  "identities_live_sessions",
  "identities_latest_handoff",
  "identities_dismiss_handoff",
  "identities_warming_create",
  "identities_warming_update",
  "identities_warming_open",
  "identities_warming_promote",
  "identities_warming_delete",
  "identities_warming_probe_check",
  "identities_refresh_quota",
  "identities_wakeup_quota_window",
  "identities_wakeup_state",
  "identities_wakeup_configure",
  "identities_wakeup_migrate",
  "identities_wakeup_resume",
  "identities_refresh_all_quotas",
  "identities_quota_revision",
  "identities_quota_batch_state",
  "identities_cancel_quota_batch",
  "identities_set_subscription_expiry",
  "identities_orchestrator_state",
  "identities_orchestrator_configure",
  "identities_orchestrator_clear_cooldown",
  "identities_install_cli_wrappers",
  "identities_release_cli_slot",
  "identities_launch_relay_cli",
  "identities_sync_browser_proxy",
  "identities_apply_active_slot_proxy",
  "identities_sync_subscription",
  "usage_statistics_read",
  "usage_request_logs_read",
  "usage_attribution_read",
  "usage_attribution_set",
  "usage_attribution_clear",
  "identities_backup_location",
  "identities_backup_open_location",
  "identities_backup_preview",
  "identities_backup_export",
  "identities_backup_inspect",
  "identities_backup_restore_new",
  "identities_browser",
  "browser_open_identity_profile",
  "identities_stop",
  "identities_save",
  "identities_switch",
  "identities_rename",
  "identities_delete",
  "identities_set_banned",
  "claude_cli_read",
  "claude_cli_check",
  "claude_cli_manage",
  "get_regions",
  "system_read",
  "system_set_timezone",
  "system_set_language",
  "system_disable_location",
  "system_open_settings",
  "system_set_region",
  "system_change_history",
  "system_change_restore_plan",
  "system_change_restore",
  "browser_read",
  "browser_runtime_read",
  "browser_return_to_cli",
  "browser_save",
  "browser_check_proxy_migration",
  "browser_launch",
  "browser_quit",
  "browser_clear",
  "browser_check",
  "browser_align",
  "browser_default_read",
  "browser_set_default",
  "browser_open_usage",
  "browser_kill_switch_state",
  "browser_kill_switch_dismiss",
  "browser_kill_switch_acknowledge_purity",
  "browser_kill_switch_set_enabled",
  "network_diagnose_domains",
  "risk_inspect_local_env",
  "risk_probe_consistency",
] as const;

export type TauriCommandName = (typeof TAURI_COMMANDS)[number];

export interface TauriCommandArgs {
  ui_language_read: Record<string, never>;
  ui_language_write: { language: string };
  ui_privacy_read: Record<string, never>;
  ui_privacy_write: { masked: boolean };
  ui_appearance_read: Record<string, never>;
  ui_appearance_write: { prefs: Record<string, unknown> };
  ui_wallpaper_read: Record<string, never>;
  ui_wallpaper_write: { wallpaper: Record<string, unknown> };
  ui_wallpaper_clear: Record<string, never>;
  monitor_window_state: Record<string, never>;
  monitor_window_set_open: { open: boolean };
  monitor_window_set_always_on_top: { alwaysOnTop: boolean };
  monitor_window_set_compact: { compact: boolean };
  monitor_window_set_locked: { locked: boolean };
  monitor_window_set_click_through: { clickThrough: boolean };
  monitor_window_set_auto_hide: { autoHide: boolean };
  monitor_window_set_collapsed: { collapsed: boolean };
  monitor_window_snap_edge: Record<string, never>;
  monitor_window_start_drag: Record<string, never>;
  monitor_live_telemetry: Record<string, never>;
  quota_setup_status: Record<string, never>;
  runtime_platform: Record<string, never>;
  open_permissions: Record<string, never>;
  unlock_keychain: Record<string, never>;
  copy_result: { text: string };
  cleaner_scan: { orgId?: string | null; folder?: string | null; onProgress: unknown };
  cleaner_stop: Record<string, never>;
  cleaner_processes: Record<string, never>;
  claude_residue_scan: { onProgress: unknown };
  claude_residue_clean: { ids: string[]; onProgress: unknown };
  identities_read: Record<string, never>;
  identities_live_sessions: Record<string, never>;
  identities_latest_handoff: Record<string, never>;
  identities_dismiss_handoff: Record<string, never>;
  identities_warming_create: { name: string; email?: string | null; note?: string | null; stage: Record<string, unknown>; createdYmd: string; openMode: string; onProgress: unknown };
  identities_warming_update: { id: string; name: string; email?: string | null; note?: string | null; stage: Record<string, unknown>; createdYmd: string; registeredCountry?: string | null; registeredTimezone?: string | null };
  identities_warming_open: { id: string; openMode: string; onProgress: unknown };
  identities_warming_promote: { id: string; currentName: string; policy: Record<string, unknown>; onProgress: unknown };
  identities_warming_delete: { id: string; deleteBrowser: boolean };
  identities_warming_probe_check: { id: string; lockCurrent?: boolean | null; expectedIp?: string | null };
  identities_refresh_quota: { accountId: string; expectedIdentity: string };
  identities_wakeup_quota_window: { accountId: string; expectedIdentity: string; trigger?: string | null; expiredResetAt?: number | null };
  identities_wakeup_state: Record<string, never>;
  identities_wakeup_configure: { config: Record<string, unknown> };
  identities_wakeup_migrate: { migration: Record<string, unknown> };
  identities_wakeup_resume: { expectedIdentity: string };
  identities_refresh_all_quotas: { targets: Record<string, unknown>[]; requestId: string; allowBrowserFallback?: boolean | null };
  identities_quota_revision: Record<string, never>;
  identities_quota_batch_state: { requestId?: string | null };
  identities_cancel_quota_batch: { requestId: string };
  identities_set_subscription_expiry: { accountId: string; expectedIdentity?: string | null; expiryYmd?: string | null; rechargeYmd?: string | null; manualPlan?: string | null; manualResetsRemaining?: number | null; manualResetsExpiryYmd?: string | null };
  identities_orchestrator_state: Record<string, never>;
  identities_orchestrator_configure: { config: Record<string, unknown> };
  identities_orchestrator_clear_cooldown: { id: string };
  identities_install_cli_wrappers: Record<string, never>;
  identities_release_cli_slot: { recordId: string };
  identities_launch_relay_cli: { cwd?: string | null; autoContinue?: boolean | null };
  identities_sync_browser_proxy: { id: string };
  identities_apply_active_slot_proxy: Record<string, never>;
  identities_sync_subscription: { expectedIdentity: string; accountId?: string | null };
  usage_statistics_read: { period: string; accountId?: string | null; offsetMinutes: number; fallbackAccountName?: string | null; timezone?: string | null };
  usage_request_logs_read: { period: string; accountId?: string | null; model?: string | null; effort?: string | null; sourceFilter?: string | null; sessionKey?: string | null; search?: string | null; sortBy?: string | null; sortDir?: string | null; page?: number | null; pageSize?: number | null; offsetMinutes: number; timezone?: string | null };
  usage_attribution_read: Record<string, never>;
  usage_attribution_set: { accountId: string };
  usage_attribution_clear: Record<string, never>;
  identities_backup_location: Record<string, never>;
  identities_backup_open_location: Record<string, never>;
  identities_backup_preview: Record<string, never>;
  identities_backup_export: { path: string; passphrase: string; confirmation: string; rescueMode: boolean };
  identities_backup_inspect: { path: string; passphrase: string };
  identities_backup_restore_new: { path: string; passphrase: string };
  identities_browser: { enabled: boolean; useExisting: boolean };
  browser_open_identity_profile: { accountId: string; expectedIdentity: string; openMode?: string | null };
  identities_stop: { onProgress?: Record<string, unknown> | null };
  identities_save: { currentName: string; policy: Record<string, unknown>; onProgress: unknown };
  identities_switch: { targetId: string; currentName: string; policy: Record<string, unknown>; recover: boolean; onProgress: unknown };
  identities_rename: { id: string; value: string };
  identities_delete: { id: string; policy: Record<string, unknown>; deleteBrowser?: boolean | null; onProgress: unknown };
  identities_set_banned: { id: string; banned: boolean; reason?: string | null; note?: string | null };
  claude_cli_read: Record<string, never>;
  claude_cli_check: Record<string, never>;
  claude_cli_manage: { action: string; onProgress: unknown };
  get_regions: Record<string, never>;
  system_read: Record<string, never>;
  system_set_timezone: { timezone: string };
  system_set_language: { language: string };
  system_disable_location: Record<string, never>;
  system_open_settings: { pane: string };
  system_set_region: { region: string };
  system_change_history: Record<string, never>;
  system_change_restore_plan: { id: string };
  system_change_restore: { id: string; fields: string[] };
  browser_read: Record<string, never>;
  browser_runtime_read: Record<string, never>;
  browser_return_to_cli: { expectedIdentity: string; openMode?: string | null; onProgress?: Record<string, unknown> | null };
  browser_save: { config: Record<string, unknown>; confirmMigration?: boolean | null; confirmedExitIp?: string | null; expectedSlot?: string | null };
  browser_check_proxy_migration: { proxy: string };
  browser_launch: { onProgress: unknown };
  browser_quit: Record<string, never>;
  browser_clear: { includeSiteData: boolean; resetProfile?: boolean | null; onProgress: unknown };
  browser_check: Record<string, never>;
  browser_align: { onProgress: unknown };
  browser_default_read: Record<string, never>;
  browser_set_default: Record<string, never>;
  browser_open_usage: { expectedIdentity: string; onProgress?: Record<string, unknown> | null };
  browser_kill_switch_state: Record<string, never>;
  browser_kill_switch_dismiss: { targetSlot?: string | null };
  browser_kill_switch_acknowledge_purity: { targetSlot?: string | null; observedIp?: string | null };
  browser_kill_switch_set_enabled: { enabled: boolean };
  network_diagnose_domains: Record<string, never>;
  risk_inspect_local_env: { targetKey?: string | null };
  risk_probe_consistency: { targetKey?: string | null };
}

export type TauriCommandArgsInput<C extends TauriCommandName> =
  keyof TauriCommandArgs[C] extends never
    ? [args?: Record<string, never>]
    : {} extends TauriCommandArgs[C]
      ? [args?: TauriCommandArgs[C]]
      : [args: TauriCommandArgs[C]];

/**
 * Commands registered in main.rs with zero static production invoke() sites under src/.
 * Retained for backwards compatibility, test harnesses, or explicit deprecation tracking.
 */
export const ORPHAN_DEPRECATED_COMMANDS = [
  "runtime_platform",
  "open_permissions",
  "cleaner_scan",
  "cleaner_stop",
  "cleaner_processes",
  "identities_dismiss_handoff",
  "identities_refresh_quota",
  "identities_release_cli_slot",
  "usage_attribution_read",
  "usage_attribution_set",
  "usage_attribution_clear",
  "get_regions",
  "system_set_region",
  "system_change_history",
  "system_change_restore_plan",
  "system_change_restore",
  "browser_default_read",
  "browser_set_default",
  "browser_kill_switch_acknowledge_purity",
] as const;

export type OrphanDeprecatedCommand = (typeof ORPHAN_DEPRECATED_COMMANDS)[number];
