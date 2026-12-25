# JandaPress — Agent Operating Guide

This document defines the engineering standards, architecture, and verification workflow for **JandaPress**.

---

## 1. Project Overview & Architecture

- **Project**: `jandapress` — Unified Rust REST + GraphQL API wrapping multiple scraper & API backends.
- **Language / Edition**: Rust (`2024` Edition).
- **Runtime & Allocator**: Tokio multi-thread runtime + standard system allocator. Runtime and allocator tuning (`TOKIO_WORKER_THREADS`, `MALLOC_TRIM`, and glibc `MALLOC_*` env vars) are **opt-in** and default to native OS/runtime behavior when unset.
- **Memory Management Strategy**: Byte-bounded Moka in-memory fallback (`16 MiB` capacity) or remote Redis (`REDIS_URL` via `deadpool-redis`), cached parsed/JSON payloads (`Hitomi` B-Tree/GG metadata + route caching skipping `/random` endpoints), and background `spawn_blocking` glibc trimming when `MALLOC_TRIM=true` on Linux GNU.
- **Core Stack**: `axum`, `tower-http`, `reqwest` (TLS + HTTP/HTTPS/SOCKS5 proxy via `PROXY_URL`), `scraper`, `deadpool-redis`, `moka`, `dashmap`, `async-graphql`.

---

## 2. Engineering Rules

1. **Zero-Panic, Checked Slicing & 7-Lint Discipline**:
   - `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::undocumented_unsafe_blocks, clippy::indexing_slicing, clippy::string_slice, clippy::clone_on_ref_ptr))]` is enforced in `src/main.rs` and `src/bin/chore_release.rs` (keeping `#[cfg(test)]` free of repetitive `#[allow(...)]`). Propagate errors via `Result<T, AppError>` or safe fallbacks.
   - Do **not** work around `unwrap_used`/`expect_used` by writing `match ... { Ok(v) => v, Err(e) => panic!(...) }` in runtime code. For static CSS selectors or fallible init, use `Option`/`Result` helpers (`static_selector`, `select_first`, `select_all`, verified via `assert!(SEL_*.is_some())` in `#[cfg(test)]`).
   - **Checked Indexing & Safe Slicing**: Never use unchecked vector/slice indexing (`vec[i]`, `&s[start..end]`) on dynamic or parsed input (`clippy::indexing_slicing`, `clippy::string_slice`); prefer `.get(i)`, `.get(start..end)`, `.first()`, `.last()`, `.chunks_exact(...)`, `.split_once()`, `.strip_prefix()`, or `crate::utils::slice_utf8_clamped`.

2. **Idiomatic Ownership, Async Safety & Typed Schemas (Anti-Slop)**:
   - **Borrow Before `.clone()`**: Pass `&T` / `&str` references or consume owned collections with `into_iter()` in loops and parsers; write `Arc::clone(&x)` for shared `Arc`/`Semaphore`/client handles (`clippy::clone_on_ref_ptr`).
   - **Strict `unsafe` + `// SAFETY:`**: Reserve `unsafe` strictly for unavoidable OS/C FFI (`libc::malloc_trim`), never as a borrow-checker shortcut, and place an explicit `// SAFETY:` comment above every `unsafe` block stating its invariants (`clippy::undocumented_unsafe_blocks`).
   - **Async Reactor Isolation**: Never hold `std::sync::Mutex` / `std::sync::RwLock` guards across `.await` points, and never run blocking OS/FFI (`libc::malloc_trim`) directly on Tokio worker threads (`tokio::task::spawn_blocking` only).
   - **Typed Structs Over `serde_json::Value`**: Model upstream API/meta JSON contracts (such as `IpWhoResponse` and embedded scraper JSON payloads) with explicit `Deserialize`/`Serialize` structs rather than unchecked `json["field"]` indexing.
   - **Minimal Lifetimes, DRY Helpers & Shallow Functions**: Reuse shared helpers (`crate::utils::{static_selector, select_first, select_all, slice_utf8_clamped}`, `crate::config::sanitize_url_credentials`) instead of duplicating selector parsing or unsafe string slicing across `src/scraper/*`, and keep functions concise with shallow nesting and early returns.
   - **No Silent Error Swallowing**: Never ignore IO, network, lock, or spawn-task errors silently with bare `let _ =`; propagate via `?` or log via `tracing::warn!` (with credentials masked via `sanitize_url_credentials`). Where a best-effort setter/helper return value is intentionally ignored (such as `Url::set_password` on redacted output), use `.ok()` or document why explicitly.

3. **Opt-In Runtime & Allocator Tuning (No Forced Defaults)**:
   - Keep Tokio worker threads and glibc allocator settings at native defaults in `Dockerfile` and `src/main.rs` unless explicitly configured via env vars (`TOKIO_WORKER_THREADS`, `MALLOC_TRIM`, `MALLOC_*`).
   - **Never** call `malloc_trim` on per-request HTTP middleware or hot paths. Periodic `libc::malloc_trim(0)` only runs when `MALLOC_TRIM=true` and must remain offloaded via `tokio::task::spawn_blocking`.

