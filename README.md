<div align="center">
<a href="https://sinkaroid.github.io/jandapress"><img width="500" src="resources/project/images/tomoe-janda.webp" alt="jandapress"></a>

<h4 align="center">Unified REST + GraphQL API for nhentai and other doujinshi</h4>
<p align="center">
	<a href="https://github.com/sinkaroid/jandapress/actions/workflows/playground.yml"><img src="https://github.com/sinkaroid/jandapress/workflows/Playground/badge.svg"></a>
	<a href="https://qlty.sh/gh/sinkaroid/projects/jandapress"><img src="https://qlty.sh/gh/sinkaroid/projects/jandapress/maintainability.svg" alt="Maintainability" /></a>
</p>

Jandapress was originally named **JCE** (Janda Cheerio ExpressJS (`legacy-name`)).  
The motivation behind this project is to provide, accessible and actionable data from various doujinshi sources, with a focus on aggregation and ease of integration for applications and services.

<a href="https://sinkaroid.github.io/jandapress">Playground</a> •
<a href="https://github.com/sinkaroid/jandapress/blob/master/CONTRIBUTING.md">Contributing</a> •
<a href="https://github.com/sinkaroid/jandapress/issues/new/choose">Report Issues</a>

</div>

---

<a href="https://sinkaroid.github.io/jandapress"><img align="right" src="resources/project/images/tomoe.webp" width="300"></a>

