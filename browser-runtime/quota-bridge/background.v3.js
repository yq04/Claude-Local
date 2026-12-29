// [INPUT]: Explicit local pairing ticket, sender.frameId === 0 tab messages, bounded Claude account/org candidates, and projected metadata (subscription, usage, optional kyc_status).
// [OUTPUT]: Versioned MV3 bridge service worker (v3 / protocolVersion: 2) with session-persisted + synchronously reserved consumed-nonce replay guards (surviving SW sleep/restart and closing pre-await double-delivery races), nonce/tab-bound pairing (`tab:{id}` in `chrome.storage.session`), `/login*` fast-fail claim support, and bounded-retry callback (80ms/200ms on network throw, no retry on HTTP 4xx/5xx) after fingerprint matching, or an allowlisted failure with no account payload.
// [POS]: Fixed versioned MV3 bridge service worker (`background.v3.js`); fingerprint stays in session storage and never reaches claude.ai.
"use strict";

const PROTOCOL_VERSION = 2;
const consumed = new Set();
const inFlightDelivery = new Set();
const CONSUMED_PREFIX = "consumed:";
const UUID = /^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/i;
const FAILURES = new Set(["identity_unavailable", "identity_changed", "usage_unavailable",
  "web_auth_required", "web_access_denied", "request_timeout", "invalid_response"]);

function isUsageSyncUrl(tab) {
  if (tab.origin !== "https://claude.ai") return false;
  if (tab.pathname === "/settings/usage") return true;
  return tab.pathname === "/new" && tab.hash.startsWith("#settings/usage");
}

function isLoginRedirectUrl(tab) {
  return tab.origin === "https://claude.ai" &&
    (tab.pathname === "/login" || tab.pathname.startsWith("/login/"));
}

function consumedKeyFor(nonce) {
  return `${CONSUMED_PREFIX}${nonce}`;
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (sender.id !== chrome.runtime.id || !sender.tab?.id || !sender.tab?.url || sender.frameId !== 0) return;
  if (message?.kind === "claude-local-quota-pair") {
    void pair(message, sender).then(sendResponse, () => sendResponse({ paired: false }));
    return true;
  }
  if (message?.kind === "claude-local-quota-claim") {
    void claimTabTask(message, sender).then(sendResponse, () => sendResponse({ nonce: null }));
    return true;
  }
  if (message?.kind === "claude-local-quota-candidates") {
    void matchCandidates(message, sender).then(sendResponse, () => sendResponse({ matched: null }));
    return true;
  }
  if (message?.kind === "claude-local-quota-snapshot") {
    void deliver(message, sender).then(sendResponse, () => sendResponse({ ok: false }));
    return true;
  }
});

async function pair(message, sender) {
  if (sender.id !== chrome.runtime.id || sender.frameId !== 0 || !sender.tab?.id || !sender.tab?.url) {
    return { paired: false };
  }
  const tab = new URL(sender.tab.url);
  const nonce = message.nonce;
  const fragment = new URLSearchParams(tab.hash.slice(1));
  const quotaIdentity = message.quotaIdentity;
  if (tab.protocol !== "http:" || tab.hostname !== "127.0.0.1" ||
      !Number.isInteger(Number(tab.port)) || Number(tab.port) < 1 || Number(tab.port) > 65535 ||
      !/^\/[a-f0-9]{48}\/browser\.html$/.test(tab.pathname) ||
      fragment.get("quota-sync") !== nonce || fragment.get("quota_identity") !== quotaIdentity ||
      !/^[a-f0-9]{48}$/.test(nonce) || !/^[a-f0-9]{64}$/.test(quotaIdentity) ||
      consumed.has(nonce) || inFlightDelivery.has(nonce)) return { paired: false };
  const callbackUrl = new URL(tab.pathname.replace(/\/browser\.html$/, "/quota-sync"), tab.origin);
  const expiresAt = Date.now() + 90_000;
  const value = {
    callbackUrl: callbackUrl.href,
    tabId: sender.tab.id,
    expectedHash: quotaIdentity,
    expiresAt
  };
  const consumedKey = consumedKeyFor(nonce);
  const existing = await chrome.storage.session.get([nonce, consumedKey]);
  if (existing[nonce] || existing[consumedKey]) {
    if (existing[consumedKey]) consumed.add(nonce);
    return { paired: false };
  }
  const tabKey = `tab:${sender.tab.id}`;
  await chrome.storage.session.set({
    [nonce]: value,
    [tabKey]: { nonce, expiresAt }
  });
  return { paired: true, protocolVersion: PROTOCOL_VERSION };
}

