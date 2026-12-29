// [INPUT]: Explicit top-frame `document_start` loopback fragment (verifying `protocolVersion === 2`) or tab-bound `claude-local-quota-claim` session claim on `/settings/usage` or SPA-rewritten `/new#settings/usage`, and same-origin Claude account/organization API responses (`/api/account` with `?parts=identity` + `memberships` fallback, subscription, usage `at_wall=1`/`cedar_ember=1`, optional kyc_status).
// [OUTPUT]: Protocol-version handshake guard (fast-failing stale workers via zero-write `POST /{token}/bridge-diagnostic` without navigating to `claude.ai`), fingerprint candidates, clean navigation to `https://claude.ai/settings/usage` without URL fragments, allowlisted metadata (including stripped kyc_status), 5s optional endpoint timeouts, one bounded non-burning recheck on non-reloading Cloudflare `cf-mitigated` challenges, and bounded failure reasons for the local callback.
// [POS]: Fixed MV3 page bridge; account identity is selected by the local quota_identity fingerprint.
"use strict";
const EXPECTED_PROTOCOL_VERSION = 2;
const CF_RECHECK_DELAY_MS = 2200;
let quotaRequestDeadlineMs = 0;

function isUsageSyncUrl(url) {
  if (url.origin !== "https://claude.ai") return false;
  if (url.pathname === "/settings/usage") return true;
  return url.pathname === "/new" && url.hash.startsWith("#settings/usage");
}

function isLoginRedirectUrl(url) {
  return url.origin === "https://claude.ai" &&
    (url.pathname === "/login" || url.pathname.startsWith("/login/"));
}

async function sendBridgeMessage(message) {
  const retryDelays = [40, 100, 220];
  for (let attempt = 0; attempt <= retryDelays.length; attempt++) {
    try {
      const response = await chrome.runtime.sendMessage(message);
      if (response !== undefined) return response;
    } catch (error) {
      if (attempt >= retryDelays.length) throw error;
    }
    if (attempt < retryDelays.length) {
      await new Promise((resolve) => setTimeout(resolve, retryDelays[attempt]));
    }
  }
  return undefined;
}

(async () => {
  if (window !== window.top) return;
  const url = new URL(location.href);
  if (url.protocol === "http:" && url.hostname === "127.0.0.1" &&
      Number(url.port) >= 1 && Number(url.port) <= 65535 && /^\/[a-f0-9]{48}\/browser\.html$/.test(url.pathname)) {
    const fragment = new URLSearchParams(url.hash.slice(1));
    const nonce = fragment.get("quota-sync") || "";
    const quotaIdentity = fragment.get("quota_identity") || "";
    if (!/^[a-f0-9]{48}$/.test(nonce) || !/^[a-f0-9]{64}$/.test(quotaIdentity)) return;
    const response = await sendBridgeMessage({ kind: "claude-local-quota-pair", nonce, quotaIdentity });
    if (response?.paired) {
      if (response.protocolVersion !== EXPECTED_PROTOCOL_VERSION) {
        await reportBridgeVersionMismatch(url, nonce);
        return;
      }
      location.assign("https://claude.ai/settings/usage");
    }
    return;
  }

  if (isLoginRedirectUrl(url)) {
    const claim = await sendBridgeMessage({ kind: "claude-local-quota-claim" });
    const nonce = typeof claim?.nonce === "string" ? claim.nonce : "";
    if (/^[a-f0-9]{48}$/.test(nonce)) {
      await sendFailure(nonce, "web_auth_required");
    }
    return;
  }

  if (!isUsageSyncUrl(url)) return;
  const claim = await sendBridgeMessage({ kind: "claude-local-quota-claim" });
  const nonce = typeof claim?.nonce === "string" ? claim.nonce : "";
  if (!/^[a-f0-9]{48}$/.test(nonce)) return;
  quotaRequestDeadlineMs = Date.now() + 25_000;
  for (let attempt = 0; attempt < 2; attempt++) {
    const outcome = await runQuotaSyncAttempt(nonce);
    if (outcome.status === "done") return;
    if (outcome.status === "cf_challenge") {
      if (attempt === 0) {
        const remaining = quotaRequestDeadlineMs - Date.now();
        if (remaining <= CF_RECHECK_DELAY_MS + 1500) {
          if (outcome.apiOnly) {
            await sendFailure(nonce, outcome.reason || "web_access_denied");
          }
          return;
        }
        await new Promise((resolve) => setTimeout(resolve, CF_RECHECK_DELAY_MS));
        if (!isUsageSyncUrl(new URL(location.href))) return;
        const recheckClaim = await sendBridgeMessage({ kind: "claude-local-quota-claim" });
        if (recheckClaim?.nonce !== nonce) return;
        continue;
      }
      if (outcome.apiOnly) {
        // API-level cf-mitigated challenge on a normal page has no visible interstitial to reload;
        // report failure actively instead of hanging until the Rust deadline expires.
        await sendFailure(nonce, outcome.reason || "web_access_denied");
        return;
      }
      // Full-page interstitial challenge: keep the ticket unburned so a user-completed reload can sync.
      return;
    }
    await sendFailure(nonce, outcome.reason);
    return;
  }
})();

