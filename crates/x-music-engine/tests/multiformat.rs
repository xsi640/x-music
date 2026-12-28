use std::fs::{self, File};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use opus_pure::{Application, OpusEncoder, OpusHead, OpusTags};
use oxideav_musepack::mpc_decode::{MpcDecodedStream, decode_mpc_stream_tagged};
use oxideav_musepack::sv7_pcm_encode::{Sv7EncoderSettings, encode_sv7_from_pcm_s16};
use oxideav_musepack::sv8_file_encode::{Sv8EncoderSettings, encode_sv8_from_pcm_f64};
use oxideav_wavpack::{
    DecorrProfile, HybridOptions, decode_multichannel_stream, decode_stream, decode_stream_f32,
    decode_stream_with_correction, encode_multichannel_stream, encode_stream_mono_float,
    encode_stream_stereo, encode_stream_stereo_hybrid, set_stream_sample_rate,
};
use symphonia::core::codecs::audio::well_known::{CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_OPUS};
use symphonia::core::codecs::audio::{AudioCodecId, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use x_music_engine::LibraryTrack;
use x_music_engine::library::{MediaFormat, ScanOptions, inspect_audio_file};
use x_music_engine::playback::{PlaybackEngine, PlayerEvent};

const RATE: u32 = 48_000;
const OPUS_PACKET_FRAMES: usize = 960;
const OPUS_PACKETS: usize = 4;
const OPUS_MS: u64 = 80;

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);
static PLAYBACK_LOCK: Mutex<()> = Mutex::new(());

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "x-music-engine-multiformat-{}-{name}-{unique}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn pcm_stereo_f32(frames: usize, rate: u32, left_hz: f32, right_hz: f32) -> Vec<f32> {
    let mut pcm = Vec::with_capacity(frames * 2);
    for frame in 0..frames {
        let time = frame as f32 / rate as f32;
        pcm.push(0.30 * (std::f32::consts::TAU * left_hz * time).sin());
        pcm.push(0.25 * (std::f32::consts::TAU * right_hz * time).sin());
    }
    pcm
}

fn pcm_mono_f32(frames: usize, rate: u32, frequency: f32) -> Vec<f32> {
    (0..frames)
        .map(|frame| {
            let time = frame as f32 / rate as f32;
            0.30 * (std::f32::consts::TAU * frequency * time).sin()
        })
        .collect()
}

fn pcm_stereo_s16(frames: usize) -> Vec<i16> {
    pcm_stereo_f32(frames, RATE, 440.0, 660.0)
        .into_iter()
        .map(|sample| (sample * f32::from(i16::MAX)) as i16)
        .collect()
}

fn opus_head_bytes(channels: u8, pre_skip: u16, input_rate: u32, with_magic: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(19);
    if with_magic {
        out.extend_from_slice(b"OpusHead");
    }
    out.push(if with_magic { 1 } else { 0 });
    out.push(channels);
    out.extend_from_slice(&pre_skip.to_le_bytes());
    out.extend_from_slice(&input_rate.to_le_bytes());
    out.extend_from_slice(&0_i16.to_le_bytes());
    out.push(0);
    out
}

fn encode_ogg_opus(pcm: &[f32]) -> Vec<u8> {
    let mut encoder = OpusEncoder::new(RATE as i32, 2, Application::Audio).unwrap();
    encoder.bitrate_bps = 96_000;
    let mut tags = OpusTags::new();
    tags.push("TITLE", "Opus Ogg Probe").unwrap();
    tags.push("ARTIST", "X-Music Tests").unwrap();
    encoder.encode_ogg_with_tags(pcm, Vec::new(), tags).unwrap()
}

fn encode_caf_opus(pcm: &[f32]) -> Vec<u8> {
    let mut encoder = OpusEncoder::new(RATE as i32, 2, Application::Audio).unwrap();
    encoder.bitrate_bps = 96_000;
    encoder
        .encode_caf(pcm, Cursor::new(Vec::new()))
        .unwrap()
        .into_inner()
}

fn encode_opus_packets(pcm: &[f32]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let mut encoder = OpusEncoder::new(RATE as i32, 2, Application::Audio).unwrap();
    encoder.bitrate_bps = 96_000;
    let pre_skip = OpusHead::for_encoder(&encoder, RATE).pre_skip;
    let mut packets = Vec::new();
    let mut packet = vec![0_u8; opus_pure::MAX_PACKET_BYTES];
    for frame in pcm.chunks(OPUS_PACKET_FRAMES * 2) {
        assert_eq!(frame.len(), OPUS_PACKET_FRAMES * 2);
        let len = encoder
            .encode(frame, OPUS_PACKET_FRAMES, &mut packet)
            .unwrap();
        packets.push(packet[..len].to_vec());
    }
    (opus_head_bytes(2, pre_skip, RATE, true), packets)
}

fn atom(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let size = u32::try_from(payload.len() + 8).unwrap();
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    out
}

fn full_box(version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 4);
    out.push(version);
    out.extend_from_slice(&flags.to_be_bytes()[1..]);
    out.extend_from_slice(body);
    out
}

fn identity_matrix() -> [u8; 36] {
    let values = [0x0001_0000_u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];
    let mut out = [0_u8; 36];
    for (index, value) in values.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&value.to_be_bytes());
    }
    out
}

