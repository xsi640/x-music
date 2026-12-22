//! GD Studio aggregate music API provider.
//!
//! The upstream endpoint exposes search, stream resolution, lyrics and cover
//! lookup behind query parameters. This module only talks HTTP; UI concerns and
//! caching stay in the app layer.

use std::time::Duration;

use serde_json::Value;

use crate::provider::{
    MusicProvider, ProviderCapabilities, ProviderError, ProviderErrorCode,
    ProviderLyrics, ProviderResult, ProviderSearchPage, ProviderSearchRequest, ProviderStream,
    ProviderTrack,
};

pub const GD_STUDIO_DEFAULT_BASE: &str = "https://music-api.gdstudio.xyz/api.php";
pub const GD_STUDIO_SOURCE: &str = "netease";
const GD_STUDIO_TIMEOUT_SECS: u64 = 8;
const MAX_COVER_BYTES: u64 = 16 * 1024 * 1024;
const SEARCH_QUALITIES: [&str; 2] = ["128k", "320k"];

/// Music provider backed by the public GD Studio aggregate API.
#[derive(Clone)]
pub struct GdStudioProvider {
    agent: ureq::Agent,
    base_url: String,
    source: String,
}

impl GdStudioProvider {
    pub fn new() -> Self {
        let base_url = std::env::var("X_MUSIC_GDSTUDIO_URL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| GD_STUDIO_DEFAULT_BASE.to_owned());
        Self::with_base_url(base_url)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(GD_STUDIO_TIMEOUT_SECS)))
            .proxy(ureq::Proxy::try_from_env())
            .build()
            .into();
        Self {
            agent,
            base_url: base_url.into(),
            source: GD_STUDIO_SOURCE.to_owned(),
        }
    }

    #[cfg(test)]
    fn local_agent() -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(GD_STUDIO_TIMEOUT_SECS)))
            .proxy(None)
            .build()
            .into()
    }

    #[cfg(test)]
    fn with_local_base_url(base_url: impl Into<String>) -> Self {
        Self {
            agent: Self::local_agent(),
            base_url: base_url.into(),
            source: GD_STUDIO_SOURCE.to_owned(),
        }
    }

    fn get_json(&self, params: &[(&str, String)]) -> ProviderResult<Value> {
        let mut request = self.agent.get(&self.base_url);
        for (key, value) in params {
            request = request.query(*key, value.as_str());
        }
        let mut response = request.call().map_err(map_ureq_error)?;
        let body = response.body_mut().read_to_string().map_err(map_ureq_error)?;
        let value: Value = serde_json::from_str(&body)
            .map_err(|error| ProviderError::new(ProviderErrorCode::InvalidResponse, error.to_string()))?;
        if let Some(detail) = value.get("detail").and_then(Value::as_str) {
            let code = if detail.to_ascii_lowercase().contains("not supported") {
                ProviderErrorCode::NotSupported
            } else {
                ProviderErrorCode::InvalidResponse
            };
            return Err(ProviderError::new(code, detail.to_owned()));
        }
        if let Some(error) = value.get("error").and_then(Value::as_str) {
            let code = if error.to_ascii_lowercase().contains("not found") {
                ProviderErrorCode::NotFound
            } else {
                ProviderErrorCode::Unavailable
            };
            return Err(ProviderError::new(code, error.to_owned()));
        }
        Ok(value)
    }
}

impl Default for GdStudioProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl MusicProvider for GdStudioProvider {
    fn id(&self) -> &str {
        "gdstudio"
    }