function renderBridgeMismatchNotice() {
  if (typeof document === "undefined") return;
  const apply = () => {
    try {
      const target = document.body || document.documentElement;
      if (!target) return;
      document.title = "Claude-Local Quota Bridge";
      const box = document.createElement("main");
      box.setAttribute("data-bridge-version-mismatch", "true");
      const heading = document.createElement("h1");
      heading.textContent = "Claude-Local Quota Bridge version mismatch / 额度同步扩展版本不匹配";
      const detail = document.createElement("p");
      detail.textContent = "Close this isolated browser window and retry web quota sync from Claude-Local. / 请关闭当前伴生浏览器窗口后，在 Claude-Local 中重试网页额度同步。";
      box.append(heading, detail);
      if (typeof target.replaceChildren === "function") {
        target.replaceChildren(box);
      } else {
        target.textContent = `${heading.textContent} - ${detail.textContent}`;
      }
    } catch (_) {}
  };
  if (document.body) {
    apply();
  } else if (document.readyState === "loading" && typeof document.addEventListener === "function") {
    document.addEventListener("DOMContentLoaded", apply, { once: true });
  } else {
    apply();
  }
}

async function reportBridgeVersionMismatch(url, nonce) {
  renderBridgeMismatchNotice();
  const diagnosticUrl = new URL(url.pathname.replace(/\/browser\.html$/, "/bridge-diagnostic"), url.origin);
  try {
    await fetch(diagnosticUrl.href, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ nonce, reason: "bridge_version_mismatch" }),
      cache: "no-store",
      credentials: "omit",
      redirect: "error"
    });
  } catch (_) {}
}

async function runQuotaSyncAttempt(nonce) {
  let failure = "identity_unavailable";
  let stage = "identity";
  try {
    const identity = await readIdentity(true);
    const { accountUuids, emails, organizationUuids } = identity;
    const match = await sendBridgeMessage({
      kind: "claude-local-quota-candidates", nonce, accountUuids, emails, organizationUuids
    });
    const accountUuid = match?.matched?.account_uuid;
    const organizationUuid = match?.matched?.organization_uuid;
    if (typeof accountUuid !== "string" || typeof organizationUuid !== "string") {
      return { status: "failure", reason: "identity_unavailable" };
    }

    const encoded = encodeURIComponent(organizationUuid);
    stage = "usage";
    failure = "usage_unavailable";
    const [subscriptionDetails, rawUsage, kycStatus] = await Promise.all([
      getJsonOptional(`/api/organizations/${encoded}/subscription_details`, 5000),
      getJson(`/api/organizations/${encoded}/usage?at_wall=1&skip_spend=1`),
      getJsonOptional(`/api/organizations/${encoded}/kyc_status`, 5000)
    ]);
    let usage = rawUsage;
    if (usage && typeof usage === "object" && !Array.isArray(usage) && !usage.cedar_ember) {
      const cedarUsage = await getJsonOptional(`/api/organizations/${encoded}/usage?cedar_ember=1&skip_spend=1`, 5000);
      if (cedarUsage && typeof cedarUsage === "object" && !Array.isArray(cedarUsage)) {
        usage = {
          ...cedarUsage,
          ...usage,
          ...(cedarUsage.cedar_ember ? { cedar_ember: cedarUsage.cedar_ember } : {})
        };
      }
    }
    stage = "recheck";
    failure = "identity_unavailable";
    const identityAfter = await readIdentity(identity.profileContributed);
    if (!sameIdentity(identity, identityAfter) ||
        !identityAfter.organizationUuids.includes(organizationUuid)) {
      return { status: "failure", reason: "identity_changed" };
    }
    const cedar = usage?.cedar_ember;
    const grants = Array.isArray(cedar?.grants) ? cedar.grants.slice(0, 101).map((grant) => ({
      resets_left: grant?.resets_left,
      ...(grant?.starts_at !== undefined ? { starts_at: grant.starts_at } : {}),
      ...(grant?.ends_at !== undefined ? { ends_at: grant.ends_at } : {}),
      ...(grant?.paused !== undefined ? { paused: grant.paused } : {})
    })) : undefined;
    const projectedSubscription = projectSubscriptionDetails(subscriptionDetails);
    const projectedKyc = projectKycStatus(kycStatus);
    const snapshot = {
      nonce,
      account_uuid: accountUuid,
      organization_uuid: organizationUuid,
      ...(projectedSubscription ? { subscription_details: projectedSubscription } : {}),
      ...(projectedKyc ? { kyc_status: projectedKyc } : {}),
      usage: usage ? { ...(cedar ? { cedar_ember: {
        ...(typeof cedar.eligible === "boolean" ? { eligible: cedar.eligible } : {}),
        ...(grants ? { grants } : {})
      } } : {}), ...projectWindows(usage) } : undefined
    };
    await sendBridgeMessage({
      kind: "claude-local-quota-snapshot",
      nonce,
      snapshot
    });
    return { status: "done" };
  } catch (error) {
    const reason = error?.quotaFailure || failure;
    const isPageChallenge = await isCloudflareChallengePage();
    if (error?.cfMitigated === true) {
      return { status: "cf_challenge", apiOnly: !isPageChallenge, reason };
    }
    if (stage === "identity" &&
        (reason === "web_access_denied" || reason === "invalid_response") &&
        isPageChallenge) {
      return { status: "cf_challenge", apiOnly: false, reason };
    }
    return { status: "failure", reason };
  }
}

