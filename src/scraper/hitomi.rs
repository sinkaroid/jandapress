use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::{HITOMI_CDN_DOMAIN, HITOMI_LTN_URL, HITOMI_URL};
use crate::utils::format_upload_date;
use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use chrono::{DateTime, NaiveDate};
use reqwest::header::USER_AGENT;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{RwLock, Semaphore};
use tokio::task::JoinSet;

const HITOMI_B_TREE_NODE_SIZE: usize = 464;
const HITOMI_B_TREE_ORDER: usize = 16;
const HITOMI_PAGE_SIZE: usize = 25;
const HITOMI_MAX_DATA_BYTES: usize = 100_000_000;
const HITOMI_GG_TTL: Duration = Duration::from_secs(5 * 60);
const HITOMI_INDEX_VER_TTL: Duration = Duration::from_secs(5 * 60);
const HITOMI_MAX_CONCURRENT_GALLERIES: usize = 6;

static RANDOM_ENTROPY_COUNTER: AtomicU64 = AtomicU64::new(1);

// --- Shared In-Memory Cache for Hitomi gg.js & Index Version ---

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitomiGg {
    pub b: String,
    pub default_o: u8,
    pub branch_o: u8,
    pub cases: HashSet<u32>,
}

impl HitomiGg {
    /// Parse Hitomi's `gg.js` routing script without a JS engine.
    pub fn parse(js: &str) -> Option<Self> {
        let b = extract_quoted_field(js, "b:")?;
        let default_o = extract_var_o(js).unwrap_or(1);
        let branch_o = extract_branch_o(js).unwrap_or(0);

        let mut cases = HashSet::new();
        let mut cursor = js;
        while let Some((_, after)) = cursor.split_once("case ") {
            if let Some((num_part, rest)) = after.split_once(':') {
                if let Ok(val) = num_part.trim().parse::<u32>() {
                    cases.insert(val);
                }
                cursor = rest;
            } else {
                break;
            }
        }

        Some(Self {
            b,
            default_o,
            branch_o,
            cases,
        })
    }

    pub fn m(&self, g: u32) -> u8 {
        if self.cases.contains(&g) {
            self.branch_o
        } else {
            self.default_o
        }
    }

    /// Replicates `gg.s(h)` from `gg.js`: take last 3 hex chars `(..)(.)`, swap `m[2] + m[1]`.
    pub fn s(hash: &str) -> Option<u32> {
        let mut rev = hash.chars().rev();
        let c = rev.next()?;
        let b = rev.next()?;
        let a = rev.next()?;
        let swapped = format!("{c}{a}{b}");
        u32::from_str_radix(&swapped, 16).ok()
    }
}

#[derive(Clone, Default)]
pub struct HitomiCache {
    gg: Arc<RwLock<Option<(Instant, HitomiGg)>>>,
    galleries_index_version: Arc<RwLock<Option<(Instant, String)>>>,
}

impl HitomiCache {
    pub fn new() -> Self {
        Self::default()
    }
}

// --- Parity / Output Structs ---

#[derive(Serialize)]
pub struct HitomiGetParity {
    pub title: String,
    pub id: i64,
    pub r#type: String,
    pub language: String,
    pub tags: Vec<String>,
    pub artists: Vec<String>,
    pub groups: Vec<String>,
    pub parodies: Vec<String>,
    pub characters: Vec<String>,
    pub total: usize,
    pub image: Vec<String>,
    pub upload_date: String,
}

#[derive(Serialize)]
pub struct HitomiSearchParity {
    pub title: String,
    pub id: i64,
    pub r#type: String,
    pub language: String,
    pub cover: String,
    pub link: String,
}

// --- Raw galleryinfo JSON Deserialization Structs ---