- [Jandapress](#)
  - [The problem](#the-problem)
  - [The solution](#the-solution)
  - [Running tests](#running-tests)
    - [Tests](#tests)
  - [Features](#features)
  - [Prerequisites](#prerequisites)
    - [Installation](#installation)
      - [Docker](#docker)
      - [Manual](#manual)
    - [Tests](#tests)
    - [Nhentai Guide](#nhentai-guide)
  - [Playground](https://sinkaroid.github.io/jandapress)
    - [Routing](#playground)
    - [Status response](#status-response)
  - [Pronunciation](#Pronunciation)
  - [Timeline](#timeline)
    - [The Third Ascension](#third-ascension--rust-axum--scraper)
  - [Legal](#legal)
  - [Microservices](#microservices)

## The problem

Many people consume doujin websites as a source of data when building web applications. However, most of these sites — such as pururin, simply-hentai, and others — do not provide official APIs or public resources that can be easily integrated into applications.

As a result, they often need to implement their own scraping logic, build multiple abstractions, and manually maintain integrations for each site.

## The solution

<a href="https://sinkaroid.github.io/jandapress"><img src="resources/project/images/jandapressflow_1.webp" width="800"></a>

Jandapress acts as a unified data gateway and abstraction layer across fragmented doujin platforms. By normalizing disparate upstream sources into a single, cohesive REST and GraphQL interface, developers can bypass custom scraping pipelines and brittle integration maintenance entirely.

The service is designed for zero-friction adoption: anonymous access is enabled by default, optional `JANDAPRESS_AUTH` API key protection can be turned on for private instances, and CORS is enabled out of the box for seamless client-side and browser integration.

### The big picture

One Rust binary (Axum + Tokio) runs everything. REST, GraphQL, media proxies, caching, and optional auth all live in a single process:

```mermaid
flowchart LR
  Client["Client / Browser / Bot"]
  JP["JandaPress<br/>Axum + Tokio"]
  Auth["Optional Auth<br/>JANDAPRESS_AUTH"]
  Cache["Cache<br/>Redis / Moka"]
  Proxy["Optional Proxy<br/>PROXY_URL"]

  API["API<br/>nhentai"]
  Scrapers["Scrapers<br/>pururin · hentaifox · asmhentai<br/>simply-hentai · hentai2read · 3hentai"]
  Hybrid["Hybrid + Media Proxy<br/>hitomi · e-hentai · exhentai"]

  Client -- "REST / GraphQL" --> Auth
  Client -- "Media proxy" --> JP
  Auth --> JP
  JP <--> Cache
  JP -. "direct fallback" .-> Proxy
  Proxy --> API
  Proxy --> Scrapers
  Proxy --> Hybrid
```

| Layer        | What it owns                                                                                                                               |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `JandaPress` | REST routes, optional `/graphql`, `/hitomi/image/*`, `/ehentai/image/*`, `/exhentai/image/*`, redirects, `/metrics`, `/doc`, `/playground` |
| `Cache`      | Persistent Redis (`REDIS_URL`) or byte-bounded Moka in-memory fallback (`16 MiB`), skipping `/random`                                      |
| `Proxy`      | Optional `PROXY_URL` with 60s circuit-breaker direct fallback; direct-first `PROXY_MEDIA=false` for image CDNs                             |

- Default access is public (`JANDAPRESS_AUTH` unset); setting it protects scraper REST routes and `/graphql` while keeping `/`, media proxies, `/metrics`, `/doc`, `/playground`, and redirects public.
- `401 Unauthorized` returns before cache, rate limiter, and upstream scrapers are touched.
- `EXHENTAI_COOKIE` is optional, redacted in debug logs, and scoped strictly to `exhentai.org` (never forwarded to image hosts).

## Running tests

Some tests may fail in CI environments because certain doujin websites restrict or block automated requests originating from CI infrastructure and shared IP ranges.

| Site            | Status                                                                                                                                                                              | Get | Search | Random |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --- | ------ | ------ |
| `nhentai`       | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ✅     | ✅     |
| `hitomi`        | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ✅     | ✅     |
| `e-hentai`      | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ✅     | ✅     |
| `pururin`       | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ✅     | ✅     |
| `hentaifox`     | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ✅     | ✅     |
| `hentai2read`   | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ✅     | ❌     |
| `simply-hentai` | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ❌     | ❌     |
| `asmhentai`     | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ✅     | ✅     |
| `3hentai`       | [![Test Scraper](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml/badge.svg)](https://github.com/sinkaroid/jandapress/actions/workflows/test-scraper.yml) | ✅  | ✅     | ✅     |

## Features

- Decentralized and aggregated data.
- Consistent and structured responses.
- Objects are normalized and reassembled to support extensibility.
- Unified interface supporting **get**, **search**, and **random** methods.
- Pure scraping, only nhentai which uses official API endpoint.
- Optional upstream proxy (`http`, `https`, `socks5`, `socks5h`) with 60s circuit-breaker direct-HTTP fallback and direct-first Hitomi image streaming.
- Optional incoming API key auth (`JANDAPRESS_AUTH`) via `Authorization: Bearer`, `X-API-Key`, or `?jandapress_auth=`, leaving `/`, media proxy, metrics, docs, and redirects public.
- Scoped debug logging (`ENABLE_DEBUG_LOG=false` by default; `true` sets `jandapress=debug,info` without dependency noise).

## Prerequisites

<table>
  <td><b>NOTE:</b> Rust 1.96.0 or higher / or simply just use docker</td>
</table>

To handle several requests, You also need [Redis](https://redis.io/) for persistent caching:

- You can use `docker pull ghcr.io/sinkaroid/jandapress-redis:latest` for full control.
- If just small usage or experimenting, You can get [redis.io/try-free](https://redis.io/try-free/) for demo and free tier available on [Redis Labs](https://redislabs.com/).

## Installation

Rename `.env.schema` to `.env` and fill the value with your own

```bash
# optional: require API key on scraper REST routes and /graphql (default unset/empty = no auth)
# accepted via `Authorization: Bearer <key>`, `X-API-Key: <key>`, or `?jandapress_auth=<key>` (headers recommended)
# always public: '/', '/hitomi/image/*', '/metrics', '/doc', '/playground', and '/g|/p|/h|/a/{id}' redirects
# JANDAPRESS_AUTH = "jandapress"

# Enable or disable the GraphQL endpoint (/graphql). Set to true to enable.
JANDAPRESS_GRAPHQL = true

# default port
PORT = 3000

# backend storage, default is redis, if not set it will consume memory storage
REDIS_URL = redis://default:somenicepassword@redis-666.c10.us-east-6-6.ec666.cloud.redislabs.com:1337

# ttl expire cache (in X hour)
EXPIRE_CACHE = 1

# optional: API key for nhentai official API
NHENTAI_API_KEY = "some_nice_key"

# optional: ExHentai cookie header (only needed for /exhentai/*; redacted in logs, never sent to image CDNs)
# EXHENTAI_COOKIE = "ipb_member_id=...; ipb_pass_hash=...; igneous=..."

# max viewer pages fetched per ?all=true call on /ehentai/get and /exhentai/get (default: 10, 20 links per page)
EXHENTAI_MAX_AUTO_VIEWER_PAGES = 10

# optional custom user agent for upstream requests
USER_AGENT = "yourCustomApp/version Rust/1.96.0"

# optional: public base URL used when building Hitomi proxy image URLs (auto-detected from Host/X-Forwarded-Proto if omitted)
# PUBLIC_BASE_URL = "https://api.example.com"

# optional upstream HTTP/HTTPS/SOCKS5 proxy (falls back to direct HTTP on failure/407 with 60s cooldown)
# PROXY_URL = "http://user:pass@proxy.example.com:45050"
# optional: route Hitomi/CDN media through PROXY_URL first (default: false = direct-first)
# PROXY_MEDIA = false
# UPSTREAM_CONNECT_TIMEOUT_SECS = 10
# UPSTREAM_TIMEOUT_SECS = 15

# optional: trust X-Forwarded-For / X-Real-IP when cf-connecting-ip etc. are absent (default: false)
ALLOW_UNTRUSTED_PROXY_HEADERS = false

# optional: enable per-IP rate limiting and slow-down (default: false = disabled)
RATE_LIMIT_ENABLED = false
# RATE_LIMIT_MAX = 50
# RATE_LIMIT_WINDOW_SECS = 900

# debug log default is false (sets jandapress=debug,info)
ENABLE_DEBUG_LOG = false

# optional: tracing log filter override (if set, takes precedence over ENABLE_DEBUG_LOG)
# RUST_LOG = info

# optional (Linux glibc): periodically call malloc_trim(0) to return unused heap pages to OS (default: false)
MALLOC_TRIM = false
```

### Docker

    docker pull ghcr.io/sinkaroid/jandapress:latest
    docker run -p 3000:3000 -d ghcr.io/sinkaroid/jandapress:latest

### Docker or Podman

```bash
docker run -d \
  --name=jandapress \
  --restart unless-stopped \
  -p 8066:3000 \
  -e REDIS_URL='redis://default:somenicepassword@redis-666.c10.us-east-6-6.ec666.cloud.redislabs.com:1337' \
  -e EXPIRE_CACHE='1' \
  -e NHENTAI_API_KEY='some_nice_key' \
  ghcr.io/sinkaroid/jandapress:latest
```

#### With tuning (Adjust your demand)

> [!IMPORTANT]
>
> Optional low-memory tuning flags (omitted by default so Tokio and glibc keep native defaults, see [.env.schema](./.env.schema))

```bash
docker run -d \
  --name=jandapress \
  --restart unless-stopped \
  -p 8066:3000 \
  -e REDIS_URL='redis://default:somenicepassword@redis-666.c10.us-east-6-6.ec666.cloud.redislabs.com:1337' \
  -e EXPIRE_CACHE='1' \
  -e NHENTAI_API_KEY='some_nice_key' \
  -e TOKIO_WORKER_THREADS='2' \
  -e MALLOC_ARENA_MAX='2' \
  -e MALLOC_MMAP_THRESHOLD_='131072' \
  -e MALLOC_TRIM_THRESHOLD_='131072' \
  -e MALLOC_TOP_PAD_='65536' \
  -e MALLOC_TRIM='true' \
  ghcr.io/sinkaroid/jandapress:latest
```

### Redis (Docker or Podman)

Dedicated lightweight Redis image configured for `jandapress`:

```bash
docker run -d \
  --name=jandapress-redis \
  --restart unless-stopped \
  -p 6379:6379 \
  ghcr.io/sinkaroid/jandapress-redis:latest
```

Connect your `jandapress` container or local instance using the default password:

```env
REDIS_URL='redis://default:jandapress@localhost:6379'
```

### Upstream proxy

> [!TIP]
> `PROXY_URL` is **optional** — omit or comment it out for 100% direct HTTP requests, or set it (`PROXY_URL` / `JANDAPRESS_PROXY_URL`) to route upstream scraper/API traffic without a host-wide VPN.

- **Protocol-agnostic single URL**: Supports `http://`, `https://`, `socks5://`, and `socks5h://` (`socks5h://` resolves target hostnames on the proxy side, useful when local DNS blocks upstream domains).
- **Adaptive fallback to direct HTTP**: No startup connectivity probe is performed (proxies can die or recover at any time). If `PROXY_URL` goes unreachable, times out, or returns `407` at runtime, scraper/API requests trip a 60s cooldown and immediately fall back to direct HTTP, automatically resuming proxy routing once it recovers. If a target site blocks the proxy exit IP (`403` / `451` / `503`), that request falls back once via direct HTTP without tripping the global cooldown.
- **Direct-first Hitomi image streaming (`PROXY_MEDIA=false`)**: `/hitomi/image/{book}/{file}` (including `.avif` → `.webp` fallback) and HentaiFox CDN probes connect directly first (`Server -> CDN`) for minimal latency and zero proxy bandwidth waste, falling back to `PROXY_URL` only if direct CDN access fails or returns `403` / `451` / `503`. Set `PROXY_MEDIA=true` to force proxy-first for media.
- **Loopback isolation & credential masking**: Loopback hosts (`localhost`, `127.0.0.1`, `::1`) bypass `PROXY_URL`, startup logs mask embedded credentials (`http://***:***@proxy.example.com:45050`), and malformed `PROXY_URL` values log a warning and fall back to direct HTTP rather than aborting startup.

### Authentication (Optional)

By default, `JANDAPRESS_AUTH` is unset/empty and all endpoints are public. Set `JANDAPRESS_AUTH` to require an API key on scraper REST routes and `/graphql`:

- **Accepted inputs** (checked in order):
  - `Authorization: Bearer <key>` (recommended)
  - `X-API-Key: <key>`
  - `?jandapress_auth=<key>` (does not collide with `?key=` search param; avoid in production URLs since reverse proxies and browser history may log query strings)
- **Always public routes**: `/`, `/hitomi/image/{book}/{file}`, `/ehentai/image/{gid}/{key}/{page}`, `/exhentai/image/{gid}/{key}/{page}`, `/metrics`, `/doc`, `/playground`, and `/g|/p|/h|/a/{id}` redirects.
- **Invalid/missing key**: returns `401 Unauthorized` with `{"success":false,"message":"Unauthorized"}`.
- **Rate limit**: authenticated requests bypass rate limiting and slow-down when `RATE_LIMIT_ENABLED=true`.

```bash
curl -H "Authorization: Bearer jandapress" "http://localhost:3000/nhentai/get?book=577774"
curl -H "X-API-Key: jandapress" "http://localhost:3000/pururin/get?book=63373"
```

### Manual

```sh
## clone
git clone https://github.com/sinkaroid/jandapress.git

## dev
cargo start-dev

## prod
cargo start-prod
```

## Nhentai Guide

### The solution

The CloudFlare issue has been resolved by using nhentai official API endpoints (`/api/v2`) for search, related, and random ID discovery.

- set `NHENTAI_API_KEY` in `.env` (optional but recommended)
- set `USER_AGENT` in `.env` if you need a custom upstream identifier

## Tests

[`.cargo/config.toml`](.cargo/config.toml)

## Playground

https://sinkaroid.github.io/jandapress

> **March 11, 2026**:
> We have discontinued providing public APIs and playground services due to ongoing abuse and excessive usage.
> To continue using Jandapress, please deploy and run your own self-hosted instance.

Both the hosted GitHub Pages playground (Scalar) and self-hosted `/playground` (Swagger UI) include a **Base URL + optional Auth Key** form bar (persisted in `localStorage`) so you can point them directly at your own instance.

## GraphQL

The GraphQL endpoint is experimental and gated behind the `JANDAPRESS_GRAPHQL=true` environment variable.

1. **Start the server with GraphQL enabled**:

   ```bash
   # On Unix-like systems
   JANDAPRESS_GRAPHQL=true cargo start-dev

   # On Windows (PowerShell)
   $env:JANDAPRESS_GRAPHQL="true"; cargo start-dev
   ```

2. **Accessing endpoint**: Send `GET` or `POST` requests to `http://localhost:3000/graphql`.
3. **GraphiQL Playground**: Open `http://localhost:3000/graphql` in your browser when running in development mode to use the interactive playground.

### Curl Examples

**POST Request**:

```bash
curl -X POST http://localhost:3000/graphql \
  -H "Content-Type: application/json" \
  -d "{\"query\": \"{ nhentai { get(book: 577774) { success source data { title id tags } } } }\"}"
```

**GET Request**:

```bash
curl -G "http://localhost:3000/graphql" \
  --data-urlencode "query={ nhentai { get(book: 577774) { success source data { title id tags } } } }"
```

### Example Queries

**Query NHentai Book**:

```graphql
query {
  nhentai {
    get(book: 577774) {
      success
      source
      data {
        title
        id
        tags
      }
    }
  }
}
```

**Query simply-hentai Book**:

```graphql
query {
  simplyHentai {
    get(book: "fate-grand-order/fgo-sanbunkatsuhou/all-pages") {
      success
      source
      data {
        title
        id
        tags
        total
      }
    }
  }
}
```

**Query e-hentai Search**:

```graphql
query {
  ehentai {
    search(key: "elf", category: "doujinshi", minRating: 4) {
      success
      nextCursor
      data {
        book
        title
        numPages
      }
    }
  }
}
```

## REST

- These `parameter?`: means is optional

- `/` : index page

### Nhentai

The missing piece of nhentai - https://sinkaroid.github.io/jandapress/#GET/nhentai

- `/nhentai` : nhentai api
  - **get**, takes parameters : `book`
  - **search**, takes parameters : `key`, `?page`, `?sort`
  - **related**, takes parameters : `book`
  - **random**
  - <u>sort parameters on search</u>
    - "date", "popular", "popular-today", "popular-week", "popular-month"
  - Example
    - http://localhost:3000/nhentai/get?book=577774
    - http://localhost:3000/nhentai/search?key=futanari
    - http://localhost:3000/nhentai/search?key=futanari&page=2&sort=popular-today
    - http://localhost:3000/nhentai/related?book=577774
    - http://localhost:3000/nhentai/random

### Hitomi

The missing piece of hitomi - https://sinkaroid.github.io/jandapress/#GET/hitomi

- `/hitomi` : hitomi api
  - **get**, takes parameters : `book`
  - **search**, takes parameters : `key`, `?page`, `?sort` (supports free-text `galleriesindex` B-tree keywords and `.nozomi` filters such as `all`, `language:japanese`, `female:bbw`, `popular:year`)
  - **random**
  - **image**, streaming proxy (`/hitomi/image/{book}/{file}`): serves proxied `.webp` / `.avif` assets with upstream `Referer` injection (excluded from the 50 req/15m rate limiter)
  - <u>sort parameters on search</u>
    - "date", "published", "popular", "popular-today", "popular-week", "popular-month"
  - Example
    - http://localhost:3000/hitomi/get?book=4381173
    - http://localhost:3000/hitomi/search?key=elf
    - http://localhost:3000/hitomi/search?key=female:bbw&page=2&sort=popular-week
    - http://localhost:3000/hitomi/random
    - http://localhost:3000/hitomi/image/4381173/1.webp

#### HitomiResolver

> [!TIP]
>
> All of these paths and categories always **resolve by gallery ID** through `galleries/{id}.js` and the canonical URL `https://hitomi.la/galleries/{id}.html`. You do not need to parse the category or the long slug—just take the trailing numeric ID before `.html` (e.g., `3831620` or `4348921`) and pass it to `/hitomi/get?book={id}`.

Hitomi gallery URLs often contain category paths (`/doujinshi/`, `/cg/`, `/manga/`, `/gamecg/`, `/imageset/`) along with multi-language _percent-encoded_ slugs such as:

- `https://hitomi.la/doujinshi/fate-rewrite-...-%ED%95%9C%EA%B5%AD%EC%96%B4-3831620.html`
- `https://hitomi.la/cg/ishtar-night-raid-%E6%97%A5%E6%9C%AC%E8%AA%9E-4348921.html`

### E-Hentai

The missing piece of e-hentai - https://sinkaroid.github.io/jandapress/#GET/ehentai

- `/ehentai` (`e-hentai.org`, public) / `/exhentai` (`exhentai.org`, requires `EXHENTAI_COOKIE`): e-hentai api
  - **get**, takes parameters : `book` (`{gid}/{token}` or URL), `?p`, `?all`
  - **search**, takes parameters : `key`, `?next`, `?category`, `?min_rating`
  - **popular**
  - **random**
  - **image**, streaming proxy (`/ehentai/image/{gid}/{key}/{page}` & `/exhentai/image/{gid}/{key}/{page}`): on-demand H@H proxy with `?nl=` failover (excluded from auth and 50 req/15m rate limiter)
  - <u>category parameters on search</u> (comma-separated)
    - "doujinshi", "manga", "artist-cg", "game-cg", "western", "non-h", "image-set", "cosplay", "asian-porn", "misc"
  - <u>min_rating parameters on search</u>
    - `2`, `3`, `4`, `5` (minimum rating filter, not sorting — results stay newest-first; use `/ehentai/popular` or `/exhentai/popular` for trending)
  - <u>note on next</u>
    - numeric cursor ID from previous `next_cursor` (E-Hentai does not use `?page=N`)
  - Example
    - http://localhost:3000/ehentai/get?book=4428097/08ede7dde7
    - http://localhost:3000/ehentai/get?book=4428103/38053991c6&all=true
    - http://localhost:3000/ehentai/search?key=elf
    - http://localhost:3000/ehentai/search?key=elf&category=doujinshi&min_rating=4
    - http://localhost:3000/ehentai/search?key=language:english+elf&category=doujinshi,manga
    - http://localhost:3000/ehentai/search?key=futanari&next=4427410
    - http://localhost:3000/ehentai/popular
    - http://localhost:3000/ehentai/random
    - http://localhost:3000/ehentai/image/4428097/1b90f18987/1
    - http://localhost:3000/exhentai/popular
    - http://localhost:3000/exhentai/random
    - http://localhost:3000/exhentai/get?book=4428097/08ede7dde7

### Pururin

The missing piece of pururin - https://sinkaroid.github.io/jandapress/#GET/pururin

- `/pururin` : pururin api
  - **get**, takes parameters : `book`
  - **search**, takes parameters : `key`, `?page`
  - **random**
  - Example
    - http://localhost:3000/pururin/get?book=63373
    - http://localhost:3000/pururin/search?key=futanari
    - http://localhost:3000/pururin/random

### Hentaifox

The missing piece of hentaifox - https://sinkaroid.github.io/jandapress/#GET/hentaifox

- `/hentaifox`: hentaifox api
  - **get**, takes parameters : `book`
  - **search**, takes parameters : `key`, `?page`, `?sort`
  - **random**
  - <u>sort parameters on search</u>
    - "latest", "popular"
  - Example
    - http://localhost:3000/hentaifox/get?book=97527
    - http://localhost:3000/hentaifox/search?key=milf
    - http://localhost:3000/hentaifox/search?key=milf&page=2&sort=latest
    - http://localhost:3000/hentaifox/random

### Asmhentai

The missing piece of asmhentai - https://sinkaroid.github.io/jandapress/#GET/asmhentai

- `/asmhentai`: asmhentai api
  - **get**, takes parameters : `book`
  - **search**, takes parameters : `key`, `?page`
  - **random**
  - <u>sort parameters on search</u>
    - None
  - Example
    - http://localhost:3000/asmhentai/get?book=416773
    - http://localhost:3000/asmhentai/search?key=futanari
    - http://localhost:3000/asmhentai/search?key=futanari&page=2
    - http://localhost:3000/asmhentai/random

### 3hentai

The missing piece of 3hentai - https://sinkaroid.github.io/jandapress/#GET/3hentai

- `/3hentai`: 3hentai api
  - **get**, takes parameters : `book`
  - **search**, takes parameters : `key`, `?page`, `?sort`
  - **random**
  - <u>sort parameters on search</u>
    - "recent", "popular-24h", "popular-7d", "popular"
  - Example
    - http://localhost:3000/3hentai/get?book=608979
    - http://localhost:3000/3hentai/search?key=futanari
    - http://localhost:3000/3hentai/search?key=futanari&page=2&sort=popular-7d
    - http://localhost:3000/3hentai/random

### Hentai2read

The missing piece of hentai2read - https://sinkaroid.github.io/jandapress/#GET/hentai2read

- `/hentai2read`: hentai2read api
  - **get**, takes parameters : `book`
  - **search**, takes parameters : `key`
  - <u>sort parameters on search</u>
    - TBA
  - Example
    - http://localhost:3000/hentai2read/get?book=butabako_shotaone_matome_fgo_hen/1
    - http://localhost:3000/hentai2read/search?key=futanari

### Simply-hentai

The missing piece of simply-hentai - https://sinkaroid.github.io/jandapress/#GET/simply-hentai

- `/simply-hentai`: simply-hentai api
  - **get**, takes parameters : `book`
  - <u>sort parameters on search</u>
    - TBA
  - Example
    - http://localhost:3000/simply-hentai/get?book=fate-grand-order/fgo-sanbunkatsuhou/all-pages

## Status response

`"success": true,` or `"success": false,`

    HTTP/1.1 200 OK
    HTTP/1.1 400 Bad Request
    HTTP/1.1 401 Unauthorized
    HTTP/1.1 500 Fail to get data

## Frequently asked questions

**Q: The website response is slow**

> That's unfortunate, this repository was opensource already, You can host and deploy Jandapress with your own instance. Any fixes and improvements will updating to this repo.

> **March 11, 2026**:
> We have discontinued providing public APIs and playground services due to ongoing abuse and excessive usage.
> To continue using Jandapress, please deploy and run your own self-hosted instance.

## Pronunciation

[`id_ID`](https://www.localeplanet.com/java/id-ID/index.html) • **/jan·da/** — Dewasa dan mengikat; _(?)_ **/press/** shorthand for expressjs (legacy name); _(?)_

## Timeline

The project has gone through three major architectural phases, with each iteration driven by the same goal:

- **Serving large production workload while continuously reducing runtime overhead and memory consumption.** The jandapress powers [scathachbot.xyz](https://scathachbot.xyz/) which serves more than 60K servers. It is intentionally deployed on low-memory VMs with less than 4 GB of RAM, where every megabyte matters because the machine also hosts multiple other services.

### First Ascension — NodeJS, Express + cheerio

The initial version was built with **Express.js**. The `janda(press)` branding came from this version. But it's bloated.

### Second Ascension — Bun, Hono + cheerio

The second iteration migrated to **Hono running on Bun** significantly reducing the overhead compared to the first implementation.

- This was significant improvements. However, after running continuously for several weeks, its memory usage could reach approximately >350 MB. While reasonable in isolation, that footprint becomes significant when multiple services share the same constrained VM.

### Third Ascension — Rust, Axum + scraper

Focus on minimal runtime overhead, predictable resource consumption, and long-term performance. I will keep looking forward on it.

- The goal of the third phase is not merely higher performance, but dramatically lower and more predictable resource consumption, allowing the service to coexist efficiently with other workloads on small VMs.

## Legal

This tool can be freely copied, modified, altered, distributed without any attribution whatsoever. However, if you feel
like this tool deserves an attribution, mention it. It won't hurt anybody.

> Licence: WTF.

## Microservices

Microservices and subprojects is part of a broader ecosystem of specialized services, each focused on a specific platform or content source while sharing a common design philosophy maintained by [ScathachGrip](https://github.com/ScathachGrip)

- **sinkaroid/jandapress — Unified REST and GraphQL API for nhentai and other doujinshi.**
- [sinkaroid/lustpress](https://github.com/sinkaroid/lustpress) — Unified REST and GraphQL API for PornHub and other R18 platforms
- [sinkaroid/matoi](https://github.com/sinkaroid/matoi) — Unified REST + GraphQL gateway for booru imageboards
- [sinkaroid/pixivHono](https://github.com/sinkaroid/pixivHono) — Unified REST and GraphQL API for Pixiv

Each service is developed independently, enabling modular deployments, isolated maintenance, and platform-specific optimizations while remaining interoperable within the ecosystem.