async function isCloudflareChallengePage() {
  if (typeof document === "undefined") return false;
  const hasMarkers = () => {
    try {
      const title = (document.title || "").trim();
      if (/^(just a moment|attention required|checking your browser)/i.test(title)) return true;
      if (document.getElementById?.("challenge-running") || document.getElementById?.("challenge-form")) return true;
    } catch (_) {}
    return false;
  };
  if (hasMarkers()) return true;
  if (document.readyState === "loading" && typeof document.addEventListener === "function") {
    await new Promise((resolve) => {
      let settled = false;
      const done = () => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        resolve();
      };
      const timer = setTimeout(done, 1200);
      document.addEventListener("DOMContentLoaded", done, { once: true });
    });
    return hasMarkers();
  }
  return false;
}

async function getJson(path, maxTimeoutMs = 5500) {
  if (typeof path !== "string" || !path.startsWith("/api/") || path.startsWith("//")) {
    throw new Error("Invalid fixed quota endpoint");
  }
  const controller = new AbortController();
  const remaining = Math.min(maxTimeoutMs, quotaRequestDeadlineMs - Date.now());
  if (remaining <= 0) throw bridgeError("request_timeout");
  const timer = setTimeout(() => controller.abort(), remaining);
  try {
    const response = await fetch(path, {
      method: "GET",
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      signal: controller.signal,
      headers: { "Accept": "application/json" }
    });
    if (!response.ok) {
      const isCfChallenge = (response.headers?.get?.("cf-mitigated") || "").toLowerCase() === "challenge";
      if (response.status === 401) throw bridgeError("web_auth_required");
      if (response.status === 403) {
        const err = bridgeError("web_access_denied");
        if (isCfChallenge) err.cfMitigated = true;
        throw err;
      }
      const err = new Error("Claude endpoint unavailable");
      if (isCfChallenge) err.cfMitigated = true;
      throw err;
    }
    if (response.url && new URL(response.url).origin !== location.origin) throw bridgeError("invalid_response");
    const contentType = response.headers?.get?.("content-type") || "application/json";
    if (!contentType.toLowerCase().includes("application/json")) throw bridgeError("invalid_response");
    const declaredLength = Number(response.headers?.get?.("content-length") || 0);
    if (declaredLength > 512 * 1024) throw bridgeError("invalid_response");
    const text = typeof response.text === "function"
      ? await readTextLimited(response, 512 * 1024)
      : JSON.stringify(await response.json());
    if (text.length > 512 * 1024) throw bridgeError("invalid_response");
    try { return JSON.parse(text); } catch (_) { throw bridgeError("invalid_response"); }
  } catch (error) {
    if (error?.name === "AbortError") throw bridgeError("request_timeout");
    throw error;
  } finally { clearTimeout(timer); }
}

async function readAccountIdentity() {
  try {
    return await getJson("/api/account");
  } catch (error) {
    if (error?.quotaFailure === "web_auth_required" || error?.cfMitigated === true) {
      throw error;
    }
    try {
      return await getJson("/api/account?parts=identity");
    } catch (fallbackError) {
      if (fallbackError?.cfMitigated === true ||
          fallbackError?.quotaFailure === "web_auth_required" ||
          fallbackError?.quotaFailure === "web_access_denied") {
        throw fallbackError;
      }
      throw error;
    }
  }
}

async function readTextLimited(response, maximum) {
  if (!response.body?.getReader) return response.text();
  const reader = response.body.getReader();
  const chunks = [];
  let size = 0;
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.byteLength;
    if (size > maximum) {
      await reader.cancel();
      throw bridgeError("invalid_response");
    }
    chunks.push(value);
  }
  const bytes = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.byteLength; }
  return new TextDecoder().decode(bytes);
}