async function claimTabTask(_message, sender) {
  if (sender.id !== chrome.runtime.id || sender.frameId !== 0 || !sender.tab?.id || !sender.tab?.url) {
    return { nonce: null };
  }
  const tab = new URL(sender.tab.url);
  if (!isUsageSyncUrl(tab) && !isLoginRedirectUrl(tab)) {
    return { nonce: null };
  }
  const tabKey = `tab:${sender.tab.id}`;
  const tabStored = await chrome.storage.session.get(tabKey);
  const ticket = tabStored[tabKey];
  const nonce = ticket?.nonce;
  if (typeof nonce !== "string" || !/^[a-f0-9]{48}$/.test(nonce) ||
      !ticket.expiresAt || ticket.expiresAt <= Date.now() ||
      consumed.has(nonce) || inFlightDelivery.has(nonce)) {
    if (ticket) await chrome.storage.session.remove(tabKey);
    return { nonce: null };
  }
  const consumedKey = consumedKeyFor(nonce);
  const stored = await chrome.storage.session.get([nonce, consumedKey]);
  if (stored[consumedKey]) {
    consumed.add(nonce);
    await chrome.storage.session.remove(tabKey);
    return { nonce: null };
  }
  const paired = stored[nonce];
  if (!paired || paired.tabId !== sender.tab.id || paired.expiresAt <= Date.now()) {
    await chrome.storage.session.remove(tabKey);
    return { nonce: null };
  }
  return { nonce };
}

