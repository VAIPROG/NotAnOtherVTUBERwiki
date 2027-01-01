//! Compress the finished guest page, never the shared render-cache fragment.
use axum::http::{HeaderMap, header};
use libdeflater::{CompressionLvl, Compressor};

// Bound synchronous work on the request thread. Larger pages can still be
// compressed downstream by the reverse proxy.
pub(super) fn gzip(html: &str, headers: &HeaderMap) -> Option<Vec<u8>> {
    if !(1024..=512 * 1024).contains(&html.len()) || !accepts_gzip(headers) {
        return None;
    }
    // Level zero (fastest) only stores blocks. Level one actually compresses.
    let mut compressor = Compressor::new(CompressionLvl::new(1).ok()?);
    // An incompressible document won't fit. Fall back to the original body.
    let mut bytes = vec![0; html.len() - 1];
    let size = compressor.gzip_compress(html.as_bytes(), &mut bytes).ok()?;
    bytes.truncate(size);
    Some(bytes)
}

fn accepts_gzip(headers: &HeaderMap) -> bool {
    negotiate(headers, false, true) == Some(Coding::Gzip)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Coding {
    Brotli,
    Gzip,
    Identity,
}

/// Honor explicit refusals before wildcards. Prefer Brotli on a tie.
pub(super) fn negotiate(headers: &HeaderMap, has_br: bool, has_gzip: bool) -> Option<Coding> {
    let mut br = None;
    let mut gzip = None;
    let mut wildcard = None;
    let mut identity = None;
    for entry in headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
    {
        let (name, weight) = match entry.split_once(';') {
            Some((name, param)) => (name.trim(), quality(param.trim()).unwrap_or(0)),
            None => (entry.trim(), 1000),
        };
        if name.eq_ignore_ascii_case("gzip") || name.eq_ignore_ascii_case("x-gzip") {
            gzip = Some(weight);
        } else if name.eq_ignore_ascii_case("br") {
            br = Some(weight);
        } else if name == "*" {
            wildcard = Some(weight);
        } else if name.eq_ignore_ascii_case("identity") {
            identity = Some(weight);
        }
    }
    let br = if has_br {
        br.or(wildcard).unwrap_or(0)
    } else {
        0
    };
    let gzip = if has_gzip {
        gzip.or(wildcard).unwrap_or(0)
    } else {
        0
    };
    let preferred = identity.unwrap_or(0);
    if br > 0 && br >= gzip && br >= preferred {
        Some(Coding::Brotli)
    } else if gzip > 0 && gzip >= preferred {
        Some(Coding::Gzip)
    } else if identity == Some(0) || (identity.is_none() && wildcard == Some(0)) {
        None
    } else {
        Some(Coding::Identity)
    }
}

// RFC 9110 qvalues as thousandths.
fn quality(param: &str) -> Option<u16> {
    let (key, value) = param.split_once('=')?;
    if !key.trim().eq_ignore_ascii_case("q") {
        return None;
    }
    let value = value.trim();
    let (whole, digits) = value.split_once('.').unwrap_or((value, ""));
    if digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match whole {
        "1" if digits.trim_matches('0').is_empty() => Some(1000),
        "0" => Some(
            digits
                .bytes()
                .zip([100, 10, 1])
                .map(|(digit, place)| u16::from(digit - b'0') * place)
                .sum(),
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::document_response;
    use axum::body::to_bytes;
    use axum::http::{HeaderValue, StatusCode};

    fn request(value: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_static(value));
        headers
    }

    #[test]
    fn negotiates_gzip_across_fields() {
        assert!(!accepts_gzip(&HeaderMap::new()));
        for value in [
            "",
            "br",
            "gzip2",
            "gzip;q=0",
            "gzip;q=0.000, *",
            "gzip;q=bad",
            "gzip;q=0.1, identity;q=0.9",
            "gzip;q=1.1",
        ] {
            assert!(!accepts_gzip(&request(value)), "{value}");
        }
        for value in ["gzip", "br, GZip;Q=0.5", "gzip;q=1.000", "*;q=0.001"] {
            assert!(accepts_gzip(&request(value)), "{value}");
        }
        let mut headers = request("*");
        headers.append(
            header::ACCEPT_ENCODING,
            HeaderValue::from_static("gzip;q=0"),
        );
        assert!(!accepts_gzip(&headers));
    }

    #[tokio::test]
    async fn guest_html_round_trips_and_revalidates_with_a_new_nonce() {
        let mut headers = request("gzip");
        let page =
            |nonce: &str| format!("<script nonce='{nonce}'></script>{}", "Канае".repeat(500));
        let html = page("nonce-one");
        let response = naw_core::csp::scope("nonce-one".into(), async {
            document_response(html.clone(), &headers, true)
        })
        .await;
        assert_eq!(response.headers()[header::CONTENT_ENCODING], "gzip");
        assert!(
            response.headers()["server-timing"]
                .to_str()
                .unwrap()
                .starts_with("gzip;dur=")
        );
        assert_eq!(response.headers()[header::VARY], "Accept-Encoding");
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/html; charset=utf-8"
        );
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "private, must-revalidate"
        );
        let etag = response.headers()[header::ETAG].clone();
        let bytes = to_bytes(response.into_body(), html.len() - 1)
            .await
            .unwrap();
        let mut decoded = vec![0; html.len()];
        let size = libdeflater::Decompressor::new()
            .gzip_decompress(&bytes, &mut decoded)
            .unwrap();
        assert_eq!(&decoded[..size], html.as_bytes());

        headers.insert(header::IF_NONE_MATCH, etag.clone());
        headers.remove(header::ACCEPT_ENCODING);
        let cached = naw_core::csp::scope("nonce-two".into(), async {
            document_response(page("nonce-two"), &headers, true)
        })
        .await;
        assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(cached.headers()[header::ETAG], etag);
        assert_eq!(cached.headers()[header::VARY], "Accept-Encoding");
        assert!(to_bytes(cached.into_body(), 0).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn skips_private_small_oversized_and_unnegotiated_bodies() {
        for (len, guest, encoding) in [
            (4096, false, "gzip"),
            (1023, true, "gzip"),
            (512 * 1024 + 1, true, "gzip"),
            (4096, true, "br"),
        ] {
            let html = "a".repeat(len);
            let response = document_response(html.clone(), &request(encoding), guest);
            assert!(!response.headers().contains_key(header::CONTENT_ENCODING));
            assert_eq!(to_bytes(response.into_body(), len).await.unwrap(), html);
        }
    }

    #[tokio::test]
    async fn skin_variants_have_correct_lengths_and_revalidate() {
        use crate::pages::asset_response;
        use axum::body::Bytes;
        let asset = naw_core::assets::Asset {
            bytes: Bytes::from_static(b"original"),
            gzip: Some(Bytes::from_static(b"gzip")),
            brotli: Some(Bytes::from_static(b"br")),
            hash: "abcdef123456".into(),
            content_type: "text/css",
        };
        for (accept, expected) in [
            ("br, gzip", "br"),
            ("gzip, br;q=0.2", "gzip"),
            ("br;q=0, *", "gzip"),
            ("identity", "original"),
            ("br;q=0, gzip;q=0", "original"),
        ] {
            let mut headers = request(accept);
            let res = asset_response(&asset, true, &headers);
            let out = res.headers();
            assert_eq!(out[header::VARY], "Accept-Encoding");
            assert_eq!(out[header::CONTENT_LENGTH], expected.len().to_string());
            assert_eq!(
                out[header::CACHE_CONTROL],
                "public, max-age=31536000, immutable"
            );
            assert_eq!(out[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
            assert_eq!(
                out.get(header::CONTENT_ENCODING)
                    .map(|h| h.to_str().unwrap()),
                (expected != "original").then_some(expected)
            );
            headers.insert(header::IF_NONE_MATCH, out[header::ETAG].clone());
            assert_eq!(to_bytes(res.into_body(), 8).await.unwrap(), expected);
            let cached = asset_response(&asset, false, &headers);
            assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);
            assert_eq!(
                cached.headers()[header::CACHE_CONTROL],
                "public, max-age=300"
            );
            assert!(to_bytes(cached.into_body(), 0).await.unwrap().is_empty());
        }
        assert_eq!(
            asset_response(&asset, false, &request("*;q=0")).status(),
            StatusCode::NOT_ACCEPTABLE
        );
    }
}