#[derive(Deserialize, Debug, Clone)]
pub struct HitomiGalleryInfo {
    #[serde(deserialize_with = "deserialize_id_flex")]
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default, rename = "type")]
    pub media_type: Option<String>,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub datepublished: Option<String>,
    #[serde(default)]
    pub artists: Option<Vec<HitomiArtist>>,
    #[serde(default)]
    pub groups: Option<Vec<HitomiGroup>>,
    #[serde(default)]
    pub parodys: Option<Vec<HitomiParody>>,
    #[serde(default)]
    pub characters: Option<Vec<HitomiCharacter>>,
    #[serde(default)]
    pub tags: Option<Vec<HitomiTag>>,
    #[serde(default)]
    pub files: Vec<HitomiFile>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct HitomiArtist {
    pub artist: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct HitomiGroup {
    pub group: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct HitomiParody {
    pub parody: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct HitomiCharacter {
    pub character: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct HitomiTag {
    pub tag: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct HitomiFile {
    pub hash: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub hasavif: Option<u8>,
}

fn deserialize_id_flex<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let val = Value::deserialize(deserializer)?;
    match val {
        Value::Number(n) => n
            .as_i64()
            .ok_or_else(|| serde::de::Error::custom("invalid gallery id number")),
        Value::String(s) => s
            .trim()
            .parse::<i64>()
            .map_err(|e| serde::de::Error::custom(format!("invalid gallery id string: {}", e))),
        _ => Err(serde::de::Error::custom("expected number or string id")),
    }
}

// --- Parsing & Binary B-Tree Helpers ---

fn extract_quoted_field(src: &str, key: &str) -> Option<String> {
    let (_, rest) = src.split_once(key)?;
    let after = rest.trim_start();
    let quote = after.chars().next()?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let inner = after.strip_prefix(quote)?;
    let (val, _) = inner.split_once(quote)?;
    Some(val.to_string())
}

fn extract_var_o(src: &str) -> Option<u8> {
    let (_, rest) = src.split_once("var o = ")?;
    let after = rest.trim_start();
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u8>().ok()
}

fn extract_branch_o(src: &str) -> Option<u8> {
    let (before, _) = src.split_once("break;")?;
    let (_, after_eq) = before.rsplit_once("o = ")?;
    let after = after_eq.trim();
    let digits: String = after
        .trim_end_matches(';')
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u8>().ok()
}

pub fn format_hitomi_upload_date(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Normalize short PostgreSQL timezone offsets like "-06" or "+09" -> "-0600" / "+0900"
    let normalized = if trimmed.len() >= 19
        && let Some([sign, d1, d2]) = trimmed.as_bytes().last_chunk::<3>()
        && (*sign == b'+' || *sign == b'-')
        && d1.is_ascii_digit()
        && d2.is_ascii_digit()
    {
        format!("{}00", trimmed)
    } else {
        trimmed.to_string()
    };

    let timestamp = DateTime::parse_from_str(&normalized, "%Y-%m-%d %H:%M:%S%.f%z")
        .or_else(|_| DateTime::parse_from_str(&normalized, "%Y-%m-%d %H:%M:%S%z"))
        .or_else(|_| DateTime::parse_from_rfc3339(&normalized))
        .map(|dt| dt.timestamp())
        .ok()
        .or_else(|| {
            NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(0, 0, 0))
                .map(|dt| dt.and_utc().timestamp())
        });

    match timestamp {
        Some(ts) if ts >= 0 => format_upload_date(ts),
        _ => trimmed.to_string(),
    }
}

pub fn parse_gallery_info_js(raw: &str) -> Result<HitomiGalleryInfo, AppError> {
    let trimmed = raw.trim();
    let json_str = trimmed
        .strip_prefix("var galleryinfo =")
        .map(str::trim)
        .unwrap_or_else(|| {
            trimmed
                .find('{')
                .and_then(|idx| trimmed.get(idx..))
                .unwrap_or(trimmed)
        })
        .trim_end_matches(';');

    serde_json::from_str::<HitomiGalleryInfo>(json_str).map_err(|err| AppError::ScraperError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("Failed to parse Hitomi galleryinfo JSON: {}", err),
    })
}

pub fn resolve_cdn_url(gg: &HitomiGg, file: &HitomiFile, preferred_ext: &str) -> Option<String> {
    let g = HitomiGg::s(&file.hash)?;
    let o = gg.m(g);
    let use_avif = preferred_ext.eq_ignore_ascii_case("avif") && file.hasavif.unwrap_or(0) == 1;
    let (prefix, ext) = if use_avif {
        ("a", "avif")
    } else {
        ("w", "webp")
    };
    let subdomain = format!("{}{}", prefix, 1 + o);
    Some(format!(
        "https://{}.{}/{}{}/{}.{}",
        subdomain, HITOMI_CDN_DOMAIN, gg.b, g, file.hash, ext
    ))
}

#[derive(Debug, Clone)]
pub struct HitomiBTreeNode {
    pub keys: Vec<Vec<u8>>,
    pub datas: Vec<(u64, i32)>,
    pub subnode_addresses: Vec<u64>,
}

/// Decodes a 464-byte Hitomi B-tree node (exact layout from `search.js:decode_node`).
pub fn decode_btree_node(data: &[u8]) -> Option<HitomiBTreeNode> {
    if data.len() < 4 {
        return None;
    }

    let mut pos = 0usize;
    let num_keys = i32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?) as usize;
    pos += 4;

    let mut keys = Vec::with_capacity(num_keys);
    for _ in 0..num_keys {
        let key_size = i32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?);
        if key_size <= 0 || key_size > 32 {
            return None;
        }
        let key_len = key_size as usize;
        pos += 4;
        let slice = data.get(pos..pos + key_len)?;
        keys.push(slice.to_vec());
        pos += key_len;
    }

    let num_datas = i32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?) as usize;
    pos += 4;

    let mut datas = Vec::with_capacity(num_datas);
    for _ in 0..num_datas {
        let offset = u64::from_be_bytes(data.get(pos..pos + 8)?.try_into().ok()?);
        pos += 8;
        let length = i32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?);
        pos += 4;
        datas.push((offset, length));
    }

    let num_subnodes = HITOMI_B_TREE_ORDER + 1;
    let mut subnode_addresses = Vec::with_capacity(num_subnodes);
    for _ in 0..num_subnodes {
        let addr = u64::from_be_bytes(data.get(pos..pos + 8)?.try_into().ok()?);
        pos += 8;
        subnode_addresses.push(addr);
    }

    Some(HitomiBTreeNode {
        keys,
        datas,
        subnode_addresses,
    })
}

