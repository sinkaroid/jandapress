use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::{EHENTAI_API_URL, EHENTAI_URL, EXHENTAI_API_URL, EXHENTAI_URL};
use crate::utils::{
    format_upload_date, select_all, select_first, select_first_in, static_selector,
};
use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use reqwest::header::{COOKIE, USER_AGENT};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

const VIEWER_PAGE_SIZE: u32 = 20;
const ALL_CATEGORIES_MASK: u32 = 1023;

static SEARCH_ROW_SEL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("table.itg.gltc tr"));
static CAT_SEL: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("td.gl1c div.cn"));
static THUMB_SEL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("td.gl2c div.glthumb img"));
static POSTED_SEL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("td.gl2c div[id^=\"posted_\"]"));
static LINK_SEL: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("td.gl3c.glname a"));
static TITLE_SEL: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.glink"));
static TAG_SEL: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.gt"));
static UPLOADER_SEL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("td.gl4c.glhide a"));
static GL4_DIV_SEL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("td.gl4c.glhide div"));
static NEXT_LINK_SEL: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a#dnext"));
static GALLERY_PAGE_LINK_SEL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("a[href*=\"/s/\"]"));
static IMG_SEL: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("img#img"));

static RANDOM_COUNTER: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
pub fn selectors_valid() -> bool {
    SEARCH_ROW_SEL.is_some()
        && CAT_SEL.is_some()
        && THUMB_SEL.is_some()
        && POSTED_SEL.is_some()
        && LINK_SEL.is_some()
        && TITLE_SEL.is_some()
        && TAG_SEL.is_some()
        && UPLOADER_SEL.is_some()
        && GL4_DIV_SEL.is_some()
        && NEXT_LINK_SEL.is_some()
        && GALLERY_PAGE_LINK_SEL.is_some()
        && IMG_SEL.is_some()
}

// --- Upstream API Contracts (`api.e-hentai.org/api.php` / `api.exhentai.org/api.php`) ---

