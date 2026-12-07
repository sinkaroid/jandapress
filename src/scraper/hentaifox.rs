use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::HENTAIFOX_URL;
use crate::utils::{
    remove_non_numeric, select_all, select_first, select_first_in, slice_utf8_clamped,
    static_selector,
};
use scraper::{Html, Selector};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct HentaifoxGetParity {
    pub title: String,
    pub id: i64,
    pub tags: Vec<String>,
    pub r#type: String, // represents the extension (extensionImg)
    pub total: u32,
    pub image: Vec<String>,
}

#[derive(Serialize)]
pub struct HentaifoxSearchParity {
    pub title: String,
    pub id: i64,
    pub language: String,
    pub category: String,
    pub link: String,
}

// --- Helper Functions ---

pub async fn hentai_fox_predicted_extension(janda: &JandaPress, base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    for ext in [".jpg", ".webp", ".png"] {
        let probe_url = format!("{}/1{}", base, ext);
        if let Ok(res) = janda
            .send_direct_with_proxy_fallback(|client| client.head(&probe_url))
            .await
            && res.status().is_success()
        {
            return ext.to_string();
        }
    }
    ".webp".to_string()
}

fn map_g_th_code(code: &str) -> Option<&'static str> {
    match code.trim() {
        "j" => Some(".jpg"),
        "w" => Some(".webp"),
        "p" => Some(".png"),
        "g" => Some(".gif"),
        "b" => Some(".bmp"),
        _ => None,
    }
}

/// Extract per-page image extensions from HentaiFox's inline `var g_th = $.parseJSON('...')`.
pub fn extract_g_th_extensions(html: &str) -> HashMap<u32, &'static str> {
    let mut out = HashMap::new();
    let Some((_, after_marker)) = html.split_once("var g_th") else {
        return out;
    };

    let script_slice = after_marker
        .split_once("</script>")
        .map_or(after_marker, |(head, _)| head);

    let Some(json_start) = script_slice.find('{') else {
        return out;
    };
    let Some(from_open) = script_slice.get(json_start..) else {
        return out;
    };
    let Some(json_rel_end) = from_open.find('}') else {
        return out;
    };
    let Some(json_slice) = from_open.get(..=json_rel_end) else {
        return out;
    };

    let Ok(raw_map) = serde_json::from_str::<HashMap<String, String>>(json_slice) else {
        return out;
    };

    for (page_str, meta) in raw_map {
        if let Ok(page_num) = page_str.parse::<u32>()
            && let Some(code) = meta.split(',').next()
            && let Some(ext) = map_g_th_code(code)
        {
            out.insert(page_num, ext);
        }
    }

    out
}

use std::collections::HashMap;
use std::sync::LazyLock;

static SEL_A_BUTTON: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a.g_button"));
static SEL_TAG_BTN: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a.tag_btn"));
static SEL_G_THUMB_IMG: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.g_thumb img"));
static SEL_IMG: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("img"));
static SEL_PAGES: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.i_text.pages"));
static SEL_INFO_H1: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.info h1"));
static SEL_SEARCH_THUMB: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.lc_galleries div.thumb"));
static SEL_G_TITLE: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("h2.g_title"));
static SEL_G_CAT: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("h3.g_cat"));
static SEL_A: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a"));

#[cfg(test)]
pub(crate) fn selectors_valid() -> bool {
    [
        &SEL_A_BUTTON,
        &SEL_TAG_BTN,
        &SEL_G_THUMB_IMG,
        &SEL_IMG,
        &SEL_PAGES,
        &SEL_INFO_H1,
        &SEL_SEARCH_THUMB,
        &SEL_G_TITLE,
        &SEL_G_CAT,
        &SEL_A,
    ]
    .iter()
    .all(|s| s.is_some())
}

