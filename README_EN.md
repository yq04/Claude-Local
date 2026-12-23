<!--
[INPUT]: Independent Windows x64 product, retained CCBaga/MIT attribution, 0.4.15 Claude Code v2.1.357 cleanroom cross-account cache isolation & isolated subagent slot execution/permission parity, headless subagent opt-in bypassPermissions & clean_handoff --add-dir checkpoint authorization, expanded 2026-12 Claude/KYC/anti-fraud routing catalog & official Anthropic AS399358 IPv4 CIDRs (160.79.104.0/21, 153.61.208.0/20, 153.61.224.0/22; excluding shared GCP 34.8.0.0/16), 30-domain 1:1 NO_PROXY guard parity, and trusted local guard hook risk-audit decoupling, atop 0.4.14 CLI relay oversized-JSONL freeze elimination & subagent/handoff streaming hardening (adaptive bounded FileStream-seek JSONL tail reading replacing Get-Content -Tail, O(N) anchored redaction regexes with MaxLen pre-capping across PS 5.1/7, deduplicated continued-in subagent classification, verified-native-handoff zero-rescan fast path, mtime/length-cached live 2s polling, Claude Code 2.1.354 3-phase Base64 PowerShell AST sidecar exclusion, streaming O(1)-memory subagent failover guards & dead-code pruning, and Rust handoff.rs 256 KiB -> 4 MiB adaptive tail expansion), atop 0.4.13 Claude Code 2.1.354 cleanroom cross-account cache isolation hardening (9 new privacy/passes/window/credit keys, per-slot `clientDataCacheSlots` org pruning, `cachedGrowthBookFeaturesAt` purge, array-form model cache filtering & 1:1 native/frontend SmartRelay CLI model alias canonicalization), atop 0.4.12 full-stack Claude Opus 5.6 (claude-opus-5-6) & Claude Sonnet 5.6 (claude-sonnet-5-6) synchronization across Smart Relay, Settings, native CLI orchestrator (seamless 5.5 -> 5.6 canonicalization), Usage Analytics, Request Logs, passive/local quota pricing, 5h Auto-Wakeup fallback & cleanroom cache isolation, atop 0.4.11 tiered per-slot Kill-Switch & acknowledged_purity_ip isolation (TUN global stop, multi-slot alert map, exited-slot pruning, warming/baseline consistency & multi-token Browser.session), CLI relay live-TUI zero-overwrite & external-worker/under-threshold 300s deferral root fix (Write-LiveRelayNotice console title, single-Esc, split armed/turn ledger cache, dual-case 8-key proxy lock, UTF-8 statusLine, scoped HandoffScope, orchestrator parity & 1–5 maxSameExitConcurrency UI), and multi-port residential proxy/Mihomo upgrades (bidirectional Browser↔SmartRelay sync, credential/HTTP-fallback loopback batch probe with real exit IP/24 clustering, exposed/UDP/shared-group/sub-rules Mihomo audit, and 2–12 custom port dual-hop Clash template generator), atop 0.4.10 multi-source IP purity consensus (broadcast/Tier-1/IPXO lease/subnet proxy detection), high-priority CLI `--settings` multi-port proxy lock & unified `store.rs` alignment, Mihomo `sub-rules:`/`listeners[].rule` parser + TUN `REJECT-DROP` multi-port template, persistent `exit-baseline.json` migration guard, and panoramic Risk Verification (multi-slot purity, remote EDNS check, project `.claude/settings` conflict scan), atop 0.4.9 CLI relay sentinel UTF-8 binary stdin / explicit hook-event isolation / fail-safe JSON parse fix, P0+P1 multi-port per-account proxy architecture (`proxy_baseline` fallback, stripped `slotProxies["current"]`, browser-to-CLI inheritance & bidirectional sync, active CLI apply), Mihomo multi-port dedicated listener & `tun:` indented-sequence parsing, and rotating `deploy-local.ps1` backups, atop 0.4.8 versioned MV3 Service Worker (`background.v2.js`) fixing Chromium 148 `ScriptCache` freeze on existing profiles, `profile.rs` `CACHE` fix, isolated `deploy-local.ps1` extension cleanup, content-hashed `quota_bridge_revision`, zero-write `/bridge-diagnostic` fast-fail, 5s optional sync timeouts, strict zero-extension OAuth isolation + official manual code callback allowlist, and legacy `native_graphics: false` one-click restore, atop 0.4.7 companion browser /duet ECH GREASE & login attestation fixes, MV3 SPA /new#settings/usage + cf-mitigated detection + v2 quota fallbacks, first-class manual reset-card calibration, and full-chain CLI relay/handoff/subagent context desensitization, atop 0.4.6 sub-second claude.ai launch pipeline, 2-button QuotaDetailsModal & 10-page UI unification, and 6-domain multi-account / companion browser security hardening, atop 0.4.5 Request Logs full-stack overhaul & mid-response stream-drop resilience, atop 0.4.4 per-request Request Logs workspace & companion browser anti-leak / 30s datacenter Kill-Switch hardening, atop 0.4.3 5-provider resilient exit verification, 0.4.2 zero-warning Rust cleanup & modular splits, 0.4.1 CLI-browser exit sync & cooldown convergence, 0.4.0 proactive 2-stage threshold auto-relay & Sift/Yoti/KYC audit, 0.3.7 Strategy A1 reset_harvest & modular --orchestrate CLI relay, 0.3.6 Quick-Setup-aligned workbench overhaul, 0.3.5 UI De-AI unification across all 9 pages, 0.3.3 kernel-handle CLI liveness & zero-residue rollback, 0.3.2 five-core-area polish, 0.3.1 Smart Relay/Usage Analytics 2.1, and 0.3.0 cleanroom/Smart Relay 2.0/HUD 2.0 foundation.
[OUTPUT]: Full English flagship project presentation foregrounding anti-ban & multi-identity isolation engineering, architectural lineage, feature matrix, visual tour, installation workflow and runtime boundaries.
[POS]: English repository introduction linked bidirectionally with README.md.
[PROTOCOL]: Keep private data, format compatibility and distribution boundaries in linked project documents.
-->

<div align="center">

<img src="assets/claude-local-mark.svg" width="84" height="84" alt="Claude-Local Logo" />

# Claude-Local

**A Windows 10 / 11 x64 Multi-Identity Anti-Ban & Isolation Workbench for Claude — Featuring Fingerprint-Isolated Chromium, 4D Residue Sanitization, Full-Chain WebRTC/IPv6/DNS Anti-Leak & KYC Defense, Free Warming Lifecycle Protection, and Smart Relay Rotation**