pub fn hash_term(term: &str) -> [u8; 4] {
    let digest = Sha256::digest(term.as_bytes());
    let mut out = [0u8; 4];
    if let Some(prefix) = digest.get(..4) {
        out.copy_from_slice(prefix);
    }
    out
}

fn compare_key_prefix(key: &[u8], node_key: &[u8]) -> std::cmp::Ordering {
    let top = key.len().min(node_key.len());
    match (key.get(..top), node_key.get(..top)) {
        (Some(a), Some(b)) => a.cmp(b),
        _ => std::cmp::Ordering::Equal,
    }
}

pub fn locate_key_in_node(key: &[u8], node: &HitomiBTreeNode) -> (bool, usize) {
    for (i, nkey) in node.keys.iter().enumerate() {
        match compare_key_prefix(key, nkey) {
            std::cmp::Ordering::Equal => return (true, i),
            std::cmp::Ordering::Less => return (false, i),
            std::cmp::Ordering::Greater => {}
        }
    }
    (false, node.keys.len())
}

pub fn decode_gallery_ids_be(bytes: &[u8]) -> Vec<i64> {
    let (chunks, _) = bytes.as_chunks::<4>();
    chunks
        .iter()
        .map(|c| u32::from_be_bytes(*c) as i64)
        .filter(|&id| id > 0)
        .collect()
}

fn parse_total_from_content_range(header_val: Option<&str>) -> Option<u64> {
    let raw = header_val?;
    let (_, total_str) = raw.rsplit_once('/')?;
    total_str.trim().parse::<u64>().ok()
}

fn build_proxy_url(base_url: &str, book_id: i64, page: usize, ext: &str) -> String {
    let trimmed = base_url.trim_end_matches('/');
    if trimmed.is_empty() {
        format!("/hitomi/image/{}/{}.{}", book_id, page, ext)
    } else {
        format!("{}/hitomi/image/{}/{}.{}", trimmed, book_id, page, ext)
    }
}

fn parse_image_file_param(file_param: &str) -> Result<(usize, &'static str), AppError> {
    let trimmed = file_param.trim();
    let (page_str, ext) = match trimmed.rsplit_once('.') {
        Some((p, e)) => {
            let norm_ext = match e.to_ascii_lowercase().as_str() {
                "webp" => "webp",
                "avif" => "avif",
                _ => {
                    return Err(AppError::ValidationError {
                        message: "Image extension must be .webp or .avif".to_string(),
                    });
                }
            };
            (p, norm_ext)
        }
        None => (trimmed, "webp"),
    };

    let page = page_str
        .parse::<usize>()
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| AppError::ValidationError {
            message: "Image page number must be positive integer".to_string(),
        })?;

    Ok((page, ext))
}

pub fn parse_search_tokens(input: &str) -> (Vec<String>, Vec<String>) {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in input.trim().chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    let mut positives = Vec::new();
    let mut negatives = Vec::new();
    for tok in tokens {
        let lower = tok.to_lowercase();
        if lower == "-" {
            continue;
        }
        if let Some(stripped) = lower.strip_prefix('-') {
            if !stripped.is_empty() {
                negatives.push(stripped.to_string());
            }
        } else {
            positives.push(lower);
        }
    }

    if positives.is_empty() && !negatives.is_empty() {
        positives.push("all".to_string());
    }

    (positives, negatives)
}