async function matchCandidates(message, sender) {
  const nonce = message.nonce;
  const tab = new URL(sender.tab.url);
  if (sender.id !== chrome.runtime.id || sender.frameId !== 0 ||
      tab.origin !== "https://claude.ai" ||
      !/^[a-f0-9]{48}$/.test(nonce) || consumed.has(nonce) || inFlightDelivery.has(nonce)) {
    return { matched: null };
  }
  const consumedKey = consumedKeyFor(nonce);
  const stored = await chrome.storage.session.get([nonce, consumedKey]);
  if (stored[consumedKey]) {
    consumed.add(nonce);
    return { matched: null };
  }
  const paired = stored[nonce];
  if (!paired || paired.tabId !== sender.tab.id || paired.expiresAt <= Date.now()) return { matched: null };
  const accountUuids = [...new Set((Array.isArray(message.accountUuids) ? message.accountUuids : [])
    .filter((value) => typeof value === "string" && UUID.test(value)).slice(0, 8))];
  const emails = [...new Set((Array.isArray(message.emails) ? message.emails : [])
    .filter((value) => typeof value === "string" && value.trim() && value.length <= 320)
    .map((value) => value.trim().toLowerCase()).slice(0, 8))];
  const organizations = [...new Set((Array.isArray(message.organizationUuids) ? message.organizationUuids : [])
    .filter((value) => typeof value === "string" && UUID.test(value)).slice(0, 100))];
  const matches = new Map();
  for (const accountUuid of accountUuids) {
    for (const email of emails) {
      for (const organizationUuid of organizations) {
        const bytes = new TextEncoder().encode(JSON.stringify([accountUuid.trim(), email, organizationUuid.trim()]));
        const digest = await crypto.subtle.digest("SHA-256", bytes);
        const hash = [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
        if (hash === paired.expectedHash) {
          const pair = { account_uuid: accountUuid.trim(), organization_uuid: organizationUuid.trim() };
          matches.set(JSON.stringify(pair), pair);
        }
      }
    }
  }
  if (matches.size !== 1) return { matched: null };
  const [selected] = matches.values();
  if (paired.selected && (paired.selected.account_uuid !== selected.account_uuid ||
      paired.selected.organization_uuid !== selected.organization_uuid)) {
    return { matched: null };
  }
  await chrome.storage.session.set({ [nonce]: { ...paired, selected } });
  return { matched: selected };
}

async function deliver(message, sender) {
  const nonce = message.nonce;
  const tab = new URL(sender.tab.url);
  if (sender.id !== chrome.runtime.id || sender.frameId !== 0 ||
      tab.origin !== "https://claude.ai" ||
      !/^[a-f0-9]{48}$/.test(nonce) || consumed.has(nonce) || inFlightDelivery.has(nonce)) {
    return { ok: false };
  }
  // Synchronously reserve this nonce before the first `await` to eliminate any concurrent
  // double-delivery window across overlapping messages.
  inFlightDelivery.add(nonce);
  try {
    const consumedKey = consumedKeyFor(nonce);
    const stored = await chrome.storage.session.get([nonce, consumedKey]);
    if (stored[consumedKey]) {
      consumed.add(nonce);
      return { ok: false };
    }
    const paired = stored[nonce];
    if (!paired || paired.tabId !== sender.tab.id || paired.expiresAt <= Date.now()) return { ok: false };
    const callback = new URL(paired.callbackUrl);
    if (callback.protocol !== "http:" || callback.hostname !== "127.0.0.1" ||
        !/^\/[a-f0-9]{48}\/quota-sync$/.test(callback.pathname) ||
        !Number.isInteger(Number(callback.port)) ||
        Number(callback.port) < 1 || Number(callback.port) > 65535) return { ok: false };
    consumed.add(nonce);
    // Persist consumed marker in `chrome.storage.session` so MV3 SW sleep/restart cannot
    // forget a consumed nonce and allow replay.
    await chrome.storage.session.set({ [consumedKey]: Date.now() });
    await chrome.storage.session.remove([nonce, `tab:${sender.tab.id}`]);
    const snapshot = message.snapshot;
    if (!snapshot || snapshot.nonce !== nonce) return { ok: false };
    const failure = FAILURES.has(snapshot.failure);
    if (snapshot.failure !== undefined && !failure) return { ok: false };
    if (!failure && (!paired.selected || snapshot.account_uuid !== paired.selected.account_uuid ||
        snapshot.organization_uuid !== paired.selected.organization_uuid)) return { ok: false };
    const safeSnapshot = failure ? { nonce, failure: snapshot.failure } : projectSnapshot(snapshot, paired.selected);
    const RETRY_DELAYS_MS = [80, 200];
    const requestInit = {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(safeSnapshot),
      cache: "no-store",
      credentials: "omit",
      redirect: "error"
    };
    for (let attempt = 0; attempt <= RETRY_DELAYS_MS.length; attempt++) {
      try {
        const response = await fetch(callback.href, requestInit);
        return { ok: response.ok };
      } catch (_err) {
        if (attempt >= RETRY_DELAYS_MS.length) {
          return { ok: false };
        }
        await new Promise((resolve) => setTimeout(resolve, RETRY_DELAYS_MS[attempt]));
      }
    }
    return { ok: false };
  } finally {
    inFlightDelivery.delete(nonce);
  }
}

function projectSnapshot(snapshot, selected) {
  const safe = {
    nonce: snapshot.nonce,
    account_uuid: selected.account_uuid,
    organization_uuid: selected.organization_uuid
  };
  const details = snapshot.subscription_details;
  if (details && typeof details === "object" && !Array.isArray(details)) {
    const projectedDetails = {};
    if (typeof details.cancel_at_period_end === "boolean") {
      projectedDetails.cancel_at_period_end = details.cancel_at_period_end;
    }
    for (const key of [
      "next_charge_date",
      "canceled_at",
      "cancelled_at",
      "ends_at",
      "cancel_at",
      "current_period_end",
      "access_until"
    ]) {
      const value = details[key];
      if (typeof value === "string" && value.trim() && value.length <= 128) {
        projectedDetails[key] = value.trim();
      }
    }
    if (Object.keys(projectedDetails).length > 0) {
      safe.subscription_details = projectedDetails;
    }
  }
  const projectedKyc = projectKycStatus(snapshot.kyc_status);
  if (projectedKyc) {
    safe.kyc_status = projectedKyc;
  }
  const cedar = snapshot.usage?.cedar_ember;
  if (cedar && typeof cedar === "object") {
    const projected = {};
    if (typeof cedar.eligible === "boolean") projected.eligible = cedar.eligible;
    if (Array.isArray(cedar.grants)) projected.grants = cedar.grants.slice(0, 101).map((grant) => ({
      resets_left: grant?.resets_left,
      starts_at: grant?.starts_at,
      ends_at: grant?.ends_at,
      paused: grant?.paused
    }));
    safe.usage = { cedar_ember: projected };
  }
  if (snapshot.usage && snapshot.usage.five_hour === null) {
    safe.usage ??= {};
    safe.usage.five_hour = null;
  }
  for (const name of ["five_hour", "seven_day", "seven_day_fable", "seven_day_opus", "seven_day_sonnet"]) {
    const window = snapshot.usage?.[name];
    if (window && typeof window === "object" && !Array.isArray(window)) {
      safe.usage ??= {};
      safe.usage[name] = { utilization: window.utilization, resets_at: window.resets_at };
    }
  }
  if (Array.isArray(snapshot.usage?.limits)) {
    const projectedLimits = snapshot.usage.limits
      .filter((item) => item && typeof item === "object" && !Array.isArray(item) && item.kind === "weekly_scoped")
      .slice(0, 32)
      .map((item) => {
        const model = item.scope?.model;
        const safeModel = model && typeof model === "object" && !Array.isArray(model)
          ? {
              ...(typeof model.id === "string" ? { id: model.id.slice(0, 128) } : {}),
              ...(typeof model.display_name === "string" ? { display_name: model.display_name.slice(0, 128) } : {})
            }
          : undefined;
        return {
          kind: "weekly_scoped",
          utilization: item.utilization,
          resets_at: item.resets_at,
          ...(safeModel && Object.keys(safeModel).length > 0 ? { scope: { model: safeModel } } : {})
        };
      });
    if (projectedLimits.length > 0) {
      safe.usage ??= {};
      safe.usage.limits = projectedLimits;
    }
  }
  return safe;
}

function projectKycStatus(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return undefined;
  const status = typeof raw.status === "string" ? raw.status.trim().toLowerCase() : "";
  if (!status || status.length > 32) return undefined;
  const rawKind = typeof raw.check_kind === "string" ? raw.check_kind.trim().toLowerCase() : "";
  const check_kind = /^[a-z0-9_-]{1,32}$/.test(rawKind) ? rawKind : undefined;
  return {
    status,
    ...(check_kind ? { check_kind } : {})
  };
}