async function readIdentity(includeProfile = true) {
  const [accountRes, profileRes, organizationsRes] = await Promise.allSettled([
    readAccountIdentity(),
    includeProfile ? getJsonOptional("/api/account_profile", 5000) : Promise.resolve(null),
    getJson("/api/organizations")
  ]);
  if (accountRes.status !== "fulfilled") {
    throw accountRes.reason;
  }
  const account = accountRes.value;
  const profile = profileRes.status === "fulfilled" ? profileRes.value : null;
  const organizationsResponse = organizationsRes.status === "fulfilled" ? organizationsRes.value : null;
  const organizations = Array.isArray(organizationsResponse)
    ? organizationsResponse : organizationsResponse?.organizations;
  const membershipOrgs = [
    ...(Array.isArray(account?.memberships) ? account.memberships : []),
    ...(Array.isArray(account?.account?.memberships) ? account.account.memberships : [])
  ].map((item) => item?.organization).filter((item) => item && typeof item === "object");
  const organizationUuids = uniqueStrings([
    ...(Array.isArray(organizations) ? organizations.slice(0, 100).flatMap((item) => [item?.uuid, item?.id]) : []),
    ...membershipOrgs.slice(0, 100).flatMap((item) => [item?.uuid, item?.id])
  ], 100);
  if (organizationUuids.length === 0 && organizationsRes.status === "rejected") {
    throw organizationsRes.reason;
  }
  const accountOnlyObjects = [account, account?.account]
    .filter((item) => item && typeof item === "object" && !Array.isArray(item));
  const accountObjects = [account, account?.account, profile, profile?.account]
    .filter((item) => item && typeof item === "object" && !Array.isArray(item));
  const accountOnlyUuids = uniqueStrings(accountOnlyObjects.flatMap((item) =>
    [item.account_uuid, item.accountUuid, item.uuid, item.id]), 8);
  const accountOnlyEmails = uniqueStrings(accountOnlyObjects.flatMap((item) =>
    [item.email_address, item.emailAddress]), 8).map((value) => value.toLowerCase());
  const accountUuids = uniqueStrings(accountObjects.flatMap((item) =>
    [item.account_uuid, item.accountUuid, item.uuid, item.id]), 8);
  const emails = uniqueStrings(accountObjects.flatMap((item) =>
    [item.email_address, item.emailAddress]), 8).map((value) => value.toLowerCase());
  const profileContributed = includeProfile &&
    !sameIdentity(
      { accountUuids: accountOnlyUuids, emails: accountOnlyEmails },
      { accountUuids, emails }
    );
  return {
    accountUuids,
    emails,
    organizationUuids,
    profileContributed
  };
}

function projectSubscriptionDetails(details) {
  if (!details || typeof details !== "object" || Array.isArray(details)) return undefined;
  const projected = {};
  if (typeof details.cancel_at_period_end === "boolean") {
    projected.cancel_at_period_end = details.cancel_at_period_end;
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
      projected[key] = value.trim();
    }
  }
  return Object.keys(projected).length > 0 ? projected : undefined;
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

function sameIdentity(left, right) {
  const normalize = (arr) => [...new Set(Array.isArray(arr) ? arr : [])].sort();
  const same = (a, b) => {
    const leftSet = normalize(a);
    const rightSet = normalize(b);
    return leftSet.length === rightSet.length &&
      leftSet.every((value, index) => value === rightSet[index]);
  };
  return same(left.accountUuids, right.accountUuids) && same(left.emails, right.emails);
}

function projectWindows(usage) {
  const result = {};
  if (usage && usage.five_hour === null) {
    result.five_hour = null;
  }
  for (const name of ["five_hour", "seven_day", "seven_day_fable", "seven_day_opus", "seven_day_sonnet"]) {
    const window = usage?.[name];
    if (window && typeof window === "object" && !Array.isArray(window)) {
      result[name] = { utilization: window.utilization, resets_at: window.resets_at };
    }
  }
  if (Array.isArray(usage?.limits)) {
    const projectedLimits = usage.limits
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
      result.limits = projectedLimits;
    }
  }
  return result;
}

async function getJsonOptional(path, maxTimeoutMs = 5000) {
  try { return await getJson(path, maxTimeoutMs); } catch (_) { return null; }
}

function uniqueStrings(values, limit) {
  return [...new Set(values.filter((value) => typeof value === "string" && value.trim())
    .map((value) => value.trim()))].slice(0, limit);
}

function bridgeError(reason) {
  const error = new Error("Quota bridge request failed");
  error.quotaFailure = reason;
  return error;
}

async function sendFailure(nonce, failure = "identity_unavailable") {
  await sendBridgeMessage({
    kind: "claude-local-quota-snapshot",
    nonce,
    snapshot: { nonce, failure }
  });
}