pub fn build_nozomi_url_with_lang(query: &str, language: &str, sort: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    let s = sort.trim().to_lowercase();
    let lang_norm = {
        let l = language.trim().to_lowercase().replace('_', " ");
        if l.is_empty() { "all".to_string() } else { l }
    };
    let encoded_lang = urlencoding::encode(&lang_norm);

    let (is_default_date, sort_path) = match s.as_str() {
        "published" => (false, "date/published"),
        "popular-today" => (false, "popular/today"),
        "popular-week" => (false, "popular/week"),
        "popular-month" => (false, "popular/month"),
        "popular" => (false, "popular/year"),
        _ => (true, ""),
    };

    if q.is_empty() || q == "all" || q == "latest" {
        return Some(if is_default_date && lang_norm == "all" {
            format!("{}/index-all.nozomi", HITOMI_LTN_URL)
        } else if is_default_date {
            format!("{}/n/index-{}.nozomi", HITOMI_LTN_URL, encoded_lang)
        } else {
            format!("{}/n/{}-{}.nozomi", HITOMI_LTN_URL, sort_path, encoded_lang)
        });
    }

    if let Some(period) = q.strip_prefix("popular:") {
        let clean_period = match period.trim() {
            "day" | "today" => "today",
            "week" => "week",
            "month" => "month",
            _ => "year",
        };
        return Some(format!(
            "{}/n/popular/{}-{}.nozomi",
            HITOMI_LTN_URL, clean_period, encoded_lang
        ));
    }

    let (left, right) = q.split_once(':')?;
    let left = left.trim();
    let right_norm = right.trim().replace('_', " ");
    if right_norm.is_empty() {
        return None;
    }

    if left == "language" {
        let explicit_lang = urlencoding::encode(&right_norm);
        return Some(if is_default_date {
            format!("{}/n/index-{}.nozomi", HITOMI_LTN_URL, explicit_lang)
        } else {
            format!(
                "{}/n/{}-{}.nozomi",
                HITOMI_LTN_URL, sort_path, explicit_lang
            )
        });
    }

    let (area, tag_value) = if left == "female" || left == "male" {
        ("tag", format!("{}:{}", left, right_norm))
    } else {
        (left, right_norm)
    };

    let encoded_area = urlencoding::encode(area);
    let encoded_tag = urlencoding::encode(&tag_value);
    Some(if is_default_date {
        format!(
            "{}/n/{}/{}-{}.nozomi",
            HITOMI_LTN_URL, encoded_area, encoded_tag, encoded_lang
        )
    } else {
        format!(
            "{}/n/{}/{}/{}-{}.nozomi",
            HITOMI_LTN_URL, encoded_area, sort_path, encoded_tag, encoded_lang
        )
    })
}

pub fn build_nozomi_url(query: &str, sort: &str) -> Option<String> {
    build_nozomi_url_with_lang(query, "all", sort)
}

// --- Network Fetchers ---

async fn get_cached_gg(janda: &JandaPress) -> Result<HitomiGg, AppError> {
    {
        let read = janda.hitomi.gg.read().await;
        if let Some((ts, ref gg)) = *read
            && ts.elapsed() < HITOMI_GG_TTL
        {
            return Ok(gg.clone());
        }
    }

    let mut write = janda.hitomi.gg.write().await;
    if let Some((ts, ref gg)) = *write
        && ts.elapsed() < HITOMI_GG_TTL
    {
        return Ok(gg.clone());
    }

    let url = format!("{}/gg.js", HITOMI_LTN_URL);
    let res = janda
        .send_with_direct_fallback(|client| client.get(&url).header(USER_AGENT, &janda.user_agent))
        .await?;

    if !res.status().is_success() {
        return Err(AppError::ScraperError {
            status: res.status(),
            message: format!("Failed to fetch Hitomi gg.js: {}", res.status()),
        });
    }

    let text = res.text().await?;
    let parsed = HitomiGg::parse(&text).ok_or_else(|| AppError::ScraperError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: "Failed to parse Hitomi gg.js".to_string(),
    })?;

    *write = Some((Instant::now(), parsed.clone()));
    Ok(parsed)
}

async fn get_cached_index_version(janda: &JandaPress) -> Result<String, AppError> {
    {
        let read = janda.hitomi.galleries_index_version.read().await;
        if let Some((ts, ref ver)) = *read
            && ts.elapsed() < HITOMI_INDEX_VER_TTL
        {
            return Ok(ver.clone());
        }
    }

    let mut write = janda.hitomi.galleries_index_version.write().await;
    if let Some((ts, ref ver)) = *write
        && ts.elapsed() < HITOMI_INDEX_VER_TTL
    {
        return Ok(ver.clone());
    }

    let url = format!("{}/galleriesindex/version", HITOMI_LTN_URL);
    let res = janda
        .send_with_direct_fallback(|client| client.get(&url).header(USER_AGENT, &janda.user_agent))
        .await?;

    if !res.status().is_success() {
        return Err(AppError::ScraperError {
            status: res.status(),
            message: format!("Failed to fetch Hitomi index version: {}", res.status()),
        });
    }

    let ver = res.text().await?.trim().to_string();
    *write = Some((Instant::now(), ver.clone()));
    Ok(ver)
}