fn build_mp4_opus(packets: &[Vec<u8>], pre_skip: u16) -> Vec<u8> {
    let total_samples = (packets.len() * OPUS_PACKET_FRAMES) as u32;
    let ftyp = atom(
        b"ftyp",
        &[
            b"isom".as_slice(),
            &0_u32.to_be_bytes(),
            b"isom",
            b"iso2",
            b"mp41",
        ]
        .concat(),
    );

    let build_moov = |chunk_offset: u32| {
        let mut mvhd_body = Vec::new();
        mvhd_body.extend_from_slice(&0_u32.to_be_bytes());
        mvhd_body.extend_from_slice(&0_u32.to_be_bytes());
        mvhd_body.extend_from_slice(&RATE.to_be_bytes());
        mvhd_body.extend_from_slice(&total_samples.to_be_bytes());
        mvhd_body.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
        mvhd_body.extend_from_slice(&0x0100_u16.to_be_bytes());
        mvhd_body.extend_from_slice(&[0_u8; 10]);
        mvhd_body.extend_from_slice(&identity_matrix());
        mvhd_body.extend_from_slice(&[0_u8; 24]);
        mvhd_body.extend_from_slice(&2_u32.to_be_bytes());
        let mvhd = atom(b"mvhd", &full_box(0, 0, &mvhd_body));

        let mut tkhd_body = Vec::new();
        tkhd_body.extend_from_slice(&0_u32.to_be_bytes());
        tkhd_body.extend_from_slice(&0_u32.to_be_bytes());
        tkhd_body.extend_from_slice(&1_u32.to_be_bytes());
        tkhd_body.extend_from_slice(&0_u32.to_be_bytes());
        tkhd_body.extend_from_slice(&total_samples.to_be_bytes());
        tkhd_body.extend_from_slice(&[0_u8; 8]);
        tkhd_body.extend_from_slice(&0_u16.to_be_bytes());
        tkhd_body.extend_from_slice(&0_u16.to_be_bytes());
        tkhd_body.extend_from_slice(&0x0100_u16.to_be_bytes());
        tkhd_body.extend_from_slice(&0_u16.to_be_bytes());
        tkhd_body.extend_from_slice(&identity_matrix());
        tkhd_body.extend_from_slice(&0_u32.to_be_bytes());
        tkhd_body.extend_from_slice(&0_u32.to_be_bytes());
        let tkhd = atom(b"tkhd", &full_box(0, 7, &tkhd_body));

        let mut mdhd_body = Vec::new();
        mdhd_body.extend_from_slice(&0_u32.to_be_bytes());
        mdhd_body.extend_from_slice(&0_u32.to_be_bytes());
        mdhd_body.extend_from_slice(&RATE.to_be_bytes());
        mdhd_body.extend_from_slice(&total_samples.to_be_bytes());
        mdhd_body.extend_from_slice(&0x55C4_u16.to_be_bytes());
        mdhd_body.extend_from_slice(&0_u16.to_be_bytes());
        let mdhd = atom(b"mdhd", &full_box(0, 0, &mdhd_body));

        let mut hdlr_body = Vec::new();
        hdlr_body.extend_from_slice(&0_u32.to_be_bytes());
        hdlr_body.extend_from_slice(b"soun");
        hdlr_body.extend_from_slice(&[0_u8; 12]);
        hdlr_body.extend_from_slice(b"SoundHandler\0");
        let hdlr = atom(b"hdlr", &full_box(0, 0, &hdlr_body));

        let smhd = atom(b"smhd", &full_box(0, 0, &[0_u8; 4]));
        let mut dref_body = Vec::new();
        dref_body.extend_from_slice(&1_u32.to_be_bytes());
        dref_body.extend(atom(b"url ", &full_box(0, 1, &[])));
        let dinf = atom(b"dinf", &atom(b"dref", &full_box(0, 0, &dref_body)));

        let dops = atom(b"dOps", &opus_head_bytes(2, pre_skip, RATE, false));
        let mut sample_entry_body = Vec::new();
        sample_entry_body.extend_from_slice(&[0_u8; 6]);
        sample_entry_body.extend_from_slice(&1_u16.to_be_bytes());
        sample_entry_body.extend_from_slice(&0_u16.to_be_bytes());
        sample_entry_body.extend_from_slice(&0_u16.to_be_bytes());
        sample_entry_body.extend_from_slice(&0_u32.to_be_bytes());
        sample_entry_body.extend_from_slice(&2_u16.to_be_bytes());
        sample_entry_body.extend_from_slice(&16_u16.to_be_bytes());
        sample_entry_body.extend_from_slice(&0_u16.to_be_bytes());
        sample_entry_body.extend_from_slice(&0_u16.to_be_bytes());
        sample_entry_body.extend_from_slice(&(RATE << 16).to_be_bytes());
        sample_entry_body.extend(dops);
        let sample_entry = atom(b"Opus", &sample_entry_body);

        let mut stsd_body = Vec::new();
        stsd_body.extend_from_slice(&1_u32.to_be_bytes());
        stsd_body.extend(sample_entry);
        let stsd = atom(b"stsd", &full_box(0, 0, &stsd_body));

        let mut stts_body = Vec::new();
        stts_body.extend_from_slice(&1_u32.to_be_bytes());
        stts_body.extend_from_slice(&(packets.len() as u32).to_be_bytes());
        stts_body.extend_from_slice(&(OPUS_PACKET_FRAMES as u32).to_be_bytes());
        let stts = atom(b"stts", &full_box(0, 0, &stts_body));

        let mut stsc_body = Vec::new();
        stsc_body.extend_from_slice(&1_u32.to_be_bytes());
        stsc_body.extend_from_slice(&1_u32.to_be_bytes());
        stsc_body.extend_from_slice(&(packets.len() as u32).to_be_bytes());
        stsc_body.extend_from_slice(&1_u32.to_be_bytes());
        let stsc = atom(b"stsc", &full_box(0, 0, &stsc_body));

        let mut stsz_body = Vec::new();
        stsz_body.extend_from_slice(&0_u32.to_be_bytes());
        stsz_body.extend_from_slice(&(packets.len() as u32).to_be_bytes());
        for packet in packets {
            stsz_body.extend_from_slice(&(packet.len() as u32).to_be_bytes());
        }
        let stsz = atom(b"stsz", &full_box(0, 0, &stsz_body));

        let mut stco_body = Vec::new();
        stco_body.extend_from_slice(&1_u32.to_be_bytes());
        stco_body.extend_from_slice(&chunk_offset.to_be_bytes());
        let stco = atom(b"stco", &full_box(0, 0, &stco_body));

        let stbl = atom(b"stbl", &[stsd, stts, stsc, stsz, stco].concat());
        let minf = atom(b"minf", &[smhd, dinf, stbl].concat());
        let mdia = atom(b"mdia", &[mdhd, hdlr, minf].concat());
        let trak = atom(b"trak", &[tkhd, mdia].concat());
        atom(b"moov", &[mvhd, trak].concat())
    };

    let moov_placeholder = build_moov(0);
    let mdat_offset = (ftyp.len() + moov_placeholder.len() + 8) as u32;
    let moov = build_moov(mdat_offset);
    assert_eq!(moov.len(), moov_placeholder.len());

    let mut mdat_payload = Vec::new();
    for packet in packets {
        mdat_payload.extend_from_slice(packet);
    }
    let mdat = atom(b"mdat", &mdat_payload);
    [ftyp, moov, mdat].concat()
}

