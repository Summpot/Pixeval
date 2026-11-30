// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

uniffi::setup_scaffolding!();

pub mod engine;
pub mod error;
pub mod planar;
pub mod progressive;
pub mod simd;

pub use engine::*;
pub use error::*;
pub use planar::*;
pub use progressive::*;
pub use simd::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_dir() -> tempfile::TempDir {
        let repo_tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("target").join("tmp"))
            .unwrap_or_else(std::env::temp_dir);
        let _ = std::fs::create_dir_all(&repo_tmp);
        tempfile::Builder::new()
            .prefix("test_cache_")
            .tempdir_in(&repo_tmp)
            .unwrap_or_else(|_| {
                tempfile::Builder::new()
                    .prefix("test_cache_")
                    .tempdir()
                    .unwrap()
            })
    }

    #[test]
    fn test_cache_put_get_remove() {
        let dir = create_test_dir();
        let cache = ImageCache::new(dir.path().to_string_lossy().to_string(), Some(64 * 1024)).unwrap();

        assert_eq!(cache.get("key1".to_string()), None);

        cache
            .put("key1".to_string(), b"hello world".to_vec())
            .unwrap();
        assert_eq!(cache.get("key1".to_string()), Some(b"hello world".to_vec()));

        let stats = cache.stats();
        assert_eq!(stats.entry_count, 1);
        assert!(stats.total_allocated_bytes >= 64 * 1024);

        assert!(cache.remove("key1".to_string()));
        assert_eq!(cache.get("key1".to_string()), None);
    }

    #[tokio::test]
    async fn bounded_fetch_rejects_oversize_chunked_and_cached_media() {
        use std::io::{Read, Write};
        let dir = create_test_dir();
        let cache = ImageCache::new(dir.path().display().to_string(), Some(64 * 1024)).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/image", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.read(&mut [0u8; 4096]).unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3\r\nabc\r\n3\r\ndef\r\n0\r\n\r\n").unwrap();
        });
        assert!(matches!(cache.get_or_fetch_bounded(url.clone(), "https://www.pixiv.net/".into(), 5).await,
            Err(CacheError::ItemTooLarge {size: 6, limit: 5})));
        server.join().unwrap();
        assert!(cache.get(url.clone()).is_none());
        cache.put(url.clone(), vec![0; 6]).unwrap();
        assert!(matches!(cache.get_or_fetch_bounded(url.clone(), "".into(), 5).await, Err(CacheError::ItemTooLarge { .. })));
        assert_eq!(cache.get_or_fetch_bounded(url, "".into(), 6).await.unwrap().len(), 6);
    }

    #[tokio::test]
    async fn clear_and_release_cache_from_async_callback() {
        let dir = create_test_dir();
        let cache = ImageCache::new(dir.path().display().to_string(), Some(64 * 1024)).unwrap();
        cache.put("key".into(), vec![42]).unwrap();
        cache.clear().unwrap();
        assert_eq!(cache.get("key".into()), None);
        drop(cache);
    }

    #[test]
    fn test_foyer_persistence_across_restart() {
        let dir = create_test_dir();
        let dir_str = dir.path().to_string_lossy().to_string();

        {
            let cache1 = ImageCache::new(dir_str.clone(), Some(64 * 1024)).unwrap();
            cache1.put("k_persist".to_string(), b"persisted_payload".to_vec()).unwrap();
            assert_eq!(cache1.get("k_persist".to_string()), Some(b"persisted_payload".to_vec()));
        }

        {
            let cache2 = ImageCache::new(dir_str, Some(64 * 1024)).unwrap();
            let retrieved = cache2.get("k_persist".to_string());
            assert_eq!(retrieved, Some(b"persisted_payload".to_vec()));
        }
    }

    #[test]
    fn test_planar_rgba_and_simd() {
        let width = 64;
        let height = 64;
        let total_pixels = (width * height) as usize;
        let raw_len = total_pixels * 4;

        let mut rgba = vec![0u8; raw_len];
        for i in 0..total_pixels {
            rgba[i * 4] = (i % 256) as u8;
            rgba[i * 4 + 1] = ((i * 2) % 256) as u8;
            rgba[i * 4 + 2] = ((i * 3) % 256) as u8;
            rgba[i * 4 + 3] = 255;
        }

        let encoded = encode_planar_lz4(width, height, &rgba).unwrap();
        assert!(is_planar_lz4(&encoded));

        let mut bgra = vec![0u8; raw_len];
        let (w, h) = decode_planar_lz4_to_bgra(&encoded, &mut bgra).unwrap();
        assert_eq!(w, width);
        assert_eq!(h, height);

        // Verify that B, G, R, A are correctly transformed
        for i in 0..total_pixels {
            assert_eq!(bgra[i * 4], rgba[i * 4 + 2]);     // B == original B
            assert_eq!(bgra[i * 4 + 1], rgba[i * 4 + 1]); // G == original G
            assert_eq!(bgra[i * 4 + 2], rgba[i * 4]);     // R == original R
            assert_eq!(bgra[i * 4 + 3], 255);             // A == original A
        }
    }

    #[test]
    fn test_cache_clear_and_remove() {
        let dir = create_test_dir();
        let cache = ImageCache::new(dir.path().to_string_lossy().to_string(), Some(128 * 1024 * 1024)).unwrap();

        let d1 = vec![1u8; 32];
        let d2 = vec![2u8; 32];
        let d3 = vec![3u8; 32];

        cache.put("k1".to_string(), d1).unwrap();
        cache.put("k2".to_string(), d2).unwrap();
        cache.put("k3".to_string(), d3.clone()).unwrap();

        let stats = cache.stats();
        assert_eq!(stats.entry_count, 3);

        assert!(cache.remove("k1".to_string()));
        let stats_after_remove = cache.stats();
        assert_eq!(stats_after_remove.entry_count, 2);

        cache.clear().unwrap();
        let stats_after_clear = cache.stats();
        assert_eq!(stats_after_clear.entry_count, 0);
    }
}