#[derive(Serialize)]
struct GdataRequest {
    method: &'static str,
    gidlist: Vec<(u64, String)>,
    namespace: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdataResponse {
    pub gmetadata: Vec<GdataEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdataEntry {
    pub gid: Option<u64>,
    pub token: Option<String>,
    pub title: Option<String>,
    pub title_jpn: Option<String>,
    pub category: Option<String>,
    pub thumb: Option<String>,
    pub uploader: Option<String>,
    pub posted: Option<String>,
    pub filecount: Option<String>,
    pub filesize: Option<u64>,
    pub expunged: Option<bool>,
    pub rating: Option<String>,
    pub torrentcount: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub error: Option<String>,
}

// --- Outgoing REST / GraphQL Parity Contracts ---

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EhentaiPageRef {
    pub page: u32,
    pub key: String,
    pub url: String,
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhentaiGetData {
    pub title: String,
    pub title_jpn: String,
    pub id: u64,
    pub token: String,
    pub book: String,
    pub category: String,
    pub thumb: String,
    pub uploader: String,
    pub language: String,
    pub artist: Vec<String>,
    pub group: Vec<String>,
    pub parodies: Vec<String>,
    pub characters: Vec<String>,
    pub tags: Vec<String>,
    pub num_pages: u32,
    pub filesize: u64,
    pub rating: f64,
    pub expunged: bool,
    pub torrentcount: u32,
    pub upload_date: String,
    pub viewer_page: u32,
    pub total_viewer_pages: u32,
    pub has_next_page: bool,
    pub has_more: bool,
    pub pages_truncated: bool,
    pub pages: Vec<EhentaiPageRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhentaiGetResponse {
    pub success: bool,
    pub data: EhentaiGetData,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EhentaiSearchItem {
    pub title: String,
    pub id: u64,
    pub token: String,
    pub book: String,
    pub category: String,
    pub thumb: String,
    pub uploader: String,
    pub posted: String,
    pub num_pages: u32,
    pub tags: Vec<String>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EhentaiSearchResponse {
    pub success: bool,
    pub data: Vec<EhentaiSearchItem>,
    pub next_cursor: Option<String>,
    pub source: String,
}

// --- Parsing, Validation & Security Helpers ---

fn site_endpoints(
    janda: &JandaPress,
    use_exhentai: bool,
) -> Result<(&'static str, &'static str, &'static str, String), AppError> {
    if use_exhentai {
        let Some(ref raw_cookie) = janda.exhentai_cookie else {
            return Err(AppError::ValidationError {
                message: "EXHENTAI_COOKIE must be configured to use /exhentai".to_string(),
            });
        };
        let cookie = if raw_cookie.contains("nw=") {
            raw_cookie.clone()
        } else {
            format!("{}; nw=1", raw_cookie.trim_end_matches(';'))
        };
        Ok((EXHENTAI_URL, EXHENTAI_API_URL, "ex", cookie))
    } else {
        Ok((EHENTAI_URL, EHENTAI_API_URL, "eh", "nw=1".to_string()))
    }
}

/// Parses `{gid}/{token}` or `https://(e-hentai|exhentai).org/g/{gid}/{token}/` into `(gid, token)`.
pub fn parse_gallery_ref(input: &str) -> Option<(u64, String)> {
    let trimmed = input.trim().trim_end_matches('/');
    let rest = if let Some((_, after_g)) = trimmed.split_once("/g/") {
        after_g
    } else {
        trimmed.strip_prefix("g/").unwrap_or(trimmed)
    };

    let (gid_raw, tail) = rest.split_once('/')?;
    let token_raw = tail.split('/').next().unwrap_or(tail);
    let token_clean = token_raw
        .split('?')
        .next()
        .unwrap_or(token_raw)
        .trim()
        .to_ascii_lowercase();

    if gid_raw.is_empty() || !gid_raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if token_clean.len() != 10 || !token_clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }

    let gid = gid_raw.parse::<u64>().ok()?;
    Some((gid, token_clean))
}

/// Validates an E-Hentai/ExHentai image URL against the allowed CDN/H@H hosts to prevent SSRF.
pub fn is_allowed_ehentai_image_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host_str) = parsed.host_str() else {
        return false;
    };
    let host = host_str.to_ascii_lowercase();
    if host.parse::<std::net::IpAddr>().is_ok() {
        return false;
    }
    const ALLOWED_SUFFIXES: [&str; 4] = [
        ".hath.network",
        ".e-hentai.org",
        ".exhentai.org",
        ".ehgt.org",
    ];
    const ALLOWED_EXACT: [&str; 3] = ["e-hentai.org", "exhentai.org", "ehgt.org"];
    ALLOWED_EXACT.contains(&host.as_str())
        || ALLOWED_SUFFIXES.iter().any(|suffix| host.ends_with(suffix))
}

/// Maps comma-separated category names to E-Hentai's exclusion bitmask (`f_cats`).
pub fn parse_category_mask(raw: &str) -> Result<u32, AppError> {
    let mut included = 0u32;
    for part in raw.split(',') {
        let name = part.trim().to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        let bit = match name.as_str() {
            "misc" => 1,
            "doujinshi" => 2,
            "manga" => 4,
            "artist-cg" | "artistcg" => 8,
            "game-cg" | "gamecg" => 16,
            "image-set" | "imageset" => 32,
            "cosplay" => 64,
            "asian-porn" | "asianporn" => 128,
            "non-h" | "nonh" => 256,
            "western" => 512,
            _ => {
                return Err(AppError::ValidationError {
                    message: format!(
                        "Invalid category '{name}'. Allowed: doujinshi, manga, artist-cg, game-cg, western, non-h, image-set, cosplay, asian-porn, misc"
                    ),
                });
            }
        };
        included |= bit;
    }

    if included == 0 {
        return Err(AppError::ValidationError {
            message: "Parameter category must contain at least one valid category".to_string(),
        });
    }

    Ok(ALL_CATEGORIES_MASK & !included)
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParsedTags {
    pub language: String,
    pub artist: Vec<String>,
    pub group: Vec<String>,
    pub parodies: Vec<String>,
    pub characters: Vec<String>,
}

pub fn parse_gdata_tags(tags: &[String]) -> ParsedTags {
    const NON_LANGUAGE_MODIFIERS: [&str; 7] = [
        "translated",
        "rewrite",
        "text cleaned",
        "speechless",
        "incomplete",
        "machine translated",
        "retranslation",
    ];

    let mut language = String::new();
    let mut artist = Vec::new();
    let mut group = Vec::new();
    let mut parodies = Vec::new();
    let mut characters = Vec::new();

    for tag in tags {
        let Some((ns, value)) = tag.split_once(':') else {
            continue;
        };
        let val = value.trim();
        if val.is_empty() {
            continue;
        }
        match ns {
            "language"
                if !NON_LANGUAGE_MODIFIERS.contains(&val.to_ascii_lowercase().as_str())
                    && language.is_empty() =>
            {
                language = val.to_string();
            }
            "artist" => artist.push(val.to_string()),
            "group" => group.push(val.to_string()),
            "parody" => parodies.push(val.to_string()),
            "character" => characters.push(val.to_string()),
            _ => {}
        }
    }

    if language.is_empty() {
        language = "japanese".to_string();
    }

    ParsedTags {
        language,
        artist,
        group,
        parodies,
        characters,
    }
}

fn check_upstream_error(html: &str, use_exhentai: bool) -> Result<(), AppError> {
    if html.contains("Your IP address has been temporarily banned") {
        return Err(AppError::ScraperError {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: "E-Hentai temporarily banned this IP address".to_string(),
        });
    }
    if html.contains("This gallery is unavailable due to a copyright claim") {
        return Err(AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: "Gallery unavailable due to a copyright claim".to_string(),
        });
    }
    if use_exhentai && !html.contains("<html") && !html.contains("<!DOCTYPE") {
        return Err(AppError::ScraperError {
            status: StatusCode::FORBIDDEN,
            message: "ExHentai rejected the session cookie (Sad Panda)".to_string(),
        });
    }
    Ok(())
}

fn extract_next_cursor(doc: &Html) -> Option<String> {
    let next_el = select_first(doc, NEXT_LINK_SEL.as_ref())?;
    let href = next_el.value().attr("href")?;
    let (_, after_next) = href.split_once("next=")?;
    let digits: String = after_next
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

fn extract_page_count(text: &str) -> Option<u32> {
    let (num_part, _) = text.trim().split_once(" page")?;
    let digits: String = num_part.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse::<u32>().ok()
}

#[cfg(test)]
pub fn parse_search_document(doc: &Html) -> (Vec<EhentaiSearchItem>, Option<String>) {
    parse_search_document_for_site(doc, EHENTAI_URL)
}

fn parse_search_document_for_site(
    doc: &Html,
    site_url: &str,
) -> (Vec<EhentaiSearchItem>, Option<String>) {
    let mut items = Vec::new();
    for row in select_all(doc, SEARCH_ROW_SEL.as_ref()) {
        let Some(link_el) = select_first_in(row, LINK_SEL.as_ref()) else {
            continue;
        };
        let Some(href) = link_el.value().attr("href") else {
            continue;
        };
        let Some((gid, token)) = parse_gallery_ref(href) else {
            continue;
        };

        let title = select_first_in(row, TITLE_SEL.as_ref())
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let category = select_first_in(row, CAT_SEL.as_ref())
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let thumb = select_first_in(row, THUMB_SEL.as_ref())
            .and_then(|img| {
                img.value()
                    .attr("src")
                    .or_else(|| img.value().attr("data-src"))
            })
            .unwrap_or_default()
            .to_string();

        let posted = select_first_in(row, POSTED_SEL.as_ref())
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let uploader = select_first_in(row, UPLOADER_SEL.as_ref())
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let mut num_pages = 0u32;
        if let Some(sel) = GL4_DIV_SEL.as_ref() {
            for div in row.select(sel) {
                let text = div.text().collect::<String>();
                if let Some(count) = extract_page_count(&text) {
                    num_pages = count;
                    break;
                }
            }
        }

        let mut tags = Vec::new();
        if let Some(sel) = TAG_SEL.as_ref() {
            for tag_el in link_el.select(sel) {
                let tag = tag_el
                    .value()
                    .attr("title")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| tag_el.text().collect::<String>().trim().to_string());
                if !tag.is_empty() {
                    tags.push(tag);
                }
            }
        }

        let book = format!("{gid}/{token}");
        let url = format!("{site_url}/g/{book}/");
        items.push(EhentaiSearchItem {
            title,
            id: gid,
            token,
            book,
            category,
            thumb,
            uploader,
            posted,
            num_pages,
            tags,
            url,
        });
    }

    let next_cursor = extract_next_cursor(doc);
    (items, next_cursor)
}

pub fn build_image_proxy_url(
    base_url: &str,
    use_exhentai: bool,
    gid: u64,
    key: &str,
    page: u32,
) -> String {
    let prefix = if use_exhentai { "exhentai" } else { "ehentai" };
    if base_url.is_empty() {
        format!("/{prefix}/image/{gid}/{key}/{page}")
    } else {
        format!("{base_url}/{prefix}/image/{gid}/{key}/{page}")
    }
}

#[cfg(test)]
pub fn parse_gallery_pages(doc: &Html, expected_gid: u64, base_url: &str) -> Vec<EhentaiPageRef> {
    parse_gallery_pages_for_site(doc, expected_gid, EHENTAI_URL, false, base_url)
}

fn parse_gallery_pages_for_site(
    doc: &Html,
    expected_gid: u64,
    site_url: &str,
    use_exhentai: bool,
    base_url: &str,
) -> Vec<EhentaiPageRef> {
    let mut pages = Vec::new();
    for el in select_all(doc, GALLERY_PAGE_LINK_SEL.as_ref()) {
        let Some(href) = el.value().attr("href") else {
            continue;
        };
        let Some((_, after_s)) = href.split_once("/s/") else {
            continue;
        };
        let Some((key_raw, id_page_raw)) = after_s.split_once('/') else {
            continue;
        };
        let key = key_raw.trim().to_ascii_lowercase();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let id_page_clean = id_page_raw.split('?').next().unwrap_or(id_page_raw);
        let Some((gid_str, page_str)) = id_page_clean.split_once('-') else {
            continue;
        };
        let Ok(gid) = gid_str.parse::<u64>() else {
            continue;
        };
        if gid != expected_gid {
            continue;
        }
        let Ok(page) = page_str.parse::<u32>() else {
            continue;
        };
        let image_url = build_image_proxy_url(base_url, use_exhentai, gid, &key, page);
        let page_ref = EhentaiPageRef {
            page,
            key: key.clone(),
            url: format!("{site_url}/s/{key}/{gid}-{page}"),
            image_url,
        };
        if !pages.iter().any(|p: &EhentaiPageRef| p.page == page) {
            pages.push(page_ref);
        }
    }
    pages
}

fn pick_random_index(len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as usize;
    let seq = RANDOM_COUNTER.fetch_add(1, Ordering::Relaxed);
    nanos.wrapping_add(seq.wrapping_mul(2_654_435_761)) % len
}

// --- Public Scraper Entrypoints ---

#[allow(clippy::too_many_arguments)]
pub async fn scrape_get(
    janda: &JandaPress,
    book: &str,
    viewer_page: u32,
    fetch_all: bool,
    use_exhentai: bool,
    base_url: &str,
) -> Result<Value, AppError> {
    let (site_url, api_url, ns, cookie) = site_endpoints(janda, use_exhentai)?;
    let (gid, token) = parse_gallery_ref(book).ok_or_else(|| AppError::ValidationError {
        message: "Parameter book must be {gid}/{token} (e.g. 4428097/08ede7dde7) or a valid e-hentai.org/g/{gid}/{token}/ URL".to_string(),
    })?;

    let cache_key = format!("ehentai:{ns}:gdata:{gid}:{token}");
    let req_body = GdataRequest {
        method: "gdata",
        gidlist: vec![(gid, token.clone())],
        namespace: 1,
    };

    let gdata: GdataResponse = janda
        .fetch_post_json(&cache_key, api_url, &req_body)
        .await?;
    let entry = gdata
        .gmetadata
        .into_iter()
        .next()
        .ok_or_else(|| AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: "Gallery metadata not found".to_string(),
        })?;

    if let Some(err_msg) = entry.error {
        return Err(AppError::ScraperError {
            status: StatusCode::BAD_REQUEST,
            message: err_msg,
        });
    }

    let num_pages = entry
        .filecount
        .as_deref()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let total_viewer_pages = if num_pages == 0 {
        1
    } else {
        num_pages.div_ceil(VIEWER_PAGE_SIZE)
    };
    let max_auto = janda.exhentai_max_auto_viewer_pages.max(1);
    let end_page = if fetch_all {
        viewer_page.saturating_add(max_auto).min(total_viewer_pages)
    } else {
        viewer_page.saturating_add(1).min(total_viewer_pages)
    };

    let mut pages: Vec<EhentaiPageRef> = Vec::new();
    for p in viewer_page..end_page {
        let gallery_url = if p > 0 {
            format!("{site_url}/g/{gid}/{token}/?p={p}")
        } else {
            format!("{site_url}/g/{gid}/{token}/")
        };
        let html_cache_key = format!("ehentai:{ns}:gallery:{gid}:{token}:p{p}");
        let body = janda
            .fetch_body_with_cookie(&html_cache_key, &gallery_url, &cookie)
            .await?;
        let html_str = String::from_utf8_lossy(&body);
        check_upstream_error(&html_str, use_exhentai)?;
        let chunk = {
            let doc = Html::parse_document(&html_str);
            parse_gallery_pages_for_site(&doc, gid, site_url, use_exhentai, base_url)
        };
        for page_ref in chunk {
            if !pages.iter().any(|existing| existing.page == page_ref.page) {
                pages.push(page_ref);
            }
        }
    }

    let has_more = end_page < total_viewer_pages;
    let pages_truncated = fetch_all && has_more;

    let parsed_tags = parse_gdata_tags(&entry.tags);
    let posted_unix = entry
        .posted
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let upload_date = if posted_unix > 0 {
        format_upload_date(posted_unix)
    } else {
        String::new()
    };
    let torrentcount = entry
        .torrentcount
        .as_deref()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let rating = entry
        .rating
        .as_deref()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);

