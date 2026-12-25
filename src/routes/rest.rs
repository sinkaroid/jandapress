use crate::error::AppError;
use crate::jandapress::JandaPress;
use crate::scraper::{
    asmhentai, ehentai, hentai2read, hentaifox, hitomi, nhentai, pururin, simply_hentai,
    threehentai,
};
use crate::utils::is_numeric;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::Response,
};
use serde::Deserialize;
use serde_json::Value;

// --- Query Parameter Structs ---

#[derive(Deserialize)]
pub struct BookQuery {
    pub book: Option<String>,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub key: Option<String>,
    pub page: Option<String>,
    pub sort: Option<String>,
}

// --- Parameter Validation Helpers ---

fn validate_page(page_str: Option<&str>) -> Result<u32, AppError> {
    match page_str {
        None => Ok(1),
        Some(s) if s.trim().is_empty() => Ok(1),
        Some(s) => match s.parse::<u32>() {
            Ok(val) if val >= 1 => Ok(val),
            _ => Err(AppError::ValidationError {
                message: "Parameter page must be positive integer".to_string(),
            }),
        },
    }
}

fn validate_nhentai_sort(sort_str: Option<&str>) -> Result<String, AppError> {
    let sort = sort_str.filter(|s| !s.trim().is_empty()).unwrap_or("date");
    let allowed = [
        "date",
        "popular",
        "popular-today",
        "popular-week",
        "popular-month",
    ];
    if allowed.contains(&sort) {
        Ok(sort.to_string())
    } else {
        Err(AppError::ValidationError {
            message: format!("Invalid sort: {}", allowed.join(", ")),
        })
    }
}

fn validate_hentaifox_sort(sort_str: Option<&str>) -> Result<String, AppError> {
    let sort = sort_str
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("latest");
    let allowed = ["latest", "popular"];
    if allowed.contains(&sort) {
        Ok(sort.to_string())
    } else {
        Err(AppError::ValidationError {
            message: format!("Invalid sort: {}", allowed.join(", ")),
        })
    }
}

fn validate_threehentai_sort(sort_str: Option<&str>) -> Result<String, AppError> {
    let sort = sort_str
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("recent");
    let allowed = ["recent", "popular-24h", "popular-7d", "popular"];
    if allowed.contains(&sort) {
        Ok(sort.to_string())
    } else {
        Err(AppError::ValidationError {
            message: format!("Invalid sort: {}", allowed.join(", ")),
        })
    }
}

fn validate_hitomi_sort(sort_str: Option<&str>) -> Result<String, AppError> {
    let sort = sort_str.filter(|s| !s.trim().is_empty()).unwrap_or("date");
    let allowed = [
        "date",
        "published",
        "popular",
        "popular-today",
        "popular-week",
        "popular-month",
    ];
    if allowed.contains(&sort) {
        Ok(sort.to_string())
    } else {
        Err(AppError::ValidationError {
            message: format!("Invalid sort: {}", allowed.join(", ")),
        })
    }
}

// --- nhentai Route Handlers ---

pub async fn nhentai_get(
    State(janda): State<JandaPress>,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if !is_numeric(&book) {
        return Err(AppError::ValidationError {
            message: "Parameter book must be number".to_string(),
        });
    }

    let data = nhentai::scrape_get(&janda, &book).await?;
    Ok(Json(data))
}

pub async fn nhentai_search(
    State(janda): State<JandaPress>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Value>, AppError> {
    let key =
        query
            .key
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter key is required".to_string(),
            })?;

    let page = validate_page(query.page.as_deref())?;
    let sort = validate_nhentai_sort(query.sort.as_deref())?;

    let data = nhentai::scrape_search(&janda, &key, page, &sort).await?;
    Ok(Json(data))
}

pub async fn nhentai_related(
    State(janda): State<JandaPress>,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if !is_numeric(&book) {
        return Err(AppError::ValidationError {
            message: "Parameter book must be number".to_string(),
        });
    }

    let data = nhentai::scrape_related(&janda, &book).await?;
    Ok(Json(data))
}