async fn fetch_gallery_info(
    janda: &JandaPress,
    book_id: &str,
) -> Result<HitomiGalleryInfo, AppError> {
    let url = format!("{}/galleries/{}.js", HITOMI_LTN_URL, book_id);
    let bytes = janda.fetch_body(&url).await?;
    let raw = String::from_utf8_lossy(&bytes);
    parse_gallery_info_js(&raw)
}

async fn fetch_range_bytes(
    janda: &JandaPress,
    url: &str,
    start: u64,
    end: u64,
) -> Result<Vec<u8>, AppError> {
    let range_header = format!("bytes={}-{}", start, end);
    let res = janda
        .send_with_direct_fallback(|client| {
            client
                .get(url)
                .header(USER_AGENT, &janda.user_agent)
                .header(reqwest::header::ACCEPT_ENCODING, "identity")
                .header("Range", &range_header)
        })
        .await?;

    if res.status() == StatusCode::RANGE_NOT_SATISFIABLE || res.status() == StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }

    if !res.status().is_success() {
        return Err(AppError::ScraperError {
            status: res.status(),
            message: format!("Range request failed with status {}", res.status()),
        });
    }

    Ok(res.bytes().await?.to_vec())
}

async fn btree_search_term(
    janda: &JandaPress,
    version: &str,
    term: &str,
) -> Result<Vec<i64>, AppError> {
    let index_url = format!(
        "{}/galleriesindex/galleries.{}.index",
        HITOMI_LTN_URL, version
    );
    let data_url = format!(
        "{}/galleriesindex/galleries.{}.data",
        HITOMI_LTN_URL, version
    );
    let key = hash_term(term);

    let mut addr = 0u64;
    let mut found_data: Option<(u64, i32)> = None;

    for _depth in 0..16 {
        let node_bytes = fetch_range_bytes(
            janda,
            &index_url,
            addr,
            addr + HITOMI_B_TREE_NODE_SIZE as u64 - 1,
        )
        .await?;
        let Some(node) = decode_btree_node(&node_bytes) else {
            break;
        };
        if node.keys.is_empty() {
            break;
        }

        let (matched, idx) = locate_key_in_node(&key, &node);
        if matched {
            found_data = node.datas.get(idx).copied();
            break;
        }

        let is_leaf = node.subnode_addresses.iter().all(|&a| a == 0);
        if is_leaf {
            break;
        }

        let next_addr = node.subnode_addresses.get(idx).copied().unwrap_or(0);
        if next_addr == 0 {
            break;
        }
        addr = next_addr;
    }

    let Some((offset, length)) = found_data else {
        return Ok(Vec::new());
    };
    if length <= 0 || (length as usize) > HITOMI_MAX_DATA_BYTES {
        return Ok(Vec::new());
    }

    let buf = fetch_range_bytes(janda, &data_url, offset, offset + length as u64 - 1).await?;
    if buf.len() < 4 {
        return Ok(Vec::new());
    }

    let Some(header) = buf.get(0..4).and_then(|s| s.try_into().ok()) else {
        return Ok(Vec::new());
    };
    let num_ids = i32::from_be_bytes(header);
    if num_ids <= 0 {
        return Ok(Vec::new());
    }
    let expected_end = 4usize.saturating_add((num_ids as usize).saturating_mul(4));
    let slice_end = expected_end.min(buf.len());
    let payload = buf.get(4..slice_end).unwrap_or(&[]);
    Ok(decode_gallery_ids_be(payload))
}

// --- Public Scraper Endpoints ---

pub async fn scrape_get(
    janda: &JandaPress,
    book_id: &str,
    base_url: &str,
) -> Result<Value, AppError> {
    let info = fetch_gallery_info(janda, book_id).await?;
    let id = if info.id > 0 {
        info.id
    } else {
        book_id.parse::<i64>().unwrap_or(0)
    };

    let tags: Vec<String> = info
        .tags
        .unwrap_or_default()
        .into_iter()
        .map(|t| t.tag)
        .collect();
    let artists: Vec<String> = info
        .artists
        .unwrap_or_default()
        .into_iter()
        .map(|a| a.artist)
        .collect();
    let groups: Vec<String> = info
        .groups
        .unwrap_or_default()
        .into_iter()
        .map(|g| g.group)
        .collect();
    let parodies: Vec<String> = info
        .parodys
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.parody)
        .collect();
    let characters: Vec<String> = info
        .characters
        .unwrap_or_default()
        .into_iter()
        .map(|c| c.character)
        .collect();

    let total = info.files.len();
    let mut image = Vec::with_capacity(total);
    for idx in 1..=total {
        image.push(build_proxy_url(base_url, id, idx, "webp"));
    }

    let data_parity = HitomiGetParity {
        title: info.title,
        id,
        r#type: info.media_type.unwrap_or_else(|| "doujinshi".to_string()),
        language: info.language.unwrap_or_else(|| "Unknown".to_string()),
        tags,
        artists,
        groups,
        parodies,
        characters,
        total,
        image,
        upload_date: info
            .date
            .or(info.datepublished)
            .map(|d| format_hitomi_upload_date(&d))
            .unwrap_or_default(),
    };

    Ok(json!({
        "success": true,
        "data": data_parity,
        "source": format!("{}/galleries/{}.html", HITOMI_URL, id)
    }))
}