    let book_str = format!("{gid}/{token}");
    let source = format!("{site_url}/g/{book_str}/");
    let response = EhentaiGetResponse {
        success: true,
        data: EhentaiGetData {
            title: entry.title.unwrap_or_default(),
            title_jpn: entry.title_jpn.unwrap_or_default(),
            id: gid,
            token,
            book: book_str,
            category: entry.category.unwrap_or_default(),
            thumb: entry.thumb.unwrap_or_default(),
            uploader: entry.uploader.unwrap_or_default(),
            language: parsed_tags.language,
            artist: parsed_tags.artist,
            group: parsed_tags.group,
            parodies: parsed_tags.parodies,
            characters: parsed_tags.characters,
            tags: entry.tags,
            num_pages,
            filesize: entry.filesize.unwrap_or(0),
            rating,
            expunged: entry.expunged.unwrap_or(false),
            torrentcount,
            upload_date,
            viewer_page,
            total_viewer_pages,
            has_next_page: has_more,
            has_more,
            pages_truncated,
            pages,
        },
        source,
    };

    Ok(serde_json::to_value(response)?)
}

pub async fn scrape_search(
    janda: &JandaPress,
    key: &str,
    next: Option<&str>,
    category_mask: Option<u32>,
    min_rating: Option<u8>,
    use_exhentai: bool,
) -> Result<Value, AppError> {
    let (site_url, _, ns, cookie) = site_endpoints(janda, use_exhentai)?;
    let encoded_key = urlencoding::encode(key);
    let mut url = format!("{site_url}/?f_search={encoded_key}");
    if let Some(mask) = category_mask {
        url.push_str(&format!("&f_cats={mask}"));
    }
    if let Some(rating) = min_rating {
        url.push_str(&format!("&f_srdd={rating}"));
    }
    if let Some(cursor) = next {
        url.push_str(&format!("&next={cursor}"));
    }

    let cache_key = format!("ehentai:{ns}:search:{url}");
    let body = janda
        .fetch_body_with_cookie(&cache_key, &url, &cookie)
        .await?;
    let html_str = String::from_utf8_lossy(&body);
    check_upstream_error(&html_str, use_exhentai)?;

    let (items, next_cursor) = {
        let doc = Html::parse_document(&html_str);
        parse_search_document_for_site(&doc, site_url)
    };

    if items.is_empty() {
        return Err(AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: "No result found".to_string(),
        });
    }

