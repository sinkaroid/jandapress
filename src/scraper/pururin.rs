use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::PURURIN_URL;
use crate::utils::{select_all, select_first, slice_utf8_clamped, static_selector};
use scraper::{Html, Selector};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct PururinGetParity {
    pub title: String,
    pub id: i64,
    pub tags: Vec<String>,
    pub extension: String,
    pub total: u32,
    pub image: Vec<String>,
}

#[derive(Serialize)]
pub struct PururinSearchParity {
    pub title: String,
    pub cover: Option<String>,
    pub id: i64,
    pub language: String,
    pub info: String,
    pub total: u32,
}

// --- Helper Functions ---

fn get_pururin_info(value: &str) -> String {
    // Replace newlines with spaces and squeeze multiple spaces into one, then trim
    let stepped = value.replace('\n', " ");
    let mut result = String::new();
    let mut last_was_space = false;
    for c in stepped.chars() {
        if c.is_whitespace() {
            if !last_was_space {
                result.push(' ');
                last_was_space = true;
            }
        } else {
            result.push(c);
            last_was_space = false;
        }
    }
    result.trim().to_string()
}

fn get_pururin_page_count(value: &str) -> u32 {
    let cleaned = get_pururin_info(value);
    if let Some(last_part) = cleaned.split(", ").last()
        && let Some(first_word) = last_part.split_whitespace().next()
    {
        return first_word.parse::<u32>().unwrap_or(0);
    }
    0
}

fn get_pururin_language(value: &str) -> String {
    let parts: Vec<&str> = value.split(',').collect();
    if parts.len() >= 2 {
        parts
            .iter()
            .rev()
            .nth(1)
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "Unknown".to_string())
    } else {
        "Unknown".to_string()
    }
}

fn get_url(url: &str) -> String {
    if url.starts_with("//") {
        format!("https:{}", url)
    } else {
        url.to_string()
    }
}

use std::sync::LazyLock;

static SEL_META_TITLE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:title']"));
static SEL_TAG_LI: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("div.content-wrapper ul.list-inline li"));
static SEL_META_IMAGE: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:image']"));
static SEL_PAGES: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("span[itemprop='numberOfPages']"));
static SEL_META_URL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("meta[property='og:url']"));
static SEL_CARD_GALLERY: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector(".card.card-gallery"));
static SEL_INFO: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("div.info"));
static SEL_CARD_IMG: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("img.card-img-top"));

#[cfg(test)]
pub(crate) fn selectors_valid() -> bool {
    [
        &SEL_META_TITLE,
        &SEL_TAG_LI,
        &SEL_META_IMAGE,
        &SEL_PAGES,
        &SEL_META_URL,
        &SEL_CARD_GALLERY,
        &SEL_INFO,
        &SEL_CARD_IMG,
    ]
    .iter()
    .all(|s| s.is_some())
}

