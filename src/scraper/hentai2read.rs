use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::HENTAI2READ_URL;
use crate::utils::{select_all, slice_utf8_clamped, static_selector};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct Hentai2readGetParity {
    pub title: String,
    pub id: String,
    pub image: Vec<String>,
}

#[derive(Serialize)]
pub struct Hentai2readGetPushParity {
    pub data: Hentai2readGetParity,
    pub main_url: String,
    pub current_url: String,
    pub next_url: Option<String>,
    pub previus_url: Option<String>,
}

#[derive(Serialize)]
pub struct Hentai2readSearchParity {
    pub title: String,
    pub cover: String,
    pub id: String,
    pub link: String,
    pub message: String,
}

use std::sync::LazyLock;

static SEL_SCRIPT: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("script"));
static SEL_TITLE: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector(".title-text"));
static SEL_IMG: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector("img"));
static SEL_ID: LazyLock<Option<Selector>> = LazyLock::new(|| static_selector(".overlay-title a"));

#[cfg(test)]
pub(crate) fn selectors_valid() -> bool {
    [&SEL_SCRIPT, &SEL_TITLE, &SEL_IMG, &SEL_ID]
        .iter()
        .all(|s| s.is_some())
}

#[derive(Deserialize)]
struct GDataJson {
    #[serde(default)]
    title: String,
    #[serde(rename = "mainURL", default)]
    main_url: String,
    #[serde(rename = "currentURL", default)]
    current_url: String,
    #[serde(rename = "nextURL")]
    next_url: Option<String>,
    #[serde(rename = "previousURL")]
    previous_url: Option<String>,
    #[serde(default)]
    images: Vec<String>,
}

pub fn prune_search_html(html: &str) -> &str {
    let end_pos = html
        .find("class=\"pagination\"")
        .or_else(|| html.find("class=\"page-nav\""))
        .or_else(|| html.find("<footer"))
        .or_else(|| html.find("id=\"footer\""))
        .unwrap_or(html.len());
    slice_utf8_clamped(html, 0, end_pos)
}

pub fn extract_gdata_raw(html: &str) -> Option<&str> {
    let (_, after_marker) = html.split_once("var gData =")?;
    let (raw, _) = after_marker.split_once(';')?;
    Some(raw)
}

// --- Scraper Implementation ---

pub async fn scrape_get(janda: &JandaPress, book_id: &str) -> Result<Value, AppError> {
    // book_id has format "butabako_shotaone_matome_fgo_hen/1"
    let url = format!("{}/{}/", HENTAI2READ_URL, book_id);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    let fast_json = extract_gdata_raw(&html_str)
        .map(|s| s.trim().replace('\'', "\""))
        .and_then(|clean| serde_json::from_str::<GDataJson>(&clean).ok());

    let gdata = match fast_json {
        Some(val) => val,
        None => {
            // Adaptive fallback: parse full DOM with static selector
            let document = Html::parse_document(&html_str);
            let mut gdata_content = String::new();
            for el in select_all(&document, SEL_SCRIPT.as_ref()) {
                let text = el.text().collect::<String>();
                if text.contains("var gData =") {
                    gdata_content = text;
                    break;
                }
            }

            let raw = extract_gdata_raw(&gdata_content).ok_or_else(|| AppError::ScraperError {
                status: axum::http::StatusCode::NOT_FOUND,
                message: "var gData script not found in page".to_string(),
            })?;
            let clean = raw.trim().replace('\'', "\"");

            serde_json::from_str::<GDataJson>(&clean).map_err(|err| AppError::ScraperError {
                status: axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                message: format!("Failed to parse gData JSON: {:?}", err),
            })?
        }
    };

    let images: Vec<String> = gdata
        .images
        .into_iter()
        .map(|img_path| {
            format!(
                "https://cdn-ngocok-static.sinxdr.workers.dev/hentai{}",
                img_path
            )
        })
        .collect();

    let id = format!("/{}/", book_id);

    let get_parity = Hentai2readGetParity {
        title: gdata.title,
        id,
        image: images,
    };

    let push_parity = Hentai2readGetPushParity {
        data: get_parity,
        main_url: gdata.main_url,
        current_url: gdata.current_url,
        next_url: gdata.next_url,
        previus_url: gdata.previous_url,
    };

    Ok(json!({
        "success": true,
        "data": push_parity.data,
        "main_url": push_parity.main_url,
        "current_url": push_parity.current_url,
        "next_url": push_parity.next_url,
        "previus_url": push_parity.previus_url,
        "source": format!("{}{}", HENTAI2READ_URL, format!("/{}/", book_id))
    }))
}

fn parse_search_document(document: &Html) -> Vec<Hentai2readSearchParity> {
    let titles: Vec<String> = select_all(document, SEL_TITLE.as_ref())
        .into_iter()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .collect();

    let mut img_srcs = select_all(document, SEL_IMG.as_ref())
        .into_iter()
        .filter_map(|el| {
            el.value()
                .attr("data-src")
                .or_else(|| el.value().attr("src"))
                .map(|s| s.to_string())
        });

    let mut ids = select_all(document, SEL_ID.as_ref())
        .into_iter()
        .filter_map(|el| {
            el.value().attr("href").map(|s| {
                let mut cleaned = s
                    .replace("http://hentai2read.com", "")
                    .replace("https://hentai2read.com", "");
                if cleaned.ends_with('/') {
                    cleaned.pop();
                }
                cleaned
            })
        });

    let mut content = Vec::with_capacity(titles.len());
    for title in titles {
        let cover_suffix = img_srcs.next().unwrap_or_default();
        let id_clean = ids.next().unwrap_or_default();

        content.push(Hentai2readSearchParity {
            title,
            cover: format!("{}{}", HENTAI2READ_URL, cover_suffix),
            link: format!("{}{}", HENTAI2READ_URL, id_clean),
            id: id_clean,
            message: "Required chapter number is mandatory".to_string(),
        });
    }

    content
}

pub async fn scrape_search(janda: &JandaPress, key: &str) -> Result<Value, AppError> {
    let url = format!("{}/hentai-list/search/{}", HENTAI2READ_URL, key);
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
        "data": content,
        "source": url
    }))
}