    let response = EhentaiSearchResponse {
        success: true,
        data: items,
        next_cursor,
        source: url,
    };

    Ok(serde_json::to_value(response)?)
}

pub async fn scrape_popular(janda: &JandaPress, use_exhentai: bool) -> Result<Value, AppError> {
    let (site_url, _, ns, cookie) = site_endpoints(janda, use_exhentai)?;
    let url = format!("{site_url}/popular");
    let cache_key = format!("ehentai:{ns}:popular");
    let body = janda
        .fetch_body_with_cookie(&cache_key, &url, &cookie)
        .await?;
    let html_str = String::from_utf8_lossy(&body);
    check_upstream_error(&html_str, use_exhentai)?;

    let items = {
        let doc = Html::parse_document(&html_str);
        let (parsed, _) = parse_search_document_for_site(&doc, site_url);
        parsed
    };

    if items.is_empty() {
        return Err(AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: "No galleries found on popular feed".to_string(),
        });
    }

    let response = EhentaiSearchResponse {
        success: true,
        data: items,
        next_cursor: None,
        source: url,
    };

    Ok(serde_json::to_value(response)?)
}

pub async fn scrape_random(
    janda: &JandaPress,
    use_exhentai: bool,
    base_url: &str,
) -> Result<Value, AppError> {
    let (site_url, _, _, cookie) = site_endpoints(janda, use_exhentai)?;
    let popular_url = format!("{site_url}/popular");
    let res = janda
        .send_with_direct_fallback(|client| {
            client
                .get(&popular_url)
                .header(USER_AGENT, &janda.user_agent)
                .header(COOKIE, &cookie)
        })
        .await?;

    if !res.status().is_success() {
        return Err(AppError::ScraperError {
            status: res.status(),
            message: format!("Request failed with status {}", res.status()),
        });
    }

    let bytes = res.bytes().await?;
    let html_str = String::from_utf8_lossy(&bytes);
    check_upstream_error(&html_str, use_exhentai)?;

    let items = {
        let doc = Html::parse_document(&html_str);
        let (parsed, _) = parse_search_document_for_site(&doc, site_url);
        parsed
    };

    if items.is_empty() {
        return Err(AppError::ScraperError {
            status: StatusCode::NOT_FOUND,
            message: "No galleries found on popular feed".to_string(),
        });
    }

    let idx = pick_random_index(items.len());
    let chosen =
        items
            .get(idx)
            .or_else(|| items.first())
            .ok_or_else(|| AppError::ScraperError {
                status: StatusCode::NOT_FOUND,
                message: "No galleries found on popular feed".to_string(),
            })?;

    scrape_get(janda, &chosen.book, 0, false, use_exhentai, base_url).await
}

