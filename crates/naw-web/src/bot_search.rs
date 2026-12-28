//! Public article search for private chats and ephemeral replies.
use std::time::Duration;

use naw_bots::Platform;
use naw_core::state::AppState;

use crate::{api, bots, pages, resolve};

pub(crate) struct Reply {
    pub body: String,
    pub links: Vec<(String, String)>,
}

fn excerpt(text: &str, max: usize) -> String {
    let clean = text.replace(['\u{e000}', '\u{e001}'], "");
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = clean.chars();
    let mut out: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

fn absolute(origin: &str, wiki: &resolve::WikiRef, lang: &str, path: &str) -> String {
    let link = wiki.link_for(lang, path);
    if link.starts_with('/') {
        format!("{origin}{link}")
    } else {
        link
    }
}

pub(crate) async fn search(
    state: &AppState,
    wiki: Option<&resolve::WikiRef>,
    origin: &str,
    lang: &str,
    raw: &str,
    platform: Platform,
) -> Reply {
    let plain = |key| Reply {
        body: bots::text(state, lang, key, &[], platform),
        links: vec![],
    };
    let Some(wiki) = wiki else {
        return plain("failed");
    };
    let query = raw.trim();
    if query.is_empty() || query.chars().count() > naw_core::search::QUERY_MAX {
        return plain("search_usage");
    }
    let disabled = resolve::disabled_languages(&wiki.settings);
    let locale = if disabled.iter().any(|l| l == lang) {
        &wiki.default_locale
    } else {
        lang
    };
    let all = absolute(
        origin,
        wiki,
        locale,
        &format!("/search?q={}", pages::urlencode(query)),
    );
    let mut reply = Reply {
        body: String::new(),
        links: Vec::new(),
    };
    // Leave room for readers and finish before Discord's interaction deadline.
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let Ok(_slot) = SLOTS.try_acquire() else {
        return plain("search_busy");
    };
    let lookup = api::article_hits(&state.db, wiki.id, query, locale, false, 3, 0);
    match tokio::time::timeout(Duration::from_millis(1200), lookup).await {
        Ok(Ok(hits)) if hits.is_empty() => {
            reply.body = bots::text(state, lang, "search_empty", &[("query", query)], platform)
        }
        Ok(Ok(hits)) => {
            for (i, hit) in hits.into_iter().enumerate() {
                let title = excerpt(&hit.title, 55);
                let snippet = excerpt(&hit.snippet, 135);
                let number = (i + 1).to_string();
                if i > 0 {
                    reply.body.push_str("\n\n");
                }
                reply.body.push_str(&bots::text(
                    state,
                    lang,
                    "search_hit",
                    &[
                        ("number", &number),
                        ("title", &title),
                        ("snippet", &snippet),
                    ],
                    platform,
                ));
                let link = absolute(
                    origin,
                    wiki,
                    locale,
                    &format!("/{}", pages::urlencode(&hit.slug)),
                );
                reply
                    .links
                    .push((format!("{number} · {}", excerpt(&hit.title, 30)), link));
            }
        }
        _ => reply.body = plain("search_busy").body,
    }
    if all.len() <= 512 {
        reply
            .links
            .push((bots::label(state, lang, "search_more"), all));
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excerpts_keep_words_without_headline_markers() {
        assert_eq!(excerpt("  One\n\u{e000}two\u{e001} ", 12), "One two");
        assert_eq!(excerpt("Привет", 3), "При…");
    }

    #[test]
    fn result_links_follow_the_wiki_language_routing() {
        let mut wiki = resolve::WikiRef {
            id: uuid::Uuid::new_v4(),
            slug: "wiki".into(),
            domain: Some("wiki.test".into()),
            name: "Test".into(),
            default_locale: "en".into(),
            settings: serde_json::json!({}),
            is_default: true,
        };
        let base = "https://wiki.test";
        assert_eq!(
            absolute(base, &wiki, "en", "/filian"),
            "https://wiki.test/filian"
        );
        assert_eq!(
            absolute(base, &wiki, "ru", "/filian"),
            "https://wiki.test/ru/filian"
        );
        wiki.settings = serde_json::json!({"languages":{"urls":"subdomain"}});
        assert_eq!(
            absolute(base, &wiki, "ru", "/filian"),
            "https://ru.wiki.test/filian"
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn bots_search_only_published_articles_in_the_selected_wiki_and_language(
        db: sqlx::PgPool,
    ) {
        let id = uuid::Uuid::new_v4();
        let other = uuid::Uuid::new_v4();
        sqlx::query(
            "INSERT INTO wikis(id,slug,name) VALUES($1,'test','Test'),($2,'other','Other')",
        )
        .bind(id)
        .bind(other)
        .execute(&db)
        .await
        .expect("search fixture");
        for (wiki, slug, lang) in [
            (id, "live", "en"),
            (id, "gone", "en"),
            (id, "pending", "en"),
            (id, "translated", "ru"),
            (other, "outside", "en"),
        ] {
            let page = uuid::Uuid::new_v4();
            sqlx::query("INSERT INTO pages(id,wiki_id,namespace,slug,title,locale) VALUES($1,$2,'main',$3,'Filian',$4)")
                .bind(page).bind(wiki).bind(slug).bind(lang).execute(&db).await.expect("search fixture");
            if slug == "pending" {
                continue;
            }
            let rev = uuid::Uuid::new_v4();
            sqlx::query(
                "INSERT INTO revisions(id,page_id,body_md,content_hash) VALUES($1,$2,'hello','x')",
            )
            .bind(rev)
            .bind(page)
            .execute(&db)
            .await
            .expect("search fixture");
            sqlx::query("UPDATE pages SET current_revision_id=$1, deleted_at=CASE WHEN slug='gone' THEN now() END WHERE id=$2")
                .bind(rev).bind(page).execute(&db).await.expect("search fixture");
        }
        let hits = api::article_hits(&db, id, "Filian", "en", false, 3, 0)
            .await
            .expect("search fixture");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].slug, "live");
    }
}