pub async fn scrape_random(janda: &JandaPress, base_url: &str) -> Result<Value, AppError> {
    let index_url = format!("{}/index-all.nozomi", HITOMI_LTN_URL);
    let head_res = janda
        .send_with_direct_fallback(|client| {
            client
                .get(&index_url)
                .header(USER_AGENT, &janda.user_agent)
                .header(reqwest::header::ACCEPT_ENCODING, "identity")
                .header("Range", "bytes=0-3")
        })
        .await?;

    if !head_res.status().is_success() {
        return Err(AppError::ScraperError {
            status: head_res.status(),
            message: format!(
                "Failed to inspect Hitomi index-all.nozomi: {}",
                head_res.status()
            ),
        });
    }

    let total_bytes = parse_total_from_content_range(
        head_res
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok()),
    )
    .ok_or_else(|| AppError::ScraperError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: "Missing Content-Range header on Hitomi index-all.nozomi".to_string(),
    })?;

    let total_galleries = total_bytes / 4;
    if total_galleries == 0 {
        return Err(AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: "No Hitomi galleries found".to_string(),
        });
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let seq = RANDOM_ENTROPY_COUNTER.fetch_add(1, Ordering::Relaxed);
    let seed = nanos ^ seq.wrapping_mul(0x9e3779b97f4a7c15);
    let rand_idx = seed % total_galleries;
    let offset = rand_idx * 4;

    let id_bytes = fetch_range_bytes(janda, &index_url, offset, offset + 3).await?;
    let ids = decode_gallery_ids_be(&id_bytes);
    let random_id = ids.first().copied().ok_or_else(|| AppError::ScraperError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: "Failed to resolve random Hitomi gallery id".to_string(),
    })?;

    scrape_get(janda, &random_id.to_string(), base_url).await
}

async fn fetch_full_nozomi_ids(janda: &JandaPress, url: &str) -> Result<Vec<i64>, AppError> {
    let res = janda
        .send_with_direct_fallback(|client| client.get(url).header(USER_AGENT, &janda.user_agent))
        .await?;

    if res.status() == StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    if !res.status().is_success() {
        return Err(AppError::ScraperError {
            status: res.status(),
            message: format!("Failed to fetch Hitomi sorted index: {}", res.status()),
        });
    }

    let bytes = res.bytes().await?;
    Ok(decode_gallery_ids_be(&bytes))
}

async fn resolve_term_ids(
    janda: &JandaPress,
    term: &str,
    language: &str,
    sort: &str,
    index_version: &mut Option<String>,
) -> Result<(Vec<i64>, bool), AppError> {
    if let Some(url) = build_nozomi_url_with_lang(term, language, sort) {
        let ids = fetch_full_nozomi_ids(janda, &url).await?;
        Ok((ids, true))
    } else {
        if index_version.is_none() {
            *index_version = Some(get_cached_index_version(janda).await?);
        }
        let ver = index_version.as_deref().unwrap_or("");
        let ids = btree_search_term(janda, ver, term).await?;
        Ok((ids, false))
    }
}

fn try_combined_nozomi_url(positives: &[String], sort: &str) -> Option<String> {
    match positives {
        [single] => build_nozomi_url(single, sort),
        [first, second] => {
            if let Some(lang) = first.strip_prefix("language:")
                && !second.starts_with("language:")
            {
                return build_nozomi_url_with_lang(second, lang, sort);
            }
            if let Some(lang) = second.strip_prefix("language:")
                && !first.starts_with("language:")
            {
                return build_nozomi_url_with_lang(first, lang, sort);
            }
            None
        }
        _ => None,
    }
}

