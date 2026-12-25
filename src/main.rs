#![recursion_limit = "512"]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::undocumented_unsafe_blocks,
        clippy::indexing_slicing,
        clippy::string_slice,
        clippy::clone_on_ref_ptr
    )
)]

mod cache;
mod config;
mod error;
mod graphql;
mod jandapress;
mod logger;
mod metrics;
mod middleware;
mod routes;
mod scraper;
mod tests;
mod utils;

use crate::config::Config;
use crate::graphql::JandaSchema;
use crate::jandapress::JandaPress;
use crate::middleware::{auth_middleware, rate_limiter_middleware, slow_down_middleware};
use crate::routes::{doc, redirect, rest, status};
use async_graphql::{EmptyMutation, EmptySubscription, Schema};
use axum::{
    Json, Router, body::Body, extract::Request, http::StatusCode, response::IntoResponse,
    routing::get,
};
use serde_json::json;
use std::net::SocketAddr;
use tracing::{info, warn};

async fn not_found_handler(req: Request<Body>) -> impl IntoResponse {
    let path = req.uri().path();
    let method = req.method().as_str();
    let message = format!("The page not found in path {} and method {}", path, method);
    (StatusCode::NOT_FOUND, Json(json!({ "message": message })))
}

#[tokio::main]
async fn main() {
    // 1. Load Configuration
    let config = Config::from_env();

    // 2. Initialize Logger (ENABLE_DEBUG_LOG sets jandapress=debug,info unless RUST_LOG overrides)
    logger::init(config.enable_debug_log);
    info!("Starting Jandapress Version {}", env!("CARGO_PKG_VERSION"));

    // 3. Initialize Custom Prometheus Metrics Collector
    metrics::init_metrics(config.malloc_trim);

    // 4. Create JandaPress Shared State Client
    let janda = JandaPress::new(&config);

    // 4b. Verify Redis connection status asynchronously
    if config.redis_url.is_some() {
        let janda_clone = janda.clone();
        tokio::spawn(async move {
            match janda_clone.cache.test_connection().await {
                Ok(_) => {
                    info!("Redis cache connection verified successfully! Backend status: Connected")
                }
                Err(err) => warn!(
                    "Redis connection verification failed: {}. Falling back to In-Memory operations.",
                    err
                ),
            }
        });
    }

    // 5. Build application router
    let app = build_app(janda, config.jandapress_graphql);

    // 10. Start Server
    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    info!("jandapress is running on port {}", config.port);

    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(err) => {
            tracing::error!("Failed to bind server listener on {addr}: {err}");
            return;
        }
    };
    if let Err(err) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!("Server exited with error: {err}");
    }
}

