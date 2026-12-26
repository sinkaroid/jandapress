use std::env;
use std::fmt;
use std::time::Duration;
use tracing::warn;
use url::Url;

#[derive(Clone)]
pub struct Config {
    pub port: u16,
    pub jandapress_graphql: bool,
    pub jandapress_auth: Option<String>,
    pub redis_url: Option<String>,
    pub expire_cache: u64, // In hours
    pub nhentai_api_key: Option<String>,
    pub exhentai_cookie: Option<String>,
    pub exhentai_max_auto_viewer_pages: u32,
    pub user_agent: String,
    pub enable_debug_log: bool,
    pub malloc_trim: bool,
    pub public_base_url: Option<String>,
    pub proxy_url: Option<String>,
    pub proxy_media: bool,
    pub upstream_connect_timeout: Duration,
    pub upstream_timeout: Duration,
    pub rate_limit_enabled: bool,
    pub rate_limit_max: u32,
    pub rate_limit_window_secs: u64,
    pub allow_untrusted_proxy_headers: bool,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("port", &self.port)
            .field("jandapress_graphql", &self.jandapress_graphql)
            .field(
                "jandapress_auth",
                &self.jandapress_auth.as_ref().map(|_| "***"),
            )
            .field(
                "redis_url",
                &self.redis_url.as_deref().map(sanitize_url_credentials),
            )
            .field("expire_cache", &self.expire_cache)
            .field(
                "nhentai_api_key",
                &self.nhentai_api_key.as_ref().map(|_| "***"),
            )
            .field(
                "exhentai_cookie",
                &self.exhentai_cookie.as_ref().map(|_| "***"),
            )
            .field(
                "exhentai_max_auto_viewer_pages",
                &self.exhentai_max_auto_viewer_pages,
            )
            .field("user_agent", &self.user_agent)
            .field("enable_debug_log", &self.enable_debug_log)
            .field("malloc_trim", &self.malloc_trim)
            .field("public_base_url", &self.public_base_url)
            .field(
                "proxy_url",
                &self.proxy_url.as_deref().map(sanitize_url_credentials),
            )
            .field("proxy_media", &self.proxy_media)
            .field("upstream_connect_timeout", &self.upstream_connect_timeout)
            .field("upstream_timeout", &self.upstream_timeout)
            .field("rate_limit_enabled", &self.rate_limit_enabled)
            .field("rate_limit_max", &self.rate_limit_max)
            .field("rate_limit_window_secs", &self.rate_limit_window_secs)
            .field(
                "allow_untrusted_proxy_headers",
                &self.allow_untrusted_proxy_headers,
            )
            .finish()
    }
}

/// Validates an upstream proxy URL (`http://`, `https://`, `socks5://`, `socks5h://`).
pub(crate) fn validate_proxy_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let parsed =
        Url::parse(trimmed).map_err(|_| "Invalid PROXY_URL: must be a valid URL".to_owned())?;
    let scheme = parsed.scheme();
    if !matches!(scheme, "http" | "https" | "socks5" | "socks5h") {
        return Err(format!(
            "Invalid PROXY_URL scheme '{scheme}': expected http, https, socks5, or socks5h"
        ));
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return Err("Invalid PROXY_URL: missing proxy host".to_owned());
    }
    Ok(trimmed.to_owned())
}

/// Masks user/password credentials in URLs before logging or debugging.
pub fn sanitize_url_credentials(raw: &str) -> String {
    match Url::parse(raw) {
        Ok(mut parsed) => {
            if parsed.password().is_some() {
                // Best-effort credential masking for redacted logging output.
                parsed.set_password(Some("***")).ok();
            }
            if !parsed.username().is_empty() {
                // Best-effort username masking for redacted logging output.
                parsed.set_username("***").ok();
            }
            parsed.to_string()
        }
        Err(_) => "<invalid-url>".to_owned(),
    }
}

fn parse_timeout_secs(raw: Option<String>, name: &str, default: u64) -> Result<u64, String> {
    match raw {
        Some(val) => {
            let secs = val
                .parse::<u64>()
                .map_err(|_| format!("Invalid {name}: '{val}' must be a positive integer"))?;
            if secs == 0 {
                return Err(format!("Invalid {name}: must be greater than 0"));
            }
            Ok(secs)
        }
        None => Ok(default),
    }
}

fn clean_env_val(val: String) -> String {
    let trimmed = val.trim();
    if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        return inner.to_string();
    }
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner.to_string();
    }
    trimmed.to_string()
}