pub fn extract_nl_token(html: &str) -> Option<String> {
    let (_, after) = html.split_once("return nl('")?;
    let (token, _) = after.split_once('\'')?;
    let trimmed = token.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return None;
    }
    Some(trimmed.to_string())
}

async fn fetch_viewer_image_target(
    janda: &JandaPress,
    viewer_url: &str,
    cookie: &str,
    use_exhentai: bool,
) -> Result<(String, Option<String>), AppError> {
    let viewer_res = janda
        .send_with_direct_fallback(|client| {
            client
                .get(viewer_url)
                .header(USER_AGENT, &janda.user_agent)
                .header(COOKIE, cookie)
        })
        .await?;

    if !viewer_res.status().is_success() {
        return Err(AppError::ScraperError {
            status: viewer_res.status(),
            message: format!(
                "Failed to load E-Hentai viewer page: {}",
                viewer_res.status()
            ),
        });
    }

    let viewer_bytes = viewer_res.bytes().await?;
    let viewer_html = String::from_utf8_lossy(&viewer_bytes);
    check_upstream_error(&viewer_html, use_exhentai)?;

    let nl_token = extract_nl_token(&viewer_html);
    let img_url = {
        let doc = Html::parse_document(&viewer_html);
        select_first(&doc, IMG_SEL.as_ref())
            .and_then(|el| el.value().attr("src"))
            .map(str::to_string)
    }
    .ok_or_else(|| AppError::ScraperError {
        status: StatusCode::BAD_GATEWAY,
        message: "Image URL not found on viewer page".to_string(),
    })?;

    Ok((img_url, nl_token))
}

