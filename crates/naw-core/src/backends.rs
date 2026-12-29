//! Storage backend trait and the local filesystem implementation.

use async_trait::async_trait;
use std::fmt;

use crate::error::AppError;

#[async_trait]
pub trait SearchBackend: fmt::Debug + Send + Sync {
    async fn ping(&self) -> Result<(), AppError>;
}

#[derive(Debug, Default)]
pub struct NoopSearch;

#[async_trait]
impl SearchBackend for NoopSearch {
    async fn ping(&self) -> Result<(), AppError> {
        Ok(())
    }
}

#[async_trait]
pub trait StorageBackend: fmt::Debug + Send + Sync {
    async fn ping(&self) -> Result<(), AppError>;
    /// Stores `data` under `key` (slash separated, e.g. `media/ab/<hash>.png`).
    async fn put(&self, key: &str, data: Vec<u8>) -> Result<(), AppError>;
    /// The object at `key`, or `None` when there is none.
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, AppError>;
    /// Whether `key` holds an object, without reading it.
    async fn exists(&self, key: &str) -> Result<bool, AppError>;
    /// Removes `key`. Removing something that is not there is not an error.
    async fn delete(&self, key: &str) -> Result<(), AppError>;
}

#[derive(Debug)]
pub struct LocalStorage {
    root: std::sync::Arc<cap_tempfile::cap_std::fs::Dir>,
}

impl LocalStorage {
    pub fn new(root: &str) -> Result<Self, AppError> {
        std::fs::create_dir_all(root)
            .map_err(|err| AppError::Config(format!("storage root {root}: {err}")))?;
        let dir = cap_tempfile::cap_std::fs::Dir::open_ambient_dir(
            root,
            cap_tempfile::ambient_authority(),
        )
        .map_err(|err| AppError::Config(err.to_string()))?;
        Ok(Self { root: dir.into() })
    }

    // Resolve all file operations relative to the open directory handle.
    // A symlink may not lead a read or write outside the configured root.
    async fn run<T: Send + 'static>(
        &self,
        key: &str,
        operation: impl FnOnce(&cap_tempfile::cap_std::fs::Dir, &str) -> std::io::Result<T>
        + Send
        + 'static,
    ) -> Result<T, AppError> {
        if key.split('/').any(|part| {
            matches!(part, "" | "." | "..")
                || part.contains(['\\', ':'])
                || part.chars().any(char::is_control)
        }) {
            return Err(AppError::Internal);
        }
        let root = self.root.clone();
        let key = key.to_owned();
        tokio::task::spawn_blocking(move || operation(&root, &key))
            .await
            .map_err(storage_error)?
            .map_err(storage_error)
    }
}

fn storage_error(err: impl fmt::Display) -> AppError {
    tracing::error!(error = %err, "storage operation failed");
    AppError::Internal
}

fn optional<T>(result: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

#[async_trait]
impl StorageBackend for LocalStorage {
    async fn ping(&self) -> Result<(), AppError> {
        Ok(())
    }

    async fn put(&self, key: &str, data: Vec<u8>) -> Result<(), AppError> {
        self.run(key, move |root, key| {
            use std::io::Write;
            let (parent, name) = key.rsplit_once('/').unwrap_or((".", key));
            root.create_dir_all(parent)?;
            let dir = root.open_dir(parent)?;
            let mut temp = cap_tempfile::TempFile::new(&dir)?;
            temp.write_all(&data)?;
            temp.replace(name)
        })
        .await
    }

    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, AppError> {
        self.run(key, |root, key| optional(root.read(key))).await
    }

    async fn exists(&self, key: &str) -> Result<bool, AppError> {
        self.run(key, |root, key| root.try_exists(key)).await
    }

    async fn delete(&self, key: &str) -> Result<(), AppError> {
        self.run(key, |root, key| optional(root.remove_file(key)).map(|_| ()))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn storage_preserves_existing_paths_and_rejects_escapes() {
        let root = std::env::temp_dir().join(format!("naw-{}", uuid::Uuid::new_v4()));
        let storage = LocalStorage::new(root.to_str().unwrap()).unwrap();
        std::fs::write(root.join("old"), b"old").unwrap();
        assert_eq!(storage.get("old").await.unwrap().unwrap(), b"old");
        storage.put("old", b"new".to_vec()).await.unwrap();
        assert_eq!(std::fs::read(root.join("old")).unwrap(), b"new");
        for bad in [
            "",
            "/absolute",
            "../escape",
            "x/../y",
            "x//y",
            r"x\y",
            "C:/file",
        ] {
            assert!(storage.get(bad).await.is_err());
            assert!(storage.put(bad, vec![]).await.is_err());
            assert!(storage.delete(bad).await.is_err());
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("..", root.join("outside")).unwrap();
            assert!(storage.put("outside/escape", vec![]).await.is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn local_storage_round_trips() {
        let root = std::env::temp_dir().join(format!("naw-storage-{}", std::process::id()));
        let storage = LocalStorage::new(root.to_str().unwrap()).expect("root");
        assert_eq!(storage.get("media/ab/x.png").await.unwrap(), None);
        assert!(!storage.exists("media/ab/x.png").await.unwrap());
        storage
            .put("media/ab/x.png", b"bytes".to_vec())
            .await
            .unwrap();
        assert_eq!(
            storage.get("media/ab/x.png").await.unwrap(),
            Some(b"bytes".to_vec())
        );
        assert!(storage.exists("media/ab/x.png").await.unwrap());
        storage.delete("media/ab/x.png").await.unwrap();
        storage.delete("media/ab/x.png").await.unwrap();
        assert_eq!(storage.get("media/ab/x.png").await.unwrap(), None);
        let _ = std::fs::remove_dir_all(root);
    }
}
