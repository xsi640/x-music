//! Community-maintained multi-platform music source provider.
//!
//! Search uses the public platform web endpoints (NetEase, QQ, Kugou,
//! Kuwo), while stream resolution uses the community source pools collected
//! from actively maintained LX Music / MusicFree projects. Stream candidates
//! are tried in health-aware order with automatic fallback, and lyrics/covers
//! use the platform APIs directly.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::provider::{
    CancellationToken, MusicProvider, ProviderCapabilities, ProviderError, ProviderErrorCode,
    ProviderLyrics, ProviderResult, ProviderSearchPage, ProviderSearchRequest, ProviderStream,
    ProviderTrack, ProviderTrackInfo,
};

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const MOBILE_UA: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36";
const REQUEST_TIMEOUT_SECS: u64 = 8;
const MAX_JSON_BYTES: u64 = 8 * 1024 * 1024;
const MAX_COVER_BYTES: u64 = 16 * 1024 * 1024;
const ENDPOINT_FAILURE_THRESHOLD: u32 = 3;
const ENDPOINT_COOLDOWN: Duration = Duration::from_secs(10 * 60);
const QUALITIES: [&str; 2] = ["128k", "320k"];

const HEADERS_NETEASE: &[(&str, &str)] = &[("Referer", "https://music.163.com/")];
const HEADERS_TENCENT: &[(&str, &str)] = &[("Referer", "https://y.qq.com/")];
const HEADERS_KUWO: &[(&str, &str)] = &[
    ("Referer", "https://www.kuwo.cn/"),
    ("User-Agent", MOBILE_UA),
];
const HEADERS_KUGOU: &[(&str, &str)] = &[
    ("Referer", "https://m.kugou.com/"),
    ("User-Agent", MOBILE_UA),
];

const QQ_CYAPI_KEY: &str =
    "1ffdf5733f5d538760e63d7e46ba17438d9f7b9dfc18c51be1109386fd74c3a1";
const QQ_YUAFENG_KEY: &str =
    "3ff23523e47465224a3f48579acf41f241540ce04b6cc0b94164f37a5b6299d5";