fn read_non_empty<F: Fn(&str) -> Option<String>>(get: F, key: &str) -> Option<String> {
    get(key)
        .map(clean_env_val)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub(crate) fn parse_bool_env(val: &str) -> bool {
    matches!(val.trim().to_ascii_lowercase().as_str(), "true" | "1")
}

impl Config {
    pub fn from_env() -> Self {
        // Load .env file if it exists (for local development; missing .env is non-fatal).
        dotenvy::dotenv().ok();

        let port = env::var("PORT")
            .ok()
            .map(clean_env_val)
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(3000);

        let jandapress_graphql = env::var("JANDAPRESS_GRAPHQL")
            .ok()
            .map(clean_env_val)
            .map(|val| parse_bool_env(&val))
            .unwrap_or(true);

        let redis_url = env::var("REDIS_URL")
            .ok()
            .map(clean_env_val)
            .filter(|s| !s.trim().is_empty());

        let expire_cache = env::var("EXPIRE_CACHE")
            .ok()
            .map(clean_env_val)
            .and_then(|val| val.parse::<u64>().ok())
            .unwrap_or(1);

        let nhentai_api_key = env::var("NHENTAI_API_KEY")
            .ok()
            .map(clean_env_val)
            .filter(|s| !s.trim().is_empty());

        let user_agent = env::var("USER_AGENT")
            .ok()
            .map(clean_env_val)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                format!(
                    "jandapress/{} Rust/{}",
                    env!("CARGO_PKG_VERSION"),
                    env!("CARGO_PKG_RUST_VERSION")
                )
            });

        let malloc_trim = env::var("MALLOC_TRIM")
            .ok()
            .map(clean_env_val)
            .map(|val| parse_bool_env(&val))
            .unwrap_or(false);

        let public_base_url = env::var("PUBLIC_BASE_URL")
            .ok()
            .map(clean_env_val)
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty());

        match Self::from_env_parts(
            |key| env::var(key).ok(),
            port,
            jandapress_graphql,
            redis_url.clone(),
            expire_cache,
            nhentai_api_key.clone(),
            user_agent.clone(),
            malloc_trim,
            public_base_url.clone(),
            false,
        ) {
            Ok(cfg) => cfg,
            Err(err) => {
                warn!("{err}; falling back to direct default timeouts");
                Self {
                    port,
                    jandapress_graphql,
                    jandapress_auth: read_non_empty(|key| env::var(key).ok(), "JANDAPRESS_AUTH"),
                    redis_url,
                    expire_cache,
                    nhentai_api_key,
                    exhentai_cookie: read_non_empty(|key| env::var(key).ok(), "EXHENTAI_COOKIE"),
                    exhentai_max_auto_viewer_pages: 10,
                    user_agent,
                    enable_debug_log: read_non_empty(|key| env::var(key).ok(), "ENABLE_DEBUG_LOG")
                        .map(|v| parse_bool_env(&v))
                        .unwrap_or(false),
                    malloc_trim,
                    public_base_url,
                    proxy_url: None,
                    proxy_media: false,
                    upstream_connect_timeout: Duration::from_secs(10),
                    upstream_timeout: Duration::from_secs(15),
                    rate_limit_enabled: read_non_empty(
                        |key| env::var(key).ok(),
                        "RATE_LIMIT_ENABLED",
                    )
                    .map(|v| parse_bool_env(&v))
                    .unwrap_or(false),
                    rate_limit_max: 50,
                    rate_limit_window_secs: 900,
                    allow_untrusted_proxy_headers: read_non_empty(
                        |key| env::var(key).ok(),
                        "ALLOW_UNTRUSTED_PROXY_HEADERS",
                    )
                    .map(|v| parse_bool_env(&v))
                    .unwrap_or(false),
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn from_env_vars_checked<F>(get: F) -> Result<Self, String>
    where
        F: Fn(&str) -> Option<String>,
    {
        let non_empty = |k: &str| -> Option<String> {
            get(k).map(clean_env_val).filter(|s| !s.trim().is_empty())
        };
        let port = non_empty("PORT")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(3000);
        let jandapress_graphql = non_empty("JANDAPRESS_GRAPHQL")
            .map(|val| parse_bool_env(&val))
            .unwrap_or(true);
        let redis_url = non_empty("REDIS_URL");
        let expire_cache = non_empty("EXPIRE_CACHE")
            .and_then(|val| val.parse::<u64>().ok())
            .unwrap_or(1);
        let nhentai_api_key = non_empty("NHENTAI_API_KEY");
        let user_agent = non_empty("USER_AGENT").unwrap_or_else(|| {
            format!(
                "jandapress/{} Rust/{}",
                env!("CARGO_PKG_VERSION"),
                env!("CARGO_PKG_RUST_VERSION")
            )
        });
        let malloc_trim = non_empty("MALLOC_TRIM")
            .map(|val| parse_bool_env(&val))
            .unwrap_or(false);
        let public_base_url = non_empty("PUBLIC_BASE_URL")
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty());

        Self::from_env_parts(
            get,
            port,
            jandapress_graphql,
            redis_url,
            expire_cache,
            nhentai_api_key,
            user_agent,
            malloc_trim,
            public_base_url,
            true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn from_env_parts<F>(
        get: F,
        port: u16,
        jandapress_graphql: bool,
        redis_url: Option<String>,
        expire_cache: u64,
        nhentai_api_key: Option<String>,
        user_agent: String,
        malloc_trim: bool,
        public_base_url: Option<String>,
        strict: bool,
    ) -> Result<Self, String>
    where
        F: Fn(&str) -> Option<String>,
    {
        let jandapress_auth = read_non_empty(&get, "JANDAPRESS_AUTH");
        let exhentai_cookie = read_non_empty(&get, "EXHENTAI_COOKIE");
        let exhentai_max_auto_viewer_pages = match read_non_empty(
            &get,
            "EXHENTAI_MAX_AUTO_VIEWER_PAGES",
        ) {
            None => 10,
            Some(raw) => match raw.parse::<u32>() {
                Ok(v) if v >= 1 => v,
                _ if strict => {
                    return Err(format!(
                        "Invalid EXHENTAI_MAX_AUTO_VIEWER_PAGES '{raw}': must be a positive integer"
                    ));
                }
                _ => {
                    warn!(
                        "Invalid EXHENTAI_MAX_AUTO_VIEWER_PAGES '{raw}'; falling back to default 10"
                    );
                    10
                }
            },
        };
        let raw_proxy = read_non_empty(&get, "PROXY_URL")
            .or_else(|| read_non_empty(&get, "JANDAPRESS_PROXY_URL"));
        let proxy_url = match raw_proxy.as_deref().map(validate_proxy_url).transpose() {
            Ok(val) => val,
            Err(err) if strict => return Err(err),
            Err(err) => {
                warn!("{err}; ignoring PROXY_URL and running in direct HTTP mode");
                None
            }
        };

        let enable_debug_log = read_non_empty(&get, "ENABLE_DEBUG_LOG")
            .map(|v| parse_bool_env(&v))
            .unwrap_or(false);

        let proxy_media = read_non_empty(&get, "PROXY_MEDIA")
            .map(|v| parse_bool_env(&v))
            .unwrap_or(false);

        let connect_secs = match parse_timeout_secs(
            read_non_empty(&get, "UPSTREAM_CONNECT_TIMEOUT_SECS"),
            "UPSTREAM_CONNECT_TIMEOUT_SECS",
            10,
        ) {
            Ok(secs) => secs,
            Err(err) if strict => return Err(err),
            Err(err) => {
                warn!("{err}; falling back to default 10s");
                10
            }
        };

        let timeout_secs = match parse_timeout_secs(
            read_non_empty(&get, "UPSTREAM_TIMEOUT_SECS"),
            "UPSTREAM_TIMEOUT_SECS",
            15,
        ) {
            Ok(secs) => secs,
            Err(err) if strict => return Err(err),
            Err(err) => {
                warn!("{err}; falling back to default 15s");
                15
            }
        };

        let rate_limit_enabled = read_non_empty(&get, "RATE_LIMIT_ENABLED")
            .map(|v| parse_bool_env(&v))
            .unwrap_or(false);

        let rate_limit_max = match read_non_empty(&get, "RATE_LIMIT_MAX") {
            None => 50,
            Some(raw) => match raw.parse::<u32>() {
                Ok(v) if v >= 1 => v,
                _ if strict => {
                    return Err(format!(
                        "Invalid RATE_LIMIT_MAX '{raw}': must be a positive integer"
                    ));
                }
                _ => {
                    warn!("Invalid RATE_LIMIT_MAX '{raw}'; falling back to default 50");
                    50
                }
            },
        };

        let rate_limit_window_secs = match read_non_empty(&get, "RATE_LIMIT_WINDOW_SECS") {
            None => 900,
            Some(raw) => match raw.parse::<u64>() {
                Ok(v) if v >= 1 => v,
                _ if strict => {
                    return Err(format!(
                        "Invalid RATE_LIMIT_WINDOW_SECS '{raw}': must be a positive integer"
                    ));
                }
                _ => {
                    warn!("Invalid RATE_LIMIT_WINDOW_SECS '{raw}'; falling back to default 900s");
                    900
                }
            },
        };

        let allow_untrusted_proxy_headers = read_non_empty(&get, "ALLOW_UNTRUSTED_PROXY_HEADERS")
            .map(|v| parse_bool_env(&v))
            .unwrap_or(false);

        Ok(Self {
            port,
            jandapress_graphql,
            jandapress_auth,
            redis_url,
            expire_cache,
            nhentai_api_key,
            exhentai_cookie,
            exhentai_max_auto_viewer_pages,
            user_agent,
            enable_debug_log,
            malloc_trim,
            public_base_url,
            proxy_url,
            proxy_media,
            upstream_connect_timeout: Duration::from_secs(connect_secs),
            upstream_timeout: Duration::from_secs(timeout_secs),
            rate_limit_enabled,
            rate_limit_max,
            rate_limit_window_secs,
            allow_untrusted_proxy_headers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::parse_bool_env;

    #[test]
    fn test_parse_bool_env() {
        assert!(parse_bool_env("true"));
        assert!(parse_bool_env(" TRUE "));
        assert!(parse_bool_env("1"));
        assert!(!parse_bool_env("false"));
        assert!(!parse_bool_env("0"));
        assert!(!parse_bool_env(""));
    }
}