async fn resolve_multi_term_ids(
    janda: &JandaPress,
    positives: &[String],
    negatives: &[String],
    page_idx: usize,
    sort: &str,
) -> Result<(Vec<i64>, String), AppError> {
    if negatives.is_empty()
        && let Some(nozomi_url) = try_combined_nozomi_url(positives, sort)
    {
        let start = (page_idx * HITOMI_PAGE_SIZE * 4) as u64;
        let end = start + (HITOMI_PAGE_SIZE * 4) as u64 - 1;
        let slice = fetch_range_bytes(janda, &nozomi_url, start, end).await?;
        return Ok((decode_gallery_ids_be(&slice), nozomi_url));
    }

    // Fold a language:X filter into non-language .nozomi terms so e.g. `female:bbw language:japanese elf`
    // fetches the smaller tag-language .nozomi instead of the multi-MB full language index.
    let mut folded_lang = "all";
    let mut terms_to_resolve: Vec<&str> = Vec::with_capacity(positives.len());
    let has_non_lang_nozomi = positives
        .iter()
        .any(|t| !t.starts_with("language:") && build_nozomi_url(t, sort).is_some());

    if has_non_lang_nozomi {
        let mut lang_candidates = positives.iter().filter_map(|t| t.strip_prefix("language:"));
        if let Some(first_lang) = lang_candidates.next()
            && lang_candidates.next().is_none()
        {
            folded_lang = first_lang;
        }
    }

    for t in positives {
        if folded_lang != "all" && t.strip_prefix("language:") == Some(folded_lang) {
            continue;
        }
        terms_to_resolve.push(t.as_str());
    }

    // Put .nozomi terms first so `current_ids` preserves Hitomi's requested `sort` order
    terms_to_resolve.sort_by_key(|t| usize::from(build_nozomi_url(t, sort).is_none()));

    let mut index_version: Option<String> = None;
    let mut current_ids: Vec<i64> = Vec::new();
    let mut had_nozomi = false;

    for (i, term) in terms_to_resolve.iter().take(6).enumerate() {
        let lang_for_term = if build_nozomi_url(term, sort).is_some() {
            folded_lang
        } else {
            "all"
        };
        let (term_ids, is_nozomi) =
            resolve_term_ids(janda, term, lang_for_term, sort, &mut index_version).await?;

        if i == 0 {
            current_ids = term_ids;
            had_nozomi = is_nozomi;
        } else {
            let next_set: HashSet<i64> = term_ids.into_iter().collect();
            current_ids.retain(|id| next_set.contains(id));
        }

        if current_ids.is_empty() {
            break;
        }
    }

    if !current_ids.is_empty()
        && !had_nozomi
        && !sort.trim().eq_ignore_ascii_case("date")
        && let Some(sorted_url) = build_nozomi_url("all", sort)
    {
        let id_set: HashSet<i64> = current_ids.iter().copied().collect();
        let ordered_all = fetch_full_nozomi_ids(janda, &sorted_url).await?;
        current_ids = ordered_all
            .into_iter()
            .filter(|id| id_set.contains(id))
            .collect();
    }

    for neg in negatives.iter().take(5) {
        if current_ids.is_empty() {
            break;
        }
        let (neg_ids, _) = resolve_term_ids(janda, neg, "all", "date", &mut index_version).await?;
        if !neg_ids.is_empty() {
            let neg_set: HashSet<i64> = neg_ids.into_iter().collect();
            current_ids.retain(|id| !neg_set.contains(id));
        }
    }

    let start = page_idx * HITOMI_PAGE_SIZE;
    let end = (start + HITOMI_PAGE_SIZE).min(current_ids.len());
    let page_ids = current_ids.get(start..end).unwrap_or(&[]).to_vec();

    Ok((page_ids, String::new()))
}

