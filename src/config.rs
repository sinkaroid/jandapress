use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub jandapress_graphql: bool,
    pub redis_url: Option<String>,
    pub expire_cache: u64, // In hours
    pub nhentai_api_key: Option<String>,
    pub user_agent: String,
    pub malloc_trim: bool,
    pub public_base_url: Option<String>,
}

fn clean_env_val(val: String) -> String {
    let trimmed = val.trim();
    if ((trimmed.starts_with('\'') && trimmed.ends_with('\''))
        || (trimmed.starts_with('"') && trimmed.ends_with('"')))
        && trimmed.len() >= 2
    {
        return trimmed[1..trimmed.len() - 1].to_string();
    }
    trimmed.to_string()
}

fn parse_bool_env(val: &str) -> bool {
    matches!(val.trim().to_ascii_lowercase().as_str(), "true" | "1")
}

impl Config {
    pub fn from_env() -> Self {
        // Load .env file if it exists (for local development)
        let _ = dotenvy::dotenv();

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

        Self {
            port,
            jandapress_graphql,
            redis_url,
            expire_cache,
            nhentai_api_key,
            user_agent,
            malloc_trim,
            public_base_url,
        }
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