pub fn prune_search_html(html: &str) -> &str {
    let end_pos = html
        .rfind("class=\"pagination")
        .or_else(|| html.rfind("class='pagination"))
        .or_else(|| html.find("class=\"row footer\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .or_else(|| html.find("class=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

pub fn prune_gallery_html(html: &str) -> &str {
    let end_pos = html
        .find("id=\"g-edit-modal\"")
        .or_else(|| html.find("class=\"gallery-preview\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .or_else(|| html.find("class=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

pub fn prune_head_html(html: &str) -> &str {
    let end_pos = html
        .find("</head>")
        .or_else(|| html.find("<body"))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

// --- Scraper Implementation ---

pub(crate) fn parse_gallery_document(document: &Html, book_id: &str) -> Result<Value, AppError> {
    let title = select_first(document, SEL_META_TITLE.as_ref())
        .and_then(|el| el.value().attr("content"))
        .ok_or_else(|| AppError::ScraperError {
            status: axum::http::StatusCode::NOT_FOUND,
            message: "Not found".to_string(),
        })?
        .to_string();

    let tags: Vec<String> = select_all(document, SEL_TAG_LI.as_ref())
        .into_iter()
        .map(|el| get_pururin_info(&el.text().collect::<String>()))
        .collect();

    let cover = select_first(document, SEL_META_IMAGE.as_ref())
        .and_then(|el| el.value().attr("content"))
        .unwrap_or("");

    let extension = if !cover.is_empty() {
        format!(".{}", cover.split('.').next_back().unwrap_or("jpg"))
    } else {
        ".jpg".to_string()
    };

    let total = select_first(document, SEL_PAGES.as_ref())
        .and_then(|el| el.text().collect::<String>().trim().parse::<u32>().ok())
        .unwrap_or(0);

    let id_str = select_first(document, SEL_META_URL.as_ref())
        .and_then(|el| el.value().attr("content"))
        .and_then(|url| url.split('/').nth(4))
        .unwrap_or(book_id);
    let id = id_str.parse::<i64>().unwrap_or(0);

    let mut image = Vec::new();
    if !cover.is_empty() {
        for i in 0..total {
            let replaced = cover.replace("cover", &(i + 1).to_string());
            image.push(get_url(&replaced));
        }
    }

    let data_parity = PururinGetParity {
        title,
        id,
        tags,
        extension,
        total,
        image,
    };

    Ok(json!({
        "success": true,
        "data": data_parity,
        "source": format!("{}/gallery/{}/janda", PURURIN_URL, id)
    }))
}

pub async fn scrape_get(janda: &JandaPress, book_id: &str) -> Result<Value, AppError> {
    let url = format!("{}/gallery/{}/janda", PURURIN_URL, book_id);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    // 1. Fast path: parse pruned HTML
    let pruned_html = prune_gallery_html(&html_str);
    let res = parse_gallery_document(&Html::parse_document(pruned_html), book_id);

    // 2. Adaptive fallback: if pruned parsing failed, re-parse full HTML
    if res.is_err() && pruned_html.len() < html_str.len() {
        let full_doc = Html::parse_document(&html_str);
        return parse_gallery_document(&full_doc, book_id);
    }

    res
}

pub(crate) fn parse_search_document(document: &Html) -> Vec<PururinSearchParity> {
    let covers: Vec<String> = select_all(document, SEL_CARD_IMG.as_ref())
        .into_iter()
        .filter_map(|el| el.value().attr("src").map(|s| s.to_string()))
        .collect();

    let infos: Vec<String> = select_all(document, SEL_INFO.as_ref())
        .into_iter()
        .map(|el| get_pururin_info(&el.text().collect::<String>()))
        .collect();

    let mut content = Vec::new();

    for (index, abc) in select_all(document, SEL_CARD_GALLERY.as_ref())
        .into_iter()
        .enumerate()
    {
        let title = abc.value().attr("title").unwrap_or("").to_string();
        let cover = covers.get(index).cloned();

        let data_gid_str = abc.value().attr("data-gid").unwrap_or("0");
        let id = data_gid_str.parse::<i64>().unwrap_or(0);

        let info_str = infos.get(index).cloned().unwrap_or_default();
        let language = get_pururin_language(&info_str);
        let total = get_pururin_page_count(&info_str);
        content.push(PururinSearchParity {
            title,
            cover,
            id,
            language,
            info: info_str,
            total,
        });
    }

    content
}

pub async fn scrape_search(janda: &JandaPress, key: &str, page: u32) -> Result<Value, AppError> {
    let url = format!(
        "{}/search?q={}&page={}",
        PURURIN_URL,
        urlencoding::encode(key),
        page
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
        "sort": null,
        "source": url
    }))
}

pub async fn scrape_random(janda: &JandaPress) -> Result<Value, AppError> {
    let url = format!("{}/random", PURURIN_URL);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    // 1. Try fast path on head slice
    let pruned_html = prune_head_html(&html_str);
    let id_opt = {
        let document = Html::parse_document(pruned_html);

        select_first(&document, SEL_META_URL.as_ref())
            .and_then(|el| el.value().attr("content"))
            .and_then(|url| url.split('/').nth(4))
            .map(|s| s.to_string())
    };

    // 2. Adaptive fallback to full document if head slice missed it
    let id_str = match id_opt {
        Some(id) if !id.is_empty() => id,
        _ if pruned_html.len() < html_str.len() => {
            let full_doc = Html::parse_document(&html_str);
            select_first(&full_doc, SEL_META_URL.as_ref())
                .and_then(|el| el.value().attr("content"))
                .and_then(|url| url.split('/').nth(4))
                .unwrap_or("")
                .to_string()
        }
        _ => String::new(),
    };

    if id_str.is_empty() {
        return Err(AppError::ScraperError {
            status: axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            message: "Failed to resolve random gallery id".to_string(),
        });
    }

    // Call get using the resolved ID
    let mut get_result = scrape_get(janda, &id_str).await?;

    if let Some(obj) = get_result.as_object_mut() {
        obj.insert(
            "source".to_string(),
            json!(format!("{}/gallery/{}/janda", PURURIN_URL, id_str)),
        );
    }

    Ok(get_result)
}
