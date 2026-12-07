use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::THREEHENTAI_URL;
use crate::utils::{
    remove_non_numeric, select_all, select_first, select_first_in, slice_utf8_clamped,
    static_selector,
};
use scraper::{Html, Selector};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct ThreehentaiGetParity {
    pub title: String,
    pub id: i64,
    pub tags: Vec<String>,
    pub total: usize,
    pub image: Vec<String>,
    pub upload_date: String,
}

#[derive(Serialize)]
pub struct ThreehentaiSearchParity {
    pub title: String,
    pub id: i64,
}

use std::sync::LazyLock;

static SEL_CANONICAL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("link[rel='canonical']"));
static SEL_COVER: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector(".main-cover, a.main-cover, #main-cover a, div.main-cover a"));
static SEL_D_HREF: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a[href*='/d/']"));
static SEL_H1: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("h1"));
static SEL_FILTER_ELEM: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span.filter-elem"));
static SEL_SINGLE_THUMB: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.single-thumb-col img"));
static SEL_TIME: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("time"));
static SEL_DOUJIN: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.doujin"));
static SEL_A: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a"));
static SEL_TITLE: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.title"));

#[cfg(test)]
pub(crate) fn selectors_valid() -> bool {
    [
        &SEL_CANONICAL,
        &SEL_COVER,
        &SEL_D_HREF,
        &SEL_H1,
        &SEL_FILTER_ELEM,
        &SEL_SINGLE_THUMB,
        &SEL_TIME,
        &SEL_DOUJIN,
        &SEL_A,
        &SEL_TITLE,
    ]
    .iter()
    .all(|s| s.is_some())
}

