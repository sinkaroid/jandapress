use crate::cache::CacheManager;
use crate::config::{Config, sanitize_url_credentials};
use crate::error::AppError;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use reqwest::{NoProxy, Proxy, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::middleware::RateLimitState;
use crate::scraper::hitomi::HitomiCache;

const PROXY_COOLDOWN_SECS: u64 = 60;

enum ProxyAttempt {
    Response(reqwest::Response),
    Blocked(reqwest::Response),
    Unavailable,
}

#[derive(Clone)]
pub struct JandaPress {
    pub client: reqwest::Client,
    proxy_client: Option<reqwest::Client>,
    pub proxy_media: bool,
    proxy_cooldown_until: Arc<AtomicU64>,
    proxy_tripped: Arc<AtomicBool>,
    pub cache: CacheManager,
    #[allow(dead_code)]
    pub nhentai_api_key: Option<String>,
    pub exhentai_cookie: Option<String>,
    pub exhentai_max_auto_viewer_pages: u32,
    pub user_agent: String,
    pub public_base_url: Option<String>,
    pub auth_key_digest: Option<[u8; 32]>,
    pub rate_limit: RateLimitState,
    pub nhentai_headers: HeaderMap,
    pub hitomi: HitomiCache,
    server_location_cache: Arc<RwLock<Option<(Instant, String)>>>,
    simply_hentai_mock_cache: Arc<RwLock<Option<(Instant, bool)>>>,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn base_client_builder(config: &Config) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(config.upstream_connect_timeout)
        .read_timeout(config.upstream_timeout)
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_keepalive(Duration::from_secs(60))
        .gzip(true)
        .deflate(true)
}

pub(crate) fn build_proxy_client_with_no_proxy(
    config: &Config,
    no_proxy_list: Option<&str>,
) -> Option<reqwest::Client> {
    let proxy_url = config.proxy_url.as_deref()?;
    let mut proxy = match Proxy::all(proxy_url) {
        Ok(p) => p,
        Err(err) => {
            warn!("Failed to parse proxy URL ({err}); running in direct HTTP mode");
            return None;
        }
    };
    if let Some(list) = no_proxy_list {
        proxy = proxy.no_proxy(NoProxy::from_string(list));
    }
    match base_client_builder(config).proxy(proxy).build() {
        Ok(client) => {
            info!(
                "Upstream proxy enabled (direct HTTP fallback on failure): {}",
                sanitize_url_credentials(proxy_url)
            );
            Some(client)
        }
        Err(err) => {
            warn!("Failed to initialize proxy HTTP client ({err}); running in direct HTTP mode");
            None
        }
    }
}

impl JandaPress {
    pub fn new(config: &Config) -> Self {
        let client = base_client_builder(config).build().unwrap_or_default();
        let proxy_client =
            build_proxy_client_with_no_proxy(config, Some("localhost,127.0.0.1,::1"));

        Self::from_clients(config, client, proxy_client)
    }

    #[cfg(test)]
    pub(crate) fn new_with_proxy_no_proxy(config: &Config, no_proxy_list: Option<&str>) -> Self {
        let client = base_client_builder(config).build().unwrap_or_default();
        let proxy_client = build_proxy_client_with_no_proxy(config, no_proxy_list);

        Self::from_clients(config, client, proxy_client)
    }

    fn from_clients(
        config: &Config,
        client: reqwest::Client,
        proxy_client: Option<reqwest::Client>,
    ) -> Self {
        let cache = CacheManager::new(config.redis_url.as_deref(), config.expire_cache);
        let rate_limit = RateLimitState::new(
            config.rate_limit_enabled,
            config.rate_limit_max,
            config.rate_limit_window_secs,
            config.allow_untrusted_proxy_headers,
        );

        let mut nhentai_headers = HeaderMap::new();
        nhentai_headers.insert(
            USER_AGENT,
            HeaderValue::from_str(&config.user_agent)
                .unwrap_or_else(|_| HeaderValue::from_static("")),
        );
        let mut auth_type = "none";
        let masked_key = match &config.nhentai_api_key {
            Some(k) if !k.trim().is_empty() => {
                let trimmed = k.trim();
                if let Ok(val) = HeaderValue::from_str(&format!("Key {}", trimmed)) {
                    nhentai_headers.insert(AUTHORIZATION, val);
                    auth_type = "Key";
                }
                let prefix: String = trimmed.chars().take(6).collect();
                format!("{}...({})", prefix, trimmed.chars().count())
            }
            _ => "none".to_string(),
        };
        info!(
            "[nhentai] headers ready | apiKey={} | auth={} | ua={}",
            masked_key, auth_type, config.user_agent
        );

        let auth_key_digest = config
            .jandapress_auth
            .as_deref()
            .map(|key| Sha256::digest(key.as_bytes()).into());
        if auth_key_digest.is_some() {
            info!("Incoming API auth enabled (JANDAPRESS_AUTH)");
        } else {
            info!("Incoming API auth disabled (default public access)");
        }

        if config.exhentai_cookie.is_some() {
            info!("ExHentai cookie configured (EXHENTAI_COOKIE)");
        }

        Self {
            client,
            proxy_client,
            proxy_media: config.proxy_media,
            proxy_cooldown_until: Arc::new(AtomicU64::new(0)),
            proxy_tripped: Arc::new(AtomicBool::new(false)),
            cache,
            nhentai_api_key: config.nhentai_api_key.clone(),
            exhentai_cookie: config.exhentai_cookie.clone(),
            exhentai_max_auto_viewer_pages: config.exhentai_max_auto_viewer_pages,
            user_agent: config.user_agent.clone(),
            public_base_url: config.public_base_url.clone(),
            auth_key_digest,
            rate_limit,
            nhentai_headers,
            hitomi: HitomiCache::new(),
            server_location_cache: Arc::new(RwLock::new(None)),
            simply_hentai_mock_cache: Arc::new(RwLock::new(None)),
        }
    }

    /// Executes a scraper/API request via `PROXY_URL` when healthy, falling back to direct HTTP
    /// with a 60s circuit-breaker cooldown if the proxy fails or returns 407, and falling back
    /// once per request if the target returns 403/451/503 against the proxy IP.
    pub async fn send_with_direct_fallback<F>(
        &self,
        build_req: F,
    ) -> Result<reqwest::Response, reqwest::Error>
    where
        F: Fn(&reqwest::Client) -> reqwest::RequestBuilder,
    {
        match self.try_send_via_proxy(&build_req).await {
            ProxyAttempt::Response(resp) => Ok(resp),
            ProxyAttempt::Blocked(proxy_resp) => match build_req(&self.client).send().await {
                Ok(direct_resp) => Ok(direct_resp),
                Err(_) => Ok(proxy_resp),
            },
            ProxyAttempt::Unavailable => build_req(&self.client).send().await,
        }
    }

    /// Executes media CDN requests directly first for minimal latency and zero proxy bandwidth
    /// waste, falling back to `PROXY_URL` only if direct fails or returns 403/451/503 (or always
    /// proxying first when `PROXY_MEDIA=true`).
    pub async fn send_direct_with_proxy_fallback<F>(
        &self,
        build_req: F,
    ) -> Result<reqwest::Response, reqwest::Error>
    where
        F: Fn(&reqwest::Client) -> reqwest::RequestBuilder,
    {
        if self.proxy_media {
            return self.send_with_direct_fallback(build_req).await;
        }

        match build_req(&self.client).send().await {
            Ok(resp) if !matches!(resp.status().as_u16(), 403 | 451 | 503) => Ok(resp),
            Ok(direct_resp) => match self.try_send_via_proxy(&build_req).await {
                ProxyAttempt::Response(resp) | ProxyAttempt::Blocked(resp) => Ok(resp),
                ProxyAttempt::Unavailable => Ok(direct_resp),
            },
            Err(direct_err) => match self.try_send_via_proxy(&build_req).await {
                ProxyAttempt::Response(resp) | ProxyAttempt::Blocked(resp) => Ok(resp),
                ProxyAttempt::Unavailable => Err(direct_err),
            },
        }
    }

    async fn try_send_via_proxy<F>(&self, build_req: &F) -> ProxyAttempt
    where
        F: Fn(&reqwest::Client) -> reqwest::RequestBuilder,
    {
        let Some(proxy_client) = self.proxy_client.as_ref() else {
            return ProxyAttempt::Unavailable;
        };
        let now = now_unix_secs();
        if now < self.proxy_cooldown_until.load(Ordering::Relaxed) {
            return ProxyAttempt::Unavailable;
        }

        match build_req(proxy_client).send().await {
            Ok(resp) if resp.status() == StatusCode::PROXY_AUTHENTICATION_REQUIRED => {
                self.trip_proxy_cooldown(now, "proxy returned 407 Proxy Authentication Required");
                ProxyAttempt::Unavailable
            }
            Ok(resp) => {
                if self.proxy_tripped.swap(false, Ordering::Relaxed) {
                    self.proxy_cooldown_until.store(0, Ordering::Relaxed);
                    info!("Upstream proxy recovered; resuming proxied routing");
                }
                if matches!(resp.status().as_u16(), 403 | 451 | 503) {
                    ProxyAttempt::Blocked(resp)
                } else {
                    ProxyAttempt::Response(resp)
                }
            }
            Err(err) => {
                self.trip_proxy_cooldown(now, &err.to_string());
                ProxyAttempt::Unavailable
            }
        }
    }

    fn trip_proxy_cooldown(&self, now_secs: u64, reason: &str) {
        self.proxy_cooldown_until.store(
            now_secs.saturating_add(PROXY_COOLDOWN_SECS),
            Ordering::Relaxed,
        );
        if !self.proxy_tripped.swap(true, Ordering::Relaxed) {
            warn!(
                "Upstream proxy unavailable ({reason}); falling back to direct for {PROXY_COOLDOWN_SECS}s"
            );
        }
    }

    #[cfg(test)]
    pub(crate) fn is_proxy_in_cooldown(&self) -> bool {
        self.proxy_tripped.load(Ordering::Relaxed)
            && now_unix_secs() < self.proxy_cooldown_until.load(Ordering::Relaxed)
    }

    /// Resolve the external base URL (PUBLIC_BASE_URL or X-Forwarded-Proto + Host) for proxied image URLs.
    pub fn resolve_public_base_url(&self, headers: &axum::http::HeaderMap) -> String {
        if let Some(ref base) = self.public_base_url {
            return base.clone();
        }

        let host = headers
            .get("x-forwarded-host")
            .or_else(|| headers.get(axum::http::header::HOST))
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let Some(host) = host else {
            return String::new();
        };

        let proto = headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
                    "http"
                } else {
                    "https"
                }
            });

        format!("{}://{}", proto, host)
    }

    pub fn nhentai_headers(&self) -> HeaderMap {
        self.nhentai_headers.clone()
    }

    pub async fn simulate_nhentai_request(&self, target: &str) -> Result<Value, AppError> {
        let res = self
            .send_with_direct_fallback(|client| client.get(target).headers(self.nhentai_headers()))
            .await?;

        if !res.status().is_success() {
            return Err(AppError::ScraperError {
                status: res.status(),
                message: format!("Request failed with status {}", res.status()),
            });
        }

        let json = res.json::<Value>().await?;
        Ok(json)
    }

    pub async fn fetch_body(&self, url: &str) -> Result<Vec<u8>, AppError> {
        let is_volatile = url.contains("/random");

        if !is_volatile {
            if let Some(cached) = self.cache.get(url).await {
                debug!("Fetching from cache: {}", url);
                return Ok(cached);
            }
        } else {
            debug!("Random endpoint is volatile, bypassing cache: {}", url);
        }

        debug!("Fetching from source: {}", url);
        let res = self
            .send_with_direct_fallback(|client| {
                client.get(url).header(USER_AGENT, &self.user_agent)
            })
            .await?;

        if !res.status().is_success() {
            return Err(AppError::ScraperError {
                status: res.status(),
                message: format!("Request failed with status {}", res.status()),
            });
        }

        let bytes = res.bytes().await?.to_vec();
        if !is_volatile {
            self.cache.set(url, &bytes).await;
        }

        Ok(bytes)
    }

    pub async fn fetch_json(&self, url: &str) -> Result<Value, AppError> {
        if let Some(cached_bytes) = self.cache.get(url).await {
            debug!("Fetching from cache: {}", url);
            if let Ok(json) = serde_json::from_slice::<Value>(&cached_bytes) {
                return Ok(json);
            }
        }

        debug!("Fetching from source: {}", url);
        let json = self.simulate_nhentai_request(url).await?;
        if let Ok(bytes) = serde_json::to_vec(&json) {
            self.cache.set(url, &bytes).await;
        }

        Ok(json)
    }

    pub async fn fetch_body_with_cookie(
        &self,
        cache_key: &str,
        url: &str,
        cookie: &str,
    ) -> Result<Vec<u8>, AppError> {
        if let Some(cached) = self.cache.get(cache_key).await {
            debug!("Fetching from cache: {}", cache_key);
            return Ok(cached);
        }

        debug!("Fetching from source with cookie: {}", url);
        let res = self
            .send_with_direct_fallback(|client| {
                client
                    .get(url)
                    .header(USER_AGENT, &self.user_agent)
                    .header(reqwest::header::COOKIE, cookie)
            })
            .await?;

        if !res.status().is_success() {
            return Err(AppError::ScraperError {
                status: res.status(),
                message: format!("Request failed with status {}", res.status()),
            });
        }

        let bytes = res.bytes().await?.to_vec();
        self.cache.set(cache_key, &bytes).await;
        Ok(bytes)
    }

    pub async fn fetch_post_json<B, R>(
        &self,
        cache_key: &str,
        url: &str,
        body: &B,
    ) -> Result<R, AppError>
    where
        B: Serialize + Sync,
        R: Serialize + DeserializeOwned,
    {
        if let Some(cached_bytes) = self.cache.get(cache_key).await {
            debug!("Fetching from cache: {}", cache_key);
            if let Ok(parsed) = serde_json::from_slice::<R>(&cached_bytes) {
                return Ok(parsed);
            }
        }

        debug!("Fetching POST JSON from source: {}", url);
        let res = self
            .send_with_direct_fallback(|client| {
                client
                    .post(url)
                    .header(USER_AGENT, &self.user_agent)
                    .json(body)
            })
            .await?;

        if !res.status().is_success() {
            return Err(AppError::ScraperError {
                status: res.status(),
                message: format!("Request failed with status {}", res.status()),
            });
        }

        let parsed = res.json::<R>().await?;
        if let Ok(bytes) = serde_json::to_vec(&parsed) {
            self.cache.set(cache_key, &bytes).await;
        }

        Ok(parsed)
    }

    pub fn current_process(&self) -> (String, String) {
        let mem_bytes = crate::metrics::METRICS_RSS.load(Ordering::Relaxed);
        let virt_bytes = crate::metrics::METRICS_VSZ.load(Ordering::Relaxed);

        let rss_mb = mem_bytes as f64 / 1024.0 / 1024.0;
        let virt_mb = virt_bytes as f64 / 1024.0 / 1024.0;

        (
            format!("{:.2} MB", rss_mb),
            format!("{:.2}/{:.2} MB", rss_mb * 0.7, virt_mb),
        )
    }

    pub async fn get_server_location(&self) -> String {
        const LOCATION_TTL: Duration = Duration::from_secs(30 * 60);

        // Fast path: check read lock
        {
            let cache_read = self.server_location_cache.read().await;
            if let Some((timestamp, ref location)) = *cache_read
                && timestamp.elapsed() < LOCATION_TTL
            {
                return location.clone();
            }
        }

        // Slow path: acquire write lock and refresh
        let mut cache_write = self.server_location_cache.write().await;
        if let Some((timestamp, ref location)) = *cache_write
            && timestamp.elapsed() < LOCATION_TTL
        {
            return location.clone();
        }

        let result = match self
            .send_with_direct_fallback(|client| {
                client
                    .get("https://ipwho.is/")
                    .timeout(Duration::from_secs(3))
            })
            .await
        {
            Ok(res) if res.status().is_success() => {
                #[derive(Deserialize)]
                struct IpWhoResponse {
                    #[serde(default)]
                    success: bool,
                    #[serde(default)]
                    country: String,
                    #[serde(default)]
                    region: String,
                }

                if let Ok(info) = res.json::<IpWhoResponse>().await
                    && info.success
                {
                    let country = info.country.trim();
                    let region = info.region.trim();
                    if !country.is_empty() && !region.is_empty() {
                        format!("{}, {}", country, region)
                    } else {
                        "Unknown".to_string()
                    }
                } else {
                    "Unknown".to_string()
                }
            }
            _ => "Unknown".to_string(),
        };

        *cache_write = Some((Instant::now(), result.clone()));
        result
    }

    pub async fn check_simply_hentai_mock(&self, url: &str) -> bool {
        const MOCK_TTL: Duration = Duration::from_secs(10 * 60);

        // Fast path: check read lock
        {
            let cache_read = self.simply_hentai_mock_cache.read().await;
            if let Some((timestamp, is_healthy)) = *cache_read
                && timestamp.elapsed() < MOCK_TTL
            {
                return is_healthy;
            }
        }

        let mut cache_write = self.simply_hentai_mock_cache.write().await;
        if let Some((timestamp, is_healthy)) = *cache_write
            && timestamp.elapsed() < MOCK_TTL
        {
            return is_healthy;
        }

        let is_healthy = match self
            .send_with_direct_fallback(|client| client.get(url).timeout(Duration::from_secs(5)))
            .await
        {
            Ok(res) => {
                let status = res.status();
                status == axum::http::StatusCode::OK
                    || status == axum::http::StatusCode::PERMANENT_REDIRECT
            }
            Err(_) => false,
        };

        *cache_write = Some((Instant::now(), is_healthy));
        is_healthy
    }
}
