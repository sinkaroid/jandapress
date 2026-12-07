use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::{SIMPLY_HENTAI_PROXIFIED_URL, SIMPLY_HENTAI_URL};
use crate::utils::{select_first, static_selector};
use axum::http::StatusCode;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::LazyLock;

pub(crate) static NEXT_DATA_SEL: LazyLock<Option<Selector>> =
    LazyLock::new(|| static_selector("script#__NEXT_DATA__"));

pub fn extract_next_data(html: &str) -> Option<&str> {
    let marker = html
        .find("id=\"__NEXT_DATA__\"")
        .or_else(|| html.find("id='__NEXT_DATA__'"))?;
    let after_marker = html.get(marker..)?;
    let (_, after_gt) = after_marker.split_once('>')?;
    let (content, _) = after_gt.split_once("</script>")?;
    Some(content.trim())
}

#[derive(Deserialize)]
struct NextDataRoot {
    props: Option<NextDataProps>,
}

#[derive(Deserialize)]
struct NextDataProps {
    #[serde(rename = "pageProps")]
    page_props: Option<NextDataPageProps>,
}

#[derive(Deserialize)]
struct NextDataPageProps {
    data: Option<NextDataGallery>,
    meta: Option<NextDataMeta>,
}

#[derive(Deserialize)]
struct NextDataMeta {
    title: Option<String>,
}

#[derive(Deserialize)]
struct NextDataGallery {
    pages: Option<Vec<NextDataPage>>,
    tags: Option<Vec<NextDataSlug>>,
    language: Option<NextDataSlug>,
}

#[derive(Deserialize)]
struct NextDataPage {
    sizes: Option<NextDataPageSizes>,
}

#[derive(Deserialize)]
struct NextDataPageSizes {
    full: Option<String>,
}

#[derive(Deserialize)]
struct NextDataSlug {
    slug: Option<String>,
}

#[derive(Serialize)]
pub struct SimplyHentaiGetParity {
    pub title: String,
    pub id: String,
    pub tags: Vec<String>,
    pub total: usize,
    pub image: Vec<String>,
    pub language: String,
}

pub async fn check_mock(janda: &JandaPress, url: &str) -> bool {
    janda.check_simply_hentai_mock(url).await
}

pub async fn scrape_get(janda: &JandaPress, book_path: &str) -> Result<Value, AppError> {
    let mut actual_api = SIMPLY_HENTAI_URL;
    if !check_mock(janda, SIMPLY_HENTAI_URL).await {
        actual_api = SIMPLY_HENTAI_PROXIFIED_URL;
    }

    let url = format!("{}/{}", actual_api, book_path);
    let bytes = janda.fetch_body(&url).await?;
    let html_str = String::from_utf8_lossy(&bytes);

    // 1. Fast path: zero-DOM string slice extraction
    let fast_json = extract_next_data(&html_str)
        .and_then(|raw_json| serde_json::from_str::<NextDataRoot>(raw_json).ok());

    let parsed = match fast_json {
        Some(val) => val,
        None => {
            // 2. Adaptive fallback: full DOM parse with LazyLock selector
            let document = Html::parse_document(&html_str);
            let script_content = select_first(&document, NEXT_DATA_SEL.as_ref())
                .map(|el| el.text().collect::<String>())
                .ok_or_else(|| AppError::ScraperError {
                    status: StatusCode::NOT_FOUND,
                    message: "script#__NEXT_DATA__ not found".to_string(),
                })?;

            serde_json::from_str::<NextDataRoot>(&script_content).map_err(|err| {
                AppError::ScraperError {
                    status: StatusCode::INTERNAL_SERVER_ERROR,
                    message: format!("Failed to parse __NEXT_DATA__ JSON: {:?}", err),
                }
            })?
        }
    };

    // Navigate to pageProps data
    let page_props =
        parsed
            .props
            .and_then(|p| p.page_props)
            .ok_or_else(|| AppError::ScraperError {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                message: "Failed to read props.pageProps".to_string(),
            })?;
    let title = page_props.meta.and_then(|m| m.title).unwrap_or_default();
    let data = page_props.data.ok_or_else(|| AppError::ScraperError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: "Failed to read props.pageProps.data.pages".to_string(),
    })?;
    let pages = data.pages.ok_or_else(|| AppError::ScraperError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: "Failed to read props.pageProps.data.pages".to_string(),
    })?;

    let images: Vec<String> = pages
        .into_iter()
        .filter_map(|p| p.sizes.and_then(|s| s.full))
        .collect();

    let tags: Vec<String> = data
        .tags
        .unwrap_or_default()
        .into_iter()
        .filter_map(|t| t.slug)
        .collect();

    let language = data.language.and_then(|l| l.slug).unwrap_or_default();

    let id = format!("/{}", book_path);

    let data_parity = SimplyHentaiGetParity {
        title,
        id,
        tags,
        total: images.len(),
        image: images,
        language,
    };

    Ok(json!({
        "success": true,
        "data": data_parity,
        "source": url
    }))
}