pub(crate) fn build_app(janda: JandaPress, enable_graphql: bool) -> Router {
    // A. Root status route
    let root_route = Router::<JandaPress>::new()
        .route("/", get(status::root_handler))
        .route_layer(axum::middleware::from_fn_with_state(
            janda.clone(),
            rate_limiter_middleware,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            janda.clone(),
            slow_down_middleware,
        ));

    // B. Direct Redirect routes (HTTP 301)
    let redirect_routes = Router::<JandaPress>::new()
        .route("/g/{id}", get(redirect::redirect_nhentai))
        .route("/p/{id}", get(redirect::redirect_pururin))
        .route("/h/{id}", get(redirect::redirect_hentaifox))
        .route("/a/{id}", get(redirect::redirect_asmhentai))
        .route_layer(axum::middleware::from_fn_with_state(
            janda.clone(),
            rate_limiter_middleware,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            janda.clone(),
            slow_down_middleware,
        ));

    // C. REST Scrapers routes (with CORS outside auth, and auth outside rate limiting)
    let scraper_routes = Router::<JandaPress>::new()
        .route("/nhentai/get", get(rest::nhentai_get))
        .route("/nhentai/search", get(rest::nhentai_search))
        .route("/nhentai/related", get(rest::nhentai_related))
        .route("/nhentai/random", get(rest::nhentai_random))
        .route("/pururin/get", get(rest::pururin_get))
        .route("/pururin/search", get(rest::pururin_search))
        .route("/pururin/random", get(rest::pururin_random))
        .route("/hentaifox/get", get(rest::hentaifox_get))
        .route("/hentaifox/search", get(rest::hentaifox_search))
        .route("/hentaifox/random", get(rest::hentaifox_random))
        .route("/asmhentai/get", get(rest::asmhentai_get))
        .route("/asmhentai/search", get(rest::asmhentai_search))
        .route("/asmhentai/random", get(rest::asmhentai_random))
        .route("/hentai2read/get", get(rest::hentai2read_get))
        .route("/hentai2read/search", get(rest::hentai2read_search))
        .route("/simply-hentai/get", get(rest::simply_hentai_get))
        .route("/3hentai/get", get(rest::threehentai_get))
        .route("/3hentai/search", get(rest::threehentai_search))
        .route("/3hentai/random", get(rest::threehentai_random))
        .route("/hitomi/get", get(rest::hitomi_get))
        .route("/hitomi/search", get(rest::hitomi_search))
        .route("/hitomi/random", get(rest::hitomi_random))
        .route("/ehentai/get", get(rest::ehentai_get))
        .route("/ehentai/search", get(rest::ehentai_search))
        .route("/ehentai/popular", get(rest::ehentai_popular))
        .route("/ehentai/random", get(rest::ehentai_random))
        .route("/exhentai/get", get(rest::exhentai_get))
        .route("/exhentai/search", get(rest::exhentai_search))
        .route("/exhentai/popular", get(rest::exhentai_popular))
        .route("/exhentai/random", get(rest::exhentai_random))
        .route_layer(axum::middleware::from_fn_with_state(
            janda.clone(),
            rate_limiter_middleware,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            janda.clone(),
            slow_down_middleware,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            janda.clone(),
            auth_middleware,
        ))
        .layer(tower_http::cors::CorsLayer::permissive()); // Permissive CORS wraps auth so OPTIONS preflights and 401 JSON work in browsers

    // D. Streaming media proxy routes (excluded from auth and 50 req/15m rate limiter)
    let hitomi_image_route = Router::<JandaPress>::new()
        .route("/hitomi/image/{book}/{file}", get(rest::hitomi_image))
        .route(
            "/ehentai/image/{gid}/{key}/{page}",
            get(rest::ehentai_image),
        )
        .route(
            "/exhentai/image/{gid}/{key}/{page}",
            get(rest::exhentai_image),
        )
        .layer(tower_http::cors::CorsLayer::permissive());

    // 7. Assemble final Router
    let mut app = Router::new()
        .merge(root_route.with_state(janda.clone()))
        .merge(redirect_routes.with_state(janda.clone()))
        .merge(scraper_routes.with_state(janda.clone()))
        .merge(hitomi_image_route.with_state(janda.clone()))
        .route("/metrics", get(metrics::metrics_handler))
        .route("/doc", get(doc::doc_handler))
        .route("/playground", get(doc::playground_handler));

    // 8. Conditional GraphQL Integration
    if enable_graphql {
        info!("Integrating GraphQL routes (/graphql) with active schema");
        let schema: JandaSchema = Schema::build(graphql::Query, EmptyMutation, EmptySubscription)
            .data(janda.clone())
            .limit_depth(5)
            .limit_complexity(50)
            .finish();

        let gql_state = graphql::handler::GraphQLState {
            schema,
            janda: janda.clone(),
        };

        app = app.route(
            "/graphql",
            get(graphql::graphql_get_handler)
                .post(graphql::graphql_post_handler)
                .route_layer(axum::middleware::from_fn_with_state(janda, auth_middleware))
                .layer(tower_http::cors::CorsLayer::permissive())
                .with_state(gql_state),
        );
    }

    // 9. Add global telemetry and fallback 404
    app.layer(axum::middleware::from_fn(metrics::telemetry_middleware))
        .fallback(not_found_handler)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::warn!("Failed to install Ctrl+C handler: {err}");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => tracing::info!("Received SIGINT (Ctrl+C), draining active connections..."),
        _ = terminate => tracing::info!("Received SIGTERM, draining active connections..."),
    }
}