4. **Adaptive Upstream Proxy, SSRF & Media Routing**:
   - `PROXY_URL` (optional) accepts `http://`, `https://`, `socks5://`, or `socks5h://` and routes upstream requests via `JandaPress` with a 60s transport/407 cooldown and direct fallback.
   - `PROXY_MEDIA` defaults to `false`: high-bandwidth image CDNs (Hitomi `/hitomi/image/{book}/{file}`, E-Hentai/ExHentai `/ehentai/image/{gid}/{key}/{page}` & `/exhentai/image/{gid}/{key}/{page}`, and HentaiFox CDN) use direct HTTP first and fall back to proxy only on transport error or `403`/`451`/`503` without tripping the global proxy cooldown.
   - Always sanitize `REDIS_URL` and `PROXY_URL` credentials with `crate::config::sanitize_url_credentials` before logging, and keep `EXHENTAI_COOKIE` redacted in `Config::fmt::Debug` and scoped strictly to `e-hentai.org`/`exhentai.org` (never forwarded to third-party image hosts).
   - Maintain SSRF allowlist checks on CDN image hosts (`is_allowed_hitomi_cdn_host` for Hitomi and `is_allowed_ehentai_image_url` for E-Hentai/ExHentai) and route-level ID/path validation across REST and GraphQL handlers.

5. **Adding a New Scraper Backend**:
   - Parse static CSS selectors with `static_selector` + `select_first` / `select_all` (`LazyLock<Option<Selector>>`) and register a `selectors_valid()` check in `test_all_scraper_selectors_valid()` (`src/tests.rs`).
   - Slice HTML/text with `slice_utf8_clamped`, `.split_once()`, or `.get(...)` (checked automatically by the crate-root 7-lint lock), and deserialize embedded/upstream JSON into typed `Deserialize` structs.
   - Route HTTP via `JandaPress::fetch_body` / `fetch_json` (or `send_direct_with_proxy_fallback` for media CDNs) and wire validation + OpenAPI/GraphQL parity in `src/routes/rest.rs`, `src/routes/doc.rs`, and `src/graphql/schema.rs`.

---

## 3. Optional Reference: `rust-shapeshift`

The `.agents/skills/rust-shapeshift/` skill and `rust-shapeshift` MCP tools (`detect_anti_slop`, `audit_memory_antipatterns`, `inspect_struct_layout`, etc.) are available as advisory references.

> Note: `AGENTS.md` overrides `rust-shapeshift`'s aggressive container defaults—do **not** re-add `ENV MALLOC_ARENA_MAX=2`, `TOKIO_WORKER_THREADS=2`, `MALLOC_MMAP_THRESHOLD_`, or per-request `malloc_trim` to `Dockerfile` or request middleware.

---

## 4. Standard Verification Workflow

Before reporting completion or committing changes, run:

```bash
# 1. Check formatting
cargo fmt --check

# 2. Run strict Clippy with zero warnings (all 7 crate-root lints active)
cargo clippy --all-targets --all-features -- -D warnings

# 3. Execute locked unit & integration tests
cargo test --locked

# 4. Verify locked release build
cargo build --release --locked --bin jandapress
```

> Clean up any generated `openapi.json` after tests if created, and verify uncached live endpoints (`/random`, `/hitomi/*`, `/graphql`, `/`) before claiming steady-state memory or upstream parity.

---

## 5. Directory Structure Quick Reference

```text
jandapress/
├── .cargo/config.toml         # Cargo helper aliases (chore-release, etc.)
├── .env.schema                # Documented env defaults & opt-in tuning/proxy examples
├── .agents/skills/            # Reference skills (rust-shapeshift)
├── src/
│   ├── main.rs                # Entrypoint, 7-lint crate-root lock, router, metrics loop
│   ├── bin/chore_release.rs   # Release automation CLI (7-lint crate-root lock)
│   ├── config.rs              # Env parsing, PROXY_URL validation, sanitize_url_credentials
│   ├── jandapress.rs          # AppState, proxy-aware reqwest clients, geo-IP & fetch helpers
│   ├── cache.rs               # Redis Pool (deadpool-redis) & Moka fallback cache
│   ├── metrics.rs             # Prometheus telemetry & opt-in spawn_blocking malloc_trim
│   ├── utils.rs               # static_selector, select_first/all, slice_utf8_clamped, dates
│   ├── error.rs               # AppError, rate-limit headers, JSON error responses
│   ├── middleware/rate_limit.rs # DashMap per-IP/route rate limiter
│   ├── graphql/               # async-graphql schema & handler (/graphql via JANDAPRESS_GRAPHQL)
│   ├── routes/                # REST endpoints, status (/), Scalar/OpenAPI (/docs), redirects
│   ├── scraper/               # Upstream scraper & API backends
│   └── tests.rs               # Unit, selector-validity, proxy/config & integration tests
├── Dockerfile                 # Multi-stage build (native runtime defaults)
└── AGENTS.md                  # This file
```