fn ebml_size(size: usize) -> Vec<u8> {
    for width in 1..=8 {
        let max = (1_usize << (7 * width)) - 2;
        if size <= max {
            let mut out = vec![0_u8; width];
            let mut value = size;
            for index in (0..width).rev() {
                out[index] = (value & 0xFF) as u8;
                value >>= 8;
            }
            out[0] |= 1 << (8 - width);
            return out;
        }
    }
    panic!("EBML element is too large: {size}");
}

fn ebml_id(id: u32) -> Vec<u8> {
    let bytes = id.to_be_bytes();
    let start = bytes.iter().position(|byte| *byte != 0).unwrap_or(3);
    bytes[start..].to_vec()
}

fn ebml_element(id: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = ebml_id(id);
    out.extend(ebml_size(payload.len()));
    out.extend_from_slice(payload);
    out
}

fn ebml_master(id: u32, children: &[Vec<u8>]) -> Vec<u8> {
    ebml_element(id, &children.concat())
}

fn ebml_uint(id: u32, value: u64) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    let start = bytes.iter().position(|byte| *byte != 0).unwrap_or(7);
    ebml_element(id, &bytes[start..])
}

fn ebml_float(id: u32, value: f64) -> Vec<u8> {
    ebml_element(id, &value.to_be_bytes())
}

fn ebml_string(id: u32, value: &str) -> Vec<u8> {
    ebml_element(id, value.as_bytes())
}

fn ebml_binary(id: u32, value: &[u8]) -> Vec<u8> {
    ebml_element(id, value)
}

enum MkvTrackKind {
    Audio,
    Video,
}

struct MkvTrack<'a> {
    number: u64,
    uid: u64,
    kind: MkvTrackKind,
    codec_id: &'a str,
    codec_private: Option<&'a [u8]>,
    channels: u64,
    sample_rate: f64,
    is_default: bool,
    codec_delay_ns: Option<u64>,
    default_duration_ns: Option<u64>,
}

fn mkv_track_element(track: &MkvTrack<'_>) -> Vec<u8> {
    let mut children = vec![
        ebml_uint(0xD7, track.number),
        ebml_uint(0x73C5, track.uid),
        ebml_uint(
            0x83,
            match track.kind {
                MkvTrackKind::Audio => 2,
                MkvTrackKind::Video => 1,
            },
        ),
        ebml_uint(0x88, u64::from(track.is_default)),
        ebml_string(0x86, track.codec_id),
    ];
    if let Some(private) = track.codec_private {
        children.push(ebml_binary(0x63A2, private));
    }
    if let Some(delay) = track.codec_delay_ns {
        children.push(ebml_uint(0x56AA, delay));
    }
    if let Some(duration) = track.default_duration_ns {
        children.push(ebml_uint(0x23E383, duration));
    }
    if track.codec_id == "A_OPUS" {
        children.push(ebml_uint(0x56BB, 80_000_000));
    }
    match track.kind {
        MkvTrackKind::Audio => {
            let audio = vec![
                ebml_float(0xB5, track.sample_rate),
                ebml_uint(0x9F, track.channels),
            ];
            children.push(ebml_master(0xE1, &audio));
        }
        MkvTrackKind::Video => {
            children.push(ebml_master(
                0xE0,
                &[ebml_uint(0xB0, 640), ebml_uint(0xBA, 360)],
            ));
        }
    }
    ebml_master(0xAE, &children)
}

fn mkv_tags(tags: &[(&str, &str)]) -> Option<Vec<u8>> {
    if tags.is_empty() {
        return None;
    }
    let simple = tags
        .iter()
        .map(|(name, value)| {
            ebml_master(
                0x67C8,
                &[ebml_string(0x45A3, name), ebml_string(0x4487, value)],
            )
        })
        .collect::<Vec<_>>();
    Some(ebml_master(0x1254C367, &[ebml_master(0x7373, &simple)]))
}