    fn display_name(&self) -> &str {
        "GD Studio"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            search_tracks: true,
            stream: true,
            download: true,
            lyrics: true,
            qualities: SEARCH_QUALITIES.iter().map(|value| (*value).to_owned()).collect(),
            regions: vec!["CN".to_owned()],
            ..ProviderCapabilities::default()
        }
    }

    fn search(&self, request: &ProviderSearchRequest) -> ProviderResult<ProviderSearchPage> {
        if request.cancel.is_cancelled() {
            return Err(ProviderError::cancelled());
        }
        let query = request.query.trim();
        if query.is_empty() {
            return Ok(ProviderSearchPage::default());
        }
        let limit = request.limit.clamp(1, 50);
        let page = request.offset / limit + 1;
        let value = self.get_json(&[
            ("types", "search".to_owned()),
            ("source", self.source.clone()),
            ("name", query.to_owned()),
            ("count", limit.to_string()),
            ("pages", page.to_string()),
        ])?;
        if request.cancel.is_cancelled() {
            return Err(ProviderError::cancelled());
        }
        let tracks = parse_search_value(&value)?;
        let next_offset = (tracks.len() >= limit).then_some(request.offset + tracks.len());
        Ok(ProviderSearchPage {
            tracks,
            next_offset,
        })
    }

    fn resolve_stream(
        &self,
        track_id: &str,
        quality: Option<&str>,
    ) -> ProviderResult<ProviderStream> {
        if track_id.trim().is_empty() {
            return Err(ProviderError::not_found("track"));
        }
        let br = quality_bitrate(quality);
        let value = self.get_json(&[
            ("types", "url".to_owned()),
            ("source", self.source.clone()),
            ("id", track_id.to_owned()),
            ("br", br.to_string()),
        ])?;
        parse_stream_value(&value, br)
    }

    fn fetch_lyrics(&self, track_id: &str) -> ProviderResult<ProviderLyrics> {
        if track_id.trim().is_empty() {
            return Err(ProviderError::not_found("track"));
        }
        let value = self.get_json(&[
            ("types", "lyric".to_owned()),
            ("source", self.source.clone()),
            ("id", track_id.to_owned()),
        ])?;
        parse_lyrics_value(&value)
    }

    fn fetch_cover(&self, track_id: &str, size: u32) -> ProviderResult<Vec<u8>> {
        if track_id.trim().is_empty() {
            return Err(ProviderError::not_found("track"));
        }
        let size = size.clamp(64, 1024);
        let value = self.get_json(&[
            ("types", "pic".to_owned()),
            ("source", self.source.clone()),
            ("id", track_id.to_owned()),
            ("size", size.to_string()),
        ])?;
        let url = value
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .ok_or_else(|| ProviderError::not_found("cover"))?;
        let mut response = self.agent.get(url).call().map_err(map_ureq_error)?;
        let bytes = response
            .body_mut()
            .with_config()
            .limit(MAX_COVER_BYTES)
            .read_to_vec()
            .map_err(map_ureq_error)?;
        if bytes.is_empty() {
            return Err(ProviderError::new(
                ProviderErrorCode::InvalidResponse,
                "empty cover",
            ));
        }
        Ok(bytes)
    }
}

fn map_ureq_error(error: ureq::Error) -> ProviderError {
    match error {
        ureq::Error::StatusCode(429) => ProviderError::rate_limited(30_000),
        ureq::Error::StatusCode(404) => ProviderError::not_found("http:404"),
        ureq::Error::StatusCode(code) if code >= 500 => {
            ProviderError::new(ProviderErrorCode::Unavailable, format!("http:{code}"))
        }
        ureq::Error::StatusCode(code) => {
            ProviderError::new(ProviderErrorCode::InvalidResponse, format!("http:{code}"))
        }
        ureq::Error::Timeout(_) => ProviderError::new(ProviderErrorCode::Timeout, "timeout"),
        ureq::Error::Io(_)
        | ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed => ProviderError::network("network"),
        other => ProviderError::new(ProviderErrorCode::Unknown, other.to_string()),
    }
}

fn quality_bitrate(quality: Option<&str>) -> u32 {
    match quality.unwrap_or("320k").to_ascii_lowercase().as_str() {
        "128" | "128k" | "low" | "standard" | "sd" => 128,
        "999" | "flac" | "lossless" | "sq" | "hq" => 999,
        _ => 320,
    }
}

fn quality_label(bitrate: u32) -> &'static str {
    match bitrate {
        128 => "128k",
        999 => "flac",
        _ => "320k",
    }
}

fn json_id(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn json_artist(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(text) => Some(text.trim().to_owned()),
                Value::Object(object) => object
                    .get("name")
                    .and_then(Value::as_str)
                    .map(|text| text.trim().to_owned()),
                _ => None,
            })
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>()
            .join(" / "),
        Some(Value::String(text)) => text.trim().to_owned(),
        _ => String::new(),
    }
}

fn parse_search_value(value: &Value) -> ProviderResult<Vec<ProviderTrack>> {
    let items = value.as_array().ok_or_else(|| {
        ProviderError::new(ProviderErrorCode::InvalidResponse, "search response is not an array")
    })?;
    let mut tracks = Vec::new();
    for item in items {
        let Some(id) = item.get("id").and_then(json_id) else {
            continue;
        };
        let title = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if title.is_empty() {
            continue;
        }
        let artist = json_artist(item.get("artist"));
        let album = item
            .get("album")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_owned();
        tracks.push(ProviderTrack {
            id,
            title: title.to_owned(),
            artist,
            album,
            duration_ms: 0,
            cover_url: None,
            available_qualities: SEARCH_QUALITIES.iter().map(|value| (*value).to_owned()).collect(),
            explicit: false,
        });
    }
    Ok(tracks)
}