pub async fn proxy_image(
    janda: &JandaPress,
    gid_raw: &str,
    key_raw: &str,
    page_raw: &str,
    use_exhentai: bool,
) -> Result<Response, AppError> {
    const MAX_HATH_ATTEMPTS: usize = 3;
    let (site_url, _, _, cookie) = site_endpoints(janda, use_exhentai)?;

    let gid = if gid_raw.is_empty() || !gid_raw.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::ValidationError {
            message: "Parameter gid must be numeric".to_string(),
        });
    } else {
        gid_raw
            .parse::<u64>()
            .map_err(|_| AppError::ValidationError {
                message: "Parameter gid must be numeric".to_string(),
            })?
    };

    let key = key_raw.trim().to_ascii_lowercase();
    if key.len() != 10 || !key.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::ValidationError {
            message: "Parameter key must be a 10-character hex image token".to_string(),
        });
    }

    let page = page_raw
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|&p| p >= 1)
        .ok_or_else(|| AppError::ValidationError {
            message: "Parameter page must be a positive integer".to_string(),
        })?;

    // Fetch /s/{key}/{gid}-{page} fresh so H@H keystamp URLs are never served stale,
    // and retry with `?nl=<token>` if a volunteer H@H node is unreachable or non-2xx.
    let base_viewer_url = format!("{site_url}/s/{key}/{gid}-{page}");
    let mut viewer_url = base_viewer_url.clone();
    let mut seen_nl: Vec<String> = Vec::new();
    let mut upstream_opt = None;
    let mut last_err = AppError::ScraperError {
        status: StatusCode::BAD_GATEWAY,
        message: "Failed to fetch E-Hentai image from H@H nodes".to_string(),
    };

    for attempt in 0..MAX_HATH_ATTEMPTS {
        let (img_url, nl_token) =
            fetch_viewer_image_target(janda, &viewer_url, &cookie, use_exhentai).await?;

        if !is_allowed_ehentai_image_url(&img_url) {
            return Err(AppError::ScraperError {
                status: StatusCode::BAD_GATEWAY,
                message: "Blocked disallowed upstream image host".to_string(),
            });
        }

        // Never forward ExHentai cookies to third-party H@H / CDN image hosts.
        match janda
            .send_direct_with_proxy_fallback(|client| {
                client
                    .get(&img_url)
                    .header("Referer", &viewer_url)
                    .header(USER_AGENT, &janda.user_agent)
            })
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                upstream_opt = Some(resp);
                break;
            }
            Ok(resp) => {
                last_err = AppError::ScraperError {
                    status: resp.status(),
                    message: format!("Upstream E-Hentai image returned {}", resp.status()),
                };
            }
            Err(err) => {
                tracing::warn!(
                    "E-Hentai H@H node failed on attempt {} ({}): {}",
                    attempt + 1,
                    viewer_url,
                    err
                );
                last_err = AppError::from(err);
            }
        }

        let Some(next_nl) = nl_token.filter(|t| !seen_nl.contains(t)) else {
            break;
        };
        viewer_url = format!("{base_viewer_url}?nl={next_nl}");
        seen_nl.push(next_nl);
    }

    let upstream = upstream_opt.ok_or(last_err)?;

    let mut headers = HeaderMap::new();
    let content_type = upstream
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| HeaderValue::from_str(s).ok())
        .unwrap_or_else(|| HeaderValue::from_static("image/webp"));
    headers.insert(header::CONTENT_TYPE, content_type);

    if let Some(len) = upstream.headers().get(reqwest::header::CONTENT_LENGTH)
        && let Ok(val) = HeaderValue::from_bytes(len.as_bytes())
    {
        headers.insert(header::CONTENT_LENGTH, val);
    }

    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=3600"),
    );

    let body = Body::from_stream(upstream.bytes_stream());
    let mut response = Response::new(body);
    *response.status_mut() = StatusCode::OK;
    *response.headers_mut() = headers;
    Ok(response)
}