pub async fn scrape_search(
    janda: &JandaPress,
    key: &str,
    page: u32,
    sort: &str,
    base_url: &str,
) -> Result<Value, AppError> {
    let trimmed = key.trim();
    let page_idx = page.saturating_sub(1) as usize;
    let (positives, negatives) = parse_search_tokens(trimmed);

    if positives.is_empty() {
        return Err(AppError::ValidationError {
            message: "Parameter key is required".to_string(),
        });
    }

    let (mut ids, mut source_url) =
        resolve_multi_term_ids(janda, &positives, &negatives, page_idx, sort).await?;

    // Adaptive fallback: unquoted multi-word tag like `female:sole female`
    if ids.is_empty()
        && positives.len() >= 2
        && negatives.is_empty()
        && !trimmed.contains('"')
        && trimmed.matches(':').count() == 1
        && positives.first().is_some_and(|p| p.contains(':'))
        && let Some(phrase_url) = build_nozomi_url(trimmed, sort)
    {
        let start = (page_idx * HITOMI_PAGE_SIZE * 4) as u64;
        let end = start + (HITOMI_PAGE_SIZE * 4) as u64 - 1;
        let slice = fetch_range_bytes(janda, &phrase_url, start, end).await?;
        let phrase_ids = decode_gallery_ids_be(&slice);
        if !phrase_ids.is_empty() {
            ids = phrase_ids;
            source_url = phrase_url;
        }
    }

    if source_url.is_empty() {
        source_url = format!(
            "{}/search.html?{}",
            HITOMI_URL,
            urlencoding::encode(trimmed)
        );
    }

    if ids.is_empty() {
        return Err(AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: "No result found".to_string(),
        });
    }

    let shared_ctx = Arc::new((janda.clone(), base_url.to_string()));
    let sem = Arc::new(Semaphore::new(HITOMI_MAX_CONCURRENT_GALLERIES));
    let mut join_set = JoinSet::new();
    for (idx, gid) in ids.iter().copied().enumerate() {
        let ctx_clone = Arc::clone(&shared_ctx);
        let sem_clone = Arc::clone(&sem);
        join_set.spawn(async move {
            let (janda_ref, base_ref) = ctx_clone.as_ref();
            let _permit = sem_clone.acquire().await.ok();
            let info = fetch_gallery_info(janda_ref, &gid.to_string()).await.ok()?;
            let id = if info.id > 0 { info.id } else { gid };
            Some((
                idx,
                HitomiSearchParity {
                    title: info.title,
                    id,
                    r#type: info.media_type.unwrap_or_else(|| "doujinshi".to_string()),
                    language: info.language.unwrap_or_else(|| "Unknown".to_string()),
                    cover: build_proxy_url(base_ref, id, 1, "webp"),
                    link: format!("{}/galleries/{}.html", HITOMI_URL, id),
                },
            ))
        });
    }

    let mut ordered = Vec::with_capacity(ids.len());
    while let Some(joined) = join_set.join_next().await {
        if let Ok(Some(item)) = joined {
            ordered.push(item);
        }
    }
    ordered.sort_by_key(|(idx, _)| *idx);
    let content: Vec<HitomiSearchParity> = ordered.into_iter().map(|(_, item)| item).collect();

    if content.is_empty() {
        return Err(AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: "No result found".to_string(),
        });
    }

    Ok(json!({
        "success": true,
        "data": content,
        "page": page,
        "sort": sort,
        "source": source_url
    }))
}

pub async fn proxy_image(
    janda: &JandaPress,
    book_id: &str,
    file_param: &str,
) -> Result<Response, AppError> {
    let (page_1idx, requested_ext) = parse_image_file_param(file_param)?;
    let info = fetch_gallery_info(janda, book_id).await?;
    let file = info
        .files
        .get(page_1idx - 1)
        .ok_or_else(|| AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: format!("Page {} not found in gallery {}", page_1idx, book_id),
        })?;

    let gg = get_cached_gg(janda).await?;
    let primary_url =
        resolve_cdn_url(&gg, file, requested_ext).ok_or_else(|| AppError::ScraperError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: "Failed to resolve Hitomi CDN image URL".to_string(),
        })?;

    let mut upstream = janda
        .send_direct_with_proxy_fallback(|client| {
            client
                .get(&primary_url)
                .header("Referer", "https://hitomi.la/")
                .header(USER_AGENT, &janda.user_agent)
        })
        .await?;

    if !upstream.status().is_success()
        && requested_ext == "avif"
        && let Some(fallback_url) = resolve_cdn_url(&gg, file, "webp")
    {
        upstream = janda
            .send_direct_with_proxy_fallback(|client| {
                client
                    .get(&fallback_url)
                    .header("Referer", "https://hitomi.la/")
                    .header(USER_AGENT, &janda.user_agent)
            })
            .await?;
    }

    if !upstream.status().is_success() {
        return Err(AppError::ScraperError {
            status: upstream.status(),
            message: format!("Upstream Hitomi CDN returned {}", upstream.status()),
        });
    }

    let mut headers = HeaderMap::new();
    let content_type = upstream
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| HeaderValue::from_str(s).ok())
        .unwrap_or_else(|| {
            HeaderValue::from_static(if requested_ext == "avif" {
                "image/avif"
            } else {
                "image/webp"
            })
        });
    headers.insert(header::CONTENT_TYPE, content_type);

    if let Some(len) = upstream.headers().get(reqwest::header::CONTENT_LENGTH)
        && let Ok(val) = HeaderValue::from_bytes(len.as_bytes())
    {
        headers.insert(header::CONTENT_LENGTH, val);
    }

    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=86400"),
    );

    let stream = upstream.bytes_stream();
    let body = Body::from_stream(stream);

    let mut response = Response::new(body);
    *response.status_mut() = StatusCode::OK;
    *response.headers_mut() = headers;
    Ok(response)
}