pub fn prune_search_html(html: &str) -> &str {
    let end_pos = html
        .rfind("class=\"pagination")
        .or_else(|| html.rfind("class='pagination"))
        .or_else(|| html.rfind("class=\"page_numbers"))
        .or_else(|| html.find("id=\"footer-ban-agsy\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .or_else(|| html.find("class=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

pub fn prune_gallery_html(html: &str) -> &str {
    let end_pos = html
        .find("id=\"footer-ban-agsy\"")
        .or_else(|| html.find("id=\"similar-content\""))
        .or_else(|| html.find("id=\"related\""))
        .or_else(|| html.find("class=\"related\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .or_else(|| html.find("class=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

// --- Scraper Implementation ---

fn extract_id_from_href(href: &str) -> Option<String> {
    if let Some((_, after)) = href.split_once("/d/") {
        let id_part = after.split('/').next().unwrap_or("");
        let clean: String = id_part.chars().filter(|c| c.is_ascii_digit()).collect();
        if !clean.is_empty() {
            return Some(clean);
        }
    }
    None
}

fn extract_gallery_id_from_document(document: &Html) -> Option<String> {
    // 1. Check <link rel="canonical" href="...">
    if let Some(el) = select_first(document, SEL_CANONICAL.as_ref())
        && let Some(href) = el.value().attr("href")
        && let Some(id) = extract_id_from_href(href)
    {
        return Some(id);
    }

    // 2. Check main-cover link (.main-cover, a.main-cover, #main-cover a)
    if let Some(el) = select_first(document, SEL_COVER.as_ref())
        && let Some(href) = el.value().attr("href")
        && let Some(id) = extract_id_from_href(href)
    {
        return Some(id);
    }

    // 3. Fallback: check any a with /d/ in href
    for el in select_all(document, SEL_D_HREF.as_ref()) {
        if let Some(href) = el.value().attr("href")
            && let Some(id) = extract_id_from_href(href)
        {
            return Some(id);
        }
    }

    None
}

pub(crate) fn parse_gallery_document(document: &Html, book_id: &str) -> Result<Value, AppError> {
    let title = select_first(document, SEL_H1.as_ref())
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    let mut id = book_id.parse::<i64>().unwrap_or(0);
    if id == 0
        && let Some(extracted) = extract_gallery_id_from_document(document)
    {
        id = extracted.parse::<i64>().unwrap_or(0);
    }

    let mut tags_clean: Vec<String> = select_all(document, SEL_FILTER_ELEM.as_ref())
        .into_iter()
        .map(|el| {
            let text = el.text().collect::<String>();
            // Clean tags: replace(/<[^>]*>/g, "").replace(/\n/g, "").trim()
            text.replace('\n', " ").trim().to_string()
        })
        .collect();

    // Drop trailing element matching tagsClean.slice(0, tagsClean.length - 1)
    tags_clean.pop();

    let image_srcs: Vec<String> = select_all(document, SEL_SINGLE_THUMB.as_ref())
        .into_iter()
        .filter_map(|el| {
            el.value()
                .attr("data-src")
                .or_else(|| el.value().attr("src"))
                .map(|s| s.to_string())
        })
        .collect();

    if image_srcs.is_empty() {
        return Err(AppError::ScraperError {
            status: axum::http::StatusCode::NOT_FOUND,
            message: "No result found".to_string(),
        });
    }

    let image_clean: Vec<String> = image_srcs
        .into_iter()
        .map(|img| img.replace("t.", "."))
        .collect();

    let upload_date = select_first(document, SEL_TIME.as_ref())
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    let data_parity = ThreehentaiGetParity {
        title,
        id,
        tags: tags_clean,
        total: image_clean.len(),
        image: image_clean,
        upload_date,
    };

    let final_id_str = if id > 0 {
        id.to_string()
    } else {
        book_id.to_string()
    };

    Ok(json!({
        "success": true,
        "data": data_parity,
        "source": format!("{}/d/{}", THREEHENTAI_URL, final_id_str)
    }))
}

pub async fn scrape_get(janda: &JandaPress, book_id: &str) -> Result<Value, AppError> {
    let url = format!("{}/d/{}", THREEHENTAI_URL, book_id);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    // 1. Fast path: parse pruned HTML
    let pruned_html = prune_gallery_html(&html_str);
    let document = Html::parse_document(pruned_html);
    let res = parse_gallery_document(&document, book_id);

    // 2. Adaptive fallback: if pruned parsing failed, re-parse full HTML
    if res.is_err() && pruned_html.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        return parse_gallery_document(&full_doc, book_id);
    }

    res
}

pub(crate) fn parse_search_document(document: &Html) -> Vec<ThreehentaiSearchParity> {
    let mut hrefs = Vec::new();
    let mut titles_clean = Vec::new();

    for el in select_all(document, SEL_DOUJIN.as_ref()) {
        if let Some(a) = select_first_in(el, SEL_A.as_ref())
            && let Some(h) = a.value().attr("href")
        {
            hrefs.push(h.to_string());
        }

        if let Some(t_el) = select_first_in(el, SEL_TITLE.as_ref()) {
            let text = t_el.text().collect::<String>();
            titles_clean.push(text.replace('\n', " ").trim().to_string());
        }
    }

    let mut content = Vec::new();
    for (i, val) in hrefs.iter().enumerate() {
        let id_str = remove_non_numeric(val);
        let id = id_str.parse::<i64>().unwrap_or(0);
        let title = titles_clean.get(i).cloned().unwrap_or_default();

        if id > 0 && !title.is_empty() {
            content.push(ThreehentaiSearchParity { title, id });
        }
    }

    content
}

pub async fn scrape_search(
    janda: &JandaPress,
    key: &str,
    page: u32,
    sort: &str,
) -> Result<Value, AppError> {
    let url = format!(
        "{}/search?q={}&page={}&sort={}",
        THREEHENTAI_URL,
        urlencoding::encode(key),
        page,
        urlencoding::encode(sort)
    );
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    // 1. Fast path: parse pruned HTML
    let pruned_html = prune_search_html(&html_str);
    let mut content = parse_search_document(&Html::parse_document(pruned_html));

    // 2. Adaptive fallback: if pruned search yielded 0 items, re-parse full HTML
    if content.is_empty() && pruned_html.len() < html_str.len() {
        content = parse_search_document(&Html::parse_document(&html_str));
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
    let url = format!("{}/random", THREEHENTAI_URL);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    let pruned_html = prune_gallery_html(&html_str);
    let document = Html::parse_document(pruned_html);

    if let Some(book) = extract_gallery_id_from_document(&document) {
        let res = parse_gallery_document(&document, &book);
        if res.is_ok() || pruned_html.len() == html_str.len() {
            return res;
        }
    } else if pruned_html.len() == html_str.len() {
        return Err(AppError::ScraperError {
            status: axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            message: "Failed to resolve random gallery id".to_string(),
        });
    }

    // Adaptive fallback: re-parse full HTML only if pruning actually truncated input
    let full_doc = Html::parse_document(&html_str);
    let book =
        extract_gallery_id_from_document(&full_doc).ok_or_else(|| AppError::ScraperError {
            status: axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            message: "Failed to resolve random gallery id".to_string(),
        })?;

    parse_gallery_document(&full_doc, &book)
}