fn build_matroska(
    doc_type: &str,
    tracks: &[MkvTrack<'_>],
    tags: &[(&str, &str)],
    packets: &[Vec<u8>],
    block_track: u64,
    packet_ms: u64,
) -> Vec<u8> {
    let total_ms = (packets.len() as u64 * packet_ms) as f64;
    let ebml = ebml_master(
        0x1A45DFA3,
        &[
            ebml_uint(0x4286, 1),
            ebml_uint(0x42F7, 1),
            ebml_uint(0x42F2, 4),
            ebml_uint(0x42F3, 8),
            ebml_string(0x4282, doc_type),
            ebml_uint(0x4287, 4),
            ebml_uint(0x4285, 2),
        ],
    );
    let info = ebml_master(
        0x1549A966,
        &[
            ebml_uint(0x2AD7B1, 1_000_000),
            ebml_float(0x4489, total_ms),
            ebml_string(0x4D80, "X-MUSIC tests"),
            ebml_string(0x5741, "X-MUSIC tests"),
        ],
    );
    let tracks_element = ebml_master(
        0x1654AE6B,
        &tracks.iter().map(mkv_track_element).collect::<Vec<_>>(),
    );
    let mut segment_children = vec![info, tracks_element];
    if let Some(tags) = mkv_tags(tags) {
        segment_children.push(tags);
    }
    let mut cluster_children = vec![ebml_uint(0xE7, 0)];
    for (index, packet) in packets.iter().enumerate() {
        let mut block = ebml_size(block_track as usize);
        block.extend_from_slice(&((index as u64 * packet_ms) as i16).to_be_bytes());
        block.push(0x80);
        block.extend_from_slice(packet);
        cluster_children.push(ebml_binary(0xA3, &block));
    }
    segment_children.push(ebml_master(0x1F43B675, &cluster_children));
    let segment = ebml_master(0x18538067, &segment_children);
    [ebml, segment].concat()
}

struct BitWriter {
    bytes: Vec<u8>,
    bit_len: usize,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            bit_len: 0,
        }
    }

    fn write(&mut self, value: u32, bits: usize) {
        for shift in (0..bits).rev() {
            let bit = ((value >> shift) & 1) as u8;
            let byte_index = self.bit_len / 8;
            if byte_index == self.bytes.len() {
                self.bytes.push(0);
            }
            self.bytes[byte_index] |= bit << (7 - (self.bit_len % 8));
            self.bit_len += 1;
        }
    }

    fn finish(self, len: usize) -> Vec<u8> {
        let mut bytes = self.bytes;
        bytes.resize(len, 0);
        bytes
    }
}

fn mp1_frames(frame_count: usize) -> Vec<Vec<u8>> {
    let mut frames = Vec::with_capacity(frame_count);
    for _ in 0..frame_count {
        let mut bits = BitWriter::new();
        for subband in 0..32 {
            bits.write(u32::from(subband == 0), 4);
        }
        bits.write(3, 6);
        for _ in 0..12 {
            bits.write(0b11, 2);
        }
        let mut frame = vec![0xFF, 0xFF, 0x44, 0xC0];
        frame.extend_from_slice(&bits.finish(124));
        assert_eq!(frame.len(), 128);
        frames.push(frame);
    }
    frames
}

fn mp2_frames(frame_count: usize) -> Vec<Vec<u8>> {
    let mut frames = Vec::with_capacity(frame_count);
    for _ in 0..frame_count {
        let mut bits = BitWriter::new();
        for subband in 0..27 {
            let nbal = match subband {
                0..=10 => 4,
                11..=22 => 3,
                _ => 0,
            };
            if nbal == 0 {
                continue;
            }
            bits.write(u32::from(subband == 0), nbal);
            bits.write(0, nbal);
        }
        bits.write(2, 2);
        bits.write(3, 6);
        for _ in 0..12 {
            bits.write(26, 5);
        }
        let mut frame = vec![0xFF, 0xFD, 0x84, 0x00];
        frame.extend_from_slice(&bits.finish(380));
        assert_eq!(frame.len(), 384);
        frames.push(frame);
    }
    frames
}

fn symphonia_codecs() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        registry.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
        registry
    })
}

struct SymphoniaDecode {
    codec: AudioCodecId,
    parameter_rate: Option<u32>,
    parameter_channels: Option<u16>,
    decoded_rate: Option<u32>,
    decoded_channels: Option<u16>,
    decoded_frames: u64,
    packet_count: usize,
    peak: f32,
}

fn decode_symphonia(path: &Path) -> SymphoniaDecode {
    let file = File::open(path).unwrap();
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        hint.with_extension(extension);
    }
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .unwrap_or_else(|error| panic!("probe failed for '{}': {error}", path.display()));
    let track = format
        .default_track(TrackType::Audio)
        .unwrap_or_else(|| panic!("no audio track in '{}'", path.display()));
    let track_id = track.id;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .cloned()
        .unwrap_or_else(|| panic!("no audio parameters in '{}'", path.display()));
    let codec = codec_params.codec;
    let parameter_rate = codec_params.sample_rate;
    let parameter_channels = codec_params
        .channels
        .as_ref()
        .map(|channels| channels.count() as u16);
    let mut decoder = symphonia_codecs()
        .make_audio_decoder(
            &codec_params,
            &AudioDecoderOptions::default().gapless(false),
        )
        .unwrap_or_else(|error| panic!("codec init failed for '{}': {error}", path.display()));

    let mut decoded_frames = 0_u64;
    let mut packet_count = 0_usize;
    let mut peak = 0.0_f32;
    let mut decoded_rate = None;
    let mut decoded_channels = None;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::IoError(error))
                if error.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(error) => panic!("packet read failed for '{}': {error}", path.display()),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = decoder
            .decode(&packet)
            .unwrap_or_else(|error| panic!("decode failed for '{}': {error}", path.display()));
        let frames = decoded.frames();
        if frames == 0 {
            continue;
        }
        decoded_rate = Some(decoded.spec().rate());
        decoded_channels = Some(decoded.spec().channels().count() as u16);
        decoded_frames += frames as u64;
        packet_count += 1;
        let mut samples = vec![0.0_f32; decoded.samples_interleaved()];
        decoded.copy_to_slice_interleaved(&mut samples);
        for sample in samples {
            peak = peak.max(sample.abs());
        }
    }
    SymphoniaDecode {
        codec,
        parameter_rate,
        parameter_channels,
        decoded_rate,
        decoded_channels,
        decoded_frames,
        packet_count,
        peak,
    }
}

