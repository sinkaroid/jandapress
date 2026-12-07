use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::ASMHENTAI_URL;
use crate::utils::{
    remove_non_numeric, select_all, select_first, select_first_in, slice_utf8_clamped,
    static_selector,
};
use scraper::{Html, Selector};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct AsmhentaiGetParity {
    pub title: String,
    pub id: i64,
    pub tags: Vec<String>,
    pub total: u32,
    pub image: Vec<String>,
    pub upload_date: String,
}

#[derive(Serialize)]
pub struct AsmhentaiSearchParity {
    pub title: String,
    pub id: i64,
}

use std::sync::LazyLock;

static SEL_COVER_A: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector(".cover a"));
static SEL_H1: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("h1"));
static SEL_TAG: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("span.badge.tag"));
static SEL_FIRST_PAGES: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.pages"));
static SEL_FIRST_CHILD: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector(":first-child"));
static SEL_T_PAGES: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("input[id='t_pages']"));
static SEL_IMG_DATA_SRC: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("img[data-src]"));
static SEL_H3: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.pages h3"));
static SEL_IMAGE_DIV: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.image"));
static SEL_IMG: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("img"));
static SEL_A: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("a"));

#[cfg(test)]
pub(crate) fn selectors_valid() -> bool {
    [
        &SEL_COVER_A,
        &SEL_H1,
        &SEL_TAG,
        &SEL_FIRST_PAGES,
        &SEL_FIRST_CHILD,
        &SEL_T_PAGES,
        &SEL_IMG_DATA_SRC,
        &SEL_H3,
        &SEL_IMAGE_DIV,
        &SEL_IMG,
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
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

pub fn prune_gallery_html(html: &str) -> &str {
    // Cut trailing DOM after gallery info (related section, footer)
    let end_pos = html
        .find("id=\"related\"")
        .or_else(|| html.find("class=\"related\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

pub(crate) fn parse_get_document(
    document: &Html,
    fallback_book_id: &str,
) -> Option<AsmhentaiGetParity> {
    let actual_id_path = select_first(document, SEL_COVER_A.as_ref())
        .and_then(|el| el.value().attr("href"))
        .unwrap_or("");

    let book = actual_id_path
        .replace("/gallery/", "")
        .split('/')
        .next()
        .unwrap_or(fallback_book_id)
        .to_string();
    let actual_book = book
        .parse::<i64>()
        .unwrap_or_else(|_| fallback_book_id.parse::<i64>().unwrap_or(0));

    let title = select_first(document, SEL_H1.as_ref())
        .map(|el| el.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    let tags_clean: Vec<String> = select_all(document, SEL_TAG.as_ref())
        .into_iter()
        .map(|el| {
            let text = el.text().collect::<String>();
            text.chars()
                .filter(|c| !c.is_ascii_digit() && *c != '.' && *c != ',' && *c != '(' && *c != ')')
                .collect::<String>()
                .trim()
                .to_string()
        })
        .collect();

    let total_if_broken = select_first(document, SEL_FIRST_PAGES.as_ref())
        .map(|el| {
            select_first_in(el, SEL_FIRST_CHILD.as_ref())
                .map(|first| first.text().collect::<String>())
                .unwrap_or_default()
        })
        .unwrap_or_default();

    let actual_total = remove_non_numeric(&total_if_broken);

    let total_val = select_first(document, SEL_T_PAGES.as_ref())
        .and_then(|el| el.value().attr("value"))
        .unwrap_or(&actual_total);
    let total = total_val.parse::<u32>().unwrap_or(0);

    let img = select_first(document, SEL_IMG_DATA_SRC.as_ref())
        .and_then(|el| el.value().attr("data-src"))
        .unwrap_or("");

    let image_url = img.replace("//", "https://");

    let date: Vec<String> = select_all(document, SEL_H3.as_ref())
        .into_iter()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let mut image = Vec::new();
    if !image_url.is_empty() {
        for i in 0..total {
            image.push(image_url.replace("cover", &(i + 1).to_string()));
        }
    }

    if image.is_empty() {
        return None;
    }

    let upload_date = date
        .get(1)
        .cloned()
        .unwrap_or_else(|| "Unknown".to_string());

    Some(AsmhentaiGetParity {
        title,
        id: actual_book,
        tags: tags_clean,
        total,
        image,
        upload_date,
    })
}

pub(crate) fn parse_search_document(document: &Html) -> Vec<AsmhentaiSearchParity> {
    let mut content = Vec::new();

    for el in select_all(document, SEL_IMAGE_DIV.as_ref()) {
        let title_raw = select_first_in(el, SEL_IMG.as_ref())
            .and_then(|img| img.value().attr("alt"))
            .unwrap_or("");

        let title = title_raw.split('\n').next().unwrap_or("").to_string();

        let href_raw = select_first_in(el, SEL_A.as_ref())
            .and_then(|a| a.value().attr("href"))
            .unwrap_or("");

        let id = remove_non_numeric(href_raw).parse::<i64>().unwrap_or(0);

        if !title.is_empty() && id > 0 {
            content.push(AsmhentaiSearchParity { title, id });
        }
    }

    content
}

// --- Scraper Implementation ---

pub async fn scrape_get(janda: &JandaPress, book_id: &str) -> Result<Value, AppError> {
    let url = format!("{}/g/{}/", ASMHENTAI_URL, book_id);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    // Fast path: Pruned gallery DOM
    let pruned = prune_gallery_html(&html_str);
    let doc = Html::parse_document(pruned);
    let parsed_opt = parse_get_document(&doc, book_id);

    // Adaptive fallback: If images missing or parse failed, parse full document
    let data_parity = match parsed_opt {
        Some(res) => res,
        None if pruned.len() < html_str.len() => {
            let full_doc = Html::parse_document(&html_str);
            parse_get_document(&full_doc, book_id).ok_or_else(|| AppError::ScraperError {
                status: axum::http::StatusCode::NOT_FOUND,
                message: "Not found".to_string(),
            })?
        }
        None => {
            return Err(AppError::ScraperError {
                status: axum::http::StatusCode::NOT_FOUND,
                message: "Not found".to_string(),
            });
        }
    };

    let actual_book = data_parity.id;

    Ok(json!({
        "success": true,
        "data": data_parity,
        "source": format!("{}/g/{}/", ASMHENTAI_URL, actual_book)
    }))
}

pub async fn scrape_search(janda: &JandaPress, key: &str, page: u32) -> Result<Value, AppError> {
    let url = format!(
        "{}/search/?q={}&page={}",
        ASMHENTAI_URL,
        urlencoding::encode(key),
        page
    );
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    // Fast path: Pruned search DOM
    let pruned = prune_search_html(&html_str);
    let document = Html::parse_document(pruned);
    let mut content = parse_search_document(&document);

    // Adaptive fallback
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
        "sort": "",
        "source": url
    }))
}

pub async fn scrape_random(janda: &JandaPress) -> Result<Value, AppError> {
    let url = format!("{}/random/", ASMHENTAI_URL);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    let book = {
        let resolve_book = |doc: &Html| -> String {
            let actual_id_path = select_first(doc, SEL_COVER_A.as_ref())
                .and_then(|el| el.value().attr("href"))
                .unwrap_or("");

            actual_id_path
                .replace("/gallery/", "")
                .split('/')
                .next()
                .unwrap_or("")
                .to_string()
        };

        let pruned = prune_gallery_html(&html_str);
        let doc = Html::parse_document(pruned);
        let mut b = resolve_book(&doc);

        // Adaptive fallback
        if b.is_empty() && pruned.len() < html_str.len() {
            let full_doc = Html::parse_document(&html_str);
            b = resolve_book(&full_doc);
        }
        b
    };

    if book.is_empty() {
        return Err(AppError::ScraperError {
            status: axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            message: "Failed to resolve random gallery id".to_string(),
        });
    }

    let mut get_result = scrape_get(janda, &book).await?;

    if let Some(obj) = get_result.as_object_mut() {
        obj.insert(
            "source".to_string(),
            json!(format!("{}/g/{}/", ASMHENTAI_URL, book)),
        );
    }

    Ok(get_result)
}