#[derive(Clone, Debug, Default)]
struct EndpointHealth {
    failures: u32,
    ema_ms: u64,
    cooldown_until: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Netease,
    Tencent,
    Kuwo,
    Kugou,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CandidateKind {
    DirectAudio,
    JsonUrl,
    PlainUrl,
}

#[derive(Clone, Debug)]
struct CandidateSpec {
    id: &'static str,
    url: String,
    kind: CandidateKind,
    quality: &'static str,
    headers: &'static [(&'static str, &'static str)],
}

#[derive(Clone)]
pub struct CommunityProvider {
    agent: ureq::Agent,
    health: Arc<Mutex<HashMap<String, EndpointHealth>>>,
}

impl Default for CommunityProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl CommunityProvider {
    pub fn new() -> Self {
        Self {
            agent: build_agent(),
            health: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn ordered_candidates(&self, candidates: Vec<CandidateSpec>) -> Vec<CandidateSpec> {
        let now = Instant::now();
        let mut health = match self.health.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        for entry in health.values_mut() {
            if entry.cooldown_until.is_some_and(|until| until <= now) {
                entry.cooldown_until = None;
                entry.failures = 0;
            }
        }
        let mut indexed = candidates.into_iter().enumerate().collect::<Vec<_>>();
        indexed.sort_by_key(|(index, candidate)| {
            let entry = health.get(candidate.id);
            let cooling = entry
                .and_then(|entry| entry.cooldown_until)
                .is_some_and(|until| until > now);
            let score = if cooling {
                1_000_000_000
            } else {
                match entry {
                    Some(entry) if entry.failures > 0 => {
                        u64::from(entry.failures) * 5_000 + entry.ema_ms
                    }
                    _ => 0,
                }
            };
            (cooling, score, *index)
        });
        indexed
            .into_iter()
            .map(|(_, candidate)| candidate)
            .collect()
    }

    fn mark_success(&self, id: &str, elapsed: Duration) {
        let mut health = match self.health.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let entry = health.entry(id.to_owned()).or_default();
        entry.failures = 0;
        entry.cooldown_until = None;
        let elapsed_ms = elapsed.as_millis().min(u128::from(u64::MAX)) as u64;
        entry.ema_ms = if entry.ema_ms == 0 {
            elapsed_ms
        } else {
            (entry.ema_ms.saturating_mul(3).saturating_add(elapsed_ms)) / 4
        };
    }

    fn mark_failure(&self, id: &str) {
        let mut health = match self.health.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let entry = health.entry(id.to_owned()).or_default();
        entry.failures = entry.failures.saturating_add(1);
        if entry.failures >= ENDPOINT_FAILURE_THRESHOLD {
            entry.cooldown_until = Some(Instant::now() + ENDPOINT_COOLDOWN);
        }
    }

    fn candidates_for(
        &self,
        platform: Platform,
        payload: &[&str],
        _info: &ProviderTrackInfo,
        quality: &str,
    ) -> Vec<CandidateSpec> {
        match platform {
            Platform::Netease => {
                let id = payload[0];
                vec![
                    CandidateSpec {
                        id: "wy_bileizhen",
                        url: format!(
                            "https://api.bileizhen.top/api/netease?id={id}&level=exhigh"
                        ),
                        kind: CandidateKind::DirectAudio,
                        quality: "320k",
                        headers: HEADERS_NETEASE,
                    },
                    CandidateSpec {
                        id: "wy_qjqq",
                        url: format!(
                            "https://metings.qjqq.cn/Song_V1?url={id}&level=exhigh&type=json"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_NETEASE,
                    },
                    CandidateSpec {
                        id: "wy_official",
                        url: format!(
                            "https://music.163.com/api/song/enhance/player/url?id={id}&ids=%5B{id}%5D&br=320000"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_NETEASE,
                    },
                ]
            }
            Platform::Tencent => {
                let mid = payload[0];
                vec![
                    CandidateSpec {
                        id: "tx_vkeys",
                        url: format!(
                            "https://api.vkeys.cn/music/tencent/song/link?mid={mid}&quality=8"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_TENCENT,
                    },
                    CandidateSpec {
                        id: "tx_yuafeng",
                        url: format!(
                            "https://api-v2.yuafeng.cn/API/qqmusic.php?type=HQ&mid={mid}&apikey={QQ_YUAFENG_KEY}"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_TENCENT,
                    },
                    CandidateSpec {
                        id: "tx_cyapi",
                        url: format!(
                            "https://cyapi.top/API/qq_music.php?apikey={QQ_CYAPI_KEY}&type=json&mid={mid}"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_TENCENT,
                    },
                ]
            }
            Platform::Kuwo => {
                let rid = payload[0];
                vec![
                    CandidateSpec {
                        id: "kw_nmobi",
                        url: format!(
                            "https://nmobi.kuwo.cn/mobi.s?f=web&user=0&source=kwplayerhd_ar_4.3.0.8_tianbao_T1A_qirui.apk&type=convert_url_with_sign&rid={rid}&br=320kmp3"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_KUWO,
                    },
                    CandidateSpec {
                        id: "kw_mobi",
                        url: format!(
                            "https://mobi.kuwo.cn/mobi.s?f=web&type=convert_url_with_sign&rid={rid}&br=320kmp3"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_KUWO,
                    },
                    CandidateSpec {
                        id: "kw_anti",
                        url: format!(
                            "https://antiserver.kuwo.cn/anti.s?type=convert_url&rid={rid}&format=mp3&response=url"
                        ),
                        kind: CandidateKind::PlainUrl,
                        quality: "320k",
                        headers: HEADERS_KUWO,
                    },
                    CandidateSpec {
                        id: "kw_haitang",
                        url: format!(
                            "https://musicapi.haitangw.net/music/kw.php?type=mp3&id={rid}&level={}",
                            if quality == "128k" { "128" } else { "320" }
                        ),
                        kind: CandidateKind::DirectAudio,
                        quality: if quality == "128k" { "128k" } else { "320k" },
                        headers: HEADERS_KUWO,
                    },
                ]
            }
            Platform::Kugou => {
                let file_hash = payload.first().copied().unwrap_or("-");
                let hq_hash = payload.get(1).copied().unwrap_or("-");
                let sq_hash = payload.get(2).copied().unwrap_or("-");
                let preferred_hash = if hq_hash != "-" { hq_hash } else { file_hash };
                let lossless_hash = if sq_hash != "-" { sq_hash } else { preferred_hash };
                let official_hash = if file_hash != "-" { file_hash } else { preferred_hash };
                vec![
                    CandidateSpec {
                        id: "kg_kxwa",
                        url: format!(
                            "https://yy.kxwa.top/lx/api/?source=kg&quality=320k&mainHash={preferred_hash}"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_KUGOU,
                    },
                    CandidateSpec {
                        id: "kg_cyapi",
                        url: format!(
                            "https://cyapi.top/API/kugou_music.php?apikey={QQ_CYAPI_KEY}&id={lossless_hash}&quality=320"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "320k",
                        headers: HEADERS_KUGOU,
                    },
                    CandidateSpec {
                        id: "kg_official",
                        url: format!(
                            "https://m.kugou.com/app/i/getSongInfo.php?cmd=playInfo&hash={official_hash}"
                        ),
                        kind: CandidateKind::JsonUrl,
                        quality: "128k",
                        headers: HEADERS_KUGOU,
                    },
                ]
            }
        }
    }
}

impl CommunityProvider {
    fn resolve_kuwo_via_other_sources(
        &self,
        info: &ProviderTrackInfo,
        quality: &str,
    ) -> ProviderResult<ProviderStream> {
        if info.title.trim().is_empty() {
            return Err(ProviderError::not_found("track"));
        }
        let query = match (info.title.trim().is_empty(), info.artist.trim().is_empty()) {
            (false, false) => format!("{} {}", info.title.trim(), info.artist.trim()),
            (false, true) => info.title.trim().to_owned(),
            _ => return Err(ProviderError::not_found("track")),
        };
        let cancel = CancellationToken::new();
        let mut last_error = None;
        let searches = [
            search_netease(&self.agent, &query, 6, 0, &cancel),
            search_tencent(&self.agent, &query, 6, 0, &cancel),
            search_kugou(&self.agent, &query, 6, 0, &cancel),
        ];
        for result in searches {
            match result {
                Ok(tracks) => {
                    let Some(track) = best_matching_track(&tracks, info) else {
                        continue;
                    };
                    let Some((fallback_platform, payload)) = parse_track_id(&track.id) else {
                        continue;
                    };
                    if matches!(fallback_platform, Platform::Kuwo) {
                        continue;
                    }
                    match self.resolve_platform(fallback_platform, &payload, info, quality) {
                        Ok(stream) => return Ok(stream),
                        Err(error) => last_error = Some(error),
                    }
                }
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or_else(|| {
            ProviderError::not_found("no alternate source matched this track")
        }))
    }

    fn run_candidate(
        &self,
        spec: &CandidateSpec,
        info: &ProviderTrackInfo,
    ) -> ProviderResult<ProviderStream> {
        match spec.kind {
            CandidateKind::DirectAudio => {
                probe_audio_url(&self.agent, &spec.url, spec.headers, info.duration_ms)?;
                Ok(ProviderStream {
                    url: spec.url.clone(),
                    quality: Some(spec.quality.to_owned()),
                    expires_at_ms: None,
                    drm: false,
                })
            }
            CandidateKind::JsonUrl => {
                let body = get_text(&self.agent, &spec.url, spec.headers)?;
                let value: Value = serde_json::from_str(&body).map_err(|_| {
                    ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json")
                })?;
                let url = find_url_in_json(&value).ok_or_else(|| {
                    ProviderError::new(ProviderErrorCode::NotFound, "stream url missing")
                })?;
                if let Some(duration_ms) = find_json_duration_ms(&value)
                    && is_preview_duration(duration_ms, info.duration_ms)
                {
                    return Err(ProviderError::new(
                        ProviderErrorCode::NotFound,
                        "preview stream rejected",
                    ));
                }
                probe_audio_url(&self.agent, &url, &[], info.duration_ms)?;
                let quality = stream_quality_for_url(&url, spec.quality);
                Ok(ProviderStream {
                    url,
                    quality: Some(quality.to_owned()),
                    expires_at_ms: None,
                    drm: false,
                })
            }
            CandidateKind::PlainUrl => {
                let body = get_text(&self.agent, &spec.url, spec.headers)?;
                let url = extract_plain_url(&body).ok_or_else(|| {
                    ProviderError::new(ProviderErrorCode::NotFound, "stream url missing")
                })?;
                probe_audio_url(&self.agent, &url, &[], info.duration_ms)?;
                let quality = stream_quality_for_url(&url, spec.quality);
                Ok(ProviderStream {
                    url,
                    quality: Some(quality.to_owned()),
                    expires_at_ms: None,
                    drm: false,
                })
            }
        }
    }

    fn resolve_platform(
        &self,
        platform: Platform,
        payload: &[&str],
        info: &ProviderTrackInfo,
        quality: &str,
    ) -> ProviderResult<ProviderStream> {
        if payload.is_empty() || payload.iter().any(|part| part.is_empty()) {
            return Err(ProviderError::not_found("track"));
        }
        if matches!(platform, Platform::Kuwo) {
            return self.resolve_kuwo_via_other_sources(info, quality);
        }
        let candidates = self.candidates_for(platform, payload, info, quality);
        let mut last_error = None;
        for candidate in self.ordered_candidates(candidates) {
            let started = Instant::now();
            match self.run_candidate(&candidate, info) {
                Ok(stream) => {
                    self.mark_success(candidate.id, started.elapsed());
                    return Ok(stream);
                }
                Err(error) => {
                    self.mark_failure(candidate.id);
                    last_error = Some(error);
                }
            }
        }
        Err(last_error.unwrap_or_else(|| {
            ProviderError::new(
                ProviderErrorCode::Unavailable,
                "all stream sources failed",
            )
        }))
    }

    fn fetch_lyrics_for(
        &self,
        platform: Platform,
        payload: &[&str],
        info: &ProviderTrackInfo,
    ) -> ProviderResult<ProviderLyrics> {
        match platform {
            Platform::Netease => fetch_lyrics_netease(&self.agent, payload[0]),
            Platform::Tencent => fetch_lyrics_tencent(&self.agent, payload[0]),
            Platform::Kugou => fetch_lyrics_kugou(&self.agent, payload, info),
            Platform::Kuwo => fetch_lyrics_kuwo_fallback(&self.agent, info),
        }
    }

    fn fetch_cover_for(
        &self,
        platform: Platform,
        payload: &[&str],
        info: &ProviderTrackInfo,
    ) -> ProviderResult<Vec<u8>> {
        if let Some(cover_url) = info
            .cover_url
            .as_deref()
            .map(str::trim)
            .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
        {
            if let Ok(bytes) = get_bytes(&self.agent, cover_url, &[], MAX_COVER_BYTES)
                && !bytes.is_empty()
            {
                return Ok(bytes);
            }
        }
        match platform {
            Platform::Netease => {
                if let Ok(url) = fetch_netease_cover_url(&self.agent, payload[0])
                    && let Ok(bytes) = get_bytes(&self.agent, &url, &[], MAX_COVER_BYTES)
                    && !bytes.is_empty()
                {
                    return Ok(bytes);
                }
            }
            Platform::Tencent => {
                if let Ok(url) = fetch_tencent_cover_url(&self.agent, payload[0])
                    && let Ok(bytes) = get_bytes(&self.agent, &url, &[], MAX_COVER_BYTES)
                    && !bytes.is_empty()
                {
                    return Ok(bytes);
                }
            }
            Platform::Kuwo | Platform::Kugou => {}
        }
        if let Some(url) = find_cover_url_by_name(&self.agent, info)
            && let Ok(bytes) = get_bytes(&self.agent, &url, &[], MAX_COVER_BYTES)
            && !bytes.is_empty()
        {
            return Ok(bytes);
        }
        Err(ProviderError::not_found("cover"))
    }
}

impl MusicProvider for CommunityProvider {
    fn id(&self) -> &str {
        "community"
    }

    fn display_name(&self) -> &str {
        "Community Sources"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            search_tracks: true,
            stream: true,
            download: true,
            lyrics: true,
            qualities: QUALITIES.iter().map(|value| (*value).to_owned()).collect(),
            regions: vec!["CN".to_owned()],
            ..ProviderCapabilities::default()
        }
    }

    fn search(&self, request: &ProviderSearchRequest) -> ProviderResult<ProviderSearchPage> {
        if request.cancel.is_cancelled() {
            return Err(ProviderError::cancelled());
        }
        let query = request.query.trim().to_owned();
        if query.is_empty() {
            return Ok(ProviderSearchPage::default());
        }
        let limit = request.limit.clamp(1, 100);
        let per_source = search_per_source(limit);
        let offset = request.offset;
        let agent = self.agent.clone();
        let cancel = request.cancel.clone();
        let (netease, tencent, kugou) = std::thread::scope(|scope| {
            let n_agent = agent.clone();
            let n_query = query.clone();
            let n_cancel = cancel.clone();
            let n_handle = scope.spawn(move || {
                search_netease(&n_agent, &n_query, per_source, offset, &n_cancel)
            });
            let t_agent = agent.clone();
            let t_query = query.clone();
            let t_cancel = cancel.clone();
            let t_handle = scope.spawn(move || {
                search_tencent(&t_agent, &t_query, per_source, offset, &t_cancel)
            });
            let k_agent = agent.clone();
            let k_query = query.clone();
            let k_cancel = cancel.clone();
            let k_handle = scope.spawn(move || {
                search_kugou(&k_agent, &k_query, per_source, offset, &k_cancel)
            });
            (
                n_handle.join().unwrap_or_else(|_| Err(worker_panicked())),
                t_handle.join().unwrap_or_else(|_| Err(worker_panicked())),
                k_handle.join().unwrap_or_else(|_| Err(worker_panicked())),
            )
        });

        let mut lists = Vec::new();
        let mut last_error = None;
        for result in [netease, tencent, kugou] {
            match result {
                Ok(tracks) => lists.push(tracks),
                Err(error) if error.code == ProviderErrorCode::Cancelled => return Err(error),
                Err(error) => last_error = Some(error),
            }
        }
        if lists.is_empty() {
            return Err(last_error.unwrap_or_else(|| {
                ProviderError::new(ProviderErrorCode::Unavailable, "all search sources failed")
            }));
        }

        let mut seen = HashSet::new();
        let mut tracks = Vec::with_capacity(limit);
        let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
        'outer: for index in 0..longest {
            for list in &lists {
                if let Some(track) = list.get(index) {
                    let key = format!(
                        "{}|{}",
                        normalize_match_text(&track.title),
                        normalize_match_text(&track.artist)
                    );
                    if seen.insert(key) {
                        tracks.push(track.clone());
                        if tracks.len() >= limit {
                            break 'outer;
                        }
                    }
                }
            }
        }
        Ok(ProviderSearchPage {
            next_offset: lists
                .iter()
                .any(|list| list.len() >= per_source)
                .then_some(offset.saturating_add(per_source)),
            tracks,
        })
    }

    fn resolve_stream(
        &self,
        track_id: &str,
        quality: Option<&str>,
    ) -> ProviderResult<ProviderStream> {
        self.resolve_stream_with_info(track_id, &ProviderTrackInfo::default(), quality)
    }

    fn resolve_stream_with_info(
        &self,
        track_id: &str,
        info: &ProviderTrackInfo,
        quality: Option<&str>,
    ) -> ProviderResult<ProviderStream> {
        let (platform, payload) = parse_track_id(track_id)
            .ok_or_else(|| ProviderError::not_found("track"))?;
        let quality = normalize_quality(quality);
        self.resolve_platform(platform, &payload, info, quality)
    }

    fn fetch_lyrics(&self, track_id: &str) -> ProviderResult<ProviderLyrics> {
        self.fetch_lyrics_with_info(track_id, &ProviderTrackInfo::default())
    }

    fn fetch_lyrics_with_info(
        &self,
        track_id: &str,
        info: &ProviderTrackInfo,
    ) -> ProviderResult<ProviderLyrics> {
        let (platform, payload) = parse_track_id(track_id)
            .ok_or_else(|| ProviderError::not_found("track"))?;
        self.fetch_lyrics_for(platform, &payload, info)
    }

    fn fetch_cover(&self, track_id: &str, size: u32) -> ProviderResult<Vec<u8>> {
        self.fetch_cover_with_info(track_id, &ProviderTrackInfo::default(), size)
    }

    fn fetch_cover_with_info(
        &self,
        track_id: &str,
        info: &ProviderTrackInfo,
        _size: u32,
    ) -> ProviderResult<Vec<u8>> {
        let (platform, payload) = parse_track_id(track_id)
            .ok_or_else(|| ProviderError::not_found("track"))?;
        self.fetch_cover_for(platform, &payload, info)
    }
}

macro_rules! with_headers {
    ($request:expr, $headers:expr $(,)?) => {{
        let mut request = $request;
        let headers: &[(&str, &str)] = $headers;
        let mut has_user_agent = false;
        for (name, value) in headers {
            if name.eq_ignore_ascii_case("user-agent") {
                has_user_agent = true;
            }
            request = request.header(*name, *value);
        }
        if !has_user_agent {
            request = request.header("User-Agent", USER_AGENT);
        }
        request
    }};
}

fn worker_panicked() -> ProviderError {
    ProviderError::new(ProviderErrorCode::Unknown, "search worker panicked")
}

fn search_per_source(limit: usize) -> usize {
    limit.div_ceil(3).clamp(4, 34)
}

fn build_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(REQUEST_TIMEOUT_SECS)))
        .proxy(ureq::Proxy::try_from_env())
        .build()
        .into()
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

fn get_text(
    agent: &ureq::Agent,
    url: &str,
    headers: &[(&str, &str)],
) -> ProviderResult<String> {
    let request = with_headers!(agent.get(url), headers);
    let mut response = request.call().map_err(map_ureq_error)?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)
}

fn get_bytes(
    agent: &ureq::Agent,
    url: &str,
    headers: &[(&str, &str)],
    limit: u64,
) -> ProviderResult<Vec<u8>> {
    let request = with_headers!(agent.get(url), headers);
    let mut response = request.call().map_err(map_ureq_error)?;
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(map_ureq_error)
}

fn probe_audio_url(
    agent: &ureq::Agent,
    url: &str,
    headers: &[(&str, &str)],
    expected_duration_ms: u64,
) -> ProviderResult<()> {
    let request = with_headers!(agent.get(url).header("Range", "bytes=0-1023"), headers);
    let mut response = request.call().map_err(map_ureq_error)?;
    let status = response.status().as_u16();
    if status != 200 && status != 206 {
        return Err(ProviderError::new(
            ProviderErrorCode::InvalidResponse,
            format!("audio probe status:{status}"),
        ));
    }
    if let Some(total_bytes) = response_total_bytes(&response, status)
        && is_preview_size(total_bytes, expected_duration_ms)
    {
        return Err(ProviderError::new(
            ProviderErrorCode::InvalidResponse,
            "preview stream rejected",
        ));
    }
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if content_type.starts_with("audio/") || content_type.contains("octet-stream") {
        return Ok(());
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(2048)
        .read_to_vec()
        .map_err(map_ureq_error)?;
    if is_audio_magic(&bytes) {
        Ok(())
    } else {
        Err(ProviderError::new(
            ProviderErrorCode::InvalidResponse,
            "response is not audio",
        ))
    }
}

fn is_preview_duration(actual_ms: u64, expected_ms: u64) -> bool {
    expected_ms >= 30_000 && actual_ms > 0 && actual_ms.saturating_add(5_000) < expected_ms * 6 / 10
}

fn is_preview_size(total_bytes: u64, expected_ms: u64) -> bool {
    if expected_ms < 90_000 || total_bytes == 0 {
        return false;
    }
    let seconds = expected_ms as f64 / 1000.0;
    (total_bytes as f64 * 8.0 / seconds) < 80_000.0
}

fn response_total_bytes(response: &ureq::http::Response<ureq::Body>, status: u16) -> Option<u64> {
    if let Some(range) = response
        .headers()
        .get("content-range")
        .and_then(|value| value.to_str().ok())
        && let Some(total) = range.rsplit('/').next().and_then(|value| value.trim().parse::<u64>().ok())
    {
        return Some(total);
    }
    if status == 200 {
        return response
            .headers()
            .get("content-length")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok());
    }
    None
}

fn find_json_duration_ms(value: &Value) -> Option<u64> {
    match value {
        Value::Object(map) => {
            let has_url = map.values().any(|child| match child {
                Value::String(text) => valid_audio_url(text.trim()),
                _ => false,
            });
            if has_url {
                for (key, child) in map {
                    let Some(number) = child.as_u64() else {
                        continue;
                    };
                    let key = key.to_ascii_lowercase();
                    if matches!(key.as_str(), "duration" | "timelength" | "time_length" | "interval") {
                        let ms = if number < 10_000 { number * 1_000 } else { number };
                        return Some(ms);
                    }
                    if matches!(key.as_str(), "time" | "dt") && number >= 1_000 {
                        return Some(number);
                    }
                }
            }
            map.values().find_map(find_json_duration_ms)
        }
        Value::Array(items) => items.iter().find_map(find_json_duration_ms),
        _ => None,
    }
}

fn is_audio_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ID3")
        || bytes.starts_with(b"fLaC")
        || bytes.starts_with(b"OggS")
        || bytes.starts_with(b"RIFF")
        || bytes.get(4..8) == Some(b"ftyp")
        || (bytes.len() >= 2 && bytes[0] == 0xff && (bytes[1] & 0xe0) == 0xe0)
}

fn parse_track_id(track_id: &str) -> Option<(Platform, Vec<&str>)> {
    let mut parts = track_id.split(':');
    let platform = match parts.next()? {
        "wy" => Platform::Netease,
        "tx" => Platform::Tencent,
        "kw" => Platform::Kuwo,
        "kg" => Platform::Kugou,
        _ => return None,
    };
    let payload = parts.collect::<Vec<_>>();
    if payload.is_empty() || payload.iter().any(|part| part.is_empty()) {
        return None;
    }
    Some((platform, payload))
}

fn normalize_quality(quality: Option<&str>) -> &'static str {
    match quality.unwrap_or("320k").to_ascii_lowercase().as_str() {
        "128" | "128k" | "low" | "standard" | "sd" => "128k",
        _ => "320k",
    }
}

fn stream_quality_for_url<'a>(url: &str, fallback: &'a str) -> &'a str {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    if path.ends_with(".flac") {
        "flac"
    } else if path.ends_with(".m4a") || path.ends_with(".mp4") {
        "m4a"
    } else if path.ends_with(".aac") {
        "aac"
    } else if path.ends_with(".opus") {
        "opus"
    } else if path.ends_with(".ogg") || path.ends_with(".oga") {
        "ogg"
    } else if path.ends_with(".wav") {
        "wav"
    } else {
        fallback
    }
}

fn valid_audio_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return false;
    }
    if lower.contains("playsong.html")
        || lower.contains("music.163.com/song?")
        || lower.contains("music.163.com/#/song")
        || lower.contains("y.qq.com/n/ryqq/songdetail")
        || lower.contains("kuwo.cn/play_detail")
        || lower.contains("kugou.com/song")
    {
        return false;
    }
    let path = lower.split(['?', '#']).next().unwrap_or(&lower);
    !matches!(
        path.rsplit('.').next(),
        Some(
            "jpg"
                | "jpeg"
                | "png"
                | "gif"
                | "webp"
                | "svg"
                | "html"
                | "htm"
                | "json"
                | "js"
                | "css"
                | "txt"
                | "xml"
        )
    )
}

fn find_url_in_json(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => {
            for key in [
                "url",
                "music",
                "music_url",
                "play_url",
                "purl",
                "song_url",
                "src",
            ] {
                if let Some(url) = map.get(key).and_then(Value::as_str) {
                    let url = url.trim();
                    if valid_audio_url(url) {
                        return Some(url.to_owned());
                    }
                }
            }
            for child in map.values() {
                if let Some(url) = find_url_in_json(child) {
                    return Some(url);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(find_url_in_json),
        Value::String(text) => {
            let text = text.trim();
            valid_audio_url(text).then(|| text.to_owned())
        }
        _ => None,
    }
}

fn extract_plain_url(body: &str) -> Option<String> {
    body.lines()
        .map(str::trim)
        .map(|line| line.trim_matches(|ch| ch == '"' || ch == '\''))
        .find(|line| valid_audio_url(line))
        .map(str::to_owned)
}

fn normalize_match_text(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(|field| match field {
            Value::String(text) => Some(text.trim().to_owned()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        })
        .filter(|text| !text.is_empty())
}

fn number_field(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(|field| match field {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.trim().parse::<u64>().ok(),
        _ => None,
    })
}

fn artist_names(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| {
                item.get("name")
                    .and_then(Value::as_str)
                    .or_else(|| item.as_str())
            })
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>()
            .join(" / "),
        Some(Value::String(text)) => text.trim().to_owned(),
        _ => String::new(),
    }
}

fn album_name(value: Option<&Value>) -> String {
    match value {
        Some(Value::Object(_)) => value
            .and_then(|album| album.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_owned(),
        Some(Value::String(text)) => text.trim().to_owned(),
        _ => String::new(),
    }
}

fn cover_url_from_album(value: Option<&Value>) -> Option<String> {
    value
        .and_then(|album| album.get("picUrl"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
        .map(str::to_owned)
}

fn parse_netease_search(value: &Value, limit: usize) -> Vec<ProviderTrack> {
    let Some(songs) = value
        .get("result")
        .and_then(|result| result.get("songs"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut tracks = Vec::new();
    for song in songs.iter().take(limit) {
        let Some(id) = string_field(song, "id") else {
            continue;
        };
        let title = string_field(song, "name").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let artist = artist_names(song.get("ar").or_else(|| song.get("artists")));
        let album_value = song.get("al").or_else(|| song.get("album"));
        let album = album_name(album_value);
        let duration_ms = number_field(song, "dt")
            .or_else(|| number_field(song, "duration"))
            .unwrap_or(0);
        let cover_url = cover_url_from_album(album_value).or_else(|| {
            string_field(song, "picUrl")
                .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
        });
        tracks.push(ProviderTrack {
            id: format!("wy:{id}"),
            title,
            artist,
            album,
            duration_ms,
            cover_url,
            available_qualities: QUALITIES.iter().map(|value| (*value).to_owned()).collect(),
            explicit: false,
        });
    }
    tracks
}

fn parse_tencent_search(value: &Value, limit: usize) -> Vec<ProviderTrack> {
    let Some(songs) = value
        .get("data")
        .and_then(|data| data.get("song"))
        .and_then(|song| song.get("list"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut tracks = Vec::new();
    for song in songs.iter().take(limit) {
        let Some(mid) = string_field(song, "songmid").or_else(|| string_field(song, "mid")) else {
            continue;
        };
        let title = string_field(song, "songname").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let artist = artist_names(song.get("singer"));
        let album = string_field(song, "albumname").unwrap_or_default();
        let mut duration_ms = number_field(song, "interval").unwrap_or(0);
        if duration_ms > 0 && duration_ms < 10_000 {
            duration_ms = duration_ms.saturating_mul(1_000);
        }
        let cover_url = string_field(song, "albummid").map(|album_mid| {
            format!("https://y.gtimg.cn/music/photo_new/T002R500x500M000{album_mid}.jpg")
        });
        tracks.push(ProviderTrack {
            id: format!("tx:{mid}"),
            title,
            artist,
            album,
            duration_ms,
            cover_url,
            available_qualities: QUALITIES.iter().map(|value| (*value).to_owned()).collect(),
            explicit: false,
        });
    }
    tracks
}

fn parse_kugou_search(value: &Value, limit: usize) -> Vec<ProviderTrack> {
    let Some(lists) = value
        .get("data")
        .and_then(|data| data.get("lists"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut tracks = Vec::new();
    for song in lists.iter().take(limit) {
        let file_hash = string_field(song, "FileHash").unwrap_or_default();
        let hq_hash = string_field(song, "HQFileHash").unwrap_or_default();
        let sq_hash = string_field(song, "SQFileHash").unwrap_or_default();
        if file_hash.is_empty() && hq_hash.is_empty() && sq_hash.is_empty() {
            continue;
        }
        let title = string_field(song, "SongName").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let artist = string_field(song, "SingerName").unwrap_or_default();
        let album = string_field(song, "AlbumName").unwrap_or_default();
        let mut duration_ms = number_field(song, "Duration").unwrap_or(0);
        if duration_ms > 0 && duration_ms < 10_000 {
            duration_ms = duration_ms.saturating_mul(1_000);
        }
        let album_id = string_field(song, "AlbumID").unwrap_or_else(|| "-".to_owned());
        let cover_url = string_field(song, "Image")
            .map(|url| url.replace("{size}", "500"))
            .filter(|url| url.starts_with("http://") || url.starts_with("https://"));
        let file_hash = dash_if_empty(&file_hash);
        let hq_hash = dash_if_empty(&hq_hash);
        let sq_hash = dash_if_empty(&sq_hash);
        tracks.push(ProviderTrack {
            id: format!("kg:{file_hash}:{hq_hash}:{sq_hash}:{album_id}:{duration_ms}"),
            title,
            artist,
            album,
            duration_ms,
            cover_url,
            available_qualities: QUALITIES.iter().map(|value| (*value).to_owned()).collect(),
            explicit: false,
        });
    }
    tracks
}

fn dash_if_empty(value: &str) -> String {
    if value.is_empty() {
        "-".to_owned()
    } else {
        value.to_owned()
    }
}

fn parse_kuwo_search(body: &str, limit: usize) -> Vec<ProviderTrack> {
    let mut tracks = Vec::new();
    for object in split_kuwo_objects(body).into_iter().take(limit) {
        let rid = kuwo_field(object, "MUSICRID")
            .map(|value| value.trim_start_matches("MUSIC_").to_owned())
            .or_else(|| kuwo_field(object, "DC_TARGETID"))
            .unwrap_or_default();
        if rid.is_empty() {
            continue;
        }
        let title = kuwo_field(object, "SONGNAME")
            .or_else(|| kuwo_field(object, "NAME"))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let artist = kuwo_field(object, "ARTIST").unwrap_or_default();
        let album = kuwo_field(object, "ALBUM").unwrap_or_default();
        let mut duration_ms = kuwo_field(object, "DURATION")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        if duration_ms > 0 && duration_ms < 10_000 {
            duration_ms = duration_ms.saturating_mul(1_000);
        }
        let cover_url = kuwo_field(object, "web_album_cover")
            .or_else(|| kuwo_field(object, "web_albumpic_short"))
            .filter(|url| url.starts_with("http://") || url.starts_with("https://"));
        tracks.push(ProviderTrack {
            id: format!("kw:{rid}"),
            title,
            artist,
            album,
            duration_ms,
            cover_url,
            available_qualities: QUALITIES.iter().map(|value| (*value).to_owned()).collect(),
            explicit: false,
        });
    }
    tracks
}

fn split_kuwo_objects(body: &str) -> Vec<&str> {
    let Some(key_pos) = body.find("'abslist'").or_else(|| body.find("\"abslist\"")) else {
        return Vec::new();
    };
    let Some(array_offset) = body[key_pos..].find('[') else {
        return Vec::new();
    };
    let start = key_pos + array_offset + 1;
    let bytes = body.as_bytes();
    let mut objects = Vec::new();
    let mut depth = 0usize;
    let mut object_start = None;
    let mut quote = None;
    let mut escaped = false;
    for (offset, byte) in bytes.iter().copied().enumerate().skip(start) {
        if escaped {
            escaped = false;
            continue;
        }
        if let Some(active_quote) = quote {
            if byte == b'\\' {
                escaped = true;
            } else if byte == active_quote {
                quote = None;
            }
            continue;
        }
        match byte {
            b'\'' | b'"' => quote = Some(byte),
            b'{' => {
                if depth == 0 {
                    object_start = Some(offset);
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0
                    && let Some(start_offset) = object_start.take()
                {
                    objects.push(&body[start_offset..=offset]);
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
    }
    objects
}

fn kuwo_field(object: &str, key: &str) -> Option<String> {
    let single = format!("'{key}':");
    let double = format!("\"{key}\":");
    let start = object.find(&single).or_else(|| object.find(&double))?;
    let value_start = start
        + if object[start..].starts_with(&single) {
            single.len()
        } else {
            double.len()
        };
    let value_text = object[value_start..].trim_start();
    let (raw, quoted) = if let Some(rest) = value_text.strip_prefix('\'') {
        let end = find_unescaped_quote(rest, '\'')?;
        (&rest[..end], true)
    } else if let Some(rest) = value_text.strip_prefix('"') {
        let end = find_unescaped_quote(rest, '"')?;
        (&rest[..end], true)
    } else {
        let end = value_text
            .find(|ch: char| ch == ',' || ch == '}')
            .unwrap_or(value_text.len());
        (&value_text[..end], false)
    };
    let decoded = if quoted {
        decode_kuwo_string(raw)
    } else {
        raw.trim().to_owned()
    };
    let decoded = decode_html_entities(&decoded).trim().to_owned();
    (!decoded.is_empty()).then_some(decoded)
}

fn find_unescaped_quote(text: &str, quote: char) -> Option<usize> {
    let mut escaped = false;
    for (index, ch) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if ch == quote {
            return Some(index);
        }
    }
    None
}

fn decode_kuwo_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars = raw.chars().collect::<Vec<_>>();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '\\' && index + 1 < chars.len() {
            let next = chars[index + 1];
            match next {
                'n' => {
                    out.push('\n');
                    index += 2;
                }
                'r' => {
                    out.push('\r');
                    index += 2;
                }
                't' => {
                    out.push('\t');
                    index += 2;
                }
                'u' if index + 5 < chars.len() => {
                    let hex = chars[index + 2..index + 6].iter().collect::<String>();
                    if let Ok(code) = u32::from_str_radix(&hex, 16)
                        && let Some(ch) = char::from_u32(code)
                    {
                        out.push(ch);
                        index += 6;
                        continue;
                    }
                    out.push('u');
                    index += 2;
                }
                '\\' => {
                    out.push('\\');
                    index += 2;
                }
                '\'' => {
                    out.push('\'');
                    index += 2;
                }
                '"' => {
                    out.push('"');
                    index += 2;
                }
                other => {
                    out.push(other);
                    index += 2;
                }
            }
        } else {
            out.push(chars[index]);
            index += 1;
        }
    }
    decode_unicode_escapes(&decode_html_entities(&out))
}

fn decode_unicode_escapes(text: &str) -> String {
    let chars = text.chars().collect::<Vec<_>>();
    let mut out = String::with_capacity(text.len());
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '\\' {
            let run_end = (index..chars.len())
                .find(|position| chars[*position] != '\\')
                .unwrap_or(chars.len());
            if run_end + 4 < chars.len() && chars[run_end] == 'u' {
                let hex = chars[run_end + 1..run_end + 5].iter().collect::<String>();
                if let Ok(code) = u32::from_str_radix(&hex, 16)
                    && let Some(ch) = char::from_u32(code)
                {
                    out.push(ch);
                    index = run_end + 5;
                    continue;
                }
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

fn decode_html_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn search_netease(
    agent: &ureq::Agent,
    query: &str,
    limit: usize,
    offset: usize,
    cancel: &CancellationToken,
) -> ProviderResult<Vec<ProviderTrack>> {
    if cancel.is_cancelled() {
        return Err(ProviderError::cancelled());
    }
    let limit_text = limit.to_string();
    let offset_text = offset.to_string();
    let request = with_headers!(
        agent.get("https://music.163.com/api/cloudsearch/pc"),
        HEADERS_NETEASE,
    )
    .query("s", query)
    .query("type", "1")
    .query("limit", &limit_text)
    .query("offset", &offset_text);
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    if cancel.is_cancelled() {
        return Err(ProviderError::cancelled());
    }
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    Ok(parse_netease_search(&value, limit))
}

fn search_tencent(
    agent: &ureq::Agent,
    query: &str,
    limit: usize,
    offset: usize,
    cancel: &CancellationToken,
) -> ProviderResult<Vec<ProviderTrack>> {
    if cancel.is_cancelled() {
        return Err(ProviderError::cancelled());
    }
    let page = (offset / limit.max(1) + 1).to_string();
    let limit_text = limit.to_string();
    let request = with_headers!(
        agent.get("https://c.y.qq.com/soso/fcgi-bin/client_search_cp"),
        HEADERS_TENCENT,
    )
    .query("p", &page)
    .query("n", &limit_text)
    .query("w", query)
    .query("format", "json");
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    if cancel.is_cancelled() {
        return Err(ProviderError::cancelled());
    }
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    Ok(parse_tencent_search(&value, limit))
}

fn search_kugou(
    agent: &ureq::Agent,
    query: &str,
    limit: usize,
    offset: usize,
    cancel: &CancellationToken,
) -> ProviderResult<Vec<ProviderTrack>> {
    if cancel.is_cancelled() {
        return Err(ProviderError::cancelled());
    }
    let page = (offset / limit.max(1) + 1).to_string();
    let limit_text = limit.to_string();
    let request = with_headers!(
        agent.get("https://songsearch.kugou.com/song_search_v2"),
        &[("Referer", "https://www.kugou.com/")],
    )
    .query("keyword", query)
    .query("page", &page)
    .query("pagesize", &limit_text)
    .query("platform", "WebFilter")
    .query("userid", "-1")
    .query("clientver", "2000")
    .query("filter", "2")
    .query("iscorrection", "1")
    .query("privilege_filter", "0");
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    if cancel.is_cancelled() {
        return Err(ProviderError::cancelled());
    }
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    Ok(parse_kugou_search(&value, limit))
}

#[allow(dead_code)]
fn search_kuwo(
    agent: &ureq::Agent,
    query: &str,
    limit: usize,
    offset: usize,
    cancel: &CancellationToken,
) -> ProviderResult<Vec<ProviderTrack>> {
    if cancel.is_cancelled() {
        return Err(ProviderError::cancelled());
    }
    let page = (offset / limit.max(1)).to_string();
    let limit_text = limit.to_string();
    let request = with_headers!(agent.get("https://search.kuwo.cn/r.s"), HEADERS_KUWO)
        .query("all", query)
        .query("ft", "music")
        .query("itemset", "web_2013")
        .query("client", "kt")
        .query("pn", &page)
        .query("rn", &limit_text)
        .query("rformat", "json")
        .query("encoding", "utf8");
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    if cancel.is_cancelled() {
        return Err(ProviderError::cancelled());
    }
    Ok(parse_kuwo_search(&body, limit))
}

fn fetch_lyrics_netease(agent: &ureq::Agent, song_id: &str) -> ProviderResult<ProviderLyrics> {
    let request = with_headers!(
        agent.get("https://music.163.com/api/song/lyric"),
        HEADERS_NETEASE,
    )
    .query("id", song_id)
    .query("lv", "1")
    .query("tv", "1");
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    let lyric = value
        .get("lrc")
        .and_then(|lrc| lrc.get("lyric"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    let translation = value
        .get("tlyric")
        .and_then(|lrc| lrc.get("lyric"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned);
    if lyric.is_empty() && translation.is_none() {
        return Err(ProviderError::not_found("lyrics"));
    }
    Ok(ProviderLyrics {
        lyric,
        translation,
    })
}

fn fetch_lyrics_tencent(agent: &ureq::Agent, song_mid: &str) -> ProviderResult<ProviderLyrics> {
    let request = with_headers!(
        agent.get("https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg"),
        HEADERS_TENCENT,
    )
    .query("songmid", song_mid)
    .query("format", "json")
    .query("nobase64", "1");
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    let lyric =
        decode_maybe_base64_text(value.get("lyric").and_then(Value::as_str).unwrap_or(""));
    let translation = value
        .get("trans")
        .and_then(Value::as_str)
        .map(decode_maybe_base64_text)
        .filter(|text| !text.trim().is_empty());
    let lyric = decode_html_entities(lyric.trim()).trim().to_owned();
    let translation = translation
        .map(|text| decode_html_entities(&text).trim().to_owned())
        .filter(|text| !text.is_empty());
    if lyric.is_empty() && translation.is_none() {
        return Err(ProviderError::not_found("lyrics"));
    }
    Ok(ProviderLyrics {
        lyric,
        translation,
    })
}

fn fetch_lyrics_kugou(
    agent: &ureq::Agent,
    payload: &[&str],
    info: &ProviderTrackInfo,
) -> ProviderResult<ProviderLyrics> {
    let file_hash = payload
        .first()
        .copied()
        .filter(|value| *value != "-")
        .unwrap_or("");
    if file_hash.is_empty() {
        return Err(ProviderError::not_found("lyrics"));
    }
    let mut title = info.title.trim().to_owned();
    let mut artist = info.artist.trim().to_owned();
    let mut duration_ms = info.duration_ms;
    if title.is_empty() || artist.is_empty() || duration_ms == 0 {
        let url = format!(
            "https://m.kugou.com/app/i/getSongInfo.php?cmd=playInfo&hash={file_hash}"
        );
        if let Ok(body) = get_text(agent, &url, HEADERS_KUGOU)
            && let Ok(value) = serde_json::from_str::<Value>(&body)
        {
            if title.is_empty() {
                title = string_field(&value, "songName").unwrap_or(title);
            }
            if artist.is_empty() {
                artist = string_field(&value, "author_name").unwrap_or(artist);
            }
            if duration_ms == 0 {
                duration_ms = number_field(&value, "timeLength").unwrap_or(0);
                if duration_ms > 0 && duration_ms < 10_000 {
                    duration_ms = duration_ms.saturating_mul(1_000);
                }
            }
        }
    }
    if title.is_empty() {
        return Err(ProviderError::not_found("lyrics"));
    }
    let keyword = if artist.is_empty() {
        title.clone()
    } else {
        format!("{artist} - {title}")
    };
    let duration_text = duration_ms.to_string();
    let request = with_headers!(
        agent.get("https://krcs.kugou.com/search"),
        &[("Referer", "https://www.kugou.com/")],
    )
    .query("ver", "1")
    .query("man", "yes")
    .query("client", "mobi")
    .query("keyword", &keyword)
    .query("duration", &duration_text)
    .query("hash", file_hash);
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    let candidate = value
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .ok_or_else(|| ProviderError::not_found("lyrics"))?;
    let id = string_field(candidate, "id").ok_or_else(|| ProviderError::not_found("lyrics"))?;
    let accesskey = string_field(candidate, "accesskey")
        .ok_or_else(|| ProviderError::not_found("lyrics"))?;
    let request = with_headers!(
        agent.get("https://krcs.kugou.com/download"),
        &[("Referer", "https://www.kugou.com/")],
    )
    .query("ver", "1")
    .query("client", "pc")
    .query("id", &id)
    .query("accesskey", &accesskey)
    .query("fmt", "lrc")
    .query("charset", "utf8");
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    let content = string_field(&value, "content")
        .ok_or_else(|| ProviderError::not_found("lyrics"))?;
    let lyric = if content.contains("[00:") {
        content
    } else {
        let bytes = decode_base64(&content)
            .ok_or_else(|| ProviderError::new(ProviderErrorCode::InvalidResponse, "bad lyrics"))?;
        String::from_utf8(bytes)
            .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "bad lyrics"))?
    };
    if lyric.trim().is_empty() {
        return Err(ProviderError::not_found("lyrics"));
    }
    Ok(ProviderLyrics {
        lyric,
        translation: None,
    })
}

fn fetch_lyrics_kuwo_fallback(
    agent: &ureq::Agent,
    info: &ProviderTrackInfo,
) -> ProviderResult<ProviderLyrics> {
    if info.title.trim().is_empty() {
        return Err(ProviderError::not_found("lyrics"));
    }
    let query = format!("{} {}", info.title.trim(), info.artist.trim());
    let cancel = CancellationToken::new();
    if let Ok(tracks) = search_netease(agent, &query, 4, 0, &cancel)
        && let Some(track) = best_matching_track(&tracks, info)
        && let Some(id) = track.id.strip_prefix("wy:")
        && let Ok(lyrics) = fetch_lyrics_netease(agent, id)
    {
        return Ok(lyrics);
    }
    if let Ok(tracks) = search_tencent(agent, &query, 4, 0, &cancel)
        && let Some(track) = best_matching_track(&tracks, info)
        && let Some(mid) = track.id.strip_prefix("tx:")
        && let Ok(lyrics) = fetch_lyrics_tencent(agent, mid)
    {
        return Ok(lyrics);
    }
    Err(ProviderError::not_found("lyrics"))
}

fn fetch_netease_cover_url(agent: &ureq::Agent, song_id: &str) -> ProviderResult<String> {
    let ids = format!("[{song_id}]");
    let request = with_headers!(
        agent
            .get("https://music.163.com/api/song/detail/")
            .query("id", song_id)
            .query("ids", &ids),
        HEADERS_NETEASE,
    );
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    value
        .get("songs")
        .and_then(Value::as_array)
        .and_then(|songs| songs.first())
        .and_then(|song| song.get("album").and_then(|album| album.get("picUrl")))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| ProviderError::not_found("cover"))
}

fn fetch_tencent_cover_url(agent: &ureq::Agent, song_mid: &str) -> ProviderResult<String> {
    let request = with_headers!(
        agent.get("https://c.y.qq.com/v8/fcg-bin/fcg_play_single_song.fcg"),
        HEADERS_TENCENT,
    )
    .query("songmid", song_mid)
    .query("format", "json");
    let mut response = request.call().map_err(map_ureq_error)?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_string()
        .map_err(map_ureq_error)?;
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| ProviderError::new(ProviderErrorCode::InvalidResponse, "invalid json"))?;
    let album_mid = value
        .get("data")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|song| song.get("album"))
        .and_then(|album| album.get("mid"))
        .and_then(Value::as_str)
        .ok_or_else(|| ProviderError::not_found("cover"))?;
    Ok(format!(
        "https://y.gtimg.cn/music/photo_new/T002R500x500M000{album_mid}.jpg"
    ))
}

fn find_cover_url_by_name(agent: &ureq::Agent, info: &ProviderTrackInfo) -> Option<String> {
    if info.title.trim().is_empty() {
        return None;
    }
    let query = format!("{} {}", info.title.trim(), info.artist.trim());
    let cancel = CancellationToken::new();
    if let Ok(tracks) = search_netease(agent, &query, 4, 0, &cancel)
        && let Some(track) = best_matching_track(&tracks, info)
        && let Some(url) = track.cover_url.clone()
    {
        return Some(url);
    }
    if let Ok(tracks) = search_tencent(agent, &query, 4, 0, &cancel)
        && let Some(track) = best_matching_track(&tracks, info)
        && let Some(url) = track.cover_url.clone()
    {
        return Some(url);
    }
    None
}

fn best_matching_track<'a>(
    tracks: &'a [ProviderTrack],
    info: &ProviderTrackInfo,
) -> Option<&'a ProviderTrack> {
    tracks
        .iter()
        .max_by_key(|track| match_score(track, info))
        .filter(|track| match_score(track, info) > 0)
}

fn match_score(track: &ProviderTrack, info: &ProviderTrackInfo) -> u32 {
    let wanted_title = normalize_match_text(&info.title);
    let candidate_title = normalize_match_text(&track.title);
    let wanted_artist = normalize_match_text(&info.artist);
    let candidate_artist = normalize_match_text(&track.artist);
    let mut score = 0;
    if !wanted_title.is_empty()
        && !candidate_title.is_empty()
        && (wanted_title == candidate_title
            || candidate_title.contains(&wanted_title)
            || wanted_title.contains(&candidate_title))
    {
        score += 10;
    }
    if !wanted_artist.is_empty()
        && !candidate_artist.is_empty()
        && (wanted_artist == candidate_artist
            || candidate_artist.contains(&wanted_artist)
            || wanted_artist.contains(&candidate_artist))
    {
        score += 5;
    }
    score
}

fn decode_maybe_base64_text(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.contains("[00:") || trimmed.contains("[ti:") {
        return trimmed.to_owned();
    }
    if let Some(bytes) = decode_base64(trimmed)
        && let Ok(decoded) = String::from_utf8(bytes)
        && (decoded.contains("[00:") || decoded.contains("[ti:"))
    {
        return decoded;
    }
    trimmed.to_owned()
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut output = Vec::with_capacity(input.len() * 3 / 4);
    let mut accumulator = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes() {
        if byte == b'=' || byte.is_ascii_whitespace() {
            continue;
        }
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        accumulator = (accumulator << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push((accumulator >> bits) as u8);
            accumulator &= (1u32 << bits) - 1;
        }
    }
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_page_size_scales_with_requested_limit() {
        assert_eq!(search_per_source(24), 8);
        assert_eq!(search_per_source(60), 20);
        assert_eq!(search_per_source(100), 34);
        assert_eq!(search_per_source(1), 4);
        assert_eq!(search_per_source(500), 34);
    }

    #[test]
    fn parses_search_payloads_from_four_platforms() {
        let netease = serde_json::json!({
            "result": { "songs": [{
                "id": 2668397359u64,
                "name": "晴天",
                "ar": [{"name": "周杰伦"}],
                "al": {"name": "叶惠美", "picUrl": "https://p1.music.126.net/a.jpg"},
                "dt": 269000u64
            }]}
        });
        let tracks = parse_netease_search(&netease, 10);
        assert_eq!(tracks[0].id, "wy:2668397359");
        assert_eq!(tracks[0].artist, "周杰伦");
        assert_eq!(tracks[0].album, "叶惠美");
        assert_eq!(tracks[0].duration_ms, 269_000);

        let tencent = serde_json::json!({
            "data": { "song": { "list": [{
                "songmid": "0039MnYb0qxYhV",
                "songname": "晴天",
                "singer": [{"name": "周杰伦"}],
                "albumname": "叶惠美",
                "albummid": "000MkMni19ClKG",
                "interval": 269
            }]}}
        });
        let tracks = parse_tencent_search(&tencent, 10);
        assert_eq!(tracks[0].id, "tx:0039MnYb0qxYhV");
        assert_eq!(tracks[0].duration_ms, 269_000);
        assert!(tracks[0]
            .cover_url
            .as_deref()
            .unwrap()
            .contains("000MkMni19ClKG"));

        let kugou = serde_json::json!({
            "data": { "lists": [{
                "FileHash": "B3A52A7A958BF0AED0EBFBA2E9A818B7",
                "HQFileHash": "1B56126A8A03924F1DD066259C095CBC",
                "SQFileHash": "0A69169202DE95AAF24A9944CCF0730D",
                "AlbumID": "966846",
                "SongName": "晴天",
                "SingerName": "周杰伦",
                "AlbumName": "叶惠美",
                "Duration": 269,
                "Image": "http://imge.kugou.com/stdmusic/{size}/a.jpg"
            }]}
        });
        let tracks = parse_kugou_search(&kugou, 10);
        assert!(tracks[0].id.starts_with("kg:"));
        assert_eq!(tracks[0].duration_ms, 269_000);
        assert!(tracks[0].cover_url.as_deref().unwrap().contains("500"));

        let kuwo_body = "{'abslist':[{'MUSICRID':'MUSIC_51685512','SONGNAME':'晴天','ARTIST':'周杰伦','ALBUM':'叶惠美','DURATION':'269'}],'total':1}";
        let tracks = parse_kuwo_search(kuwo_body, 10);
        assert_eq!(tracks[0].id, "kw:51685512");
        assert_eq!(tracks[0].artist, "周杰伦");
        assert_eq!(tracks[0].duration_ms, 269_000);
    }

    #[test]
    fn extracts_audio_urls_but_rejects_page_and_image_links() {
        let value = serde_json::json!({
            "data": {
                "link": "https://y.qq.com/v8/playsong.html?songmid=1",
                "url": "http://ws.stream.qqmusic.qq.com/a.mp3?x=1"
            },
            "cover": "https://y.gtimg.cn/a.jpg"
        });
        assert_eq!(
            find_url_in_json(&value).as_deref(),
            Some("http://ws.stream.qqmusic.qq.com/a.mp3?x=1")
        );
        assert_eq!(
            find_url_in_json(&serde_json::json!({"url": "https://y.gtimg.cn/a.jpg"})),
            None
        );
        assert_eq!(
            extract_plain_url("https://kw-bj.kuwo.cn/a.mp3\n"),
            Some("https://kw-bj.kuwo.cn/a.mp3".to_owned())
        );
    }

    #[test]
    fn rejects_kuwo_preview_clip_for_full_length_track() {
        let kuwo_preview = serde_json::json!({
            "code": 200,
            "data": {
                "bitrate": 48,
                "duration": 30,
                "format": "aac",
                "url": "http://car-bj.kuwo.cn/preview.aac"
            }
        });
        let duration = find_json_duration_ms(&kuwo_preview).expect("duration parsed");
        assert_eq!(duration, 30_000);
        assert!(is_preview_duration(duration, 315_064));
        assert!(!is_preview_duration(duration, 31_564));
        assert!(is_preview_size(180_000, 315_064));
        assert!(!is_preview_size(9_000_000, 315_064));
    }

    #[test]
    fn decodes_kugou_base64_lyrics_and_kuwo_escapes() {
        let lyrics = "[00:00.00]晴天\n[00:01.00]故事的小黄花";
        let encoded = "WzAwOjAwLjAwXeaZtOWkqQpbMDA6MDEuMDBd5pWF5LqL55qE5bCP6buE6Iqx";
        let decoded = String::from_utf8(decode_base64(encoded).unwrap()).unwrap();
        assert_eq!(decoded, lyrics);
        assert_eq!(decode_html_entities("晴天&nbsp;Live"), "晴天 Live");
        assert_eq!(decode_kuwo_string(r"Jay\u0026Chou"), "Jay&Chou");
        assert_eq!(decode_kuwo_string(r"Jay\\u0026Chou"), "Jay&Chou");
    }

    #[test]
    fn stream_quality_detects_extension_and_track_ids_roundtrip() {
        assert_eq!(
            stream_quality_for_url("https://x/a.flac?sign=1", "320k"),
            "flac"
        );
        assert_eq!(
            stream_quality_for_url("https://x/a.m4a?sign=1", "320k"),
            "m4a"
        );
        assert_eq!(
            stream_quality_for_url("https://x/a.mp3?sign=1", "320k"),
            "320k"
        );
        assert_eq!(normalize_quality(Some("128k")), "128k");
        assert_eq!(normalize_quality(Some("flac")), "320k");
        assert!(parse_track_id("kg:FILE:HQ:SQ:123:269000").is_some());
        assert!(parse_track_id("wy:2668397359").is_some());
        assert!(parse_track_id("bad").is_none());
    }
}
