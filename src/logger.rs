use tracing_subscriber::{EnvFilter, fmt, prelude::*};

pub fn init(enable_debug_log: bool) {
    let default_filter = if enable_debug_log {
        "jandapress=debug,info"
    } else {
        "info"
    };
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));

    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(env_filter)
        .init();
}