Derived from [CCBaga](https://github.com/liseami/CCBaga) ([@liseami](https://github.com/liseami)) and independently maintained, retaining the original contributors' copyright and [MIT license](LICENSE) · 100% Local-First · Zero Cloud Credential Hosting · Never Force-Kills Running `claude.exe` Sessions

[![Latest Release](https://img.shields.io/badge/Release-v0.4.15-d97757?style=flat-square)](https://github.com/yq04/Claude-Local/releases/tag/v0.4.15)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D4?style=flat-square)](https://github.com/yq04/Claude-Local/releases)
[![Tech Stack](https://img.shields.io/badge/Stack-Tauri%202%20%C2%B7%20Rust%20%C2%B7%20React%2019%20%C2%B7%20Python-2b3137?style=flat-square)](docs/DEVELOPMENT.md)
[![License](https://img.shields.io/badge/License-MIT-2ea44f?style=flat-square)](LICENSE)
[![Lineage](https://img.shields.io/badge/Derived%20from-CCBaga-6f42c1?style=flat-square)](docs/PROJECT_ORIGIN.md)

<p>
  <strong>🌐 Language / 语言：</strong>
  <a href="README.md"><strong>🇨🇳 简体中文</strong></a> · <strong>🇺🇸 English (Current)</strong>
</p>

<p>
  <a href="https://github.com/yq04/Claude-Local/releases/download/v0.4.15/Claude-Local_0.4.15_x64-setup.exe"><strong>⬇️ Download v0.4.15 Installer (Windows x64)</strong></a>
  ·
  <a href="https://github.com/yq04/Claude-Local/releases/tag/v0.4.15"><strong>✨ v0.4.15 Release Notes</strong></a>
  ·
  <a href="#-why-claude-local-solving-the-4-multi-account-anti-ban-pain-points"><strong>🔥 Anti-Ban Core Architecture</strong></a>
  ·
  <a href="#-visual-tour--core-capabilities"><strong>🖼️ Visual Tour</strong></a>
  ·
  <a href="#-origin--evolution-from-ccbaga"><strong>🧬 Origin & Lineage</strong></a>
</p>

</div>

---

## 📖 Table of Contents

- [🔥 Why Claude-Local? (Solving the 4 Multi-Account Anti-Ban Pain Points)](#-why-claude-local-solving-the-4-multi-account-anti-ban-pain-points)
- [✨ Eight Core Capability Pillars](#-eight-core-capability-pillars)
- [🖼️ Visual Tour & Core Capabilities](#️-visual-tour--core-capabilities)
  - [1. Per-Identity Fingerprint Chromium, Kill-Switch & 20-Item Anti-Correlation Verification](#1-per-identity-fingerprint-chromium-kill-switch--20-item-anti-correlation-verification)
  - [2. Risk / KYC Verification, One-Click Clash Override & Mobile Residential Bridge](#2-risk--kyc-verification-one-click-clash-override--mobile-residential-bridge)
  - [3. Encrypted Identity Vault, 4D Sanitization, Free Warming Cards & Smart Relay](#3-encrypted-identity-vault-4d-sanitization-free-warming-cards--smart-relay)
  - [4. Quick Setup, Computer Environment Alignment & Network Diagnostics](#4-quick-setup-computer-environment-alignment--network-diagnostics)
  - [5. Auxiliary Capabilities: Quota HUD, Usage USD Analytics & 5h Auto-Wake](#5-auxiliary-capabilities-quota-hud-usage-usd-analytics--5h-auto-wake)
- [🧬 Origin & Evolution from CCBaga](#-origin--evolution-from-ccbaga)
- [📦 Download, Installation & Release History](#-download-installation--release-history)
- [⚙️ Prerequisites & Building from Source](#️-prerequisites--building-from-source)
- [🛡️ Architecture & Data Safety Boundaries](#️-architecture--data-safety-boundaries)
- [🔧 Known Limitations & Troubleshooting](#-known-limitations--troubleshooting)
- [🤝 Contributing, License & Acknowledgements](#-contributing-license--acknowledgements)

---

## 🔥 Why Claude-Local? (Solving the 4 Multi-Account Anti-Ban Pain Points)

For developers running **Claude Code CLI** heavily on Windows and managing multiple **Claude Pro / Max / Free Warming** accounts, **the primary threat is never "missing a token chart" — it is chain-reaction account bans caused by fingerprint correlation, proxy/IPv6/WebRTC leaks, cross-account CLI telemetry residue, and split exits during mobile KYC**:

1. **🛡️ Barrier 1 — Per-Account Physical Browser Isolation & Deterministic Fingerprint Seeds (Eliminates Browser Cross-Contamination)**
   - Every CLI identity and every Free warming card is bound to an **exclusive Chromium `user-data-dir` slot and an immutable 64-bit deterministic `--fingerprint=<seed>`**.
   - Built-in **20-item real-time anti-correlation verification** (`v0.2.5` adds **real 32-bit FNV-1a Canvas pixel hash calculation**, `OfflineAudioContext`, `WebGL UNMASKED_RENDERER`, `Intl` vs. `Date.getTimezoneOffset()` dual-path timezone audit, sanitized `--accept-lang=en-US,en` header chains, and word-boundary ASN purity checks), with **persistent in-memory verification retention across browser close and menu navigation**.
2. **🔒 Barrier 2 — Full-Chain WebRTC / IPv6 / DNS / QUIC Anti-Leak & On-Demand Kill-Switch (Eliminates Physical IP & Split-Exit Exposure)**
   - **Browser Layer**: Enforces all 3 Google `WebRTC Network Limiter` `Default/Preferences` keys (`disable_non_proxied_udp`, `multiple_routes_enabled: false`, `nonproxied_udp_enabled: false`) + `--enforce-webrtc-ip-permission-check` + `dns_prefetching.enabled: false`.
   - **System & Proxy Layer (`v0.2.5` Hardened)**: One-click **Clash Verge Rev / Mihomo Global Anti-Leak Override YAML** enforcing **`ipv6: false` + `dns.ipv6: false`** (cutting off OS IPv6 dual-stack direct bypass), blocking `UDP 443` QUIC and `UDP 3478/19302/5349` STUN/TURN, rejecting `198.18.0.0/15` Fake-IP leaks, and binding **Anthropic (`claude.ai` / `claude.com` / `anthropic.com`) + Persona KYC (`withpersona.com` / ` inquiry.withpersona.com`) + Stripe (`stripe.com` / `stripe.network` / `hcaptcha.com`) + Sentry (`sentry.io`) + WorkOS (`authkit.app`)** to the exact same static residential exit.
   - **Emergency Protection**: **On-Demand Non-Blocking Browser Kill-Switch** (automatically closes managed browser slots on 5s TUN drop or 60s exit-country drift — **never interrupting running `claude.exe` sessions**) + **CSPRNG-Authenticated Mobile Shadowrocket Same-Residential LAN Bridge** (routing iPhone SMS/Persona KYC through your PC's static residential proxy).
3. **🧹 Barrier 3 — 4D Cross-Account Residue Sanitization & Encrypted `.baga` Vaults (Eliminates CLI Device-ID Correlation)**
   - Switching accounts is never just swapping an OAuth token: Claude-Local verifies that no `claude.exe` process is running, archives the current identity into an **AES-256-GCM + Zstandard encrypted `.baga` vault**, and executes **4-dimensional cross-account residue cleanup** (purging `~/.claude.json` device/telemetry fingerprints, session caches, Keychain/Credential residuals, and temporary logs) before restoring the target identity's isolated environment.
   - Supports **full-chain `.clbackup` password-encrypted vault backups** (covering identity vaults, browser seeds, Free warming cards, and manual subscription dates) with isolated recovery copies.
4. **🌱 Barrier 4 — Free Warming Lifecycle Protection & Multi-Account Smart Relay (Eliminates Cold-Start Bans & Rate-Limit Downtime)**
   - **Dedicated Free Warming Cards**: 4-stage lifecycle tracking (`Pending signup → KYC passed → Free warming → Ready for Pro`), **automatic country + IANA timezone lock on first verified check** (`v0.2.5` clearly distinguishes `US (America/Los_Angeles)` vs. `US (America/New_York)` same-country timezone drift), pre-open cross-country drift confirmation, collapsible stage SOP guides, and **zero-rebind promotion to Pro/Max** (retaining original browser slot, seed, and cookies).
   - **Multi-Account Smart Relay & Passive Quota/Wakeup**: Opt-in Magpie-inspired 5-strategy Smart Relay (`Smart / In Order / Round-Robin / Least Used / Use Before Reset`) + in-process Rust 5h auto-wake scheduler + passive CLI quota observation (**zero background OAuth polling, zero writes to `.claude.json`**), complemented by the **Quota HUD (`额度小窗`)** and **Official API USD Cost (`$`) Analytics**.

---

## ✨ Eight Core Capability Pillars

**New in v0.2.7**: Same-exit Mihomo co-routing for Claude Code direct telemetry (`datadoghq.com`) and OpenAI Codex CLI (`openai.com` / `chatgpt.com` / `oaistatic.com` / `oaiusercontent.com` / `auth0.com`), same-port dual-protocol proxy alignment (`socks5://` Browser vs. `http://` CLI), one-click CLI anti-leak `settings.json` snippet with safe merge hint, and native `GRPC_PROXY` vault archiving. [Full release notes](docs/RELEASE_NOTES_0.2.7.md).

Full-vault `.clbackup` backup and Copy Handoff Spec remain available. Single-identity encrypted import/export and `.bagapack` portable identity packages are cancelled; handoff specs copy environment guidance only. Environment checks do not guarantee freedom from account enforcement.

| Core Pillar | Key Capabilities & Engineering Highlights |
| :--- | :--- |
| **🌐 1. Per-Identity Fingerprint Chromium & 20-Item Verification** | Binds each identity and warming card to an isolated Chromium `user-data-dir` and deterministic 64-bit seed; **`v0.2.5` enforces `--accept-lang=en-US,en` header chains, disables `dns_prefetching`, computes real 32-bit FNV-1a Canvas pixel hashes, fixes word-boundary ASN matching, and retains verified checkmarks across browser close & tab switches**. |
| **🛡️ 2. On-Demand Browser Kill-Switch & WebRTC 3-Key Lockdown** | Persists all 3 official Google `WebRTC Network Limiter` keys + `--enforce-webrtc-ip-permission-check`; monitors managed browsers on demand and gracefully closes them on **two consecutive 5s TUN drops or 60s exit-country drift** with **zero interference to running `claude.exe` sessions**. |
| **⚡ 3. Risk / KYC Workbench, Clash Override & Mobile LAN Bridge** | 2-step static & live cross-domain exit audit (`claude.ai` vs. `withpersona.com`); **`v0.2.5` one-click Clash Verge / Mihomo Override YAML enforces `ipv6: false` + `dns.ipv6: false`, blocks QUIC/STUN, recognizes `prepend-rules`, and routes Anthropic + Persona + Stripe + Sentry + WorkOS to the same static residential exit**, plus 4-client mobile LAN QR bridging (Shadowrocket / Clash Mi / Stash / sing-box). |
| **🔐 4. Encrypted `.baga` Vault & 4D Cross-Account Sanitization** | Preserves `BAGAID01` / `.baga` (Zstandard + AES-256-GCM) archives and SQLite `user_version = 3`; enforces live `claude.exe` process locks before switching, executes 4D residue sanitization, and provides full-chain `.clbackup` password-encrypted backups. |
| **🌱 5. Free Warming Cards & Zero-Rebind Pro Promotion** | Dedicated Free warming workbench with 4-stage progress, **country + IANA timezone lock (`US (America/New_York)` vs. `US (America/Los_Angeles)`)**, pre-open drift confirmation, stage anti-ban SOP disclosure, and zero-rebind promotion to Pro/Max. |
| **🔀 6. Multi-Account Smart Relay & Passive Recovery Queue** | Opt-in Magpie-inspired Smart Relay (`Smart` 3-tier headroom pool, `In Order`, `Round-Robin`, `Least Used`, `Use Before Reset`), session stickiness, preferred-account hysteresis recovery, and zero-write passive CLI quota sync. |
| **⏱️ 7. In-Process Native 5h Auto-Wake Scheduler** | Single Rust in-process scheduler with configurable active windows (e.g. `08:00–23:00`), primary-account threshold pre-warming, and staggered per-account backoff; strictly requires a fresh `new_5h_confirmed` server reset anchor and registers zero Windows background services. |
| **📊 8. Auxiliary Quota HUD (`额度小窗`) & Usage USD Analytics** | Unified `[• Quota HUD]` toggle (`v0.2.5` compact single-row identity header, **real 5h four-counter cache hit rate**, and **5h exhaustion ETA**) + redesigned **Usage Analytics** workbench (2×2 KPI grid, official API USD cost `$`, cache savings `$`, and full model/Effort breakdown). |

---

## 🖼️ Visual Tour & Core Capabilities

> **Screenshot Notice & Privacy Protection**: All screenshots were captured in an isolated environment using **synthetic demonstration data**. Account names, organizations, token counts, and CLI versions are fictional; emails use the reserved `@example.invalid` domain with privacy masking enabled. See the [v0.3.1 Release Notes](docs/RELEASE_NOTES_0.3.1.md) for the latest enhancements; Identity Management and Usage Analytics previews below use the `v0.3.1` interface.

### 1. Per-Identity Fingerprint Chromium, Kill-Switch & 20-Item Anti-Correlation Verification

![Claude-Local Browser Environment (English)](docs/screenshots/0.2.0/browser-environment-en.png)

- **Exclusive Slot & Deterministic Fingerprint Seed per Account**: Clearly separates the active CLI identity from the selected browser profile (CLI identity or Free warming card); never auto-launches at ordinary app startup.
- **20-Item Anti-Correlation Verification & Persistent Results (`v0.2.5` Upgraded)**:
  - **Real 32-Bit FNV-1a Canvas Hash & Hardware Probes**: Draws a multi-primitive Canvas 2D test pattern and reads `getImageData()` RGBA bytes to display a deterministic hash (`Canvas #a1b2c3d4 · OfflineAudioContext 44100Hz OK`), verifying that `--fingerprint=<seed>` noise injection is active without breaking `WebGL UNMASKED_RENDERER` or `Intl` / `Date.getTimezoneOffset()` consistency.
  - **Sanitized `Accept-Language` & Word-Boundary ASN Matching**: Normalizes `--accept-lang=en-US,en` to eliminate regional subtag anomalies (`en-US,en-US;q=0.9`), disables `dns_prefetching` to prevent split-DNS prefetch leaks, and uses strict word-boundary matching so residential ISPs like `RCN` (`AS6079`) are never false-flagged by substring rules (`cn`).
  - **Persistent Verification Across Browser Close & Tab Switches**: Retains the 10 verified checkmarks and machine exit IP in memory for each `(slot, config)` (`Browser closed · retaining HH:MM:SS verified result`), resetting only when the profile is switched, edited, or cleared.
- **On-Demand, Non-Blocking Companion Browser Kill-Switch (`v0.2.3+`)**:
  - Sleeps with zero overhead when no managed browser is running; gracefully closes managed browser slots on **two consecutive 5s TUN drops or 60s exit-country drift**, protecting against physical NIC IP exposure while **never interrupting running `claude.exe` sessions**.

---

### 2. Risk / KYC Verification, One-Click Clash Override & Mobile Residential Bridge

- **Two-Step Desktop Static & Live Cross-Domain Exit Audit**:
  - Automatically audits 3 desktop static anti-leak rules on entry (`tun.strict-route`, Fake-IP bypass, and UDP/QUIC/STUN rejection, including Clash Verge Rev `prepend-rules` / `append-rules` scripts) and probes `claude.ai` vs. `withpersona.com` live exit IP consistency on demand.
- **One-Click Desktop Clash Verge / Mihomo Global Anti-Leak Override YAML (`v0.2.5` Hardened)**:
  - Generates and copies a complete Global Merge `.yaml` that enforces **`ipv6: false` + `dns.ipv6: false`**, blocks `UDP 443` QUIC and `UDP 3478/19302/5349` WebRTC STUN/TURN, rejects `198.18.0.0/15` Fake-IP leaks, configures the `:7899` TCP-only listener, and binds **`claude.ai`, `claude.com`, `anthropic.com`, `withpersona.com`, `stripe.com`, `stripe.network`, `hcaptcha.com`, `sentry.io`, `authkit.app`, `ipquery.io`, and `ippure.com`** to the same static residential exit.
- **Mobile Same-Residential KYC LAN Bridge (`v0.2.5` IPv6-Hardened)**:
  - Balanced 2-column generator with smart proxy paste splitting (`socks5://user:pass@host:port` or `host:port:user:pass`), building CSPRNG-authenticated LAN proxy profiles for **Shadowrocket (`ipv6 = false` + full KYC/Stripe/Sentry domain rules), Clash Mi, Stash, and sing-box** with in-memory offline SVG QR codes so your phone completes SMS/Persona verification through your PC's exact residential IP.

---

### 3. Encrypted Identity Vault, 4D Sanitization, Free Warming Cards & Smart Relay

![Claude-Local Identity Management (English)](docs/screenshots/0.3.1/identity-management-en.png)

- **Unified `30px` Segmented Header Toolbar (`v0.2.5` Refined)**: Combines `[• Auto-wake | 08:00–23:00]`, `[• Smart Relay | Strategy]` (opt-in, default OFF), **`[• Quota HUD]`** (unified label with green/gray status dot), `[↻ Sync local quota]`, and `[⋯]` overflow actions.
- **Encrypted `.baga` Switching & 4D Cross-Account Sanitization**: Checks for running `claude.exe` processes before switching, verifies `.baga` archive integrity, sanitizes 4 dimensions of local CLI residue, and optionally auto-launches the target identity's linked browser.
- **Dedicated Free Warming Cards Workbench (`v0.2.3` – `v0.2.5`)**:
  - 4-stage lifecycle tracking (`Pending signup → KYC passed → Free warming → Ready for Pro`) with `Day N` progress and inline warming logs;
  - **Country + IANA Timezone Lock (`v0.2.5`)**: Locks both country and timezone on first verified check, clearly distinguishing cross-country drift from same-country timezone drift (`US (America/Los_Angeles)` vs. `US (America/New_York)`);
  - **Zero-Rebind Promotion to Pro/Max**: Promotes upgraded Free accounts to formal CLI identities while preserving their original browser slot, fingerprint seed, cookies, and subscription dates.
- **Multi-Account Smart Relay & Rotation (`v0.2.4+`, Default OFF)**:
  - Supports 5 routing strategies (`Smart`, `In Order`, `Round-Robin`, `Least Used`, `Use Before Reset`), rate-limit handling, session stickiness, and `90%–100%` switch thresholds with hysteresis preferred-account recovery.

---

### 4. Quick Setup, Computer Environment Alignment & Network Diagnostics

| Quick Setup (4 Independent Status Cards & Guided Shortcuts) | Network Environment (4-Domain Read-Only Concurrent Probes) |
| :---: | :---: |
| ![Claude-Local Quick Setup (English)](docs/screenshots/0.2.0/quick-setup-en.png) | ![Claude-Local Network Environment (English)](docs/screenshots/0.2.0/network-environment-en.png) |

- **Quick Setup & Computer Environment Alignment**: Independently inspects the active identity, companion browser, Windows timezone/locale/geolocation state, and Claude Code CLI readiness, offering one-click US system environment alignment with automatic snapshot rollback.
- **Network Environment**: Runs read-only concurrent connectivity probes across `claude.ai`, `api.anthropic.com`, `console.anthropic.com`, and official installer endpoints on manual trigger.

---

### 5. Auxiliary Capabilities: Quota HUD, Usage USD Analytics & 5h Auto-Wake

![Claude-Local Usage Analytics (English)](docs/screenshots/0.3.1/usage-analytics-en.png)

- **Redesigned Quota HUD (`额度小窗`, `v0.2.5`)**:
  - Compact single-row identity header (`Identity Name + Verified Check + Plan Badge + Subscribed Model Pill`) eliminating wasted horizontal whitespace;
  - **Real 5h Four-Counter Cache Hit Rate**: Computed directly from the active account's 5h SQLite window (`cache_read / (uncached_input + cache_creation + cache_read)`), matching Usage Analytics;
  - **5h Exhaustion ETA**: Displays estimated time to exhaustion alongside the 5h reset countdown when actively consuming quota, plus Expanded / Compact / Edge-Collapsed Capsule modes, Pin, Lock, 18px Magnetic Snap, Auto-Hide, and 50%–100% Opacity.
- **Redesigned Usage Analytics & Official API USD Cost (`$`, `v0.2.5`)**:
  - Clean 2-column top hero layout (`Total Tokens & 2×2 Four-Part Grid` on the left + `2×2 KPI Cards` for **API Equivalent Cost `$`, Cache Savings `$`, Cache Hit Rate `%`, and Daily/Hourly Avg Cost `$`** on the right), with full model/Effort breakdown, IANA/DST timezones, and TSV export.
- **In-Process 5h Auto-Wake Scheduler**: Configurable active windows, primary-account threshold pre-warming, and fresh `new_5h_confirmed` reset anchor verification with zero Windows background services.

---

## 🧬 Origin & Evolution from CCBaga

Claude-Local is **derived from the open-source project [CCBaga](https://github.com/liseami/CCBaga) (created by [@liseami](https://github.com/liseami) and contributors)**. We gratefully acknowledge the original authors for their foundational work on multi-identity archive encoding and browser profile isolation.

While preserving 100% compatibility with existing `.baga` vaults and browser seeds, Claude-Local is independently engineered for **Windows 10 / 11 x64 anti-ban isolation, full-chain WebRTC/IPv6/DNS/KYC defense, persistent 20-item browser verification, Free warming lifecycle management, Smart Relay rotation, passive quota/wake scheduling, and desktop HUD/USD analytics**:

| Dimension | Inherited CCBaga Baseline | Claude-Local (`v0.2.5`) Independent Engineering & Enhancements |
| :--- | :--- | :--- |
| **Browser Isolation & Anti-Ban Verification** | Basic Chromium launch & deterministic seed | **20-item anti-correlation verification (`v0.2.5` real 32-bit FNV-1a Canvas hash, sanitized `--accept-lang=en-US,en`, disabled `dns_prefetching`, word-boundary ASN check, and persistent in-memory results across browser close & tab switches)** + **Google WebRTC Network Limiter 3-key lockdown** + **On-Demand Non-Blocking Browser Kill-Switch (5s TUN drop / 60s country drift stop, zero CLI disruption)**. |
| **Risk / KYC & Full-Chain Network Defense** | Basic connectivity check | **Risk & KYC Workbench** + **One-Click Clash Verge / Mihomo Global Anti-Leak Override YAML (`v0.2.5` `ipv6: false` + `dns.ipv6: false`, QUIC/STUN block, Fake-IP reject, `prepend-rules` recognition, and full Anthropic/Persona/Stripe/Sentry/WorkOS residential routing)** + **4-client Mobile Same-Residential LAN QR Bridge**. |
| **Vault, 4D Sanitization & Full-Chain Backup** | `BAGAID01` magic header, `.baga` archives, SQLite `user_version = 3`, account HMACs | **Full backward compatibility**; added Zstandard streaming compression, bounded tar extraction, `ScratchGuard` cleanup, 4D cross-account CLI residue sanitization, and **full-chain `.clbackup` password-encrypted backups (vaults + `warming_cards.json` + `manual_subscriptions.json`)**. |
| **Free Warming Cards & Smart Relay** | Single identity list | Added **Free Warming Cards** (4-stage progress, **country + IANA timezone lock**, pre-open drift check, stage SOP guide, zero-rebind Pro promotion) and **Magpie-inspired Multi-Account Smart Relay & Rotation** (5 routing strategies + hysteresis preferred-account recovery). |
| **Passive Quota, Auto-Wake & HUD / USD Analytics** | Basic identity state | **Zero-write passive CLI quota observation + Python single-writer ledger** + **in-process Rust 5h auto-wake scheduler** + **redesigned `v0.2.5` Quota HUD (real 5h cache hit rate + exhaustion ETA)** + **Usage USD Cost (`$`) & Cache Savings Analytics**. |

---

## 📦 Download, Installation & Release History

### 1. Latest Windows x64 Installer (`v0.4.15`)

| Asset | Platform | File Size | SHA-256 Checksum |
| :--- | :--- | :--- | :--- |
| **[Claude-Local_0.4.15_x64-setup.exe](https://github.com/yq04/Claude-Local/releases/download/v0.4.15/Claude-Local_0.4.15_x64-setup.exe)** | Windows 10 / 11 (64-bit x64) | See Release assets | [SHA256SUMS.txt](https://github.com/yq04/Claude-Local/releases/download/v0.4.15/SHA256SUMS.txt) |

Compute the installer SHA-256 in PowerShell and compare it with the checksum published in the [v0.4.15 Release](https://github.com/yq04/Claude-Local/releases/tag/v0.4.15):

```powershell
Get-FileHash .\Claude-Local_0.4.15_x64-setup.exe -Algorithm SHA256
```

### 2. Installation & Non-Disruptive Upgrade Notes

1. **Install Location & Identifiers**: Per-user NSIS installer defaulting to `%LOCALAPPDATA%\Programs\Claude-Local`; main executable `claude-local.exe`, bundle identifier `ai.local.claude-local`, companion browser registration `Claude-Local-Browser`.
2. **User Data Root**: All encrypted vaults, master keys, quota/usage ledgers, appearance settings, and browser profiles live under `%APPDATA%\ai.local.claude-local`.
3. **Seamless Upgrades**: Upgrading from `0.1.x`, `0.2.x`, `0.3.x`, and `0.4.0`–`0.4.14` to `0.4.15` preserves existing vaults, keys, and browser profiles without re-creating identities or interrupting running `claude.exe` sessions. Export a password-encrypted backup from `App settings → Data management` before upgrading.

### 3. Public Release Series (`0.1.0` – `0.4.15`)

| Version | Date | Highlights | Documentation |
| :--- | :--- | :--- | :--- |
| **`v0.4.15`** *(Latest)* | 2026-12-23 | **Claude Code `v2.1.357` cleanroom cross-account isolation & isolated subagent slot permission parity, `clean_handoff` `--add-dir` checkpoint authorization, and expanded 2026-12 Claude/KYC routing & official `AS399358` CIDRs**: purges new `v2.1.357` cross-account cache keys (`lowerAutoWindowAnsweredBy`/`lowerAutoWindowTriedOn`/`passesLastSeenRemaining`/`stopHoldSecondsByAccount`) and `cachedFeatureFlags*` across switches while preserving `s13` invariants and ignoring 11 runtime bookkeeping keys in 5s UI revision checks; allowlists 18 benign local execution and Windows mounted-drive/PowerShell false-positive suppression `CLAUDE_CODE_*` env keys into isolated slots, retains `cachedFeatureFlags*` for `same_owner` slot continuity, and stamps `bypassPermissionsModeAccepted: true` when opted in; adds dual-case-safe slot `bypassPermissions` opt-in `--dangerously-skip-permissions` and expanded `-ReadOnly` MCP/ToolSearch tools in `claude-subagent.ps1` plus `--add-dir` checkpoint authorization and 1:1 inline `local-task-worker` parity in `claude-relay.ps1`; expands desktop Mihomo, multi-port `sub-rules:`, 4-client mobile KYC profiles, and bilingual AI prompts with `claude-media.com`, `servd-anthropic-website.b-cdn.net`, `anthropic-com.ghost.io`, `anthropic.auth0.com`, `*.cdn.cloudflare.net`, `intercom-messenger.com`, `us5.datadoghq.com`, `usefathom.com`, exact push endpoints `fcmtoken.googleapis.com` (exempted from `REJECT-DROP` under `tunFailClosed`), and official Anthropic `AS399358` IPv4 blocks `160.79.104.0/21`, `153.61.208.0/20`, `153.61.224.0/22` (post-domain + `no-resolve`, excluding shared GCP `34.8.0.0/16`), with 30-domain 1:1 `NO_PROXY` guard parity and trusted local guard hook risk-audit decoupling | [Release notes](docs/RELEASE_NOTES_0.4.15.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.15.md) |
| **`v0.4.14`** | 2026-12-22 | **Elimination of oversized-JSONL CLI quota relay freezes & streaming subagent/handoff performance hardening**: replaces `Get-Content -Tail` and unbounded `$StartOffset` scans in `claude-relay.ps1` with adaptive bounded `FileStream.Seek` tail windows (`512 KiB`/`256 KiB` → `4 MiB` cap with `> 4 MiB` partial fallback), eliminating multi-minute `SeekItemsBackward` stalls on multi-MB `.jsonl` transcripts containing `160 KB`–`900 KB+` single-line tool results; eliminates `.NET Framework 4.8` PS 5.1 quadratic regex backtracking via `MaxLen + 4096` pre-truncation, `IndexOf` guards, and `(?<=^\|...)` anchored path redaction; deduplicates `continued-in` mirrored subagent classification, adds a zero-`.jsonl`-rescan verified-native-handoff fast path, stamp-caches 2s live 429 polling by `(Length, LastWriteTimeUtc, StartOffset)`, excludes Claude Code `2.1.354`'s 3-phase UTF-16LE Base64 PowerShell AST sidecar from 300s external-worker waits, and prunes unused C# injection helpers; upgrades `claude-subagent.ps1` failover checks to streaming `O(1)`-memory scans while removing dead `Sanitize-TranscriptLines` full-file parsing; aligns Rust `handoff.rs` `read_bounded_head_tail` with `256 KiB → 4 MiB` adaptive tail expansion | [Release notes](docs/RELEASE_NOTES_0.4.14.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.14.md) |
| **`v0.4.13`** | 2026-12-21 | **Claude Code `2.1.354` cleanroom cross-account cache isolation hardening & 1:1 SmartRelay model alias canonicalization**: adds 9 new account/org cache keys (`passesLastSeenByOrg`/`privacyCheckupCache`/`privacyCheckupShown`/`autoCompactOffer`/`lowerAutoWindowAskedOf`/`groveChoiceSeenAt`/`autoDefaultNoticeOnAccount`/`savedModelSuccessorShown`/`apiCreditLinkStatusCache`) to `cleaner_config.rs` & `cleaner_identity.rs` with active-account/org pruning and signed-out purge, fixes per-slot `clientDataCacheSlots` nested `org` filtering, purges `cachedGrowthBookFeaturesAt`, and filters array-form `modelAccessCache`/`additionalModelOptionsCache` while preserving `s13` device and `cachedExperimentData` invariants; adds 5 UI-notice keys to `online.rs` `REVISION_IGNORED_CONFIG_KEYS`; aligns Rust `canonicalize_default_cli_model` 1:1 with frontend `sanitizeRelayCliModel` across short and `[1m]` aliases | [Release notes](docs/RELEASE_NOTES_0.4.13.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.13.md) |
| **`v0.4.12`** | 2026-12-21 | **Full-stack Claude Opus 5.6 (`claude-opus-5-6`) & Sonnet 5.6 (`claude-sonnet-5-6`) synchronization**: upgrades Smart Relay preset chips, App Settings default CLI model selector, and native `--orchestrate` validation to `Opus 5.6` / `Sonnet 5.6` with automatic `5.5 → 5.6` config canonicalization across GUI and headless `cr` (`claude-relay.ps1`); aligns 4-engine API USD pricing across frontend Usage Analytics/posters/exports, native Request Logs, native local `.jsonl` slice estimation, and the Python single-writer quota collector (`$4/$20/$5/$8/$0.20` with `2x` `fast` mode for Opus 5.6; `$2/$10/$2.50/$4/$0.10` for Sonnet 5.6, preventing `5.0` fallback overcharges while preserving legacy `5.5`/`5.0`/`4.x` accuracy); strips optional regional `*.anthropic.claude-` prefixes in `compactModelLabel`; advances the `WAKEUP_MODELS` Sonnet fallback to `claude-sonnet-5-6` and broadens dynamic foreign-org `*OrgPickMove*` cleanroom cache pruning to `opus*`/`sonnet*` | [Release notes](docs/RELEASE_NOTES_0.4.12.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.12.md) |
| **`v0.4.11`** | 2026-12-07 | **Zero-overwrite live CLI relay TUI fix, tiered per-slot Kill-Switch isolation, scoped cross-workspace `HandoffScope` & multi-port residential proxy/Mihomo upgrades**: adds `Write-LiveRelayNotice` eliminating live-TUI `Write-Host` overwrites of Ink's `> ` prompt (routing to console title with restore on exit), fixes `TurnEndPath` prematurely deferring/notifying before switch eligibility, splits `$lastLedgerArmedEligible`/`$lastLedgerTurnEligible` cache, tightens `Test-HasActiveExternalWorker`, removes 150ms double-`Esc` Rewind triggers, and resets 429 re-injection after `/exit`; completes 8-key dual-case proxy lock + direct clearing in both PS1 wrappers and explicit UTF-8 binary `stdin` in `claude_quota.py`; unifies `evaluator.rs`/`smart-relay-model.ts` proxy fallback, `reset_harvest` ranking, and `current_spent` trigger, fixes `slots.rs` CLI+browser exit double-counting & TUN buckets, wires `(session_id, cwd)` `HandoffScope`, and exposes `1–5` `maxSameExitConcurrency` in `SmartRelayModal`; upgrades `KillSwitchState` to `global_alert` + per-slot `slot_alerts` and IP-scoped `acknowledged_purity_ip` (with TUN global stop, per-tick exited-slot pruning, and 5-site slot-isolated launches), fixes `warming.rs` revoke bypass & unsupported-country lock, clears stale `exit-baseline.json` on proxy-change probe timeout in `browser_save`, and upgrades `Browser.session` to a bounded 16-token map preventing `410 Gone` collisions across concurrent verification tabs; adds reverse Browser→SmartRelay sync, credential-hashed & HTTP-fallback loopback batch probing with real `same_ip`/`same_subnet24` clustering warnings, exposed/UDP/shared-group/full-`sub-rules`/`dns.ipv6`/`respect-rules+prefer-h3` Mihomo audits, and `risk-clash-template.ts` `2–12` custom port + dual-hop template generation (`2,660` 1:1 bilingual keys) | [Release notes](docs/RELEASE_NOTES_0.4.11.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.11.md) |
| **`v0.4.10`** | 2026-12-06 | **Multi-source IP purity consensus against broadcast/Tier-1/IPXO lease exits, high-priority CLI `--settings` multi-port proxy lock, Mihomo `sub-rules:` anti-bleed & persistent exit-baseline migration guard**: inspired by `IPQuality`, `mihomo`, `sandbox-runtime`, and `camoufox`, overhauls frontend/Rust exit purity (tightens `ntt`/`verizon`/`uunet`/`pccw` residential allowlists, expands 70 Tier-1/hosting ASNs & IPXO lease markers, removes bare `hosting=false` green fallback, integrates concurrent `my.ippure.com` + `stat.ripe.net` + `proxycheck.io/v2` + `ipquery.io` consensus rejecting broadcast/non-residential/dirty-subnet/RIR-conflict exits); hardens `claude-relay.ps1` & `claude-subagent.ps1` with high-priority ephemeral `--settings` proxy locks (rewriting on port switches, covering `-p` non-interactive mode, PS 5.1/7 mixed-case user `--settings` merge, and cleanup on proxy-to-direct handoffs), unifies `store.rs` `sync_active_settings_proxy()` across all 5 promotion/switch/recover paths plus dotted-key cleanup, and aligns `claude_cli.rs` to active CLI slot proxy; extends `mihomo.rs` to parse `sub-rules:` & `listeners[].rule` (short-circuiting at `MATCH`) alongside a per-slot `sub-rules:` + fail-closed TUN `REJECT-DROP` multi-port Clash template; persists `exit-baseline.json` with cross-city/ASN/dirty-exit migration confirmation, Kill-Switch broadcast/ASN drift alerts, and panoramic Risk Verification (multi-slot batch purity, 32-hex HTTPS EDNS leak check, project `.claude/settings` conflict scan, `2,624` 1:1 bilingual keys) | [Release notes](docs/RELEASE_NOTES_0.4.10.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.10.md) |
| **`v0.4.9`** | 2026-12-06 | **Root-cause fix for Chinese Windows CLI relay sentinel false switches, full-stack multi-port per-account proxy architecture & Mihomo multi-port/`tun:` indented-sequence support**: `claude-relay.ps1` passes explicit per-hook event tags (`StopFailure`/`Stop`/`PostToolUse`), reads `stdin` as bounded `1 MiB` UTF-8 binary streams across both `sentinel_hook.py` and `sentinel_hook.ps1`, fast-exits unarmed `PostToolUse` before touching `stdin`, fails safe on malformed JSON without scanning raw tool output (eliminating false switches & 15m cooldowns when tool output contains literal `429`), and filters `attachment`/`file-history-delta` JSONL records; unifies `proxy_baseline` as the global fallback across `evaluator.rs`/`slots.rs`/`workspaces.rs` to prevent active-slot port bleed, strips temporary `slotProxies["current"]`, cleans up deleted accounts, auto-inherits browser slot proxies on initial save/promotion, and fixes `browser_save` self-rollback; adds bidirectional CLI ↔ browser alignment, one-click **Lock proxies from browser**, direct-baseline pills, and safe **Apply to CLI now** (`identities_apply_active_slot_proxy`) in Smart Relay; upgrades `mihomo.rs` for `tun:` indented sequences & multi-port `dedicated_listener_ports` and `deploy-local.ps1` with rolling host backups | [Release notes](docs/RELEASE_NOTES_0.4.9.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.9.md) |
| **`v0.4.8`** | 2026-12-02 | **Root-cause fix for Chromium 148 `ScriptCache` freeze causing 45s web quota sync timeouts on existing profiles, cache-cleanup self-damage fix & OAuth zero-extension login hardening**: versions the MV3 Service Worker filename to `background.v2.js` (`manifest.version = "2.0.0"`, keeping `"key"` and fixed extension ID intact so existing profiles refresh on first launch with zero profile/cookie deletion), removes `Default/Service Worker/ScriptCache` from `profile.rs` `CACHE` to eliminate `DidStartWorkerFail`, adds content-hashed `LaunchRuntimeSnapshot.quota_bridge_revision` (fail-closed against path escapes/symlinks), adds `protocolVersion = 2` handshake with zero-write `/bridge-diagnostic` fast-fail, fail-fast valid-origin `400` handling, `5000ms` optional endpoint timeouts & full-stage `cf-mitigated: challenge` bounded recheck; moves `deploy-local.ps1` backups out of `quota-bridge/` and purges retired files; enforces strict zero-extension `LaunchPurpose::OAuth` isolation across all entrypoints, strictly allowlists official manual callback `https://platform.claude.com/oauth/code/callback`, and adds legacy `native_graphics: false` one-click restore (preserving unsaved drafts) plus `--host-resolver-rules` infobar guidance | [Release notes](docs/RELEASE_NOTES_0.4.8.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.8.md) |
| **`v0.4.7`** | 2026-12-01 | **Companion Browser `/duet` & login attestation fixes, MV3 web quota bridge recovery, manual reset-card calibration & full-chain CLI relay/handoff context desensitization**: self-heals `Local State` to preserve TLS 1.3 ECH GREASE while restoring `HappyEyeballsV3`, retains legacy `"legacy"` card compatibility, restores `native_graphics = true` default with 3-part `UniversalApiContract` / Chrome 148 stable patch mapping and dead screen/test flag removal, relaxes dual-hop exit preflight timeouts (`3000/4000/6500ms`) with asymmetric `drifted_from` anti-ping-pong; upgrades MV3 bridge with `document_start` & `/new#settings/usage` SPA routing, replaces `jsd/main.js` false positives with strict `cf-mitigated: challenge` detection, and adds `claude.ai` v2 account/usage fallbacks; introduces inline **Set** manual reset-card calibration (`Auto sync`, `0–4` chips, `0–100` count & optional UTC-noon expiry in `manual_subscriptions.json`); neutralizes all model-facing `PostToolUse`/`Stop` hooks, `latest-handoff.md`, `copy_prompt`, `fork_resume` transcripts, and subagent `[task-runner]` errors with neutral `%TEMP%\ws-ctx-*` staging, explicit anti-`MEMORY.md` rules, and `~/.claude/agents/local-task-worker.md` rename | [Release notes](docs/RELEASE_NOTES_0.4.7.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.7.md) |
| **`v0.4.6`** | 2026-11-28 | **Sub-second card-to-`claude.ai` launch pipeline, redesigned 2-button `QuotaDetailsModal` & 10-page UI unification, and 6-domain multi-account / Companion Browser security hardening**: replaces the global `Cleaner` gate with per-account sharded concurrency (`Cleaner < SlotGate < Browser::gate`), adds `CliProofCache` (with final uncached TOCTOU recheck), `ntdll!RtlGetVersion`, `1.1.1.1`-first pooled exit preflight, dirty-checked `Preferences`/`Local State` writes, and Chromium 148 `--set-ipv6-probe-false` / TUN `--no-proxy-server` / DNS & HappyEyeballs suppression flags; redesigns `QuotaDetailsModal` into 5 visual tiers keeping only **Enter Claude.ai** and **Sync Quota & Resets** in the footer while unifying all 10 sidebar pages (`2,547` 1:1 i18n keys); defaults new profiles to `native_graphics = false`, adds a 6-context × 9-dimension anti-tamper probe, enforces exclusive 32-hex slots with junction-safe `SingletonLock`, upgrades Kill-Switch with 5-check process-tree enforcement & all-entrypoint route re-verification, switches MV3 quota bridge to on-demand hash-free `frameId === 0` session claims, and scrubs inherited secrets / dangerous `helper` keys across `cli-slots` | [Release notes](docs/RELEASE_NOTES_0.4.6.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.6.md) |
| **`v0.4.5`** | 2026-11-26 | **Request Logs full-stack overhaul, parser v5/v6 duration & synthetic-chain fixes, and `Connection lost mid-response` stream-drop resilience**: restores `.system-page` spacing/token palette, rebalances 8-column layout & `@container logs-detail` modal, adds top quick-pager, sort toggle, full bottom pager + page jump + flicker-free scroll-to-top, unattributed count pill & immutable cause banner, per-row historical `EDT`/`EST` DST badges, and zero-OS-mutation Beijing/US Eastern/UTC timezone switcher; bumps `USAGE_PARSER_VERSION` to `6` (ancestor-cycle duration outlier repair + `<synthetic>` `uuid_nodes` chain bridging); decouples generic `isApiErrorMessage` from 429 rate-limits in `handoff.rs` (classifying unrecovered non-429 subagent drops as `incomplete`); hardens `claude-relay.ps1` & `claude-subagent.ps1` with short non-429 hook suppression, 1 same-slot jittered retry for `-ReadOnly` (with `-Resume` mutation guard), and `<synthetic>` digest scrubbing; adds TCP Keep-Alive defaults to desktop Mihomo YAML and Hop-1 stability guidance in AI proxy prompts | [Release notes](docs/RELEASE_NOTES_0.4.5.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.5.md) |
| **`v0.4.4`** | 2026-11-25 | **Per-Request Logs workspace & Companion Browser anti-leak / 30s datacenter Kill-Switch hardening**: adds the 10th `Request Logs` page (`usage_request_logs_read` + `RequestLogsPanel` with ms timestamps, duration/P95, weighted output TPS, exact USD cost/cache savings, search/filter/sort, inspector modal & TSV/JSON export, zero raw prompts/paths/credentials); hardens Companion Browser across all explicit proxies (`--host-resolver-rules` remote DNS lock), restricted-host `follow_machine = false` defaults (`en-US` / `America/New_York`), disabled Chromium prediction (`network_prediction_options=2`) & built-in DoH (`off`), 30s explicit-proxy trace cadence, and 3s double-verified mid-session datacenter IP failover shutdown (`exit_datacenter`) | [Release notes](docs/RELEASE_NOTES_0.4.4.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.4.md) |
| **`v0.4.3`** | 2026-11-23 | **5-provider resilient exit verification, production CSP drift guard & zero-quota-burn Kill-Switch country probe**: resolves 17/20 companion browser exit-check failures caused by `ipwho.is` HTTP 429 and Cloudflare-challenged `ipapi.co` (`Failed to fetch`); upgrades the exit directory to `api.ipquery.io/?format=json` (single-shot geo + `risk.is_datacenter`) → `ipinfo.io/json` → `api.ip.sb/geoip` → `get.geojs.io/v1/ip/geo.json` → `ipwho.is/` with same-origin classifier deduplication, normalized bilingual network diagnostics, and exact production `connect-src` coverage assertions; routes explicit-proxy Kill-Switch checks through lightweight Cloudflare `/cdn-cgi/trace`, aligns Mihomo TUN YAML/prompts, and updates `NOTICE.md` | [Release notes](docs/RELEASE_NOTES_0.4.3.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.3.md) |
| **`v0.4.2`** | 2026-11-22 | **Full-stack de-redundancy, zero-warning Rust cleanup & modular splits**: eliminates all `7` Rust `dead_code` warnings and gates `9` test-only session helpers while consolidating shared `valid_fingerprint`; prunes dead Python/PS1/TS symbols, removes obsolete nested `TaskHandoff` plus `6` legacy handoff files, trims `497` dead CSS lines, and removes `743` zero-reference i18n keys (`3,165 → 2,422` `1:1` parity, `0` CJK in `en.yaml`); decomposes `risk_check.rs` into `risk_check/` (`6` files), `identities/profile.rs` into `identities/profile/` (`5` files), and `src/identities.tsx` (`5,443 → 3,018` lines) into `5` `src/identities/` components with recursive `i18n.test.ts` coverage | [Release notes](docs/RELEASE_NOTES_0.4.2.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.2.md) |
| **`v0.4.1`** | 2026-11-22 | **CLI ↔ Browser exit sync, cooldown convergence, read-only multi-port Clash helper & anti-ban hardening**: fixes subagent cooldown `rotation_tick` overwrites, adds atomic `identities_orchestrator_clear_cooldown` + passive `wakeup` 429 propagation, and removes dead `autoSwitchWhenIdle`; fixes unbound browser donor-proxy bleed, cross-switch `slotProxies` bleed, and `[::1]` loopback unification while adding Smart Relay mismatch indicators and one-click `identities_sync_browser_proxy`; adds a read-only multi-port Clash YAML snippet generator dialog (`2–5` ports) on Network page; hardens cross-section YAML/RFC1918/Sift+Hexagon rules, desktop anti-tamper & `/kyc_status` normalization, plus `forced_stop` subagent wait, `handoff.rs` false-positive filtering, and `handoffReason` telemetry | [Release notes](docs/RELEASE_NOTES_0.4.1.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.1.md) |
| **`v0.4.0`** | 2026-11-22 | **Proactive 2-stage threshold auto-relay, aligned Smart Relay UI & cluster warning, and Sift v122/Yoti/KYC anti-ban upgrades**: expands threshold options to `80%–100%` with `PostToolUse` 2-stage graceful wrap-up before hitting the 5h 100% cap, fixes 300s external-worker timeout fallthrough & mid-wrap-up 5h reset cleanup, defaults `maxSameExitConcurrency` to `1` while keeping `1..=5` backend compat; aligns all 10 Smart Relay modal rows along a `108px` single vertical axis with uniform `26px` chips and adds ≥3 shared-exit cluster notice (`findSameExitClusterWarning`); completes Sift/Hexagon/Yoti domain rules, Rust `has_sift_rules` audit, allowlisted `/kyc_status` sync (stripping vendor IDs/URLs), and multi-account `native_graphics` guidance | [Release notes](docs/RELEASE_NOTES_0.4.0.md) · [Verification](docs/RELEASE_VERIFICATION_0.4.0.md) |
| **`v0.3.7`** | 2026-11-20 | **Strategy A1 reset-card accounting & `reset_harvest`, modular `--orchestrate` CLI relay/subagent hardening & `clean_handoff`, Supported Countries Policy anti-ban & Scenario G guard, background silent resource optimization, and 5 UI refinements**: per-grant slicing with non-expiring balance preservation, [`orchestrator/`](src-tauri/src/identities/orchestrator/mod.rs) 6-submodule refactor + `claude-relay`/`claude-subagent` (`Opus 5.5 + max`, `daemon stop --any`, scrubbed `handoff.rs` checkpoint, `api-request-blob`/raw-mode fixes), sticky proxy/per-identity device IDs/pre-launch browser exit gate/Scenario G ledger guard, bounded Tokio + tray WebView2 suspension, and removal of sidebar search/CLI callouts/Smart Relay library banner alongside a 5-column zero-overflow Usage table & label-fit account filter | [Release notes](docs/RELEASE_NOTES_0.3.7.md) · [Verification](docs/RELEASE_VERIFICATION_0.3.7.md) |
| **`v0.3.6`** | 2026-11-15 | **Quick-Setup-aligned layout overhaul & second-pass polish across Browser, Computer, Network, and Risk & KYC**: shared `env-pages.css` 4-cell de-duplicated telemetry strips, `.settings-group-heading` bars, edge-to-edge hairline matrices & `@container` breakpoints; eliminates hero right-side dead space and nested risk borders, hides redundant `Location disabled` button when off, rebuilds the 4-module Risk workbench with `3+2` security pills, and synchronizes 33 workbench i18n keys | [Release notes](docs/RELEASE_NOTES_0.3.6.md) · [Verification](docs/RELEASE_VERIFICATION_0.3.6.md) |
| **`v0.3.5`** | 2026-11-15 | **End-to-end UI De-AI unification & 9-page compact layout overhaul (`44px` headers, `12px` card radius, `28×28` icon containers, tight `.settings-row`, preserving `166×286` cards and verification geometry)**, **4-cell Quick Setup telemetry + 8-action grid, shared `env-pages.css` (2-col matrix / 3-row settings / 3-col proxy chain), `.risk-grid-3` & 2-col Help topics**, **Appearance/About `Reset defaults` placement, single-row `.backup-location`, neutral `>_` CLI badge, CLI proxy boundary parity on Residue panel, and 286-key bilingual microcopy compression** | [Release notes](docs/RELEASE_NOTES_0.3.5.md) · [Verification](docs/RELEASE_VERIFICATION_0.3.5.md) |
| **`v0.3.3`** | 2026-11-14 | **Kernel handle-level CLI liveness filtering stale child handles & `identities_live_sessions` graded active badges**, **transient file-lock backoff self-healing, zero-residue switch rollback & one-click clean recovery**, **unified CLI proxy/telemetry shield checks**, **Usage Analytics `Avg. session cost` / `Avg. turn cost` KPI upgrade & aligned KPI/model/2× Retina poster layout** | [Release notes](docs/RELEASE_NOTES_0.3.3.md) · [Verification](docs/RELEASE_VERIFICATION_0.3.3.md) |
| **`v0.3.2`** | 2026-11-12 | **Full polish and hardening across the five core areas (identity cards, account isolation, risk avoidance, quota query, usage analytics)**, **faster quota/usage loading (damaged-log cursor caching, zero-read fast path, write-free idle scans, content-based identity change detection)**, **redesigned quota details dialog with real manual-reset expiry**, **concurrent multi-account web sync and side-by-side isolated usage pages** | [Release notes](docs/RELEASE_NOTES_0.3.2.md) · [Verification](docs/RELEASE_VERIFICATION_0.3.2.md) |
| **`v0.3.1`** | 2026-11-09 | **Smart Relay & Auto-Wakeup dialog GPU/React/IPC frame-rate optimizations (removal of full-screen `feTurbulence` SVG noise filter & double backdrop blur, 40-card `useMemo` & on-demand dialog subtree mounting, single-pass `quota_ledger.json`/`quota_web_metadata.json` reads, and cached Python runtime probe)**, **2× Retina Usage Overview poster export & equal-height model layout**, and **cleanroom `s13` device fingerprint continuity** | [Release Notes](docs/RELEASE_NOTES_0.3.1.md) · [Verification](docs/RELEASE_VERIFICATION_0.3.1.md) |
| **`v0.3.0`** | 2026-11-07 | **Claude Code v2.1.309~2.1.318 cleanroom isolation & 3-lock protocol (7 credential keys + 25 account cache keys + `1p_failed_events`/`statsig` cleanroom + 8-lock cleanup)**, **zero-leak OAuth URL clipboard direct launch**, **CLI telemetry shield & MCP supply-chain security audit**, **Smart Relay 2.0 (dynamic anti-ping-pong margin, 429 cooldown jail, one-way no-return lock, Magpie `WeekLow` promotion, truthful decimal percentages)**, **Floating HUD 2.0 (next-relay standby pill, burn-pace badge, 24h weekly lead-in silence)**, and **3-stage cleanroom pipeline & 5h wakeup anchor verification** | [Release Notes](docs/RELEASE_NOTES_0.3.0.md) · [Verification](docs/RELEASE_VERIFICATION_0.3.0.md) |
| **`v0.2.7`** | 2026-11-03 | CLI telemetry (`datadoghq.com`) & OpenAI Codex co-routing rules, same-port dual-protocol (`socks5://` Browser vs. `http://` CLI) alignment, one-click CLI anti-leak `settings.json` snippet, and native `GRPC_PROXY` vault archiving | [Release Notes](docs/RELEASE_NOTES_0.2.7.md) |
| **`v0.2.6`** | 2026-11-02 | Compact drag/keyboard-reorderable cards, silent 5-second local sync, blank-card promotion fixes, HUD click-through and unobstructed metrics, relay pool capacity, targeted quota queries, per-request analytics and Markdown/TSV exports | [Release Notes](docs/RELEASE_NOTES_0.2.6.md) |
| **`v0.2.5`** | 2026-11-01 | **End-to-end anti-ban & KYC/WebRTC/IPv6/DNS hardening (`ipv6: false` + Persona/Stripe/Sentry/WorkOS residential routing + `--accept-lang` & `dns_prefetching` lockdown)**, **persistent 20-item browser verification across close/tab switches + real 32-bit FNV-1a Canvas pixel hash**, **warming card IANA timezone drift clarity**, and **redesigned Quota HUD (real 5h cache hit rate + exhaustion ETA) & Usage Analytics** | [Release Notes](docs/RELEASE_NOTES_0.2.5.md) |
| **`v0.2.4`** | 2026-10-31 | Magpie-inspired Multi-Account Smart Relay & Rotation (default OFF, 5 routing strategies + preferred hysteresis recovery), Companion Browser WebRTC Network Limiter lockdown + One-Click Desktop Clash Anti-Leak Override YAML, Official API USD Cost (`$`) & Cache Savings Analytics, 2-column Shadowrocket QR bridge, and one-click CLI browser return | [Release Notes](docs/RELEASE_NOTES_0.2.4_SMART_RELAY.md) |
| **`v0.2.3`** | 2026-10-30 | On-demand non-blocking Companion Browser Kill-Switch, layered `strict-route` remediation guide, warming card country/timezone lock & pre-open drift check, stage SOP reference, pace hints, and full-chain encrypted backup extension | [Release Notes](docs/RELEASE_NOTES_0.2.3_SECURITY.md) · [Verification](docs/RELEASE_VERIFICATION_0.2.3_SECURITY.md) |
| **`v0.2.2`** | 2026-10-29 | Identity card `MM/DD` subscription expiry badges & manual recharge entry, Risk & KYC exit-consistency & mobile residential bridge, independent statistics identities, four-part token analytics, and shared account-ledger HUD | [Release Notes](docs/RELEASE_NOTES_0.2.2_USAGE.md) |
| **`v0.2.0`** | 2026-10-26 | Token Monitor-style multi-mode Floating HUD (Pin/Lock/Snap/Auto-Hide/Opacity/Theme Sync), official API USD cost & cache savings analytics, auto-launch linked browser on account switch, and global UI/sidebar polish | [UI & HUD Note](docs/UI_MONITOR_0.2.0.md) · [Release Notes](docs/RELEASE_NOTES_0.2.0.md) · [Verification](docs/RELEASE_VERIFICATION_0.2.0.md) |
| **`v0.1.5`** | 2026-10-26 | Five-page copy & toolbar refinement, synthetic preview refresh, and 20-check isolated production browser verification | [UI Polish Note](docs/UI_POLISH_0.1.5.md) · [Verification](docs/RELEASE_VERIFICATION_0.1.5_UI.md) |
| **`v0.1.4`** | 2026-10-26 | Production CSP (`api.ipquery.io`) completion for same-IP hosting classification in the companion browser | [Browser CSP Note](docs/BROWSER_CSP_0.1.4.md) · [Verification](docs/RELEASE_VERIFICATION_0.1.4_BROWSER.md) |
| **`v0.1.3`** | 2026-10-26 | Phased no-STUN WebRTC candidate timing fix and same-IP hosting/ISP supplementary classification | [Browser Verification](docs/BROWSER_VERIFICATION_0.1.3.md) |
| **`v0.1.2`** | 2026-10-26 | Encrypted storage & backup hardening (`ScratchGuard` cleanup, tar extraction bounds, strict 32-byte key check) | [Crypto Hardening](docs/CRYPTO_HARDENING_0.1.2.md) · [Verification](docs/RELEASE_VERIFICATION_0.1.2_CRYPTO.md) |
| **`v0.1.1`** | 2026-10-26 | Separation of web quota recovery vs. CLI authorization state, local wakeup readiness sync, and recovery queue | [Auth Sync Note](docs/AUTH_SYNC_0.1.1.md) · [Verification](docs/RELEASE_VERIFICATION_0.1.1_SYNC.md) |
| **`v0.1.0`** | 2026-10-26 | Initial public baseline release: multi-identity vault, passive quota tracking, Effort usage analytics, native wakeup & companion browser | [Release Notes](docs/RELEASE_NOTES_0.1.0.md) · [Verification](docs/RELEASE_VERIFICATION_0.1.0.md) |

---

## ⚙️ Prerequisites & Building from Source

### Runtime Prerequisites

1. **OS**: Windows 10 / 11 64-bit (x64).
2. **Microsoft Edge WebView2 Runtime**: Pre-installed on modern Windows 10 and Windows 11.
3. **Python 3.10+ with `cryptography`** (required for external quota collection, online queries, and password backup encryption; verified with Python 3.13 in CI):
   ```powershell
   python -m pip install cryptography
   ```

### Build & Test from Source

See [Development Guide](docs/DEVELOPMENT.md) for details. With Bun, Rust (MSVC), Python 3, and VS C++ Build Tools installed:

```powershell
# 1. Install dependencies
bun install --frozen-lockfile
python -m pip install -r scripts/requirements-ci.txt

# 2. Run synthetic test suites (never touches live accounts or running CLI sessions)
bun test
cargo test --locked --manifest-path src-tauri/Cargo.toml --bin claude-local
python scripts/test-windows.py

# 3. Build local release binary or deploy to local installation
bun run build:local
bun run deploy:local

# 4. Build audited Windows NSIS installer in a neutral staging directory
python scripts/fetch-browser.py
bun run build:windows
```

---

## 🛡️ Architecture & Data Safety Boundaries

- **100% Local-First Storage**: All identity vaults, warming cards, manual subscription records, master keys, SQLite databases, and browser profiles stay under `%APPDATA%\ai.local.claude-local`. No credentials are ever uploaded to external cloud servers.
- **Passive Observation & Single-Writer Ledger**: Default quota sync passively reads local CLI files and never writes to `.claude.json`. Python is the sole writer for `quota_ledger.json` (protected by a cross-process file lock and atomic replace), while Rust merges newer same-account anchors in memory.
- **Account Isolation Over Freshness**: Every online query or wakeup freezes the target account's `quota_identity` fingerprint and verifies its OAuth profile and organization UUID before committing.
- **On-Demand Kill-Switch & Active CLI Session Protection**: The companion browser Kill-Switch triggers a one-shot stop + alert only while a managed browser is running and a TUN drop or country drift is confirmed, clearing automatically when the user relaunches the browser; whether triggered by the Kill-Switch, warming card actions, identity switching, residue cleanup, or CLI updates, **Claude-Local never stops, interrupts, or force-kills running `claude.exe` sessions**.

---

## 🔧 Known Limitations & Troubleshooting

- **Platform Scope**: Currently built and verified exclusively for **Windows 10 / 11 x64**.
- **Single-Identity Portable Pack (`bagapack`)**: Not yet implemented; use **Full-Chain `.clbackup` Password-Encrypted Backup (covering identity vaults, browser seeds, warming cards, and manual subscription records) & Isolated Recovery** under `App settings → Data management`.
- **Unsigned Installer Notice**: The NSIS installer is independently built without a commercial code-signing certificate; verify the SHA-256 checksum above if Windows SmartScreen prompts on first run.
- **Troubleshooting Guides**:
  - 🌱 [Free Warming Cards & Lifecycle Guide](docs/FEATURE_NOTES_WARMING_CARDS.md)
  - 🔗 [Web Quota vs. CLI Authorization Recovery](docs/CONNECTION_RECOVERY.md)
  - 📊 [Usage Statistics & Timezone Methodology](docs/USAGE_STATISTICS.md)
  - 🧭 [Comparison & Trade-offs vs. CCBaga](docs/CCBAGA_COMPARISON.md)
  - 📜 [Distribution & Third-Party License Boundaries](docs/DISTRIBUTION.md)

---

## 🤝 Contributing, License & Acknowledgements

Issues and Pull Requests are welcome via [GitHub Issues](https://github.com/yq04/Claude-Local/issues/new/choose). Please read [CONTRIBUTING.md](CONTRIBUTING.md) before submitting changes.

### Acknowledgements

- **[CCBaga](https://github.com/liseami/CCBaga)**: Created by [@liseami](https://github.com/liseami) and contributors; Claude-Local inherits its MIT-licensed core vault architecture and `.baga` archive specification.
- **[magpie](https://github.com/yetone/magpie) & [agent-route](https://github.com/ryuu-restart/agent-route)**: Design inspiration for multi-account Smart Relay & rotation strategies, preferred-account hysteresis recovery, and desktop Clash/Mihomo anti-WebRTC/DNS leak override rules.
- **[ccusage](https://github.com/ccusage/ccusage), [Claude-Code-Usage-Monitor](https://github.com/Maciek-roboblog/Claude-Code-Usage-Monitor), [CPA-Manager-Plus](https://github.com/seakee/CPA-Manager-Plus) & Token Monitor**: Design inspiration for local token ledger aggregation, official API USD cost estimation, usage analytics layout, and the desktop Floating HUD monitor.
- **[Fingerprint Chromium](https://github.com/adryfish/fingerprint-chromium)**, **vendor/cromma-ui**, **[LobeHub lobe-icons](https://github.com/lobehub/lobe-icons)** & **[Unicode CLDR 48](https://github.com/unicode-org/cldr)**: Governed by their respective licenses; see [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md).

> **Disclaimer**: Claude-Local is an independent open-source utility and is not affiliated with, endorsed by, or sponsored by Anthropic or the upstream CCBaga project.