pub fn prune_search_html(html: &str) -> &str {
    // Cut trailing DOM (pagination, footer, scripts, trackers) after search results
    let end_pos = html
        .rfind("class=\"pagination")
        .or_else(|| html.rfind("class='pagination"))
        .or_else(|| html.rfind("class=\"page-nav"))
        .or_else(|| html.find("class=\"tracker\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

pub fn prune_gallery_html(html: &str) -> &str {
    // Cut trailing DOM after gallery info (related galleries, trackers, footer)
    let end_pos = html
        .find("class=\"related_galleries\"")
        .or_else(|| html.find("id=\"related\""))
        .or_else(|| html.find("class=\"related\""))
        .or_else(|| html.find("class=\"tracker\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

fn extract_img_src(el: scraper::ElementRef<'_>) -> Option<&str> {
    el.value()
        .attr("data-src")
        .or_else(|| el.value().attr("src"))
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("data:"))
}

fn normalize_base_dir(raw_img: &str) -> String {
    let without_file = raw_img
        .rsplit_once('/')
        .map(|(dir, _)| dir)
        .unwrap_or(raw_img);
    if without_file.starts_with("//") {
        format!("https:{}", without_file)
    } else {
        without_file.to_string()
    }
}

// Helper to parse gallery details from parsed document
pub(crate) fn parse_gallery_document(
    document: &Html,
    book_id: &str,
) -> Option<(i64, String, Vec<String>, u32, String)> {
    let id_str = select_first(document, SEL_A_BUTTON.as_ref())
        .and_then(|el| el.value().attr("href"))
        .and_then(|h| h.split('/').nth(2))
        .unwrap_or(book_id);
    let id = id_str.parse::<i64>().unwrap_or(0);

    let tags: Vec<String> = select_all(document, SEL_TAG_BTN.as_ref())
        .into_iter()
        .map(|el| {
            let text = el.text().collect::<String>();
            text.chars()
                .filter(|c| !c.is_ascii_digit())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .collect();

    // Prefer gallery page thumbnails (div.g_thumb img) so cover.jpg does not hijack extension probing
    let raw_img = select_all(document, SEL_G_THUMB_IMG.as_ref())
        .into_iter()
        .filter_map(extract_img_src)
        .next()
        .or_else(|| {
            let mut fallback_cover = None;
            for src in select_all(document, SEL_IMG.as_ref())
                .into_iter()
                .filter_map(extract_img_src)
            {
                if !src.contains("/cover.") {
                    return Some(src);
                }
                if fallback_cover.is_none() {
                    fallback_cover = Some(src);
                }
            }
            fallback_cover
        })?;

    let parameter_img2 = normalize_base_dir(raw_img);

    let page_count_str = select_first(document, SEL_PAGES.as_ref())
        .map(|el| el.text().collect::<String>())
        .unwrap_or_default();
    let page_count = remove_non_numeric(&page_count_str)
        .parse::<u32>()
        .unwrap_or(0);

    let title = select_first(document, SEL_INFO_H1.as_ref())
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    Some((id, title, tags, page_count, parameter_img2))
}

pub(crate) fn parse_search_document(document: &Html) -> Vec<HentaifoxSearchParity> {
    let mut content = Vec::new();
    for card in select_all(document, SEL_SEARCH_THUMB.as_ref()) {
        let Some(title_el) = select_first_in(card, SEL_G_TITLE.as_ref()) else {
            continue;
        };
        let title = title_el.text().collect::<String>().trim().to_string();
        let Some(link_id) = select_first_in(title_el, SEL_A.as_ref())
            .and_then(|a| a.value().attr("href"))
            .and_then(|h| h.split('/').nth(2))
        else {
            continue;
        };
        let id = link_id.parse::<i64>().unwrap_or(0);
        if id <= 0 || title.is_empty() {
            continue;
        }

        let category = select_first_in(card, SEL_G_CAT.as_ref())
            .and_then(|el| select_first_in(el, SEL_A.as_ref()))
            .and_then(|a| a.value().attr("href"))
            .and_then(|h| h.split('/').nth(2))
            .unwrap_or("")
            .to_string();

        if category.is_empty() {
            continue;
        }

        content.push(HentaifoxSearchParity {
            title,
            id,
            language: "Translated".to_string(),
            category,
            link: format!("{}/gallery/{}/", HENTAIFOX_URL, link_id),
        });
    }
    content
}

// --- Scraper Implementation ---

async fn build_gallery_response(
    janda: &JandaPress,
    html_str: &str,
    fallback_book_id: &str,
    require_resolved_id: bool,
) -> Result<Value, AppError> {
    // Extract per-page extensions from inline g_th before pruning cuts trailing scripts
    let page_exts = extract_g_th_extensions(html_str);

    // Fast path: Pruned DOM with fallback in isolated scope to guarantee Html is dropped before await
    let (id, title, tags, parsed_page_count, parameter_img2) = {
        let pruned = prune_gallery_html(html_str);
        let doc = Html::parse_document(pruned);
        let parsed_opt = parse_gallery_document(&doc, fallback_book_id);

        match parsed_opt {
            Some(res) => Ok(res),
            None if pruned.len() < html_str.len() => {
                let full_doc = Html::parse_document(html_str);
                parse_gallery_document(&full_doc, fallback_book_id).ok_or_else(|| {
                    AppError::ScraperError {
                        status: axum::http::StatusCode::NOT_FOUND,
                        message: "No images found".to_string(),
                    }
                })
            }
            None => Err(AppError::ScraperError {
                status: axum::http::StatusCode::NOT_FOUND,
                message: "No images found".to_string(),
            }),
        }
    }?;

    if require_resolved_id && id <= 0 {
        return Err(AppError::ScraperError {
            status: axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            message: "Failed to resolve random gallery id".to_string(),
        });
    }

    let page_count = if parsed_page_count > 0 {
        parsed_page_count
    } else {
        page_exts.len() as u32
    };

    let extension_img = if !page_exts.is_empty() {
        page_exts
            .get(&1)
            .copied()
            .or_else(|| page_exts.values().next().copied())
            .unwrap_or(".jpg")
            .to_string()
    } else {
        hentai_fox_predicted_extension(janda, &parameter_img2).await
    };

    let mut image = Vec::with_capacity(page_count as usize);
    for i in 1..=page_count {
        let ext = page_exts.get(&i).copied().unwrap_or(extension_img.as_str());
        image.push(format!("{}/{}{}", parameter_img2, i, ext));
    }

    let data_parity = HentaifoxGetParity {
        title,
        id,
        tags,
        r#type: extension_img,
        total: page_count,
        image,
    };

    Ok(json!({
        "success": true,
        "data": data_parity,
        "source": format!("{}/gallery/{}/", HENTAIFOX_URL, id)
    }))
}

pub async fn scrape_get(janda: &JandaPress, book_id: &str) -> Result<Value, AppError> {
    let url = format!("{}/gallery/{}/", HENTAIFOX_URL, book_id);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);
    build_gallery_response(janda, &html_str, book_id, false).await
}

pub async fn scrape_search(
    janda: &JandaPress,
    key: &str,
    page: u32,
    sort: &str,
) -> Result<Value, AppError> {
    let url = format!(
        "{}/search/?q={}&sort={}&page={}",
        HENTAIFOX_URL,
        urlencoding::encode(key),
        urlencoding::encode(sort),
        page
    );
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    // Fast path: Pruned search DOM
    let pruned = prune_search_html(&html_str);
    let document = Html::parse_document(pruned);
    let mut content = parse_search_document(&document);

    // Adaptive fallback: if pruned slice returned empty, re-parse full HTML
    if content.is_empty() && pruned.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        content = parse_search_document(&full_doc);
    }

    if content.is_empty() {
        return Err(AppError::ScraperError {
            status: axum::http::StatusCode::NOT_FOUND,
            message: "No result found".to_string(),
        });
    }

    Ok(json!({
        "success": true,
        "data": content,
        "page": page,
        "sort": sort,
        "source": url
    }))
}

pub async fn scrape_random(janda: &JandaPress) -> Result<Value, AppError> {
    let url = format!("{}/random", HENTAIFOX_URL);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);
    build_gallery_response(janda, &html_str, "", true).await
}