pub async fn nhentai_random(State(janda): State<JandaPress>) -> Result<Json<Value>, AppError> {
    let data = nhentai::scrape_random(&janda).await?;
    Ok(Json(data))
}

// --- pururin Route Handlers ---

pub async fn pururin_get(
    State(janda): State<JandaPress>,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if !is_numeric(&book) {
        return Err(AppError::ValidationError {
            message: "Parameter book must be number".to_string(),
        });
    }

    let data = pururin::scrape_get(&janda, &book).await?;
    Ok(Json(data))
}

pub async fn pururin_search(
    State(janda): State<JandaPress>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Value>, AppError> {
    let key =
        query
            .key
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter key is required".to_string(),
            })?;

    let page = validate_page(query.page.as_deref())?;

    let data = pururin::scrape_search(&janda, &key, page).await?;
    Ok(Json(data))
}

pub async fn pururin_random(State(janda): State<JandaPress>) -> Result<Json<Value>, AppError> {
    let data = pururin::scrape_random(&janda).await?;
    Ok(Json(data))
}

// --- hentaifox Route Handlers ---

pub async fn hentaifox_get(
    State(janda): State<JandaPress>,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if !is_numeric(&book) {
        return Err(AppError::ValidationError {
            message: "Parameter book must be number".to_string(),
        });
    }

    let data = hentaifox::scrape_get(&janda, &book).await?;
    Ok(Json(data))
}

pub async fn hentaifox_search(
    State(janda): State<JandaPress>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Value>, AppError> {
    let key =
        query
            .key
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter key is required".to_string(),
            })?;

    let page = validate_page(query.page.as_deref())?;
    let sort = validate_hentaifox_sort(query.sort.as_deref())?;

    let data = hentaifox::scrape_search(&janda, &key, page, &sort).await?;
    Ok(Json(data))
}

pub async fn hentaifox_random(State(janda): State<JandaPress>) -> Result<Json<Value>, AppError> {
    let data = hentaifox::scrape_random(&janda).await?;
    Ok(Json(data))
}

// --- asmhentai Route Handlers ---

pub async fn asmhentai_get(
    State(janda): State<JandaPress>,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if !is_numeric(&book) {
        return Err(AppError::ValidationError {
            message: "Parameter book must be number".to_string(),
        });
    }

    let data = asmhentai::scrape_get(&janda, &book).await?;
    Ok(Json(data))
}

pub async fn asmhentai_search(
    State(janda): State<JandaPress>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Value>, AppError> {
    let key =
        query
            .key
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter key is required".to_string(),
            })?;

    let page = validate_page(query.page.as_deref())?;

    let data = asmhentai::scrape_search(&janda, &key, page).await?;
    Ok(Json(data))
}

pub async fn asmhentai_random(State(janda): State<JandaPress>) -> Result<Json<Value>, AppError> {
    let data = asmhentai::scrape_random(&janda).await?;
    Ok(Json(data))
}

// --- hentai2read Route Handlers ---

pub async fn hentai2read_get(
    State(janda): State<JandaPress>,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if book.split('/').count() != 2 {
        return Err(AppError::ValidationError {
            message:
                "Book must be in format 'book_example/chapter'. Example: 'fate_lewd_summoning/1'"
                    .to_string(),
        });
    }

    let data = hentai2read::scrape_get(&janda, &book).await?;
    Ok(Json(data))
}

pub async fn hentai2read_search(
    State(janda): State<JandaPress>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Value>, AppError> {
    let key =
        query
            .key
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter key is required".to_string(),
            })?;

    let data = hentai2read::scrape_search(&janda, &key).await?;
    Ok(Json(data))
}

// --- simply-hentai Route Handlers ---

pub async fn simply_hentai_get(
    State(janda): State<JandaPress>,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message:
                    "Parameter book is required, Example: idolmaster/from-fumika-fc8496c/all-pages"
                        .to_string(),
            })?;

    let data = simply_hentai::scrape_get(&janda, &book).await?;
    Ok(Json(data))
}