fn assert_decode(
    path: &Path,
    codec: AudioCodecId,
    rate: u32,
    channels: u16,
    min_frames: u64,
    min_peak: f32,
) -> SymphoniaDecode {
    let decoded = decode_symphonia(path);
    assert_eq!(decoded.codec, codec);
    assert_eq!(decoded.parameter_rate, Some(rate));
    assert_eq!(decoded.parameter_channels, Some(channels));
    assert_eq!(decoded.decoded_rate, Some(rate));
    assert_eq!(decoded.decoded_channels, Some(channels));
    assert!(
        decoded.decoded_frames >= min_frames,
        "decoded too few frames from {}: {} < {}",
        path.display(),
        decoded.decoded_frames,
        min_frames
    );
    assert!(
        decoded.packet_count > 0,
        "no packets decoded from {}",
        path.display()
    );
    assert!(
        decoded.peak > min_peak,
        "decoded PCM from {} is silent (peak {})",
        path.display(),
        decoded.peak
    );
    decoded
}

fn scan_assert_core(
    path: &Path,
    format: MediaFormat,
    rate: u32,
    duration_ms: u64,
    tolerance_ms: u64,
) -> LibraryTrack {
    let options = ScanOptions {
        read_cover: false,
        read_lyrics: false,
        follow_links: false,
        max_depth: None,
    };
    let track = inspect_audio_file(path, &options)
        .unwrap_or_else(|error| panic!("scan failed for '{}': {error}", path.display()));
    assert_eq!(track.format, format, "format for {}", path.display());
    assert_eq!(
        track.sample_rate_hz,
        Some(rate),
        "rate for {}",
        path.display()
    );
    assert!(
        track.duration_ms.abs_diff(duration_ms) <= tolerance_ms,
        "duration for {}: {} ms (expected {} +/- {})",
        path.display(),
        track.duration_ms,
        duration_ms,
        tolerance_ms
    );
    track
}

fn scan_and_assert(
    path: &Path,
    format: MediaFormat,
    rate: u32,
    channels: u16,
    duration_ms: u64,
    tolerance_ms: u64,
) -> LibraryTrack {
    let track = scan_assert_core(path, format, rate, duration_ms, tolerance_ms);
    assert_eq!(
        track.channels,
        Some(channels),
        "channels for {}",
        path.display()
    );
    track
}

