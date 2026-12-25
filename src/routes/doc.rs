use axum::{
    Json,
    response::{Html, IntoResponse},
};
use serde_json::{Value, json};
use std::sync::LazyLock;

static OPENAPI_SPEC: LazyLock<Value> = LazyLock::new(|| {
    json!({
      "openapi": "3.0.0",
      "info": {
        "title": "JandaPress API",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Unified REST + GraphQL API for nhentai and other doujinshi.",
        "contact": {
          "name": "sinkaroid",
          "url": "https://github.com/sinkaroid/jandapress"
        }
      },
      "servers": [
        {
          "url": "http://localhost:3000",
          "description": "Local development server"
        },
        {
          "url": "{baseUrl}",
          "description": "Custom server URL",
          "variables": {
            "baseUrl": {
              "default": "https://api.example.com",
              "description": "Base URL of your JandaPress instance (no trailing slash)"
            }
          }
        }
      ],
      "components": {
        "securitySchemes": {
          "bearerAuth": {
            "type": "http",
            "scheme": "bearer",
            "description": "Optional API key when JANDAPRESS_AUTH is set (`Authorization: Bearer <key>`)."
          },
          "apiKeyHeader": {
            "type": "apiKey",
            "in": "header",
            "name": "X-API-Key",
            "description": "Optional API key when JANDAPRESS_AUTH is set (`X-API-Key: <key>`)."
          },
          "apiKeyQuery": {
            "type": "apiKey",
            "in": "query",
            "name": "jandapress_auth",
            "description": "Optional query API key when JANDAPRESS_AUTH is set (`?jandapress_auth=<key>`)."
          }
        }
      },
      "paths": {
        "/": {
          "get": {
            "summary": "Service health",
            "operationId": "health",
            "security": [],
            "responses": {
              "200": {
                "description": "Service status"
              }
            }
          }
        },
        "/nhentai/get": {
          "get": {
            "summary": "Get nhentai gallery",
            "operationId": "nhentaiGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/nhentai/search": {
          "get": {
            "summary": "Search nhentai galleries",
            "operationId": "nhentaiSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "query", "required": false, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/nhentai/related": {
          "get": {
            "summary": "Get nhentai related galleries",
            "operationId": "nhentaiRelated",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/nhentai/random": {
          "get": {
            "summary": "Get random nhentai gallery",
            "operationId": "nhentaiRandom",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/pururin/get": {
          "get": {
            "summary": "Get pururin gallery",
            "operationId": "pururinGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/pururin/search": {
          "get": {
            "summary": "Search pururin galleries",
            "operationId": "pururinSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "query", "required": false, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/pururin/random": {
          "get": {
            "summary": "Get random pururin gallery",
            "operationId": "pururinRandom",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/hentaifox/get": {
          "get": {
            "summary": "Get hentaifox gallery",
            "operationId": "hentaifoxGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/hentaifox/search": {
          "get": {
            "summary": "Search hentaifox galleries",
            "operationId": "hentaifoxSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "query", "required": false, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/hentaifox/random": {
          "get": {
            "summary": "Get random hentaifox gallery",
            "operationId": "hentaifoxRandom",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/asmhentai/get": {
          "get": {
            "summary": "Get asmhentai gallery",
            "operationId": "asmhentaiGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/asmhentai/search": {
          "get": {
            "summary": "Search asmhentai galleries",
            "operationId": "asmhentaiSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "query", "required": false, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/asmhentai/random": {
          "get": {
            "summary": "Get random asmhentai gallery",
            "operationId": "asmhentaiRandom",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/hentai2read/get": {
          "get": {
            "summary": "Get hentai2read gallery",
            "operationId": "hentai2readGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/hentai2read/search": {
          "get": {
            "summary": "Search hentai2read galleries",
            "operationId": "hentai2readSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "query", "required": false, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/simply-hentai/get": {
          "get": {
            "summary": "Get simply-hentai gallery",
            "operationId": "simplyHentaiGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/3hentai/get": {
          "get": {
            "summary": "Get 3hentai gallery",
            "operationId": "threeHentaiGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/3hentai/search": {
          "get": {
            "summary": "Search 3hentai galleries",
            "operationId": "threeHentaiSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "query", "required": false, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/3hentai/random": {
          "get": {
            "summary": "Get random 3hentai gallery",
            "operationId": "threeHentaiRandom",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/hitomi/get": {
          "get": {
            "summary": "Get hitomi gallery with proxied image URLs",
            "operationId": "hitomiGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/hitomi/search": {
          "get": {
            "summary": "Search hitomi galleries (.nozomi tags/language/popular or B-tree keywords)",
            "operationId": "hitomiSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "query", "required": false, "schema": { "type": "string" } },
              { "name": "sort", "in": "query", "required": false, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/hitomi/random": {
          "get": {
            "summary": "Get random hitomi gallery",
            "operationId": "hitomiRandom",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/ehentai/get": {
          "get": {
            "summary": "Get e-hentai gallery metadata and viewer page links",
            "operationId": "ehentaiGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" }, "description": "{gid}/{token} (e.g. 4428097/08ede7dde7) or full gallery URL" },
              { "name": "p", "in": "query", "required": false, "schema": { "type": "integer", "minimum": 0 }, "description": "Viewer page index (0-based, 20 links per page)" },
              { "name": "all", "in": "query", "required": false, "schema": { "type": "boolean" }, "description": "Fetch multiple viewer pages (capped by EXHENTAI_MAX_AUTO_VIEWER_PAGES, default 10)" }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/ehentai/search": {
          "get": {
            "summary": "Search e-hentai galleries (cursor-based pagination)",
            "operationId": "ehentaiSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "next", "in": "query", "required": false, "schema": { "type": "string" }, "description": "Cursor ID from previous response next_cursor" },
              { "name": "category", "in": "query", "required": false, "schema": { "type": "string" }, "description": "Comma-separated categories (doujinshi, manga, artist-cg, game-cg, western, non-h, image-set, cosplay, asian-porn, misc)" },
              { "name": "min_rating", "in": "query", "required": false, "schema": { "type": "integer", "minimum": 2, "maximum": 5 }, "description": "Minimum rating filter (f_srdd)" }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/ehentai/popular": {
          "get": {
            "summary": "Get popular e-hentai galleries",
            "operationId": "ehentaiPopular",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/ehentai/random": {
          "get": {
            "summary": "Get random e-hentai gallery from popular feed",
            "operationId": "ehentaiRandom",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/ehentai/image/{gid}/{key}/{page}": {
          "get": {
            "summary": "Stream proxied e-hentai page image on demand",
            "operationId": "ehentaiImageProxy",
            "security": [],
            "parameters": [
              { "name": "gid", "in": "path", "required": true, "schema": { "type": "string" } },
              { "name": "key", "in": "path", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "path", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Image stream" } }
          }
        },
        "/exhentai/get": {
          "get": {
            "summary": "Get exhentai gallery metadata and viewer page links (requires EXHENTAI_COOKIE)",
            "operationId": "exhentaiGet",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "book", "in": "query", "required": true, "schema": { "type": "string" }, "description": "{gid}/{token} or full exhentai.org/g/{gid}/{token}/ URL" },
              { "name": "p", "in": "query", "required": false, "schema": { "type": "integer", "minimum": 0 }, "description": "Viewer page index (0-based, 20 links per page)" },
              { "name": "all", "in": "query", "required": false, "schema": { "type": "boolean" }, "description": "Fetch multiple viewer pages (capped by EXHENTAI_MAX_AUTO_VIEWER_PAGES, default 10)" }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/exhentai/search": {
          "get": {
            "summary": "Search exhentai galleries (requires EXHENTAI_COOKIE)",
            "operationId": "exhentaiSearch",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "key", "in": "query", "required": true, "schema": { "type": "string" } },
              { "name": "next", "in": "query", "required": false, "schema": { "type": "string" }, "description": "Cursor ID from previous response next_cursor" },
              { "name": "category", "in": "query", "required": false, "schema": { "type": "string" }, "description": "Comma-separated categories (doujinshi, manga, artist-cg, game-cg, western, non-h, image-set, cosplay, asian-porn, misc)" },
              { "name": "min_rating", "in": "query", "required": false, "schema": { "type": "integer", "minimum": 2, "maximum": 5 }, "description": "Minimum rating filter (f_srdd)" }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/exhentai/popular": {
          "get": {
            "summary": "Get popular exhentai galleries (requires EXHENTAI_COOKIE)",
            "operationId": "exhentaiPopular",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/exhentai/random": {
          "get": {
            "summary": "Get random exhentai gallery from popular feed (requires EXHENTAI_COOKIE)",
            "operationId": "exhentaiRandom",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/exhentai/image/{gid}/{key}/{page}": {
          "get": {
            "summary": "Stream proxied exhentai page image on demand (requires EXHENTAI_COOKIE)",
            "operationId": "exhentaiImageProxy",
            "security": [],
            "parameters": [
              { "name": "gid", "in": "path", "required": true, "schema": { "type": "string" } },
              { "name": "key", "in": "path", "required": true, "schema": { "type": "string" } },
              { "name": "page", "in": "path", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Image stream" } }
          }
        },
        "/hitomi/image/{book}/{file}": {
          "get": {
            "summary": "Stream proxied hitomi gallery image (.webp or .avif)",
            "operationId": "hitomiImageProxy",
            "security": [],
            "parameters": [
              { "name": "book", "in": "path", "required": true, "schema": { "type": "string" } },
              { "name": "file", "in": "path", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Image stream" } }
          }
        },
        "/g/{id}": {
          "get": {
            "summary": "Redirect to nhentai gallery",
            "operationId": "redirectNhentai",
            "security": [],
            "parameters": [
              { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "301": { "description": "Redirect" } }
          }
        },
        "/p/{id}": {
          "get": {
            "summary": "Redirect to pururin gallery",
            "operationId": "redirectPururin",
            "security": [],
            "parameters": [
              { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "301": { "description": "Redirect" } }
          }
        },
        "/h/{id}": {
          "get": {
            "summary": "Redirect to hentaifox gallery",
            "operationId": "redirectHentaifox",
            "security": [],
            "parameters": [
              { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "301": { "description": "Redirect" } }
          }
        },
        "/a/{id}": {
          "get": {
            "summary": "Redirect to asmhentai gallery",
            "operationId": "redirectAsmhentai",
            "security": [],
            "parameters": [
              { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
            ],
            "responses": { "301": { "description": "Redirect" } }
          }
        },
        "/graphql": {
          "post": {
            "summary": "GraphQL endpoint",
            "operationId": "graphqlQuery",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "requestBody": {
              "content": {
                "application/json": {
                  "schema": {
                    "type": "object",
                    "properties": {
                      "query": { "type": "string" },
                      "variables": { "type": "object" }
                    },
                    "required": ["query"]
                  }
                }
              }
            },
            "responses": { "200": { "description": "Success" } }
          },
          "get": {
            "summary": "GraphQL GraphiQL playground or query",
            "operationId": "graphqlPlayground",
            "security": [
              { "bearerAuth": [] },
              { "apiKeyHeader": [] },
              { "apiKeyQuery": [] }
            ],
            "parameters": [
              { "name": "query", "in": "query", "required": false, "schema": { "type": "string" } }
            ],
            "responses": { "200": { "description": "Success" } }
          }
        },
        "/doc": {
          "get": {
            "summary": "OpenAPI specification",
            "operationId": "openapiDocument",
            "security": [],
            "responses": { "200": { "description": "OpenAPI JSON" } }
          }
        },
        "/playground": {
          "get": {
            "summary": "Swagger UI playground",
            "operationId": "swaggerPlayground",
            "security": [],
            "responses": { "200": { "description": "Swagger UI page" } }
          }
        }
      }
    })
});

pub async fn doc_handler() -> Json<Value> {
    Json(OPENAPI_SPEC.clone())
}

pub async fn playground_handler() -> impl IntoResponse {
    Html(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>JandaPress Swagger UI Playground</title>
  <link rel="stylesheet" href="https://cdnjs.cloudflare.com/ajax/libs/swagger-ui/5.11.0/swagger-ui.css" />
  <style>
    body { margin: 0; font-family: system-ui, -apple-system, sans-serif; }
    .jp-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 16px; background: #18181b; color: #f4f4f5; border-bottom: 1px solid #27272a; }
    .jp-bar label { display: flex; align-items: center; gap: 6px; font-size: 13px; color: #d4d4d8; }
    .jp-bar input { padding: 6px 10px; border-radius: 6px; border: 1px solid #3f3f46; background: #09090b; color: #f4f4f5; font-size: 13px; }
    .jp-bar input.jp-url { width: 260px; max-width: 100%; }
    .jp-bar input.jp-key { width: 180px; max-width: 100%; }
    .jp-bar button { padding: 6px 12px; border-radius: 6px; border: 1px solid #3f3f46; background: #27272a; color: #f4f4f5; font-size: 13px; cursor: pointer; }
    .jp-bar button.jp-apply { background: #e11d48; border-color: #e11d48; }
    .jp-bar button:hover { filter: brightness(1.1); }
    .jp-status { font-size: 12px; color: #a1a1aa; }
    .jp-status.err { color: #fda4af; }
  </style>
</head>
<body>
  <form id="jp-config-form" class="jp-bar">
    <label for="jp-base-url">Base URL
      <input id="jp-base-url" class="jp-url" type="url" placeholder="http://localhost:3000" required />
    </label>
    <label for="jp-auth-key">Auth Key
      <input id="jp-auth-key" class="jp-key" type="password" placeholder="Optional (JANDAPRESS_AUTH)" autocomplete="off" />
    </label>
    <button type="button" id="jp-toggle-key" aria-label="Show or hide auth key">Show</button>
    <button type="submit" class="jp-apply">Apply</button>
    <button type="button" id="jp-reset">Reset</button>
    <span id="jp-status" class="jp-status"></span>
  </form>
  <div id="swagger-ui"></div>
  <script src="https://cdnjs.cloudflare.com/ajax/libs/swagger-ui/5.11.0/swagger-ui-bundle.js"></script>
  <script>
    (function () {
      const URL_KEY = 'jandapress_playground_base_url';
      const AUTH_KEY = 'jandapress_playground_auth_key';
      const defaultUrl = window.location.origin;

      const normalizeBaseUrl = (raw) => {
        const trimmed = (raw || '').trim().replace(/\/+$/, '');
        if (!/^https?:\/\/.+/i.test(trimmed)) return null;
        return trimmed;
      };

      const savedUrl = normalizeBaseUrl(localStorage.getItem(URL_KEY)) || defaultUrl;
      const savedKey = (localStorage.getItem(AUTH_KEY) || '').trim();

      const form = document.getElementById('jp-config-form');
      const urlInput = document.getElementById('jp-base-url');
      const keyInput = document.getElementById('jp-auth-key');
      const toggleBtn = document.getElementById('jp-toggle-key');
      const resetBtn = document.getElementById('jp-reset');
      const statusEl = document.getElementById('jp-status');

      urlInput.value = savedUrl;
      keyInput.value = savedKey;
      statusEl.textContent = savedKey ? 'Target: ' + savedUrl + ' (auth enabled)' : 'Target: ' + savedUrl;

      toggleBtn.addEventListener('click', () => {
        const showing = keyInput.type === 'text';
        keyInput.type = showing ? 'password' : 'text';
        toggleBtn.textContent = showing ? 'Show' : 'Hide';
      });

      form.addEventListener('submit', (e) => {
        e.preventDefault();
        const normalized = normalizeBaseUrl(urlInput.value);
        if (!normalized) {
          statusEl.textContent = 'Base URL must start with http:// or https://';
          statusEl.className = 'jp-status err';
          return;
        }
        localStorage.setItem(URL_KEY, normalized);
        const key = keyInput.value.trim();
        if (key) {
          localStorage.setItem(AUTH_KEY, key);
        } else {
          localStorage.removeItem(AUTH_KEY);
        }
        window.location.reload();
      });

      resetBtn.addEventListener('click', () => {
        localStorage.removeItem(URL_KEY);
        localStorage.removeItem(AUTH_KEY);
        window.location.reload();
      });

      window.onload = async () => {
        try {
          const resp = await fetch('/doc');
          if (!resp.ok) {
            throw new Error('HTTP ' + resp.status);
          }
          const spec = await resp.json();
          const targetOrigin = new URL(savedUrl).origin;
          spec.servers = [{ url: savedUrl, description: 'Configured server' }];
          window.ui = SwaggerUIBundle({
            spec,
            dom_id: '#swagger-ui',
            requestInterceptor: (req) => {
              try {
                if (
                  savedKey &&
                  req.url &&
                  new URL(req.url, window.location.href).origin === targetOrigin
                ) {
                  req.headers['Authorization'] = 'Bearer ' + savedKey;
                }
              } catch (_) {}
              return req;
            },
          });
        } catch (err) {
          statusEl.textContent = 'Failed to load OpenAPI spec: ' + (err && err.message ? err.message : err);
          statusEl.className = 'jp-status err';
        }
      };
    })();
  </script>
</body>
</html>"#,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    #[tokio::test]
    async fn dump_openapi() {
        let json_val = doc_handler().await.0;
        let mut file = File::create("openapi.json").unwrap();
        file.write_all(serde_json::to_string_pretty(&json_val).unwrap().as_bytes())
            .unwrap();
    }
}
