use crate::jandapress::JandaPress;
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header},
    middleware::Next,
    response::Response,
};
use sha2::{Digest, Sha256};

enum AuthCandidate<'a> {
    Header(&'a str),
    Query(String),
}

fn constant_time_eq_digest(expected: &[u8; 32], candidate: &str) -> bool {
    let actual: [u8; 32] = Sha256::digest(candidate.as_bytes()).into();
    let mut diff = 0u8;
    for (a, b) in expected.iter().zip(actual.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn extract_bearer_token(headers: &HeaderMap) -> Option<&str> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?.trim();
    let (scheme, token) = raw.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let trimmed = token.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn extract_api_key_header(headers: &HeaderMap) -> Option<&str> {
    let trimmed = headers.get("x-api-key")?.to_str().ok()?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn extract_query_auth(query: Option<&str>) -> Option<String> {
    let raw_query = query?;
    url::form_urlencoded::parse(raw_query.as_bytes())
        .find(|(key, _)| key == "jandapress_auth")
        .map(|(_, val)| val.trim().to_string())
        .filter(|val| !val.is_empty())
}

fn extract_auth_candidate<'a>(
    headers: &'a HeaderMap,
    query: Option<&str>,
) -> Option<AuthCandidate<'a>> {
    if let Some(token) = extract_bearer_token(headers) {
        return Some(AuthCandidate::Header(token));
    }
    if let Some(token) = extract_api_key_header(headers) {
        return Some(AuthCandidate::Header(token));
    }
    extract_query_auth(query).map(AuthCandidate::Query)
}

fn unauthorized_response() -> Response {
    let mut res = Response::new(Body::from(r#"{"success":false,"message":"Unauthorized"}"#));
    *res.status_mut() = StatusCode::UNAUTHORIZED;
    let headers = res.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=UTF-8"),
    );
    headers.insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static("Bearer realm=\"jandapress\""),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    res
}

#[derive(Clone, Copy)]
pub struct AuthenticatedRequest;

pub async fn auth_middleware(
    State(janda): State<JandaPress>,
    mut req: Request<Body>,
    next: Next,
) -> Response {
    let Some(expected_digest) = janda.auth_key_digest else {
        return next.run(req).await;
    };

    if req.method() == Method::OPTIONS {
        return next.run(req).await;
    }

    let used_query_auth = match extract_auth_candidate(req.headers(), req.uri().query()) {
        Some(AuthCandidate::Header(token)) if constant_time_eq_digest(&expected_digest, token) => {
            false
        }
        Some(AuthCandidate::Query(token)) if constant_time_eq_digest(&expected_digest, &token) => {
            true
        }
        _ => return unauthorized_response(),
    };

    req.extensions_mut().insert(AuthenticatedRequest);
    let mut res = next.run(req).await;
    if used_query_auth {
        res.headers_mut().insert(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        );
    }
    res
}