// --- 3hentai Route Handlers ---

pub async fn threehentai_get(
    State(janda): State<JandaPress>,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if !is_numeric(&book) {
        return Err(AppError::ValidationError {
            message: "Parameter book must be number".to_string(),
        });
    }

    let data = threehentai::scrape_get(&janda, &book).await?;
    Ok(Json(data))
}

pub async fn threehentai_search(
    State(janda): State<JandaPress>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Value>, AppError> {
    let key =
        query
            .key
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter key is required".to_string(),
            })?;

    let page = validate_page(query.page.as_deref())?;
    let sort = validate_threehentai_sort(query.sort.as_deref())?;

    let data = threehentai::scrape_search(&janda, &key, page, &sort).await?;
    Ok(Json(data))
}

pub async fn threehentai_random(State(janda): State<JandaPress>) -> Result<Json<Value>, AppError> {
    let data = threehentai::scrape_random(&janda).await?;
    Ok(Json(data))
}

// --- hitomi Route Handlers ---

pub async fn hitomi_get(
    State(janda): State<JandaPress>,
    headers: HeaderMap,
    Query(query): Query<BookQuery>,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if !is_numeric(&book) {
        return Err(AppError::ValidationError {
            message: "Parameter book must be number".to_string(),
        });
    }

    let base_url = janda.resolve_public_base_url(&headers);
    let data = hitomi::scrape_get(&janda, &book, &base_url).await?;
    Ok(Json(data))
}

pub async fn hitomi_search(
    State(janda): State<JandaPress>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Value>, AppError> {
    let key =
        query
            .key
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter key is required".to_string(),
            })?;

    let page = validate_page(query.page.as_deref())?;
    let sort = validate_hitomi_sort(query.sort.as_deref())?;
    let base_url = janda.resolve_public_base_url(&headers);
    let data = hitomi::scrape_search(&janda, &key, page, &sort, &base_url).await?;
    Ok(Json(data))
}

pub async fn hitomi_random(
    State(janda): State<JandaPress>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let base_url = janda.resolve_public_base_url(&headers);
    let data = hitomi::scrape_random(&janda, &base_url).await?;
    Ok(Json(data))
}

#[derive(Deserialize)]
pub struct EhentaiBookQuery {
    pub book: Option<String>,
    pub p: Option<String>,
    pub all: Option<String>,
}

#[derive(Deserialize)]
pub struct EhentaiSearchQuery {
    pub key: Option<String>,
    pub next: Option<String>,
    pub category: Option<String>,
    pub min_rating: Option<String>,
}

fn parse_bool_query(raw: Option<&str>) -> bool {
    raw.map(crate::config::parse_bool_env).unwrap_or(false)
}

async fn handle_ehentai_get(
    janda: JandaPress,
    headers: HeaderMap,
    query: EhentaiBookQuery,
    force_ex: bool,
) -> Result<Json<Value>, AppError> {
    let book =
        query
            .book
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter book is required".to_string(),
            })?;

    if ehentai::parse_gallery_ref(&book).is_none() {
        return Err(AppError::ValidationError {
            message: "Parameter book must be {gid}/{token} (e.g. 4428097/08ede7dde7) or a valid e-hentai.org/g/{gid}/{token}/ URL".to_string(),
        });
    }

    let viewer_page = match query.p.as_deref() {
        None => 0,
        Some(s) if s.trim().is_empty() => 0,
        Some(s) => s
            .trim()
            .parse::<u32>()
            .map_err(|_| AppError::ValidationError {
                message: "Parameter p must be a non-negative integer".to_string(),
            })?,
    };

    let fetch_all = parse_bool_query(query.all.as_deref());
    let base_url = janda.resolve_public_base_url(&headers);

    let data =
        ehentai::scrape_get(&janda, &book, viewer_page, fetch_all, force_ex, &base_url).await?;
    Ok(Json(data))
}

