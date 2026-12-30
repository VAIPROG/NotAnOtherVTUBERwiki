//! Share only concurrent reads of the same cacheable, expanded fragment.
//! The renderer version is constant for this process. No lock spans an await.
use naw_core::error::AppError;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, Weak};
use tokio::sync::OnceCell;
use uuid::Uuid;

type Key = (Uuid, Vec<u8>);
static ACTIVE: LazyLock<Mutex<HashMap<Key, Weak<Flight>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) struct Flight {
    key: Key,
    html: OnceCell<Arc<String>>,
}

impl Drop for Flight {
    fn drop(&mut self) {
        let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        // A new reader may already have replaced the expired weak reference.
        if active
            .get(&self.key)
            .is_some_and(|w| std::ptr::eq(w.as_ptr(), self))
        {
            active.remove(&self.key);
        }
    }
}

impl Flight {
    pub(super) fn join(wiki_id: Uuid, text: &str) -> Arc<Self> {
        let key = (wiki_id, naw_markdown::content_hash(text));
        let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = active.get(&key).and_then(Weak::upgrade) {
            return existing;
        }
        let flight = Arc::new(Self {
            key: key.clone(),
            html: OnceCell::new(),
        });
        active.insert(key, Arc::downgrade(&flight));
        flight
    }

    pub(super) async fn read(
        self: Arc<Self>,
        db: &sqlx::PgPool,
        text: String,
    ) -> Result<(String, Option<u64>), AppError> {
        let mut elapsed = None;
        // Cancellation or failure lets the next waiter initialize the cell.
        let html = self.html.get_or_try_init(|| async {
            let wiki_id = self.key.0;
            let key = &self.key.1;
            if let Some(row) = sqlx::query!(
            "SELECT html FROM render_cache WHERE wiki_id = $1 AND content_hash = $2 AND renderer_version = $3",
            wiki_id,
            key.as_slice(),
            naw_markdown::RENDERER_VERSION
        )
        .fetch_optional(db)
        .await? {
                return Ok::<_, AppError>(Arc::new(row.html));
            }
            let (html, ms) = super::render_linked(db, wiki_id, text).await?;
            sqlx::query!(
                "INSERT INTO render_cache (wiki_id, content_hash, renderer_version, html)
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
                wiki_id,
                key.as_slice(),
                naw_markdown::RENDERER_VERSION,
                html
            )
            .execute(db)
            .await?;

            elapsed = Some(ms);
            Ok(Arc::new(html))
        }).await?.clone();
        drop(self);
        Ok((Arc::unwrap_or_clone(html), elapsed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn isolated_keys_and_cancelled_leader() {
        let wiki = Uuid::new_v4();
        let first = Flight::join(wiki, "a");
        let next = Flight::join(wiki, "a");
        assert!(Arc::ptr_eq(&first, &next));
        assert!(!Arc::ptr_eq(&first, &Flight::join(wiki, "b")));
        assert!(!Arc::ptr_eq(&first, &Flight::join(Uuid::new_v4(), "a")));
        let key = first.key.clone();
        let (started, ready) = tokio::sync::oneshot::channel();
        let leader = tokio::spawn(async move {
            first
                .html
                .get_or_init(|| async {
                    let _ = started.send(());
                    std::future::pending().await
                })
                .await;
        });
        ready.await.expect("leader started");
        leader.abort();
        let _ = leader.await;
        assert!(next.html.set(Arc::new("retry".into())).is_ok());
        drop(next);
        assert!(!ACTIVE.lock().expect("registry").contains_key(&key));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn simultaneous_http_reads_render_once(
        db: sqlx::PgPool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::Duration;
        const N: usize = 16;
        let wiki = Uuid::new_v4();
        sqlx::query("INSERT INTO wikis(id,slug,name) VALUES($1,'burst','Burst')")
            .bind(wiki)
            .execute(&db)
            .await?;
        let renders = Arc::new(AtomicUsize::new(0));
        let count = renders.clone();
        let gate = Arc::new(tokio::sync::Barrier::new(N));
        let pool = db.clone();
        let source = "# Concurrent readers";
        let app = axum::Router::new().route(
            "/",
            axum::routing::get(move || {
                let (db, count, gate) = (pool.clone(), count.clone(), gate.clone());
                async move {
                    let flight = Flight::join(wiki, source);
                    gate.wait().await;
                    let (html, ms) = flight.read(&db, source.into()).await?;
                    if ms.is_some() {
                        count.fetch_add(1, Ordering::Relaxed);
                    }
                    Ok::<_, AppError>(html)
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/", listener.local_addr()?);
        let server = tokio::spawn(async move { axum::serve(listener, app).await });
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(15))
            .build()?;
        let mut readers = tokio::task::JoinSet::new();
        for _ in 0..N {
            let req = client.get(&url);
            readers.spawn(async move { req.send().await?.error_for_status()?.text().await });
        }
        let expected = naw_markdown::render_html(source);
        while let Some(reply) = readers.join_next().await {
            assert_eq!(reply??, expected);
        }
        server.abort();
        assert_eq!(renders.load(Ordering::Relaxed), 1);
        let (html, ms) = Flight::join(wiki, source).read(&db, source.into()).await?;
        assert_eq!(html, expected);
        assert_eq!(ms, None);
        Ok(())
    }
}