fn assert_engine_probe_duration(path: &Path, duration_ms: u64, tolerance_ms: u64) {
    let mut engine = PlaybackEngine::new().unwrap();
    engine.play_queue(vec![path.to_path_buf()], 0, false);
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut probed = 0_u64;
    while Instant::now() < deadline {
        let snapshot = engine.snapshot();
        if snapshot.duration_ms > 0 {
            probed = snapshot.duration_ms;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    engine.shutdown();
    assert!(
        probed > 0,
        "PlaybackEngine probe returned no duration for {}",
        path.display()
    );
    assert!(
        probed.abs_diff(duration_ms) <= tolerance_ms,
        "PlaybackEngine duration for {}: {} ms (expected {} +/- {})",
        path.display(),
        probed,
        duration_ms,
        tolerance_ms
    );
}

fn is_audio_output_error(message: &str) -> bool {
    message.contains("audio output") || message.contains("output device")
}

fn engine_playback_if_available(path: &Path) -> bool {
    let _guard = PLAYBACK_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut engine = PlaybackEngine::new().unwrap();
    engine.set_volume(0.0);
    engine.play_path(path.to_path_buf());
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut saw_track = false;
    let mut completed = false;
    let mut output_unavailable = None;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        for event in engine.drain_events() {
            match event {
                PlayerEvent::TrackChanged { .. } => saw_track = true,
                PlayerEvent::TrackEnded { .. } => completed = true,
                PlayerEvent::Error { message, .. } if is_audio_output_error(&message) => {
                    output_unavailable = Some(message);
                }
                PlayerEvent::Error { message, .. } => {
                    panic!("PlaybackEngine failed for '{}': {message}", path.display());
                }
                _ => {}
            }
        }
        if completed || output_unavailable.is_some() {
            break;
        }
    }
    engine.shutdown();
    if let Some(message) = output_unavailable {
        eprintln!(
            "skipping hardware playback assertion for '{}': {message}",
            path.display()
        );
        return false;
    }
    assert!(
        saw_track,
        "PlaybackEngine never started '{}'",
        path.display()
    );
    assert!(
        completed,
        "PlaybackEngine never completed '{}' (decode error or timeout)",
        path.display()
    );
    true
}

fn assert_s16_correlation(decoded: &[f64], original: &[f64], minimum: f64) {
    assert_eq!(decoded.len(), original.len());
    let mut dot = 0.0_f64;
    let mut decoded_energy = 0.0_f64;
    let mut original_energy = 0.0_f64;
    for (left, right) in decoded.iter().zip(original.iter()) {
        dot += left * right;
        decoded_energy += left * left;
        original_energy += right * right;
    }
    let correlation = dot / (decoded_energy.sqrt() * original_energy.sqrt());
    assert!(
        correlation.is_finite() && correlation > minimum,
        "decoded waveform correlation {correlation} is below {minimum}"
    );
}

#[test]
fn opus_ogg_is_scanned_decoded_and_played() {
    let dir = TempDir::new("opus-ogg");
    let path = dir.join("tone.opus");
    let pcm = pcm_stereo_f32(OPUS_PACKETS * OPUS_PACKET_FRAMES, RATE, 440.0, 660.0);
    fs::write(&path, encode_ogg_opus(&pcm)).unwrap();

    let track = scan_and_assert(&path, MediaFormat::Opus, RATE, 2, OPUS_MS, 20);
    assert_eq!(track.title, "Opus Ogg Probe");
    assert_eq!(track.artist, "X-Music Tests");
    assert_engine_probe_duration(&path, OPUS_MS, 25);
    assert_decode(
        &path,
        CODEC_ID_OPUS,
        RATE,
        2,
        (OPUS_PACKETS * OPUS_PACKET_FRAMES) as u64,
        0.02,
    );
    engine_playback_if_available(&path);
}

#[test]
fn opus_caf_fixture_is_probed_decoded_and_played() {
    let dir = TempDir::new("opus-caf");
    let path = dir.join("tone.caf");
    let pcm = pcm_stereo_f32(OPUS_PACKETS * OPUS_PACKET_FRAMES, RATE, 440.0, 660.0);
    fs::write(&path, encode_caf_opus(&pcm)).unwrap();

    scan_and_assert(&path, MediaFormat::Caf, RATE, 2, OPUS_MS, 20);
    assert_engine_probe_duration(&path, OPUS_MS, 25);
    assert_decode(
        &path,
        CODEC_ID_OPUS,
        RATE,
        2,
        (OPUS_PACKETS * OPUS_PACKET_FRAMES) as u64,
        0.02,
    );
    engine_playback_if_available(&path);
}

#[test]
fn opus_mp4_fixture_is_probed_decoded_and_played() {
    let dir = TempDir::new("opus-mp4");
    let path = dir.join("tone.mp4");
    let pcm = pcm_stereo_f32(OPUS_PACKETS * OPUS_PACKET_FRAMES, RATE, 440.0, 660.0);
    let (head, packets) = encode_opus_packets(&pcm);
    let pre_skip = u16::from_le_bytes([head[10], head[11]]);
    fs::write(&path, build_mp4_opus(&packets, pre_skip)).unwrap();

    scan_and_assert(&path, MediaFormat::M4a, RATE, 2, OPUS_MS, 20);
    assert_engine_probe_duration(&path, OPUS_MS, 25);
    assert_decode(
        &path,
        CODEC_ID_OPUS,
        RATE,
        2,
        (OPUS_PACKETS * OPUS_PACKET_FRAMES) as u64,
        0.02,
    );
    engine_playback_if_available(&path);
}

#[test]
fn matroska_mka_opus_scans_tags_decodes_and_plays() {
    let dir = TempDir::new("matroska-mka");
    let path = dir.join("tone.mka");
    let pcm = pcm_stereo_f32(OPUS_PACKETS * OPUS_PACKET_FRAMES, RATE, 440.0, 660.0);
    let (head, packets) = encode_opus_packets(&pcm);
    let tracks = [MkvTrack {
        number: 1,
        uid: 1,
        kind: MkvTrackKind::Audio,
        codec_id: "A_OPUS",
        codec_private: Some(&head),
        channels: 2,
        sample_rate: f64::from(RATE),
        is_default: true,
        codec_delay_ns: Some(6_500_000),
        default_duration_ns: Some(20_000_000),
    }];
    let tags = [
        ("TITLE", "Matroska Opus Tone"),
        ("ARTIST", "X-Music Tests"),
        ("ALBUM", "Multiformat"),
    ];
    fs::write(
        &path,
        build_matroska("matroska", &tracks, &tags, &packets, 1, 20),
    )
    .unwrap();

    let track = scan_and_assert(&path, MediaFormat::Matroska, RATE, 2, OPUS_MS, 10);
    assert_eq!(track.title, "Matroska Opus Tone");
    assert_eq!(track.artist, "X-Music Tests");
    assert_eq!(track.album, "Multiformat");
    assert_engine_probe_duration(&path, OPUS_MS, 25);
    assert_decode(
        &path,
        CODEC_ID_OPUS,
        RATE,
        2,
        (OPUS_PACKETS * OPUS_PACKET_FRAMES) as u64,
        0.02,
    );
    engine_playback_if_available(&path);
}

#[test]
fn matroska_webm_opus_scans_decodes_and_plays() {
    let dir = TempDir::new("matroska-webm");
    let path = dir.join("tone.webm");
    let pcm = pcm_stereo_f32(OPUS_PACKETS * OPUS_PACKET_FRAMES, RATE, 440.0, 660.0);
    let (head, packets) = encode_opus_packets(&pcm);
    let tracks = [MkvTrack {
        number: 1,
        uid: 1,
        kind: MkvTrackKind::Audio,
        codec_id: "A_OPUS",
        codec_private: Some(&head),
        channels: 2,
        sample_rate: f64::from(RATE),
        is_default: true,
        codec_delay_ns: Some(6_500_000),
        default_duration_ns: Some(20_000_000),
    }];
    fs::write(&path, build_matroska("webm", &tracks, &[], &packets, 1, 20)).unwrap();

    scan_and_assert(&path, MediaFormat::Matroska, RATE, 2, OPUS_MS, 10);
    assert_engine_probe_duration(&path, OPUS_MS, 25);
    assert_decode(
        &path,
        CODEC_ID_OPUS,
        RATE,
        2,
        (OPUS_PACKETS * OPUS_PACKET_FRAMES) as u64,
        0.02,
    );
    engine_playback_if_available(&path);
}

#[test]
fn matroska_mkv_selects_default_audio_track_and_decodes_mp2() {
    let dir = TempDir::new("matroska-mkv");
    let path = dir.join("movie.mkv");
    let pcm = pcm_stereo_f32(OPUS_PACKETS * OPUS_PACKET_FRAMES, RATE, 440.0, 660.0);
    let (head, _) = encode_opus_packets(&pcm);
    let frames = mp2_frames(3);
    let tracks = [
        MkvTrack {
            number: 1,
            uid: 1,
            kind: MkvTrackKind::Video,
            codec_id: "V_VP9",
            codec_private: None,
            channels: 0,
            sample_rate: 0.0,
            is_default: false,
            codec_delay_ns: None,
            default_duration_ns: Some(33_333_333),
        },
        MkvTrack {
            number: 2,
            uid: 2,
            kind: MkvTrackKind::Audio,
            codec_id: "A_MPEG/L2",
            codec_private: None,
            channels: 2,
            sample_rate: f64::from(RATE),
            is_default: true,
            codec_delay_ns: None,
            default_duration_ns: Some(24_000_000),
        },
        MkvTrack {
            number: 3,
            uid: 3,
            kind: MkvTrackKind::Audio,
            codec_id: "A_OPUS",
            codec_private: Some(&head),
            channels: 2,
            sample_rate: f64::from(RATE),
            is_default: false,
            codec_delay_ns: Some(6_500_000),
            default_duration_ns: Some(20_000_000),
        },
    ];
    let tags = [("TITLE", "Matroska MP2 Tone"), ("ARTIST", "X-Music Tests")];
    fs::write(
        &path,
        build_matroska("matroska", &tracks, &tags, &frames, 2, 24),
    )
    .unwrap();

    let track = scan_and_assert(&path, MediaFormat::Matroska, RATE, 2, 72, 10);
    assert_eq!(track.title, "Matroska MP2 Tone");
    assert_eq!(track.artist, "X-Music Tests");
    assert_engine_probe_duration(&path, 72, 20);
    assert_decode(&path, CODEC_ID_MP2, RATE, 2, 3 * 1152, 0.01);
    engine_playback_if_available(&path);
}

#[test]
fn wavpack_integer_float_and_multichannel_roundtrip_scan_and_play() {
    let dir = TempDir::new("wavpack");
    let frames = 2048_usize;
    let duration_ms = (frames as u64 * 1000) / u64::from(RATE);

    let stereo_pcm = pcm_stereo_s16(frames);
    let stereo_i32 = stereo_pcm
        .iter()
        .map(|sample| i32::from(*sample))
        .collect::<Vec<_>>();
    let wv =
        set_stream_sample_rate(&encode_stream_stereo(&stereo_i32, 1024, 2).unwrap(), RATE).unwrap();
    let stereo_path = dir.join("integer.wv");
    fs::write(&stereo_path, &wv).unwrap();
    assert_eq!(decode_stream(&wv).unwrap(), stereo_i32);
    let track = scan_and_assert(&stereo_path, MediaFormat::WavPack, RATE, 2, duration_ms, 3);
    assert_eq!(track.bit_depth, Some(16));
    assert_engine_probe_duration(&stereo_path, duration_ms, 10);
    engine_playback_if_available(&stereo_path);

    let mono_pcm = pcm_mono_f32(frames, RATE, 330.0);
    let wv_float = set_stream_sample_rate(
        &encode_stream_mono_float(&mono_pcm, 1024, DecorrProfile::Normal).unwrap(),
        RATE,
    )
    .unwrap();
    let float_path = dir.join("float.wv");
    fs::write(&float_path, &wv_float).unwrap();
    assert_eq!(decode_stream_f32(&wv_float).unwrap(), mono_pcm);
    scan_and_assert(&float_path, MediaFormat::WavPack, RATE, 1, duration_ms, 3);
    assert_engine_probe_duration(&float_path, duration_ms, 10);
    engine_playback_if_available(&float_path);

    let mut multichannel_pcm = Vec::with_capacity(frames * 4);
    for frame in 0..frames {
        let time = frame as f32 / RATE as f32;
        for (channel, frequency) in [220.0_f32, 330.0, 440.0, 550.0].into_iter().enumerate() {
            let amplitude = 0.22 - channel as f32 * 0.02;
            multichannel_pcm.push(
                (amplitude * (std::f32::consts::TAU * frequency * time).sin() * f32::from(i16::MAX))
                    as i32,
            );
        }
    }
    let wv_multi = set_stream_sample_rate(
        &encode_multichannel_stream(&multichannel_pcm, 4, 1024, 2).unwrap(),
        RATE,
    )
    .unwrap();
    let multi_path = dir.join("quad.wv");
    fs::write(&multi_path, &wv_multi).unwrap();
    let decoded_multi = decode_multichannel_stream(&wv_multi).unwrap();
    assert_eq!(decoded_multi.channels, 4);
    assert_eq!(decoded_multi.samples, multichannel_pcm);
    scan_and_assert(&multi_path, MediaFormat::WavPack, RATE, 4, duration_ms, 3);
    assert_engine_probe_duration(&multi_path, duration_ms, 10);
    engine_playback_if_available(&multi_path);
}

#[test]
fn wavpack_hybrid_correction_pair_roundtrips_and_plays() {
    let dir = TempDir::new("wavpack-wvc");
    let frames = 2048_usize;
    let duration_ms = (frames as u64 * 1000) / u64::from(RATE);
    let stereo_pcm = pcm_stereo_s16(frames);
    let stereo_i32 = stereo_pcm
        .iter()
        .map(|sample| i32::from(*sample))
        .collect::<Vec<_>>();
    let encoded = encode_stream_stereo_hybrid(
        &stereo_i32,
        1024,
        2,
        &HybridOptions::from_bits_per_sample(4.0),
    )
    .unwrap();
    let wvc = encoded.wvc.expect("correction stream requested");
    let wv = set_stream_sample_rate(&encoded.wv, RATE).unwrap();
    let wvc = set_stream_sample_rate(&wvc, RATE).unwrap();
    assert_eq!(
        decode_stream_with_correction(&wv, &wvc).unwrap(),
        stereo_i32
    );

    let path = dir.join("hybrid.wv");
    fs::write(&path, &wv).unwrap();
    fs::write(dir.join("hybrid.wvc"), &wvc).unwrap();
    scan_and_assert(&path, MediaFormat::WavPack, RATE, 2, duration_ms, 3);
    assert_engine_probe_duration(&path, duration_ms, 10);
    engine_playback_if_available(&path);
}

#[test]
fn musepack_sv7_and_sv8_scan_decode_and_play() {
    let dir = TempDir::new("musepack");
    let frames = 2304_usize;
    let duration_ms = (frames as u64 * 1000) / u64::from(RATE);
    let pcm_i16 = pcm_stereo_s16(frames);
    let pcm_f64 = pcm_i16
        .iter()
        .map(|sample| f64::from(*sample))
        .collect::<Vec<_>>();

    let sv7 = encode_sv7_from_pcm_s16(&pcm_i16, 2, 1, &Sv7EncoderSettings::default()).unwrap();
    let sv7_path = dir.join("sv7.mp+");
    fs::write(&sv7_path, &sv7.bytes).unwrap();
    let decoded_sv7 = decode_mpc_stream_tagged(&sv7.bytes).unwrap();
    assert!(matches!(decoded_sv7, MpcDecodedStream::Sv7(_)));
    assert_eq!(decoded_sv7.channels(), 2);
    assert_eq!(decoded_sv7.sample_rate_hz(), Some(RATE));
    assert_s16_correlation(decoded_sv7.pcm(), &pcm_f64, 0.75);
    scan_and_assert(&sv7_path, MediaFormat::Musepack, RATE, 2, duration_ms, 5);
    assert_engine_probe_duration(&sv7_path, duration_ms, 10);
    engine_playback_if_available(&sv7_path);

    let sv8 = encode_sv8_from_pcm_f64(&pcm_f64, 2, 1, &Sv8EncoderSettings::default()).unwrap();
    let sv8_path = dir.join("sv8.mpc");
    fs::write(&sv8_path, &sv8.bytes).unwrap();
    let decoded_sv8 = decode_mpc_stream_tagged(&sv8.bytes).unwrap();
    assert!(matches!(decoded_sv8, MpcDecodedStream::Sv8(_)));
    assert_eq!(decoded_sv8.channels(), 2);
    assert_eq!(decoded_sv8.sample_rate_hz(), Some(RATE));
    assert_s16_correlation(decoded_sv8.pcm(), &pcm_f64, 0.75);
    scan_and_assert(&sv8_path, MediaFormat::Musepack, RATE, 2, duration_ms, 5);
    assert_engine_probe_duration(&sv8_path, duration_ms, 10);
    engine_playback_if_available(&sv8_path);

    let mpp_path = dir.join("sv8.mpp");
    fs::write(&mpp_path, &sv8.bytes).unwrap();
    scan_and_assert(&mpp_path, MediaFormat::Musepack, RATE, 2, duration_ms, 5);
    assert_eq!(
        decode_mpc_stream_tagged(&fs::read(&mpp_path).unwrap())
            .unwrap()
            .pcm(),
        decoded_sv8.pcm()
    );
}

#[test]
fn mp1_and_mp2_real_frames_scan_decode_and_play() {
    let dir = TempDir::new("mpeg-audio");

    let mp1_frames = mp1_frames(16);
    let mp1_bytes = mp1_frames.concat();
    let mp1_path = dir.join("layer1.mp1");
    fs::write(&mp1_path, &mp1_bytes).unwrap();
    scan_and_assert(&mp1_path, MediaFormat::Mp1, RATE, 1, 128, 5);
    assert_engine_probe_duration(&mp1_path, 128, 10);
    assert_decode(&mp1_path, CODEC_ID_MP1, RATE, 1, 16 * 384, 0.01);
    engine_playback_if_available(&mp1_path);

    let mp2_frames = mp2_frames(5);
    let mp2_bytes = mp2_frames.concat();
    let mp2_path = dir.join("layer2.mp2");
    fs::write(&mp2_path, &mp2_bytes).unwrap();
    scan_and_assert(&mp2_path, MediaFormat::Mp2, RATE, 2, 120, 5);
    assert_engine_probe_duration(&mp2_path, 120, 10);
    assert_decode(&mp2_path, CODEC_ID_MP2, RATE, 2, 5 * 1152, 0.01);
    engine_playback_if_available(&mp2_path);
}
