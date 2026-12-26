#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests {
    use crate::config::Config;
    use crate::jandapress::JandaPress;
    use crate::scraper::{
        ASMHENTAI_URL, HENTAIFOX_URL, PURURIN_URL, THREEHENTAI_URL, asmhentai, ehentai,
        hentai2read, hentaifox, hitomi, nhentai, pururin, simply_hentai, threehentai,
    };

    fn get_test_janda() -> JandaPress {
        let config = Config::from_env();
        JandaPress::new(&config)
    }

    #[test]
    fn test_config_loaded() {
        let config = Config::from_env();
        println!("Loaded config: {:?}", config);

        if let Some(ref key) = config.nhentai_api_key {
            assert!(!key.starts_with('\'') && !key.ends_with('\''));
            assert!(key.starts_with("nhk_"));
        }

        if let Some(ref redis) = config.redis_url {
            assert!(!redis.starts_with('\'') && !redis.ends_with('\''));
            assert!(redis.starts_with("redis://"));
        }

        assert_eq!(config.expire_cache, 1);
    }

    #[tokio::test]
    async fn test_nhentai_scraper() {
        let janda = get_test_janda();
        let res = nhentai::scrape_get(&janda, "577774").await;
        match res {
            Ok(val) => {
                assert_eq!(val["success"], true);
                assert_eq!(val["data"]["id"], 577774);
                assert!(!val["data"]["image"].as_array().unwrap().is_empty());
            }
            Err(e) => {
                println!(
                    "NHentai scraper was blocked or returned error (expected if without API Key): {:?}",
                    e
                );
            }
        }
    }

    #[tokio::test]
    async fn test_nhentai_search() {
        let janda = get_test_janda();
        let res = nhentai::scrape_search(&janda, "milf", 1, "date").await;
        if let Ok(val) = res {
            assert_eq!(val["success"], true);
            let items = val["data"].as_array().unwrap();
            assert_eq!(items.len(), 25);
            for item in items {
                assert_eq!(item["upload_date"], "");
            }
        }
    }

    #[tokio::test]
    async fn test_pururin_scraper() {
        let janda = get_test_janda();
        let res = pururin::scrape_get(&janda, "47226").await;
        assert!(res.is_ok(), "Pururin get failed: {:?}", res.err());
        let val = res.unwrap();
        assert_eq!(val["success"], true);
        assert_eq!(val["data"]["id"], 47226);
        assert!(!val["data"]["image"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_hentaifox_scraper() {
        let janda = get_test_janda();
        let res = hentaifox::scrape_get(&janda, "59026").await;
        assert!(res.is_ok(), "Hentaifox get failed: {:?}", res.err());
        let val = res.unwrap();
        assert_eq!(val["success"], true);
        assert_eq!(val["data"]["id"], 59026);
        assert!(!val["data"]["image"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_asmhentai_scraper() {
        let janda = get_test_janda();
        let res = asmhentai::scrape_get(&janda, "308830").await;
        assert!(res.is_ok(), "Asmhentai get failed: {:?}", res.err());
        let val = res.unwrap();
        assert_eq!(val["success"], true);
        assert_eq!(val["data"]["id"], 308830);
        assert!(!val["data"]["image"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_hentai2read_scraper() {
        let janda = get_test_janda();
        let slug = "butabako_shotaone_matome_fgo_hen/1";
        let res = hentai2read::scrape_get(&janda, slug).await;
        match res {
            Ok(val) => {
                assert_eq!(val["success"], true);
                assert!(!val["data"]["image"].as_array().unwrap().is_empty());
            }
            Err(e) => {
                println!(
                    "Hentai2read scraper was blocked or returned error (expected under Cloudflare challenge): {:?}",
                    e
                );
            }
        }
    }

    #[tokio::test]
    async fn test_simply_hentai_scraper() {
        let janda = get_test_janda();
        let slug = "fate-grand-order/fgo-sanbunkatsuhou/all-pages";
        let res = simply_hentai::scrape_get(&janda, slug).await;
        match res {
            Ok(val) => {
                assert_eq!(val["success"], true);
                assert!(!val["data"]["image"].as_array().unwrap().is_empty());
            }
            Err(e) => {
                println!(
                    "Simply Hentai scraper was blocked or returned error (expected under Cloudflare challenge): {:?}",
                    e
                );
            }
        }
    }

    #[tokio::test]
    async fn test_threehentai_scraper() {
        let janda = get_test_janda();
        let res = threehentai::scrape_get(&janda, "608979").await;
        assert!(res.is_ok(), "3Hentai get failed: {:?}", res.err());
        let val = res.unwrap();
        assert_eq!(val["success"], true);
        assert_eq!(val["data"]["id"], 608979);
        assert!(!val["data"]["image"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_threehentai_random() {
        let janda = get_test_janda();
        let res = threehentai::scrape_random(&janda).await;
        assert!(res.is_ok(), "3Hentai random failed: {:?}", res.err());
        let val = res.unwrap();
        assert_eq!(val["success"], true);
        assert!(val["data"]["id"].as_i64().unwrap() > 0);
        assert!(!val["data"]["title"].as_str().unwrap().is_empty());
        assert!(!val["data"]["image"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_redis_connection_direct() {
        crate::logger::init(false);
        let config = Config::from_env();
        let janda = JandaPress::new(&config);

        let test_key = "jandapress_test_key";
        let test_val = b"hello_redis".to_vec();

        janda.cache.set(test_key, &test_val).await;

        // Wait a tiny bit for it to resolve (since Redis set is async in set calls)
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;

        let retrieved = janda.cache.get(test_key).await;
        assert_eq!(retrieved, Some(test_val));
    }

    #[tokio::test]
    async fn test_current_process_and_location_cache() {
        let janda = get_test_janda();

        // 1. Process memory formatting
        let (rss, heap) = janda.current_process();
        assert!(rss.ends_with("MB"), "rss should end with MB: {}", rss);
        assert!(heap.ends_with("MB"), "heap should end with MB: {}", heap);

        // 2. Server location caching
        let loc1 = janda.get_server_location().await;
        let loc2 = janda.get_server_location().await;
        assert_eq!(loc1, loc2);
    }

    #[tokio::test]
    async fn test_root_handler_response() {
        let janda = get_test_janda();
        let axum::Json(res) =
            crate::routes::status::root_handler(axum::extract::State(janda)).await;

        assert_eq!(res["success"], true);
        assert_eq!(res["message"], "Hi, I'm alive!");
        assert!(res["rss"].is_string());
        assert!(res["heap"].is_string());
        assert!(res["server"].is_string());
        assert_eq!(res["version"], env!("CARGO_PKG_VERSION"));
    }

    #[tokio::test]
    async fn test_hentaifox_real_dom_structure_and_pruning() {
        let janda = get_test_janda();
        let gallery_bytes = janda
            .fetch_body(&format!("{}/gallery/179038/", HENTAIFOX_URL))
            .await
            .expect("fetch hentaifox gallery");
        let raw_gallery = String::from_utf8_lossy(&gallery_bytes);
        let pruned_gallery = hentaifox::prune_gallery_html(&raw_gallery);

        // Negative invariants: heavy trailing sections severed
        assert!(pruned_gallery.len() < raw_gallery.len());
        assert!(!pruned_gallery.contains("Related Galleries"));
        assert!(!pruned_gallery.contains("reader.min.js"));

        // Positive invariants: gallery parsed by production selectors & g_th extracted
        let doc = scraper::Html::parse_document(pruned_gallery);
        let (id, title, tags, page_count, base_dir) =
            hentaifox::parse_gallery_document(&doc, "179038").expect("gallery should parse");
        assert_eq!(id, 179038);
        assert_eq!(title, "Futanari no Elf");
        assert!(!tags.is_empty());
        assert_eq!(page_count, 503);
        assert!(base_dir.starts_with("https://"));
        assert!(!base_dir.contains("cover"));

        let exts = hentaifox::extract_g_th_extensions(&raw_gallery);
        assert_eq!(exts.len(), 503);
        assert_eq!(exts.get(&1).copied(), Some(".webp"));
        assert_eq!(exts.get(&67).copied(), Some(".webp"));
        assert_eq!(exts.get(&503).copied(), Some(".webp"));

        let search_bytes = janda
            .fetch_body(&format!(
                "{}/search/?q=elf&sort=latest&page=1",
                HENTAIFOX_URL
            ))
            .await
            .expect("fetch hentaifox search");
        let raw_search = String::from_utf8_lossy(&search_bytes);
        let pruned_search = hentaifox::prune_search_html(&raw_search);
        assert!(pruned_search.len() < raw_search.len());
        assert!(!pruned_search.contains("class='pagination'"));
        assert!(!pruned_search.contains("reader.min.js"));

        let search_doc = scraper::Html::parse_document(pruned_search);
        let parsed_search = hentaifox::parse_search_document(&search_doc);
        assert!(!parsed_search.is_empty());
        assert!(
            parsed_search
                .iter()
                .all(|r| r.id > 0 && !r.title.is_empty() && !r.category.is_empty())
        );

        // Resilience invariant: removing first card's h3.g_cat must not shift next card's category
        if parsed_search.len() >= 2
            && let Some(cat_start) = raw_search.find("<h3 class=\"g_cat\">")
            && let Some(cat_end) = raw_search[cat_start..].find("</h3>")
        {
            let second_id = parsed_search[1].id;
            let second_cat = parsed_search[1].category.clone();
            let mut mutated = raw_search.to_string();
            mutated.replace_range(cat_start..cat_start + cat_end + 5, "");
            let shifted_doc = scraper::Html::parse_document(hentaifox::prune_search_html(&mutated));
            let shifted_results = hentaifox::parse_search_document(&shifted_doc);
            assert_eq!(shifted_results.len(), parsed_search.len() - 1);
            assert_eq!(shifted_results[0].id, second_id);
            assert_eq!(shifted_results[0].category, second_cat);
        }
    }

    #[tokio::test]
    async fn test_asmhentai_real_dom_structure_and_pruning() {
        let janda = get_test_janda();
        let gallery_bytes = janda
            .fetch_body(&format!("{}/g/308830/", ASMHENTAI_URL))
            .await
            .expect("fetch asmhentai gallery");
        let raw_gallery = String::from_utf8_lossy(&gallery_bytes);
        let pruned_gallery = asmhentai::prune_gallery_html(&raw_gallery);

        assert!(pruned_gallery.len() < raw_gallery.len());
        assert!(!pruned_gallery.contains("class=\"related\""));

        let doc = scraper::Html::parse_document(pruned_gallery);
        let parsed =
            asmhentai::parse_get_document(&doc, "308830").expect("asmhentai gallery should parse");
        assert_eq!(parsed.id, 308830);
        assert!(!parsed.title.is_empty());
        assert!(parsed.total > 0);
        assert!(!parsed.tags.is_empty());
        assert!(!parsed.image.is_empty());

        let search_bytes = janda
            .fetch_body(&format!("{}/search/?q=elf&page=1", ASMHENTAI_URL))
            .await
            .expect("fetch asmhentai search");
        let raw_search = String::from_utf8_lossy(&search_bytes);
        let pruned_search = asmhentai::prune_search_html(&raw_search);
        assert!(pruned_search.len() < raw_search.len());
        assert!(!pruned_search.contains("class='pagination'"));

        let search_doc = scraper::Html::parse_document(pruned_search);
        let results = asmhentai::parse_search_document(&search_doc);
        assert!(!results.is_empty());
        assert!(results.iter().all(|r| r.id > 0 && !r.title.is_empty()));
    }

    #[tokio::test]
    async fn test_threehentai_real_dom_structure_and_pruning() {
        let janda = get_test_janda();
        let gallery_bytes = janda
            .fetch_body(&format!("{}/d/608979", THREEHENTAI_URL))
            .await
            .expect("fetch 3hentai gallery");
        let raw_gallery = String::from_utf8_lossy(&gallery_bytes);
        let pruned_gallery = threehentai::prune_gallery_html(&raw_gallery);

        assert!(pruned_gallery.len() < raw_gallery.len());
        assert!(!pruned_gallery.contains("id=\"similar-content\""));

        let doc = scraper::Html::parse_document(pruned_gallery);
        let parsed = threehentai::parse_gallery_document(&doc, "608979")
            .expect("3hentai gallery should parse");
        assert_eq!(parsed["success"], true);
        assert_eq!(parsed["data"]["id"], 608979);
        assert!(
            !parsed["data"]["image"]
                .as_array()
                .expect("image array")
                .is_empty()
        );

        let search_bytes = janda
            .fetch_body(&format!(
                "{}/search?q=elf&page=1&sort=recent",
                THREEHENTAI_URL
            ))
            .await
            .expect("fetch 3hentai search");
        let raw_search = String::from_utf8_lossy(&search_bytes);
        let pruned_search = threehentai::prune_search_html(&raw_search);
        assert!(pruned_search.len() < raw_search.len());
        assert!(!pruned_search.contains("class=\"pagination"));
        assert!(!pruned_search.contains("footer-ban-agsy"));

        let search_doc = scraper::Html::parse_document(pruned_search);
        let results = threehentai::parse_search_document(&search_doc);
        assert!(!results.is_empty());
        assert!(results.iter().all(|r| r.id > 0 && !r.title.is_empty()));
    }

    #[tokio::test]
    async fn test_pururin_real_dom_structure_and_pruning() {
        let janda = get_test_janda();
        let gallery_bytes = janda
            .fetch_body(&format!("{}/gallery/47226/janda", PURURIN_URL))
            .await
            .expect("fetch pururin gallery");
        let raw_gallery = String::from_utf8_lossy(&gallery_bytes);
        let pruned_gallery = pururin::prune_gallery_html(&raw_gallery);

        assert!(pruned_gallery.len() < raw_gallery.len());
        assert!(!pruned_gallery.contains("id=\"g-edit-modal\""));

        let doc = scraper::Html::parse_document(pruned_gallery);
        let parsed =
            pururin::parse_gallery_document(&doc, "47226").expect("pururin gallery should parse");
        assert_eq!(parsed["success"], true);
        assert_eq!(parsed["data"]["id"], 47226);
        assert!(!parsed["data"]["title"].as_str().unwrap_or("").is_empty());
        assert!(
            !parsed["data"]["image"]
                .as_array()
                .expect("image array")
                .is_empty()
        );

        let search_bytes = janda
            .fetch_body(&format!("{}/search?q=elf&page=1", PURURIN_URL))
            .await
            .expect("fetch pururin search");
        let raw_search = String::from_utf8_lossy(&search_bytes);
        let pruned_search = pururin::prune_search_html(&raw_search);
        assert!(pruned_search.len() < raw_search.len());
        assert!(!pruned_search.contains("class=\"pagination"));

        let search_doc = scraper::Html::parse_document(pruned_search);
        let results = pururin::parse_search_document(&search_doc);
        assert!(!results.is_empty());
        assert!(results.iter().all(|r| r.id > 0 && !r.title.is_empty()));
    }

    #[test]
    fn test_graphql_search_schema_deserialization() {
        let pururin_payload = serde_json::json!({
            "success": true,
            "data": [pururin::PururinSearchParity {
                title: "Jeanne Alter".to_string(),
                cover: Some("https://pururin.me/assets/images/data/47226/cover.jpg".to_string()),
                id: 47226,
                language: "English".to_string(),
                info: "English, 32 Pages".to_string(),
                total: 32,
            }],
            "page": 1,
            "sort": null,
            "source": "https://pururin.me/search?q=elf&page=1",
        });
        let pururin_gql: crate::graphql::schema::PururinSearchResult =
            serde_json::from_value(pururin_payload)
                .expect("PururinSearchResult should deserialize from PururinSearchParity");
        assert_eq!(pururin_gql.data[0].id, 47226);

        let hentaifox_payload = serde_json::json!({
            "success": true,
            "data": [hentaifox::HentaifoxSearchParity {
                title: "Futanari no Elf".to_string(),
                id: 179038,
                language: "Translated".to_string(),
                category: "doujinshi".to_string(),
                link: "https://hentaifox.com/gallery/179038/".to_string(),
            }],
            "page": 1,
            "sort": "latest",
            "source": "https://hentaifox.com/search/?q=elf&sort=latest&page=1",
        });
        let hentaifox_gql: crate::graphql::schema::HentaifoxSearchResult =
            serde_json::from_value(hentaifox_payload)
                .expect("HentaifoxSearchResult should deserialize from HentaifoxSearchParity");
        assert_eq!(hentaifox_gql.data[0].id, 179038);
    }

    #[tokio::test]
    async fn test_hitomi_gg_and_btree_and_graphql_parity() {
        let sample_gg = r#"
            'use strict';
            gg = { m: function(g) {
            var o = 1;
            switch (g) {
            case 42:
            case 1435:
            o = 0; break;
            }
            return o;
            },
            s: function(h) { var m = /(..)(.)$/.exec(h); return parseInt(m[2]+m[1], 16).toString(10); },
            b: '1796482802/'
            };
        "#;
        let gg = hitomi::HitomiGg::parse(sample_gg).expect("gg.js should parse");
        assert_eq!(gg.b, "1796482802/");
        assert_eq!(gg.m(1435), 0);
        assert_eq!(gg.m(999), 1);

        let hash = "f1c1c7a98c49b7a9718aa61d4afb00b781517d36c7ddedfb9894aad9532bc9b5";
        assert_eq!(hitomi::HitomiGg::s(hash), Some(1435));

        let file = hitomi::HitomiFile {
            hash: hash.to_string(),
            name: "01.png".to_string(),
            hasavif: Some(1),
        };
        assert_eq!(
            hitomi::resolve_cdn_url(&gg, &file, "webp").as_deref(),
            Some(
                "https://w1.gold-usergeneratedcontent.net/1796482802/1435/f1c1c7a98c49b7a9718aa61d4afb00b781517d36c7ddedfb9894aad9532bc9b5.webp"
            )
        );
        assert_eq!(
            hitomi::resolve_cdn_url(&gg, &file, "avif").as_deref(),
            Some(
                "https://a1.gold-usergeneratedcontent.net/1796482802/1435/f1c1c7a98c49b7a9718aa61d4afb00b781517d36c7ddedfb9894aad9532bc9b5.avif"
            )
        );

        let sample_gallery_js = r#"var galleryinfo = {"id":"4381173","title":"Erotic Actress Nene","language":"japanese","type":"doujinshi","artists":[{"artist":"kiliu"}],"tags":[{"tag":"bbw","female":"1"}],"files":[{"hash":"f1c1c7a98c49b7a9718aa61d4afb00b781517d36c7ddedfb9894aad9532bc9b5","name":"01.png","hasavif":1}]};"#;
        let info =
            hitomi::parse_gallery_info_js(sample_gallery_js).expect("galleryinfo should parse");
        assert_eq!(info.id, 4381173);
        assert_eq!(info.title, "Erotic Actress Nene");
        assert_eq!(info.files.len(), 1);

        // Encode and decode a synthetic 1-key B-tree node (order 16 -> 17 subnodes)
        let term_hash = hitomi::hash_term("elf");
        let mut raw_node = Vec::new();
        raw_node.extend_from_slice(&1i32.to_be_bytes()); // 1 key
        raw_node.extend_from_slice(&4i32.to_be_bytes()); // key len = 4
        raw_node.extend_from_slice(&term_hash);
        raw_node.extend_from_slice(&1i32.to_be_bytes()); // 1 data entry
        raw_node.extend_from_slice(&1024u64.to_be_bytes()); // offset
        raw_node.extend_from_slice(&12i32.to_be_bytes()); // length
        for _ in 0..17 {
            raw_node.extend_from_slice(&0u64.to_be_bytes());
        }
        let node = hitomi::decode_btree_node(&raw_node).expect("btree node should decode");
        assert_eq!(hitomi::locate_key_in_node(&term_hash, &node), (true, 0));
        assert_eq!(node.datas[0], (1024, 12));

        let ids = hitomi::decode_gallery_ids_be(&[0x00, 0x42, 0xd9, 0xf5, 0x00, 0x42, 0xd9, 0xe3]);
        assert_eq!(ids, vec![4381173, 4381155]);

        let formatted_date = hitomi::format_hitomi_upload_date("2025-12-05 10:32:00-06");
        assert!(
            formatted_date.contains("December")
                && formatted_date.contains("2025")
                && formatted_date.contains("ago)"),
            "unexpected formatted Hitomi upload_date: {}",
            formatted_date
        );
        let formatted_rfc3339 = hitomi::format_hitomi_upload_date("2025-12-05T10:32:00Z");
        assert!(formatted_rfc3339.contains("December") && formatted_rfc3339.contains("ago)"));
        assert_eq!(hitomi::format_hitomi_upload_date(""), "");

        // Public base URL resolution
        let mut janda = get_test_janda();
        janda.public_base_url = None;
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            axum::http::header::HOST,
            axum::http::HeaderValue::from_static("api.example.com"),
        );
        headers.insert(
            "x-forwarded-proto",
            axum::http::HeaderValue::from_static("https"),
        );
        assert_eq!(
            janda.resolve_public_base_url(&headers),
            "https://api.example.com"
        );

        // GraphQL parity check
        let hitomi_get_gql: crate::graphql::schema::HitomiGetResult =
            serde_json::from_value(serde_json::json!({
                "success": true,
                "data": hitomi::HitomiGetParity {
                    title: "Erotic Actress Nene".to_string(),
                    id: 4381173,
                    r#type: "doujinshi".to_string(),
                    language: "japanese".to_string(),
                    tags: vec!["bbw".to_string()],
                    artists: vec!["kiliu".to_string()],
                    groups: vec![],
                    parodies: vec![],
                    characters: vec![],
                    total: 1,
                    image: vec!["https://api.example.com/hitomi/image/4381173/1.webp".to_string()],
                    upload_date: String::new(),
                },
                "source": "https://hitomi.la/galleries/4381173.html",
            }))
            .expect("HitomiGetResult should deserialize");
        assert_eq!(hitomi_get_gql.data.id, 4381173);

        let hitomi_search_gql: crate::graphql::schema::HitomiSearchResult =
            serde_json::from_value(serde_json::json!({
                "success": true,
                "data": [hitomi::HitomiSearchParity {
                    title: "Erotic Actress Nene".to_string(),
                    id: 4381173,
                    r#type: "doujinshi".to_string(),
                    language: "japanese".to_string(),
                    cover: "https://api.example.com/hitomi/image/4381173/1.webp".to_string(),
                    link: "https://hitomi.la/galleries/4381173.html".to_string(),
                }],
                "page": 1,
                "sort": "date",
                "source": "https://ltn.gold-usergeneratedcontent.net/index-all.nozomi",
            }))
            .expect("HitomiSearchResult should deserialize");
        assert_eq!(hitomi_search_gql.data[0].id, 4381173);
        assert_eq!(hitomi_search_gql.sort, "date");

        // Sorted .nozomi URL construction checks
        assert_eq!(
            hitomi::build_nozomi_url("all", "date").as_deref(),
            Some("https://ltn.gold-usergeneratedcontent.net/index-all.nozomi")
        );
        assert_eq!(
            hitomi::build_nozomi_url("all", "popular-week").as_deref(),
            Some("https://ltn.gold-usergeneratedcontent.net/n/popular/week-all.nozomi")
        );
        assert_eq!(
            hitomi::build_nozomi_url("language:japanese", "published").as_deref(),
            Some("https://ltn.gold-usergeneratedcontent.net/n/date/published-japanese.nozomi")
        );
        assert_eq!(
            hitomi::build_nozomi_url("female:bbw", "popular-month").as_deref(),
            Some(
                "https://ltn.gold-usergeneratedcontent.net/n/tag/popular/month/female%3Abbw-all.nozomi"
            )
        );
        assert_eq!(
            hitomi::build_nozomi_url_with_lang("female:bbw", "japanese", "popular-week").as_deref(),
            Some(
                "https://ltn.gold-usergeneratedcontent.net/n/tag/popular/week/female%3Abbw-japanese.nozomi"
            )
        );
        let (pos, neg) = hitomi::parse_search_tokens(
            r#"female:"sole female" language:japanese elf -netorare -female:"guro""#,
        );
        assert_eq!(
            pos,
            vec![
                "female:sole female".to_string(),
                "language:japanese".to_string(),
                "elf".to_string()
            ]
        );
        assert_eq!(neg, vec!["netorare".to_string(), "female:guro".to_string()]);
    }

    #[tokio::test]
    async fn test_hitomi_live_get_random_search_and_proxy() {
        let janda = get_test_janda();
        let base = "https://api.example.com";

        // 1. Random gallery -> scrape_get
        let random_val = hitomi::scrape_random(&janda, base)
            .await
            .expect("hitomi scrape_random should succeed");
        assert_eq!(random_val["success"], true);
        let gid = random_val["data"]["id"]
            .as_i64()
            .expect("random gallery id");
        assert!(gid > 0);
        let images = random_val["data"]["image"].as_array().expect("image array");
        assert!(!images.is_empty());
        assert!(
            images[0]
                .as_str()
                .unwrap_or("")
                .starts_with(&format!("{}/hitomi/image/{}/1.webp", base, gid))
        );
        let upload_date = random_val["data"]["upload_date"].as_str().unwrap_or("");
        assert!(
            upload_date.contains("ago)"),
            "expected formatted upload_date, got: {}",
            upload_date
        );

        // 2. Streaming image proxy for page 1
        let proxy_res = hitomi::proxy_image(&janda, &gid.to_string(), "1.webp")
            .await
            .expect("hitomi proxy_image should succeed");
        assert_eq!(proxy_res.status(), axum::http::StatusCode::OK);
        let ct = proxy_res
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(ct.starts_with("image/"), "unexpected Content-Type: {}", ct);
        let body_bytes = axum::body::to_bytes(proxy_res.into_body(), 20 * 1024 * 1024)
            .await
            .expect("read proxied image stream");
        assert!(!body_bytes.is_empty());

        // 3. .nozomi search (tag + sorted popular-week)
        let nozomi_res = hitomi::scrape_search(&janda, "female:bbw", 1, "popular-week", base)
            .await
            .expect("hitomi nozomi sorted search should succeed");
        assert_eq!(nozomi_res["success"], true);
        assert_eq!(nozomi_res["sort"], "popular-week");
        let nozomi_items = nozomi_res["data"].as_array().expect("nozomi results");
        assert!(!nozomi_items.is_empty());

        // 4. Binary B-tree galleriesindex keyword search (date & sorted popular-today)
        let btree_res = hitomi::scrape_search(&janda, "elf", 1, "date", base)
            .await
            .expect("hitomi btree search should succeed");
        assert_eq!(btree_res["success"], true);
        let btree_items = btree_res["data"].as_array().expect("btree results");
        assert!(!btree_items.is_empty());

        let btree_sorted = hitomi::scrape_search(&janda, "elf", 1, "popular-today", base)
            .await
            .expect("hitomi btree popular-today search should succeed");
        assert_eq!(btree_sorted["success"], true);
        assert_eq!(btree_sorted["sort"], "popular-today");
        assert!(
            !btree_sorted["data"]
                .as_array()
                .expect("sorted btree")
                .is_empty()
        );

        let combined_nozomi = hitomi::scrape_search(
            &janda,
            "female:bbw language:japanese",
            1,
            "popular-week",
            base,
        )
        .await
        .expect("hitomi combined tag+language+sort search should succeed");
        assert_eq!(combined_nozomi["success"], true);
        assert!(
            combined_nozomi["source"]
                .as_str()
                .unwrap_or_default()
                .ends_with("/n/tag/popular/week/female%3Abbw-japanese.nozomi")
        );
        assert!(
            !combined_nozomi["data"]
                .as_array()
                .expect("combined nozomi")
                .is_empty()
        );

        let mixed_intersect = hitomi::scrape_search(&janda, "female:bbw elf", 1, "date", base)
            .await
            .expect("hitomi mixed nozomi + btree intersection should succeed");
        assert_eq!(mixed_intersect["success"], true);
        assert!(
            !mixed_intersect["data"]
                .as_array()
                .expect("mixed intersect")
                .is_empty()
        );

        let unquoted_multi = hitomi::scrape_search(&janda, "female:sole female", 1, "date", base)
            .await
            .expect("hitomi unquoted multi-word tag fallback should succeed");
        assert_eq!(unquoted_multi["success"], true);
        assert!(
            !unquoted_multi["data"]
                .as_array()
                .expect("unquoted multi")
                .is_empty()
        );
    }

    #[test]
    fn test_proxy_config_validation_and_credential_masking() {
        use crate::config::sanitize_url_credentials;
        use std::collections::HashMap;

        for valid in [
            "http://203.0.113.10:45050",
            "https://user:pass@proxy.example.com:8443",
            "socks5://127.0.0.1:1080",
            "  socks5h://user:pass@proxy.example.com:1080  ",
        ] {
            let mut map = HashMap::new();
            map.insert("PROXY_URL", valid.to_owned());
            let cfg = Config::from_env_vars_checked(|k| map.get(k).cloned())
                .expect("valid proxy URL should parse");
            assert_eq!(cfg.proxy_url.as_deref(), Some(valid.trim()));
        }

        let mut blank = HashMap::new();
        blank.insert("PROXY_URL", "   ".to_owned());
        let blank_cfg = Config::from_env_vars_checked(|k| blank.get(k).cloned()).unwrap();
        assert!(blank_cfg.proxy_url.is_none());
        assert!(!blank_cfg.proxy_media);

        let mut alias = HashMap::new();
        alias.insert(
            "JANDAPRESS_PROXY_URL",
            "socks5h://proxy.example.com:40000".to_owned(),
        );
        alias.insert("PROXY_MEDIA", "true".to_owned());
        let alias_cfg = Config::from_env_vars_checked(|k| alias.get(k).cloned()).unwrap();
        assert_eq!(
            alias_cfg.proxy_url.as_deref(),
            Some("socks5h://proxy.example.com:40000")
        );
        assert!(alias_cfg.proxy_media);

        let mut masked_map = HashMap::new();
        masked_map.insert(
            "PROXY_URL",
            "http://proxyuser:proxypass@203.0.113.20:45050".to_owned(),
        );
        masked_map.insert("NHENTAI_API_KEY", "nhk_secret_example_12345".to_owned());
        let masked_cfg = Config::from_env_vars_checked(|k| masked_map.get(k).cloned()).unwrap();
        let debug_str = format!("{:?}", masked_cfg);
        assert!(!debug_str.contains("proxyuser"));
        assert!(!debug_str.contains("proxypass"));
        assert!(!debug_str.contains("nhk_secret_example_12345"));
        assert!(debug_str.contains("203.0.113.20:45050"));

        let sanitized = sanitize_url_credentials("http://proxyuser:proxypass@203.0.113.20:45050");
        assert!(!sanitized.contains("proxypass"));
        assert!(sanitized.contains("203.0.113.20:45050"));

        for invalid in ["ftp://proxy.example.com:21", "not-a-url", "http://"] {
            let mut bad = HashMap::new();
            bad.insert("PROXY_URL", invalid.to_owned());
            assert!(
                Config::from_env_vars_checked(|k| bad.get(k).cloned()).is_err(),
                "expected error for {}",
                invalid
            );
        }
    }

    #[tokio::test]
    async fn test_proxy_circuit_breaker_and_direct_fallback() {
        use std::collections::HashMap;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU64, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let target_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target_addr = target_listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = target_listener.accept().await {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\ndirect-ok")
                    .await;
            }
        });

        // 1. Mock proxy returning 407 -> trips 60s cooldown & skips proxy on subsequent call
        let dead_proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let dead_proxy_addr = dead_proxy.local_addr().unwrap();
        let dead_hits = Arc::new(AtomicU64::new(0));
        let dead_hits_bg = Arc::clone(&dead_hits);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = dead_proxy.accept().await {
                dead_hits_bg.fetch_add(1, Ordering::Relaxed);
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 407 Proxy Authentication Required\r\nContent-Length: 0\r\n\r\n",
                    )
                    .await;
            }
        });

        let mut env_407 = HashMap::new();
        env_407.insert("PROXY_URL", format!("http://{dead_proxy_addr}"));
        let cfg_407 = Config::from_env_vars_checked(|k| env_407.get(k).cloned()).unwrap();
        let janda_407 = JandaPress::new_with_proxy_no_proxy(&cfg_407, None);

        let r1 = janda_407
            .send_with_direct_fallback(|c| c.get(format!("http://{target_addr}/")))
            .await
            .unwrap();
        assert_eq!(r1.status(), reqwest::StatusCode::OK);
        assert_eq!(r1.text().await.unwrap(), "direct-ok");
        assert!(janda_407.is_proxy_in_cooldown());

        // Second request skips proxy while in cooldown
        let r2 = janda_407
            .send_with_direct_fallback(|c| c.get(format!("http://{target_addr}/")))
            .await
            .unwrap();
        assert_eq!(r2.text().await.unwrap(), "direct-ok");
        assert_eq!(dead_hits.load(Ordering::Relaxed), 1);

        // 2. Unreachable proxy port -> trips cooldown & falls back to direct
        let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_addr = closed_listener.local_addr().unwrap();
        drop(closed_listener);

        let mut env_dead = HashMap::new();
        env_dead.insert("PROXY_URL", format!("http://{closed_addr}"));
        let cfg_dead = Config::from_env_vars_checked(|k| env_dead.get(k).cloned()).unwrap();
        let janda_dead = JandaPress::new_with_proxy_no_proxy(&cfg_dead, None);

        let r3 = janda_dead
            .send_with_direct_fallback(|c| c.get(format!("http://{target_addr}/")))
            .await
            .unwrap();
        assert_eq!(r3.text().await.unwrap(), "direct-ok");
        assert!(janda_dead.is_proxy_in_cooldown());

        // 3. Alive proxy blocked by target with 403 -> falls back once to direct WITHOUT cooldown
        let waf_proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let waf_proxy_addr = waf_proxy.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = waf_proxy.accept().await {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                    .await;
            }
        });

        let mut env_waf = HashMap::new();
        env_waf.insert("PROXY_URL", format!("http://{waf_proxy_addr}"));
        let cfg_waf = Config::from_env_vars_checked(|k| env_waf.get(k).cloned()).unwrap();
        let janda_waf = JandaPress::new_with_proxy_no_proxy(&cfg_waf, None);

        let r4 = janda_waf
            .send_with_direct_fallback(|c| c.get(format!("http://{target_addr}/")))
            .await
            .unwrap();
        assert_eq!(r4.status(), reqwest::StatusCode::OK);
        assert_eq!(r4.text().await.unwrap(), "direct-ok");
        assert!(!janda_waf.is_proxy_in_cooldown());
    }

    #[tokio::test]
    async fn test_media_direct_first_and_proxy_fallback() {
        use std::collections::HashMap;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU64, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let ok_server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ok_addr = ok_server.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = ok_server.accept().await {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\ndirect")
                    .await;
            }
        });

        let forbidden_server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let forbidden_addr = forbidden_server.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = forbidden_server.accept().await {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                    .await;
            }
        });

        let mock_proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mock_proxy_addr = mock_proxy.local_addr().unwrap();
        let proxy_hits = Arc::new(AtomicU64::new(0));
        let hits_bg = Arc::clone(&proxy_hits);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = mock_proxy.accept().await {
                hits_bg.fetch_add(1, Ordering::Relaxed);
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nvia-proxy")
                    .await;
            }
        });

        // Default PROXY_MEDIA=false -> direct 200 skips proxy completely (proxy_hits == 0)
        let mut env_default = HashMap::new();
        env_default.insert("PROXY_URL", format!("http://{mock_proxy_addr}"));
        let cfg_default = Config::from_env_vars_checked(|k| env_default.get(k).cloned()).unwrap();
        let janda_default = JandaPress::new_with_proxy_no_proxy(&cfg_default, None);

        let direct_resp = janda_default
            .send_direct_with_proxy_fallback(|c| c.get(format!("http://{ok_addr}/1.webp")))
            .await
            .unwrap();
        assert_eq!(direct_resp.text().await.unwrap(), "direct");
        assert_eq!(proxy_hits.load(Ordering::Relaxed), 0);

        // Direct 403 -> seamlessly falls back to proxy (proxy_hits == 1)
        let proxied_resp = janda_default
            .send_direct_with_proxy_fallback(|c| c.get(format!("http://{forbidden_addr}/1.webp")))
            .await
            .unwrap();
        assert_eq!(proxied_resp.text().await.unwrap(), "via-proxy");
        assert_eq!(proxy_hits.load(Ordering::Relaxed), 1);

        // Opt-in PROXY_MEDIA=true -> hits proxy first (proxy_hits == 2)
        let mut env_forced = HashMap::new();
        env_forced.insert("PROXY_URL", format!("http://{mock_proxy_addr}"));
        env_forced.insert("PROXY_MEDIA", "true".to_owned());
        let cfg_forced = Config::from_env_vars_checked(|k| env_forced.get(k).cloned()).unwrap();
        let janda_forced = JandaPress::new_with_proxy_no_proxy(&cfg_forced, None);

        let forced_resp = janda_forced
            .send_direct_with_proxy_fallback(|c| c.get(format!("http://{ok_addr}/1.webp")))
            .await
            .unwrap();
        assert_eq!(forced_resp.text().await.unwrap(), "via-proxy");
        assert_eq!(proxy_hits.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn test_all_scraper_selectors_valid() {
        assert!(asmhentai::selectors_valid());
        assert!(ehentai::selectors_valid());
        assert!(hentai2read::selectors_valid());
        assert!(hentaifox::selectors_valid());
        assert!(pururin::selectors_valid());
        assert!(simply_hentai::NEXT_DATA_SEL.is_some());
        assert!(threehentai::selectors_valid());
    }

    #[tokio::test]
    async fn test_threehentai_search_parses_real_id_without_domain_digit() {
        let trimmed_html = r#"<div class="doujin-col"><div class="doujin flag flag-jpn"><a href="https://3hentai.net/d/809790" class="cover"><img class="lazy" data-src="https://s1.3hentai.net/d2532773/thumb.jpg" /><div class="title">[ちーまろん] 生徒会にも穴はある！</div></a></div><div class="doujin"><a href="/d/608979" class="cover"><div class="title">Relative Link Sample</div></a></div></div>"#;
        let doc = scraper::Html::parse_document(trimmed_html);
        let parsed = threehentai::parse_search_document(&doc);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, 809790);
        assert_eq!(parsed[0].title, "[ちーまろん] 生徒会にも穴はある！");
        assert_eq!(parsed[1].id, 608979);

        let janda = get_test_janda();
        let search_val = threehentai::scrape_search(&janda, "uniform", 2, "recent")
            .await
            .expect("3hentai search uniform page 2 failed");
        let first_id = search_val["data"][0]["id"].as_i64().unwrap_or(0);
        assert!(first_id > 0 && first_id < 3_000_000);
        let gallery_val = threehentai::scrape_get(&janda, &first_id.to_string())
            .await
            .expect("3hentai get from search id failed");
        assert_eq!(gallery_val["success"], true);
        assert_eq!(gallery_val["data"]["id"], first_id);
    }

    #[tokio::test]
    async fn test_optional_jandapress_auth_and_openapi_spec() {
        use crate::routes::doc;
        use std::collections::HashMap;
        use tokio::net::TcpListener;

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("build test HTTP client");

        // 1. Default unset / whitespace JANDAPRESS_AUTH => None, ENABLE_DEBUG_LOG => false
        let empty_cfg = Config::from_env_vars_checked(|_| None).expect("default config");
        assert!(empty_cfg.jandapress_auth.is_none());
        assert!(!empty_cfg.enable_debug_log);

        for (raw, expected) in [
            ("false", false),
            ("true", true),
            ("TRUE", true),
            ("1", true),
            ("0", false),
        ] {
            let mut dbg_env = HashMap::new();
            dbg_env.insert("ENABLE_DEBUG_LOG", raw.to_owned());
            let cfg = Config::from_env_vars_checked(|k| dbg_env.get(k).cloned())
                .expect("debug log config");
            assert_eq!(cfg.enable_debug_log, expected, "ENABLE_DEBUG_LOG={raw}");
        }

        let mut blank = HashMap::new();
        blank.insert("JANDAPRESS_AUTH", "   ".to_owned());
        let blank_cfg =
            Config::from_env_vars_checked(|k| blank.get(k).cloned()).expect("blank auth config");
        assert!(blank_cfg.jandapress_auth.is_none());

        let no_auth_janda = JandaPress::new(&empty_cfg);
        let no_auth_listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind no-auth test listener");
        let no_auth_addr = no_auth_listener.local_addr().expect("no-auth local addr");
        let no_auth_app = crate::build_app(no_auth_janda, true);
        let no_auth_server = tokio::spawn(async move {
            if let Err(err) = axum::serve(no_auth_listener, no_auth_app).await {
                tracing::warn!("no-auth test server error: {err}");
            }
        });
        let no_auth_base = format!("http://{no_auth_addr}");

        assert_eq!(
            client
                .post(format!("{no_auth_base}/graphql"))
                .json(&serde_json::json!({ "query": "{ __typename }" }))
                .send()
                .await
                .expect("no-auth graphql POST")
                .status(),
            200
        );
        assert_ne!(
            client
                .get(format!("{no_auth_base}/nhentai/get?book=577774"))
                .send()
                .await
                .expect("no-auth nhentai get")
                .status(),
            401
        );
        no_auth_server.abort();

        // 2. Auth enabled => secret retained, redacted in Debug, enforced on production build_app router
        let secret = "jandapress";
        let mut auth_env = HashMap::new();
        auth_env.insert("JANDAPRESS_AUTH", secret.to_owned());
        let auth_cfg =
            Config::from_env_vars_checked(|k| auth_env.get(k).cloned()).expect("auth config");
        assert_eq!(auth_cfg.jandapress_auth.as_deref(), Some(secret));
        let dbg = format!("{:?}", auth_cfg);
        assert!(dbg.contains("jandapress_auth: Some(\"***\")"));
        assert!(!dbg.contains(&format!("jandapress_auth: Some(\"{secret}\")")));

        let auth_janda = JandaPress::new(&auth_cfg);
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind auth test listener");
        let addr = listener.local_addr().expect("auth local addr");
        let app = crate::build_app(auth_janda, true);
        let server = tokio::spawn(async move {
            if let Err(err) = axum::serve(listener, app).await {
                tracing::warn!("auth test server error: {err}");
            }
        });
        let base = format!("http://{addr}");

        // Public routes remain accessible without auth
        for (path, expected_status) in [
            ("/", 200u16),
            ("/metrics", 200),
            ("/doc", 200),
            ("/playground", 200),
            ("/g/577774", 301),
            ("/p/47226", 301),
            ("/h/59026", 301),
            ("/a/308830", 301),
        ] {
            let res = client
                .get(format!("{base}{path}"))
                .send()
                .await
                .expect("public route request");
            assert_eq!(
                res.status().as_u16(),
                expected_status,
                "public route {path} should stay open"
            );
            if path == "/playground" {
                let html = res.text().await.expect("playground html");
                assert!(html.contains("jp-config-form"));
                assert!(html.contains("jp-base-url"));
                assert!(html.contains("jp-auth-key"));
                assert!(html.contains("targetOrigin"));
                assert!(!html.contains("startsWith(savedUrl)"));
            }
        }

        // Real Hitomi media proxy path bypasses auth and streams real image bytes
        let img_res = client
            .get(format!("{base}/hitomi/image/4381173/1.webp"))
            .send()
            .await
            .expect("hitomi image proxy request");
        assert_eq!(img_res.status(), 200);
        assert!(
            img_res
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|ct| ct.starts_with("image/"))
        );
        let img_bytes = img_res.bytes().await.expect("hitomi image bytes");
        assert!(img_bytes.len() > 100);

        // Protected routes reject missing auth, wrong key, ?key=<secret>, and duplicate query smuggling
        for url in [
            format!("{base}/nhentai/get?book=577774"),
            format!("{base}/pururin/get?book=47226"),
            format!("{base}/nhentai/search?key={secret}"),
            format!(
                "{base}/nhentai/search?key=maid&jandapress_auth=wrong&jandapress_auth={secret}"
            ),
        ] {
            let res = client
                .get(&url)
                .send()
                .await
                .expect("unauthenticated protected request");
            assert_eq!(res.status(), 401, "expected 401 for {url}");
            assert!(res.headers().contains_key("www-authenticate"));
            assert_eq!(
                res.headers()
                    .get("referrer-policy")
                    .and_then(|v| v.to_str().ok()),
                Some("no-referrer")
            );
        }

        let bad_hdr = client
            .get(format!("{base}/nhentai/get?book=577774"))
            .header("Authorization", "Bearer wrong")
            .send()
            .await
            .expect("bad bearer request");
        assert_eq!(bad_hdr.status(), 401);

        // CORS preflight bypasses auth
        let opt_res = client
            .request(reqwest::Method::OPTIONS, format!("{base}/nhentai/get"))
            .header("Origin", "https://example.com")
            .header("Access-Control-Request-Method", "GET")
            .send()
            .await
            .expect("CORS preflight request");
        assert_ne!(opt_res.status(), 401);

        // First valid Bearer request returns real 200 payload & bypasses rate limiting
        let bearer_ok = client
            .get(format!("{base}/pururin/get?book=47226"))
            .header("Authorization", format!("bearer {secret}"))
            .send()
            .await
            .expect("bearer auth request");
        assert_eq!(bearer_ok.status(), 200);
        assert!(bearer_ok.headers().get("x-ratelimit-remaining").is_none());
        let pururin_json: serde_json::Value = bearer_ok.json().await.expect("pururin json");
        assert_eq!(pururin_json["success"], true);
        assert_eq!(pururin_json["data"]["id"], 47226);

        let x_api_ok = client
            .get(format!("{base}/3hentai/get?book=608979"))
            .header("X-API-Key", secret)
            .send()
            .await
            .expect("x-api-key auth request");
        assert_eq!(x_api_ok.status(), 200);
        let three_json: serde_json::Value = x_api_ok.json().await.expect("3hentai json");
        assert_eq!(three_json["success"], true);
        assert_eq!(three_json["data"]["id"], 608979);

        // Query param auth combined with real search ?key=maid passes & returns real results + Referrer-Policy
        let query_ok = client
            .get(format!(
                "{base}/pururin/search?key=maid&jandapress_auth={secret}"
            ))
            .send()
            .await
            .expect("query auth search request");
        assert_eq!(query_ok.status(), 200);
        assert_eq!(
            query_ok
                .headers()
                .get("referrer-policy")
                .and_then(|v| v.to_str().ok()),
            Some("no-referrer")
        );
        let search_json: serde_json::Value = query_ok.json().await.expect("pururin search json");
        assert_eq!(search_json["success"], true);
        assert!(
            search_json["data"]
                .as_array()
                .is_some_and(|arr| !arr.is_empty())
        );

        // GraphQL GET, POST & CORS preflight protection
        let gql_opt = client
            .request(reqwest::Method::OPTIONS, format!("{base}/graphql"))
            .header("Origin", "https://example.com")
            .header("Access-Control-Request-Method", "POST")
            .send()
            .await
            .expect("CORS preflight graphql");
        assert_ne!(gql_opt.status(), 401);
        assert!(
            gql_opt
                .headers()
                .contains_key("access-control-allow-origin")
        );

        assert_eq!(
            client
                .get(format!("{base}/graphql?query={{__typename}}"))
                .send()
                .await
                .expect("unauth graphql GET")
                .status(),
            401
        );
        assert_eq!(
            client
                .post(format!("{base}/graphql"))
                .json(&serde_json::json!({ "query": "{ __typename }" }))
                .send()
                .await
                .expect("unauth graphql POST")
                .status(),
            401
        );
        let gql_query_ok = client
            .get(format!(
                "{base}/graphql?query={{__typename}}&jandapress_auth={secret}"
            ))
            .send()
            .await
            .expect("query auth graphql GET");
        assert_eq!(gql_query_ok.status(), 200);
        assert_eq!(
            gql_query_ok
                .headers()
                .get("referrer-policy")
                .and_then(|v| v.to_str().ok()),
            Some("no-referrer")
        );
        assert_eq!(
            client
                .post(format!("{base}/graphql"))
                .header("Authorization", format!("Bearer {secret}"))
                .json(&serde_json::json!({ "query": "{ __typename }" }))
                .send()
                .await
                .expect("bearer graphql POST")
                .status(),
            200
        );
        assert_eq!(
            client
                .post(format!("{base}/graphql"))
                .header("X-API-Key", secret)
                .json(&serde_json::json!({ "query": "{ __typename }" }))
                .send()
                .await
                .expect("x-api-key graphql POST")
                .status(),
            200
        );

        // 3. OpenAPI spec parity check
        let spec = doc::doc_handler().await.0;
        let servers = spec["servers"].as_array().expect("servers array");
        assert!(servers.iter().any(|s| s["url"] == "{baseUrl}"));
        let schemes = &spec["components"]["securitySchemes"];
        assert!(schemes["bearerAuth"].is_object());
        assert!(schemes["apiKeyHeader"].is_object());
        assert!(schemes["apiKeyQuery"].is_object());
        for pub_path in [
            "/",
            "/hitomi/image/{book}/{file}",
            "/g/{id}",
            "/p/{id}",
            "/h/{id}",
            "/a/{id}",
            "/doc",
            "/playground",
        ] {
            assert_eq!(
                spec["paths"][pub_path]["get"]["security"],
                serde_json::json!([]),
                "{pub_path} should declare empty security"
            );
        }
        assert_eq!(
            spec["paths"]["/nhentai/get"]["get"]["security"]
                .as_array()
                .expect("nhentai get security")
                .len(),
            3
        );
        assert_eq!(
            spec["paths"]["/graphql"]["post"]["security"]
                .as_array()
                .expect("graphql post security")
                .len(),
            3
        );
        assert_eq!(
            spec["paths"]["/ehentai/get"]["get"]["security"]
                .as_array()
                .expect("ehentai get security")
                .len(),
            3
        );
        assert_eq!(
            spec["paths"]["/ehentai/popular"]["get"]["security"]
                .as_array()
                .expect("ehentai popular security")
                .len(),
            3
        );
        assert_eq!(
            spec["paths"]["/ehentai/image/{gid}/{key}/{page}"]["get"]["security"],
            serde_json::json!([]),
            "ehentai image proxy should declare empty security"
        );
        assert_eq!(
            spec["paths"]["/exhentai/popular"]["get"]["security"]
                .as_array()
                .expect("exhentai popular security")
                .len(),
            3
        );
        assert_eq!(
            spec["paths"]["/exhentai/image/{gid}/{key}/{page}"]["get"]["security"],
            serde_json::json!([]),
            "exhentai image proxy should declare empty security"
        );

        server.abort();
    }

    #[test]
    fn test_ehentai_parse_ref_and_real_upstream_fixtures() {
        assert_eq!(
            ehentai::extract_nl_token(
                r##"<a id="loadfail" href="#" onclick="return nl('53052-499479')">Click here</a>"##
            ),
            Some("53052-499479".to_string())
        );
        assert_eq!(
            ehentai::extract_nl_token(r#"onclick="return nl('invalid&evil=1')""#),
            None
        );

        assert_eq!(
            ehentai::parse_gallery_ref("4428097/08ede7dde7"),
            Some((4428097, "08ede7dde7".to_string()))
        );
        assert_eq!(
            ehentai::parse_gallery_ref("https://e-hentai.org/g/4428097/08EDE7DDE7/"),
            Some((4428097, "08ede7dde7".to_string()))
        );
        assert_eq!(
            ehentai::parse_gallery_ref("https://exhentai.org/g/4428097/08ede7dde7/"),
            Some((4428097, "08ede7dde7".to_string()))
        );
        assert_eq!(ehentai::parse_gallery_ref("4428103"), None);
        assert_eq!(ehentai::parse_gallery_ref("4428103/short"), None);

        // Category bitmask mapping (exclusion bitmask)
        assert_eq!(ehentai::parse_category_mask("doujinshi").unwrap(), 1021);
        assert_eq!(
            ehentai::parse_category_mask("doujinshi,manga").unwrap(),
            1017
        );
        assert!(ehentai::parse_category_mask("unknown-cat").is_err());

        // Language modifier filtering (must not return "text cleaned" / "speechless")
        let mod_tags = vec![
            "language:text cleaned".to_string(),
            "language:speechless".to_string(),
            "language:english".to_string(),
            "artist:momomimi".to_string(),
        ];
        let parsed_tags = ehentai::parse_gdata_tags(&mod_tags);
        assert_eq!(parsed_tags.language, "english");
        assert_eq!(parsed_tags.artist, vec!["momomimi"]);

        let only_mod_tags = vec!["language:text cleaned".to_string()];
        assert_eq!(
            ehentai::parse_gdata_tags(&only_mod_tags).language,
            "japanese"
        );

        // SSRF allowlist checks
        assert!(ehentai::is_allowed_ehentai_image_url(
            "https://mrvxzmk.wbbbeltryffp.hath.network:1024/h/abc/file.webp"
        ));
        assert!(ehentai::is_allowed_ehentai_image_url(
            "https://ehgt.org/w/02/901/29814-hgauxdg4.webp"
        ));
        assert!(!ehentai::is_allowed_ehentai_image_url(
            "http://127.0.0.1/secret"
        ));
        assert!(!ehentai::is_allowed_ehentai_image_url(
            "http://localhost:3000/metrics"
        ));
        assert!(!ehentai::is_allowed_ehentai_image_url(
            "https://hath.network.evil.com/x.webp"
        ));
        assert!(!ehentai::is_allowed_ehentai_image_url(
            "https://user:pass@ehgt.org/x.webp"
        ));
        assert!(!ehentai::is_allowed_ehentai_image_url("file:///etc/passwd"));

        // EXHENTAI_COOKIE redaction in Config::Debug
        let cfg = Config::from_env_vars_checked(|k| match k {
            "EXHENTAI_COOKIE" => {
                Some("ipb_member_id=12345; ipb_pass_hash=secret_hash_val".to_string())
            }
            _ => None,
        })
        .expect("config with exhentai cookie");
        let dbg = format!("{cfg:?}");
        assert!(dbg.contains("exhentai_cookie: Some(\"***\")"));
        assert!(!dbg.contains("secret_hash_val"));
        assert_eq!(cfg.exhentai_max_auto_viewer_pages, 10);

        let cfg_pages = Config::from_env_vars_checked(|k| match k {
            "EXHENTAI_MAX_AUTO_VIEWER_PAGES" => Some("3".to_string()),
            _ => None,
        })
        .expect("valid EXHENTAI_MAX_AUTO_VIEWER_PAGES");
        assert_eq!(cfg_pages.exhentai_max_auto_viewer_pages, 3);
        assert!(
            Config::from_env_vars_checked(|k| match k {
                "EXHENTAI_MAX_AUTO_VIEWER_PAGES" => Some("0".to_string()),
                _ => None,
            })
            .is_err()
        );
        assert!(
            Config::from_env_vars_checked(|k| match k {
                "EXHENTAI_MAX_AUTO_VIEWER_PAGES" => Some("abc".to_string()),
                _ => None,
            })
            .is_err()
        );
        assert_eq!(
            ehentai::build_image_proxy_url(
                "https://api.example.com",
                true,
                4428097,
                "1b90f18987",
                1
            ),
            "https://api.example.com/exhentai/image/4428097/1b90f18987/1"
        );

        let cfg_pages = Config::from_env_vars_checked(|k| match k {
            "EXHENTAI_MAX_AUTO_VIEWER_PAGES" => Some("3".to_string()),
            _ => None,
        })
        .expect("valid EXHENTAI_MAX_AUTO_VIEWER_PAGES");
        assert_eq!(cfg_pages.exhentai_max_auto_viewer_pages, 3);
        assert!(
            Config::from_env_vars_checked(|k| match k {
                "EXHENTAI_MAX_AUTO_VIEWER_PAGES" => Some("0".to_string()),
                _ => None,
            })
            .is_err()
        );
        assert!(
            Config::from_env_vars_checked(|k| match k {
                "EXHENTAI_MAX_AUTO_VIEWER_PAGES" => Some("abc".to_string()),
                _ => None,
            })
            .is_err()
        );
        assert_eq!(
            ehentai::build_image_proxy_url(
                "https://api.example.com",
                true,
                4428097,
                "1b90f18987",
                1
            ),
            "https://api.example.com/exhentai/image/4428097/1b90f18987/1"
        );

        // Real trimmed search row captured from https://e-hentai.org/?f_search=futanari
        let search_html = r#"<table class="itg gltc"><tr><th></th><th>Published</th><th>Title</th><th class="glhide">Uploader</th></tr><tr><td class="gl1c glcat"><div class="cn ct2">Doujinshi</div></td><td class="gl2c"><div class="glthumb" id="it4428097"><div><img src="https://ehgt.org/w/02/901/29814-hgauxdg4.webp" /></div></div><div><div id="posted_4428097">2026-12-24 12:11</div></div></td><td class="gl3c glname"><a href="https://e-hentai.org/g/4428097/08ede7dde7/"><div class="glink">[桃耳 / もも みみ] 入れ替わりの呪い、イリアナ編  VOL.2 【 完成版 】</div><div><div class="gt" title="language:text cleaned">text cleaned</div><div class="gt" title="artist:momomimi">momomimi</div><div class="gt" title="female:futanari">f:futanari</div></div></a></td><td class="gl4c glhide"><div><a href="https://e-hentai.org/uploader/ninetydollardoujin">ninetydollardoujin</a></div><div>13 pages</div></td></tr></table><a id="dnext" href="https://e-hentai.org/?f_search=futanari&amp;next=4427410">Next</a>"#;
        let doc = scraper::Html::parse_document(search_html);
        let (items, next_cursor) = ehentai::parse_search_document(&doc);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, 4428097);
        assert_eq!(items[0].token, "08ede7dde7");
        assert_eq!(items[0].book, "4428097/08ede7dde7");
        assert_eq!(items[0].category, "Doujinshi");
        assert_eq!(items[0].uploader, "ninetydollardoujin");
        assert_eq!(items[0].num_pages, 13);
        assert_eq!(items[0].posted, "2026-12-24 12:11");
        assert!(items[0].tags.contains(&"female:futanari".to_string()));
        assert_eq!(next_cursor.as_deref(), Some("4427410"));

        // Real gdata JSON captured from https://api.e-hentai.org/api.php
        let gdata_ok = r#"{"gmetadata":[{"gid":4428097,"token":"08ede7dde7","title":"[桃耳 / もも みみ] 入れ替わりの呪い、イリアナ編  VOL.2 【 完成版 】","title_jpn":"[桃耳 / もも みみ] 入れ替わりの呪い、イリアナ編  VOL.2 【 完成版 】","category":"Doujinshi","thumb":"https://ehgt.org/w/02/901/29814-hgauxdg4.webp","uploader":"ninetydollardoujin","posted":"1798114307","filecount":"13","filesize":71488931,"expunged":false,"rating":"2.50","torrentcount":"0","torrents":[],"tags":["language:text cleaned","artist:momomimi","male:goblin","female:futanari"]}]}"#;
        let parsed_ok: ehentai::GdataResponse = serde_json::from_str(gdata_ok).unwrap();
        assert_eq!(parsed_ok.gmetadata.len(), 1);
        assert_eq!(parsed_ok.gmetadata[0].filecount.as_deref(), Some("13"));
        assert_eq!(parsed_ok.gmetadata[0].error, None);

        // Real bad-token response captured from https://api.e-hentai.org/api.php
        let gdata_err =
            r#"{"gmetadata":[{"gid":4428103,"error":"Key missing, or incorrect key provided."}]}"#;
        let parsed_err: ehentai::GdataResponse = serde_json::from_str(gdata_err).unwrap();
        assert_eq!(
            parsed_err.gmetadata[0].error.as_deref(),
            Some("Key missing, or incorrect key provided.")
        );

        // Real viewer link captured from https://e-hentai.org/g/4428097/08ede7dde7/
        let gallery_html = r#"<a href="https://e-hentai.org/s/1b90f18987/4428097-1"><div>Page 1</div></a><a href="https://e-hentai.org/s/259ada25fd/4428103-1"><div>Other gallery</div></a>"#;
        let gdoc = scraper::Html::parse_document(gallery_html);
        let pages = ehentai::parse_gallery_pages(&gdoc, 4428097, "https://api.example.com");
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].page, 1);
        assert_eq!(pages[0].key, "1b90f18987");
        assert_eq!(
            pages[0].image_url,
            "https://api.example.com/ehentai/image/4428097/1b90f18987/1"
        );
    }

    #[tokio::test]
    async fn test_ehentai_live_get_search_random() {
        let janda = get_test_janda();
        // /exhentai without EXHENTAI_COOKIE must fail cleanly with ValidationError
        let ex_err = ehentai::scrape_popular(&janda, true).await;
        if janda.exhentai_cookie.is_none() {
            assert!(matches!(
                ex_err,
                Err(crate::error::AppError::ValidationError { .. })
            ));
        }

        match ehentai::scrape_search(&janda, "elf", None, Some(1021), Some(4), false).await {
            Ok(val) => {
                assert_eq!(val["success"], true);
                let items = val["data"].as_array().unwrap();
                assert!(!items.is_empty());
                let first_book = items[0]["book"].as_str().unwrap();
                let next_cursor = val["next_cursor"].as_str();
                if let Some(cursor) = next_cursor {
                    let page2 = ehentai::scrape_search(
                        &janda,
                        "elf",
                        Some(cursor),
                        Some(1021),
                        Some(4),
                        false,
                    )
                    .await;
                    assert!(page2.is_ok(), "cursor search failed: {:?}", page2.err());
                }
                let got = ehentai::scrape_get(&janda, first_book, 0, false, false, "").await;
                assert!(got.is_ok(), "ehentai get failed: {:?}", got.err());
                let got_val = got.unwrap();
                assert_eq!(got_val["success"], true);
                assert!(!got_val["data"]["pages"].as_array().unwrap().is_empty());
                assert!(
                    got_val["data"]["pages"][0]["image_url"]
                        .as_str()
                        .unwrap()
                        .starts_with("/ehentai/image/")
                );
            }
            Err(e) => {
                println!("E-Hentai live search skipped/blocked: {:?}", e);
            }
        }

        if let Ok(pop_val) = ehentai::scrape_popular(&janda, false).await {
            assert_eq!(pop_val["success"], true);
            assert!(!pop_val["data"].as_array().unwrap().is_empty());
        }

        if let Ok(rand_val) = ehentai::scrape_random(&janda, false, "").await {
            assert_eq!(rand_val["success"], true);
            assert!(rand_val["data"]["id"].as_u64().unwrap() > 0);
        }

        // Verify Cookie: nw=1 pagination fix on real multi-page gallery (>20 pages)
        if let Ok(p1_val) =
            ehentai::scrape_get(&janda, "4428103/38053991c6", 1, false, false, "").await
        {
            assert_eq!(p1_val["data"]["pages"][0]["page"], 21);
            assert!(p1_val["data"]["total_viewer_pages"].as_u64().unwrap() > 1);
            assert_eq!(p1_val["data"]["has_more"], true);
        }

        // Verify on-demand single-page H@H image proxy streams real image bytes
        if let Ok(img_resp) =
            ehentai::proxy_image(&janda, "4428097", "1b90f18987", "1", false).await
        {
            assert_eq!(img_resp.status(), axum::http::StatusCode::OK);
            let ct = img_resp
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            assert!(ct.starts_with("image/"), "unexpected content-type: {ct}");
        }
    }

    #[tokio::test]
    async fn test_opt_in_rate_limit_and_auth_bypass() {
        // 1. Defaults: rate limit disabled, max=50, window=900s
        let default_cfg = Config::from_env_vars_checked(|_| None).expect("default config");
        assert!(!default_cfg.rate_limit_enabled);
        assert_eq!(default_cfg.rate_limit_max, 50);
        assert_eq!(default_cfg.rate_limit_window_secs, 900);
        assert!(!default_cfg.allow_untrusted_proxy_headers);

        assert!(
            Config::from_env_vars_checked(|k| match k {
                "RATE_LIMIT_MAX" => Some("0".to_string()),
                _ => None,
            })
            .is_err()
        );
        assert!(
            Config::from_env_vars_checked(|k| match k {
                "RATE_LIMIT_WINDOW_SECS" => Some("abc".to_string()),
                _ => None,
            })
            .is_err()
        );

        let client = reqwest::Client::new();

        // 2. Disabled by default: >50 requests succeed without 429 or x-ratelimit-limit
        let app_default = crate::build_app(JandaPress::new(&default_cfg), false);
        let listener_def = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr_def = listener_def.local_addr().unwrap();
        let srv_def = tokio::spawn(async move {
            let _ = axum::serve(listener_def, app_default).await;
        });
        for _ in 0..55 {
            let resp = client
                .get(format!("http://{addr_def}/ehentai/get?book=4428103"))
                .send()
                .await
                .unwrap();
            assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
            assert!(resp.headers().get("x-ratelimit-limit").is_none());
        }
        srv_def.abort();

        // 3. Opt-in enabled (max=2): unauthenticated hits 429 on #3
        let rl_cfg = Config::from_env_vars_checked(|k| match k {
            "RATE_LIMIT_ENABLED" => Some("true".to_string()),
            "RATE_LIMIT_MAX" => Some("2".to_string()),
            "RATE_LIMIT_WINDOW_SECS" => Some("60".to_string()),
            _ => None,
        })
        .expect("rate limit config");
        let app_rl = crate::build_app(JandaPress::new(&rl_cfg), false);
        let listener_rl = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr_rl = listener_rl.local_addr().unwrap();
        let srv_rl = tokio::spawn(async move {
            let _ = axum::serve(listener_rl, app_rl).await;
        });
        for i in 1..=3 {
            let resp = client
                .get(format!("http://{addr_rl}/ehentai/get?book=4428103"))
                .send()
                .await
                .unwrap();
            if i <= 2 {
                assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
                assert_eq!(
                    resp.headers()
                        .get("x-ratelimit-limit")
                        .and_then(|v| v.to_str().ok()),
                    Some("2")
                );
            } else {
                assert_eq!(resp.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);
            }
        }
        srv_rl.abort();

        // 4. Authenticated requests bypass rate limiting even when RATE_LIMIT_ENABLED=true
        let auth_rl_cfg = Config::from_env_vars_checked(|k| match k {
            "RATE_LIMIT_ENABLED" => Some("true".to_string()),
            "RATE_LIMIT_MAX" => Some("1".to_string()),
            "JANDAPRESS_AUTH" => Some("rl_bypass_test_key".to_string()),
            _ => None,
        })
        .expect("auth + rate limit config");
        let app_auth = crate::build_app(JandaPress::new(&auth_rl_cfg), false);
        let listener_auth = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr_auth = listener_auth.local_addr().unwrap();
        let srv_auth = tokio::spawn(async move {
            let _ = axum::serve(listener_auth, app_auth).await;
        });
        for _ in 0..4 {
            let resp = client
                .get(format!("http://{addr_auth}/ehentai/get?book=4428103"))
                .header("Authorization", "Bearer rl_bypass_test_key")
                .send()
                .await
                .unwrap();
            assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);
            assert!(resp.headers().get("x-ratelimit-limit").is_none());
        }
        srv_auth.abort();
    }
}