fn parse_stream_value(value: &Value, bitrate: u32) -> ProviderResult<ProviderStream> {
    let url = value
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .ok_or_else(|| ProviderError::not_found("stream"))?;
    Ok(ProviderStream {
        url: url.to_owned(),
        quality: Some(quality_label(bitrate).to_owned()),
        expires_at_ms: None,
        drm: false,
    })
}

fn parse_lyrics_value(value: &Value) -> ProviderResult<ProviderLyrics> {
    let lyric = value
        .get("lyric")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let translation = value
        .get("tlyric")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned);
    if lyric.trim().is_empty() && translation.is_none() {
        return Err(ProviderError::not_found("lyrics"));
    }
    Ok(ProviderLyrics {
        lyric,
        translation,
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    fn spawn_stub_server(body: &'static str) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind stub server");
        let address = listener.local_addr().expect("stub address");
        let (request_tx, request_rx) = mpsc::channel();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 4096];
                let count = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..count]).to_string();
                let _ = request_tx.send(request);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        (format!("http://{}", address), request_rx)
    }

    #[test]
    fn parses_search_results_with_artist_arrays_and_strings() {
        let value = serde_json::json!([
            {
                "id": 5257138,
                "name": "晴天",
                "artist": ["周杰伦"],
                "album": "叶惠美",
                "pic_id": 123
            },
            {
                "id": "abc",
                "name": "Second",
                "artist": "A / B",
                "album": ""
            },
            { "name": "missing id" }
        ]);
        let tracks = parse_search_value(&value).expect("parse search");
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].id, "5257138");
        assert_eq!(tracks[0].title, "晴天");
        assert_eq!(tracks[0].artist, "周杰伦");
        assert_eq!(tracks[0].album, "叶惠美");
        assert_eq!(tracks[0].available_qualities, vec!["128k", "320k"]);
        assert_eq!(tracks[1].id, "abc");
        assert_eq!(tracks[1].artist, "A / B");
    }

    #[test]
    fn parses_stream_lyrics_and_quality_mapping() {
        let stream = parse_stream_value(
            &serde_json::json!({"url": " https://example.test/a.mp3 ", "br": 320}),
            320,
        )
        .expect("stream");
        assert_eq!(stream.url, "https://example.test/a.mp3");
        assert_eq!(stream.quality.as_deref(), Some("320k"));
        assert!(!stream.drm);

        let lyrics = parse_lyrics_value(&serde_json::json!({
            "lyric": "[00:00.00]line",
            "tlyric": " translation "
        }))
        .expect("lyrics");
        assert_eq!(lyrics.lyric, "[00:00.00]line");
        assert_eq!(lyrics.translation.as_deref(), Some("translation"));
        assert_eq!(
            parse_lyrics_value(&serde_json::json!({"lyric": "", "tlyric": ""}))
                .unwrap_err()
                .code,
            ProviderErrorCode::NotFound
        );
        assert_eq!(
            parse_stream_value(&serde_json::json!({"url": "", "br": 320}), 320)
                .unwrap_err()
                .code,
            ProviderErrorCode::NotFound
        );
        assert_eq!(quality_bitrate(Some("128k")), 128);
        assert_eq!(quality_bitrate(Some("flac")), 999);
        assert_eq!(quality_label(999), "flac");
    }

    #[test]
    fn provider_sends_search_query_and_decodes_response() {
        let (base_url, requests) = spawn_stub_server(
            r#"[{"id":77,"name":"晴天","artist":["周杰伦"],"album":"叶惠美"}]"#,
        );
        let provider = GdStudioProvider::with_local_base_url(base_url);
        let page = provider
            .search(&ProviderSearchRequest::new("周杰伦 晴天", 10))
            .expect("stub search");
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.tracks[0].id, "77");
        assert_eq!(page.next_offset, None);
        let request = requests.recv().expect("request line");
        assert!(request.starts_with("GET /?"));
        assert!(request.contains("types=search"));
        assert!(request.contains("source=netease"));
        assert!(request.contains("count=10"));
        assert!(request.contains("pages=1"));
    }

    #[test]
    fn provider_maps_api_detail_errors() {
        let (base_url, _requests) = spawn_stub_server(
            r#"{"detail":"Value of source is not supported."}"#,
        );
        let provider = GdStudioProvider::with_local_base_url(base_url);
        let error = provider
            .resolve_stream("77", Some("320k"))
            .unwrap_err();
        assert_eq!(error.code, ProviderErrorCode::NotSupported);
    }
}