async fn handle_ehentai_search(
    janda: JandaPress,
    query: EhentaiSearchQuery,
    force_ex: bool,
) -> Result<Json<Value>, AppError> {
    let key =
        query
            .key
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::ValidationError {
                message: "Parameter key is required".to_string(),
            })?;

    let next = match query.next.as_deref() {
        None => None,
        Some(s) if s.trim().is_empty() => None,
        Some(s) => {
            let trimmed = s.trim();
            if !trimmed.chars().all(|c| c.is_ascii_digit()) {
                return Err(AppError::ValidationError {
                    message: "Parameter next must be a numeric cursor ID".to_string(),
                });
            }
            Some(trimmed)
        }
    };

    let category_mask = match query.category.as_deref() {
        None => None,
        Some(s) if s.trim().is_empty() => None,
        Some(s) => Some(ehentai::parse_category_mask(s)?),
    };

    let min_rating = match query.min_rating.as_deref() {
        None => None,
        Some(s) if s.trim().is_empty() => None,
        Some(s) => match s.trim().parse::<u8>() {
            Ok(v) if (2..=5).contains(&v) => Some(v),
            _ => {
                return Err(AppError::ValidationError {
                    message: "Parameter min_rating must be an integer between 2 and 5".to_string(),
                });
            }
        },
    };

    let data =
        ehentai::scrape_search(&janda, &key, next, category_mask, min_rating, force_ex).await?;
    Ok(Json(data))
}

pub async fn ehentai_get(
    State(janda): State<JandaPress>,
    headers: HeaderMap,
    Query(query): Query<EhentaiBookQuery>,
) -> Result<Json<Value>, AppError> {
    handle_ehentai_get(janda, headers, query, false).await
}

pub async fn exhentai_get(
    State(janda): State<JandaPress>,
    headers: HeaderMap,
    Query(query): Query<EhentaiBookQuery>,
) -> Result<Json<Value>, AppError> {
    handle_ehentai_get(janda, headers, query, true).await
}

pub async fn ehentai_search(
    State(janda): State<JandaPress>,
    Query(query): Query<EhentaiSearchQuery>,
) -> Result<Json<Value>, AppError> {
    handle_ehentai_search(janda, query, false).await
}

pub async fn exhentai_search(
    State(janda): State<JandaPress>,
    Query(query): Query<EhentaiSearchQuery>,
) -> Result<Json<Value>, AppError> {
    handle_ehentai_search(janda, query, true).await
}

pub async fn ehentai_popular(State(janda): State<JandaPress>) -> Result<Json<Value>, AppError> {
    let data = ehentai::scrape_popular(&janda, false).await?;
    Ok(Json(data))
}

pub async fn exhentai_popular(State(janda): State<JandaPress>) -> Result<Json<Value>, AppError> {
    let data = ehentai::scrape_popular(&janda, true).await?;
    Ok(Json(data))
}

pub async fn ehentai_random(
    State(janda): State<JandaPress>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let base_url = janda.resolve_public_base_url(&headers);
    let data = ehentai::scrape_random(&janda, false, &base_url).await?;
    Ok(Json(data))
}

pub async fn exhentai_random(
    State(janda): State<JandaPress>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let base_url = janda.resolve_public_base_url(&headers);
    let data = ehentai::scrape_random(&janda, true, &base_url).await?;
    Ok(Json(data))
}

pub async fn ehentai_image(
    State(janda): State<JandaPress>,
    Path((gid, key, page)): Path<(String, String, String)>,
) -> Result<Response, AppError> {
    ehentai::proxy_image(&janda, &gid, &key, &page, false).await
}

pub async fn exhentai_image(
    State(janda): State<JandaPress>,
    Path((gid, key, page)): Path<(String, String, String)>,
) -> Result<Response, AppError> {
    ehentai::proxy_image(&janda, &gid, &key, &page, true).await
}

pub async fn hitomi_image(
    State(janda): State<JandaPress>,
    Path((book, file)): Path<(String, String)>,
) -> Result<Response, AppError> {
    if !is_numeric(&book) {
        return Err(AppError::ValidationError {
            message: "Parameter book must be number".to_string(),
        });
    }

    hitomi::proxy_image(&janda, &book, &file).await
}
