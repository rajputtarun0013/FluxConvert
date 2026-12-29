use image::{GenericImageView, ImageDecoder};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

pub type Res<T> = Result<T, String>;
pub type Stop = Arc<AtomicBool>;
pub const VIDEO: &str = "Video";
pub const HDR: &str = "iPhone HDR";
pub const AUDIO: &str = "Audio";
pub const IMAGE: &str = "Image";
pub const AUTO: &str = "Smart copy";
pub const AVC: &str = "H.264";
pub const HEVC: &str = "H.265";
pub const PRO: &str = "ProRes 422";
pub const PREF: &str = "Auto • GPU first";
pub const ORIGINAL: &str = "Original";

pub const NONE: &str = "None";

pub const NVIDIA: &str = "NVIDIA NVENC";
pub const CPU: &str = "CPU";
pub const PICS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "avif", "heic", "heif", "bmp", "tiff", "tif", "jxl", "gif",
    "ico", "exr", "tga", "jfif",
];
pub const SOUNDS: &[&str] = &[
    "mp3", "wav", "m4a", "flac", "opus", "aac", "wma", "ogg", "alac", "aiff", "ac3", "eac3", "dts",
    "aif", "mka", "weba", "amr",
];
pub const MOVIES: &[&str] = &[
    "mp4", "mkv", "mov", "webm", "avi", "wmv", "mpg", "mpeg", "m4v", "flv", "m2ts", "ts", "mts",
    "3gp", "vob", "mxf", "ogv", "divx", "m2v", "m2t", "asf", "f4v",
];
pub fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
pub fn kind(p: &Path) -> &'static str {
    let e = ext(p);
    if PICS.contains(&e.as_str()) {
        IMAGE
    } else if SOUNDS.contains(&e.as_str()) {
        AUDIO
    } else {
        VIDEO
    }
}
pub fn tool(name: &str) -> Command {
    let dir = if cfg!(test) {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../FluxConvert/engine")
    } else {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("engine")
    };
    let mut c = Command::new(dir.join(format!("{name}.exe")));
    c.creation_flags(0x08000000)
        .stdin(Stdio::null())
        .args(["-hide_banner", "-v", "error"]);
    c
}
pub fn has_gpu() -> bool {
    tool("ffmpeg")
        .args([
            "-f",
            "lavfi",
            "-i",
            "color=s=256x256",
            "-frames:v",
            "1",
            "-c:v",
            "h264_nvenc",
            "-f",
            "null",
            "-",
        ])
        .output()
        .is_ok_and(|r| r.status.success())
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub source_bps: u64,
    pub custom: Option<&'static str>,
    pub kbps: Option<&'static str>,
    pub index: usize,
    pub title: String,
    pub codec: String,
    pub channels: u64,
    pub on: bool,
    pub primary: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Media {
    pub file: PathBuf,
    pub size: u64,
    pub secs: f64,
    pub v: String,
    pub width: u64,
    pub height: u64,
    pub rate: f64,
    pub hdr: String,
    pub ten: bool,
    pub a: Vec<Track>,
    pub sub: Vec<Track>,
    pub vi: usize,
}
fn lang(code: &str) -> &str {
    match code {
        "eng" | "en" => "English",
        "hin" | "hi" => "Hindi",
        "tam" | "ta" => "Tamil",
        "tel" | "te" => "Telugu",
        "mal" | "ml" => "Malayalam",
        "kan" | "kn" => "Kannada",
        "mar" | "mr" => "Marathi",
        "pan" | "pa" => "Punjabi",
        "ben" | "bn" => "Bengali",
        "guj" | "gu" => "Gujarati",
        "urd" | "ur" => "Urdu",
        "jpn" | "ja" => "Japanese",
        "kor" | "ko" => "Korean",
        "spa" | "es" => "Spanish",
        "fre" | "fra" | "fr" => "French",
        "ger" | "deu" | "de" => "German",
        "chi" | "zho" | "zh" => "Chinese",
        "ara" => "Arabic",
        "rus" => "Russian",
        "ita" => "Italian",
        "por" => "Portuguese",
        "und" | "" => "Untagged",
        _ => code,
    }
}
fn strv(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn num(v: &Value) -> u64 {
    v.as_u64().unwrap_or_default()
}
pub fn probe(path: &Path) -> Res<Media> {
    let kind = ext(path);
    if matches!(kind.as_str(), "jpeg" | "jpg" | "png") {
        if let Ok((w, h)) = image::image_dimensions(path) {
            return Ok(Media {
                file: path.to_owned(),
                size: path.metadata().map(|m| m.len()).unwrap_or_default(),
                v: kind,
                width: w.into(),
                height: h.into(),
                ..Default::default()
            });
        }
    }
    let out = tool("ffprobe")
        .args([
            "-protocol_whitelist",
            "file,pipe",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
            "-i",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("Cannot open engine/ffprobe.exe • {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    let j: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let mut m = Media {
        file: path.to_owned(),
        size: path.metadata().map(|x| x.len()).unwrap_or(0),
        secs: strv(&j["format"]["duration"]).parse().unwrap_or(0.),
        ..Default::default()
    };
    for s in j["streams"].as_array().ok_or("No media found")? {
        let index = num(&s["index"]) as usize;
        let codec = strv(&s["codec_name"]).to_string();
        match strv(&s["codec_type"]) {
            "video" if m.v.is_empty() && num(&s["disposition"]["attached_pic"]) == 0 => {
                m.vi = index;
                m.v = codec;
                m.width = num(&s["width"]);
                m.height = num(&s["height"]);
                let r = strv(&s["avg_frame_rate"]);
                if let Some((a, b)) = r.split_once('/') {
                    m.rate = a.parse::<f64>().unwrap_or(0.) / b.parse::<f64>().unwrap_or(1.).max(1.)
                }
                m.hdr = match strv(&s["color_transfer"]) {
                    "arib-std-b67" => "HLG",
                    "smpte2084" => "PQ",
                    _ => "",
                }
                .into();
                if let Some(data) = s["side_data_list"].as_array() {
                    for it in data {
                        if it["dv_profile"].is_number() {
                            m.hdr = format!(
                                "Dolby Vision {}.{}",
                                num(&it["dv_profile"]),
                                num(&it["dv_bl_signal_compatibility_id"])
                            )
                        }
                        if it["rotation"].as_i64().unwrap_or(0).unsigned_abs() % 180 == 90 {
                            std::mem::swap(&mut m.width, &mut m.height)
                        }
                    }
                }
                m.ten = strv(&s["pix_fmt"]).contains("10")
                    || num(&s["bits_per_raw_sample"]) > 8
                    || !m.hdr.is_empty();
            }
            k @ ("audio" | "subtitle") => {
                let name = lang(strv(&s["tags"]["language"]));
                let t = strv(&s["tags"]["title"]);
                let title = if t.is_empty() || t == name {
                    name.into()
                } else {
                    format!("{name} • {t}")
                };
                let list = if k == "audio" { &mut m.a } else { &mut m.sub };
                list.push(Track {
                    source_bps: strv(&s["bit_rate"]).parse().unwrap_or_default(),
                    custom: None,
                    kbps: None,
                    index,
                    title,
                    codec,
                    channels: num(&s["channels"]),
                    on: true,
                    primary: num(&s["disposition"]["default"]) == 1,
                });
            }
            _ => (),
        }
    }
    if m.v.is_empty() && m.a.is_empty() {
        return Err("No playable media streams".into());
    }
    let idx = m.a.iter().position(|a| a.primary).unwrap_or(0);
    for (i, a) in m.a.iter_mut().enumerate() {
        a.primary = i == idx
    }
    Ok(m)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub fast_mp3: bool,
    pub mode: &'static str,
    pub fmt: &'static str,
    pub codec: &'static str,
    pub speed: &'static str,
    pub res: &'static str,
    pub fps: &'static str,
    pub audio: &'static str,
    pub rate: &'static str,
    pub encoder: &'static str,
    pub tone: &'static str,
    pub quality: u8,
    pub stereo: bool,
    pub preview: bool,
    pub input: &'static str,
    pub depth: &'static str,
    pub scale: &'static str,
}
impl Options {
    pub fn new(mode: &'static str) -> Self {
        Self {
            fast_mp3: mode == VIDEO,
            mode,
            fmt: match mode {
                IMAGE => "JPG",
                AUDIO => "MP3",
                _ => "MP4",
            },
            codec: if mode == HDR { AVC } else { AUTO },
            speed: "Balanced",
            res: ORIGINAL,
            fps: ORIGINAL,
            audio: "Auto",
            rate: "192k",
            encoder: PREF,
            tone: "Natural",
            quality: 90,
            stereo: false,
            preview: false,
            input: "Detect",
            depth: "8-bit",
            scale: ORIGINAL,
        }
    }
    pub fn codecs(&self) -> &'static [&'static str] {
        match (self.mode, self.fmt) {
            (_, "WebM") => &[AUTO, "VP9", "AV1"],
            (_, "AVI") => &[AUTO, "MPEG-4", "MJPEG"],
            (HDR, "MOV") => &[AVC, HEVC, PRO],
            (HDR, _) => &[AVC, HEVC],
            (_, "MOV") => &[AUTO, AVC, HEVC, PRO, "MJPEG"],
            (_, "MKV") => &[AUTO, AVC, HEVC, "AV1", "VP9", "FFV1", "MPEG-4", "VP8"],
            _ => &[AUTO, AVC, HEVC, "AV1", "MPEG-4"],
        }
    }
    pub fn audio_choices(&self) -> &'static [&'static str] {
        match self.fmt {
            "WebM" => &["Auto", "Opus", "Vorbis", NONE],
            "AVI" => &["Auto", "MP3", "PCM", NONE],
            "MKV" => &["Auto", "AAC", "AC3", "Opus", "FLAC", "MP3", "PCM", NONE],
            "MOV" => &["Auto", "AAC", "MP3", "AC3", "PCM", "ALAC", NONE],
            _ => &["Auto", "AAC", "AC3", "MP3", NONE],
        }
    }
    pub fn target(&self, m: &Media) -> &'static str {
        if self.codec != AUTO {
            return self.codec;
        }
        let supported = match self.fmt {
            "MKV" => true,
            "WebM" => matches!(m.v.as_str(), "av1" | "vp9" | "vp8"),
            "MOV" => matches!(m.v.as_str(), "h264" | "hevc" | "prores" | "mjpeg" | "mpeg4"),
            "AVI" => matches!(m.v.as_str(), "mpeg4" | "mjpeg" | "msmpeg4v3"),
            _ => matches!(
                m.v.as_str(),
                "h264" | "hevc" | "av1" | "mpeg4" | "vp9" | "mpeg2video"
            ),
        };
        // A matching short edge is already at the requested resolution.
        // Keep explicit FPS conversions, including variable-to-constant frame rate.
        let size_ok = self.res == ORIGINAL
            || self.res.trim_end_matches('p').parse::<u64>().ok() == Some(m.width.min(m.height));
        if supported && size_ok && self.fps == ORIGINAL {
            return AUTO;
        }
        match self.fmt {
            "WebM" => "VP9",
            "AVI" => "MPEG-4",
            _ => AVC,
        }
    }
    pub fn sub_ok(&self, s: &Track) -> bool {
        match self.fmt {
            "MKV" => true,
            "WebM" => s.codec == "webvtt",
            "AVI" => false,
            _ => text_sub(s),
        }
    }
    pub fn audio_target(&self, a: &Track) -> &'static str {
        if self.mode == AUDIO {
            return match self.fmt {
                "WAV" => "PCM",
                "M4A" | "AAC" => "AAC",
                "OGG" => "Vorbis",
                "OPUS" => "Opus",
                x => x,
            };
        }
        if self.audio == NONE {
            return NONE;
        }
        let requested = a
            .custom
            .filter(|v| self.audio_choices().contains(v))
            .unwrap_or(self.audio);
        if self.mode == VIDEO
            && self.fast_mp3
            && requested == "MP3"
            && a.codec == "mp3"
            && !self.stereo
            && a.source_bps > 0
            && a.kbps
                .unwrap_or(self.rate)
                .trim_end_matches('k')
                .parse::<u64>()
                .is_ok_and(|k| k * 1000 == a.source_bps)
        {
            return "copy";
        }
        if requested != "Auto" {
            return requested;
        }
        let c = a.codec.as_str();
        let copy = match self.fmt {
            "MKV" => true,
            "MOV" => matches!(c, "alac" | "aac" | "mp3" | "ac3" | "eac3") || c.starts_with("pcm_"),
            "WebM" => matches!(c, "opus" | "vorbis"),
            "AVI" => matches!(c, "mp3" | "pcm_s16le" | "ac3"),
            _ => matches!(c, "aac" | "mp3" | "alac" | "ac3" | "eac3"),
        };
        if copy && !self.stereo {
            "copy"
        } else {
            match self.fmt {
                "WebM" => "Opus",
                "AVI" => "MP3",
                _ => "AAC",
            }
        }
    }
    pub fn primary<'a>(&self, m: &'a Media) -> Option<&'a Track> {
        m.a.iter()
            .find(|a| a.primary && a.on)
            .or_else(|| m.a.iter().find(|a| a.on))
    }
}
fn text_sub(s: &Track) -> bool {
    matches!(
        s.codec.as_str(),
        "subrip" | "srt" | "ass" | "ssa" | "mov_text" | "webvtt" | "text"
    )
}
fn audio_codec(c: &mut Command, n: usize, t: &str, rate: &str, stereo: bool, ch: u64) {
    let name = match t {
        "MP3" => "libmp3lame",
        "AAC" => "aac",
        "FLAC" => "flac",
        "AC3" => "ac3",
        "PCM" => "pcm_s16le",
        "Opus" => "libopus",
        "Vorbis" => "libvorbis",
        "ALAC" => "alac",
        "WMA" => "wmav2",
        _ => "copy",
    };
    c.arg(format!("-c:a:{n}")).arg(name);
    if matches!(t, "MP3" | "AAC" | "AC3" | "Opus" | "Vorbis" | "WMA") {
        c.arg(format!("-b:a:{n}")).arg(
            if ch >= 6 && !stereo && rate == "192k" && matches!(t, "AAC" | "AC3" | "Opus") {
                "384k"
            } else {
                rate
            },
        );
    }
    if name != "copy" && (stereo || ch > 2 && matches!(t, "MP3" | "WMA") || ch > 6 && t == "AC3") {
        c.arg(format!("-ac:a:{n}"))
            .arg(if !stereo && t == "AC3" { "6" } else { "2" });
    }
}
fn input(c: &mut Command, m: &Media) {
    c.args(["-protocol_whitelist", "file,pipe", "-i"])
        .arg(&m.file);
}
fn tone_filter(o: &Options, gpu: bool) -> String {
    let fmt = if o.codec == PRO {
        "yuv422p10le"
    } else if o.codec == HEVC && o.depth == "10-bit" {
        "yuv420p10le"
    } else {
        "yuv420p"
    };
    let prefix = match o.input {
        "Force HLG" => {
            "setparams=color_primaries=bt2020:color_trc=arib-std-b67:colorspace=bt2020nc,"
        }
        "Force PQ" => "setparams=color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc,",
        _ => "",
    };
    if gpu {
        let curve = match o.tone {
            "Soft" => "reinhard",
            "Contrast" => "bt.2390",
            _ => "spline",
        };
        format!("{prefix}libplacebo=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv:format={fmt}:tonemapping={curve}:apply_dolbyvision=true,format={fmt}")
    } else {
        let curve = match o.tone {
            "Soft" => "reinhard",
            "Contrast" => "hable",
            _ => "mobius",
        };
        format!("{prefix}zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap={curve}:desat=2,zscale=t=bt709:m=bt709:r=tv:dither=error_diffusion,format={fmt}")
    }
}
fn image_args(c: &mut Command, o: &Options) {
    c.args(["-frames:v", "1", "-an"]);
    if o.scale != ORIGINAL {
        let factor = if o.scale == "50%" { "0.5" } else { "0.25" };
        c.arg("-vf")
            .arg(format!("scale=iw*{factor}:ih*{factor}:flags=lanczos"));
    }
    let q = o.quality;
    match o.fmt {
        "JPG" => {
            c.args(["-c:v", "mjpeg", "-q:v"])
                .arg((2 + (100 - q) as u32 * 28 / 100).to_string());
        }
        "WebP" => {
            c.args(["-c:v", "libwebp", "-quality"]).arg(q.to_string());
        }
        "AVIF" => {
            c.args([
                "-c:v",
                "libaom-av1",
                "-still-picture",
                "1",
                "-cpu-used",
                "6",
                "-crf",
            ])
            .arg(((100 - q) as u32 * 63 / 100).to_string());
        }
        "JXL" => {
            c.args(["-c:v", "libjxl", "-distance"])
                .arg(format!("{:.1}", (100 - q) as f32 / 10.));
        }
        _ => (),
    }
    if o.fmt != "AVIF" && o.fmt != "GIF" {
        c.args(["-f", "image2", "-update", "1"]);
    }
}

fn plan(m: &Media, o: &Options, nv: bool, vulkan: bool) -> Res<Command> {
    let mut c = tool("ffmpeg");
    c.args(["-nostdin", "-n", "-nostats", "-progress", "pipe:1"]);
    input(&mut c, m);
    let map = |c: &mut Command, i: usize| {
        c.arg("-map").arg(format!("0:{i}"));
    };
    if o.mode == AUDIO {
        let a = o.primary(m).ok_or("Choose one audio track to export.")?;
        map(&mut c, a.index);
        audio_codec(&mut c, 0, o.audio_target(a), o.rate, o.stereo, a.channels);
        return Ok(c);
    }
    if m.v.is_empty() {
        return Err("No video or image stream. Choose Audio for this file.".into());
    }
    map(&mut c, m.vi);
    if o.mode == IMAGE {
        image_args(&mut c, o);
        return Ok(c);
    }
    if kind(&m.file) == IMAGE {
        return Err("Choose Image to convert still pictures.".into());
    }
    let t = o.target(m);
    if o.preview {
        c.args(["-t", "5", "-map_chapters", "-1"]);
    }
    if t == AUTO {
        c.args(["-c:v", "copy"]);
    } else {
        if o.mode != HDR && !m.hdr.is_empty() {
            return Err("HDR source. Choose iPhone HDR for SDR output or use Smart copy with original size and FPS to preserve HDR.".into());
        }
        let mut filters = Vec::new();
        if o.mode == HDR {
            if m.hdr.is_empty() && o.input == "Detect" {
                return Err("No HDR tags found. For untagged HDR, choose Force HLG or Force PQ under Input signal.".into());
            }
            if !vulkan && m.hdr.starts_with("Dolby Vision 5.") {
                return Err("Dolby Vision profile 5 requires Vulkan processing.".into());
            }
            filters.push(tone_filter(o, vulkan));
            c.args([
                "-colorspace",
                "bt709",
                "-color_trc",
                "bt709",
                "-color_primaries",
                "bt709",
                "-color_range",
                "tv",
            ]);
        }
        if o.res != ORIGINAL {
            let side = o.res.trim_end_matches('p');
            filters.push(if m.height > m.width {
                format!("scale={side}:-2:flags=lanczos")
            } else {
                format!("scale=-2:{side}:flags=lanczos")
            });
        } else if m.width % 2 != 0 || m.height % 2 != 0 {
            filters.push("pad=ceil(iw/2)*2:ceil(ih/2)*2".into())
        }
        if o.fps != ORIGINAL {
            filters.push(format!("fps={}", o.fps));
        }
        if !filters.is_empty() {
            c.arg("-vf").arg(filters.join(","));
        }
        let main10 = t == HEVC && o.depth == "10-bit";
        let (preset, p, q) = match o.speed {
            "Fast" => ("veryfast", "p2", "24"),
            "High quality" => ("medium", "p6", "17"),
            _ => ("fast", "p4", "20"),
        };
        if nv && matches!(t, AVC | HEVC | "AV1") {
            c.args([
                "-c:v",
                match t {
                    HEVC => "hevc_nvenc",
                    "AV1" => "av1_nvenc",
                    _ => "h264_nvenc",
                },
                "-preset",
                p,
                "-cq",
                q,
                "-b:v",
                "0",
                "-pix_fmt",
                if main10 { "p010le" } else { "yuv420p" },
            ]);
        } else {
            match t {
                AVC | HEVC => {
                    c.args([
                        "-c:v",
                        if t == AVC { "libx264" } else { "libx265" },
                        "-preset",
                        preset,
                        "-crf",
                        q,
                        "-pix_fmt",
                        if main10 { "yuv420p10le" } else { "yuv420p" },
                    ]);
                }
                "AV1" => {
                    c.args([
                        "-c:v",
                        "libsvtav1",
                        "-crf",
                        q,
                        "-preset",
                        if preset == "medium" { "5" } else { "9" },
                        "-pix_fmt",
                        "yuv420p",
                    ]);
                }
                "VP8" | "VP9" => {
                    c.args([
                        "-c:v",
                        if t == "VP9" { "libvpx-vp9" } else { "libvpx" },
                        "-crf",
                        q,
                        "-b:v",
                        if t == "VP9" { "0" } else { "4M" },
                        "-cpu-used",
                        "4",
                        "-deadline",
                        "good",
                        "-pix_fmt",
                        "yuv420p",
                    ]);
                }
                PRO => {
                    c.args([
                        "-c:v",
                        "prores_ks",
                        "-profile:v",
                        "2",
                        "-pix_fmt",
                        "yuv422p10le",
                    ]);
                }
                "FFV1" => {
                    c.args(["-c:v", "ffv1", "-level", "3"]);
                }
                _ => {
                    c.args([
                        "-c:v",
                        if t == "MJPEG" { "mjpeg" } else { "mpeg4" },
                        "-q:v",
                        if q == "17" { "2" } else { "4" },
                    ]);
                }
            }
        }
    }
    if matches!(o.fmt, "MP4" | "MOV")
        && (t == HEVC || t == AUTO && m.v == "hevc" && !m.hdr.starts_with("Dolby"))
    {
        c.args(["-tag:v", "hvc1"]);
    }
    if o.audio != NONE {
        let primary = o.primary(m).map(|a| a.index);
        for (n, a) in m.a.iter().filter(|a| a.on).enumerate() {
            map(&mut c, a.index);
            let audio = o.audio_target(a);
            audio_codec(
                &mut c,
                n,
                audio,
                a.kbps.unwrap_or(o.rate),
                o.stereo,
                a.channels,
            );
            // Use the faster LAME search at the chosen CBR. Keep the streams
            // continuous so encoder delay is applied only once per track.
            if o.mode == VIDEO && o.fast_mp3 && audio == "MP3" {
                c.arg(format!("-compression_level:a:{n}")).arg("7");
            }
            c.arg(format!("-disposition:a:{n}"))
                .arg(if Some(a.index) == primary {
                    "default"
                } else {
                    "0"
                });
        }
    }
    for (n, s) in m.sub.iter().filter(|s| s.on && o.sub_ok(s)).enumerate() {
        map(&mut c, s.index);
        c.arg(format!("-c:s:{n}")).arg(match o.fmt {
            "MP4" | "MOV" => "mov_text",
            "MKV" if s.codec == "mov_text" => "srt",
            _ => "copy",
        });
    }
    Ok(c)
}

pub fn clock(s: f64) -> String {
    let n = s.max(0.) as u64;
    format!("{:02}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
}
pub fn bytes(n: u64) -> String {
    let v = n as f64;
    if v >= 1.0e9 {
        format!("{:.2} GB", v / 1e9)
    } else if v >= 1e6 {
        format!("{:.1} MB", v / 1e6)
    } else {
        format!("{:.1} KB", v / 1e3)
    }
}
pub fn name(m: &Media) -> String {
    m.file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
pub fn folder(m: &Media, dir: Option<&Path>) -> PathBuf {
    dir.map(Path::to_owned)
        .unwrap_or_else(|| m.file.parent().unwrap_or(Path::new(".")).join("Converted"))
}
fn run(
    mut c: Command,
    tmp: &Path,
    stop: &Stop,
    secs: f64,
    label: &str,
    send: &impl Fn(f32, String),
) -> Res<()> {
    let mut child = c
        .arg(tmp)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Unable to start FFmpeg • {e}"))?;
    let stdout = child.stdout.take().unwrap();
    let mut err = child.stderr.take().unwrap();
    let log = thread::spawn(move || {
        let mut s = Vec::new();
        let _ = err.read_to_end(&mut s);
        String::from_utf8_lossy(&s).to_string()
    });
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let mut done = 0.;
    let mut written = 0.;
    let timer = std::time::Instant::now();
    let status = loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cancelled".into());
        }
        for l in rx.try_iter() {
            if let Some(v) = l.strip_prefix("total_size=") {
                written = v.parse::<f64>().unwrap_or(0.);
            }
            if let Some(v) = l.strip_prefix("out_time_us=") {
                done = v.parse::<f64>().unwrap_or(0.) / 1e6;
            }
            if let Some(v) = l.strip_prefix("speed=") {
                let speed = v.trim().trim_end_matches('x').parse::<f64>().unwrap_or(0.);
                let elapsed = timer.elapsed().as_secs_f64();
                let eta =
                    if label.starts_with("Video copy") && secs > 0. && elapsed >= 3. && done > 0. {
                        let remaining = ((secs - done) * elapsed / done).max(0.);
                        let rate = written / elapsed / 1e6;
                        let pace = if elapsed + remaining > 300. && remaining > 1. {
                            "  •  Over 5 min total"
                        } else {
                            ""
                        };
                        format!("  •  {} left  •  {rate:.0} MB/s{pace}", clock(remaining))
                    } else if label.starts_with("Video copy") {
                        String::new()
                    } else if speed > 0. && secs > 0. {
                        format!("  •  {speed:.1}x  •  {} left", clock((secs - done) / speed))
                    } else {
                        String::new()
                    };
                send(
                    (done / secs.max(0.01)).clamp(0., 0.995) as f32,
                    format!("{label}{eta}"),
                );
            }
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        thread::sleep(Duration::from_millis(65));
    };
    let reasons = log.join().unwrap_or_default();
    if status.success() && tmp.metadata().is_ok_and(|f| f.len() > 0) {
        Ok(())
    } else {
        Err(if reasons.trim().is_empty() {
            "Conversion failed or output was empty".to_string()
        } else {
            reasons.chars().take(1600).collect()
        })
    }
}
fn rust_image(m: &Media, o: &Options, tmp: &Path) -> Res<()> {
    let mut reader = image::ImageReader::open(&m.file)
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|e| e.to_string())?;
    let rotation = reader
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(reader).map_err(|e| e.to_string())?;
    img.apply_orientation(rotation);
    if o.scale != ORIGINAL {
        let div = if o.scale == "50%" { 2 } else { 4 };
        let (w, h) = img.dimensions();
        img = img.resize_exact(
            (w / div).max(1),
            (h / div).max(1),
            image::imageops::FilterType::Lanczos3,
        );
    }
    let mut f = std::io::BufWriter::new(std::fs::File::create_new(tmp).map_err(|e| e.to_string())?);
    if o.fmt == "JPG" {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, o.quality)
            .encode_image(&img.to_rgb8())
    } else {
        img.write_to(&mut f, image::ImageFormat::Png)
    }
    .map_err(|e| e.to_string())?;
    std::io::Write::flush(&mut f).map_err(|e| e.to_string())
}
pub fn convert(
    m: &Media,
    o: &Options,
    dir: Option<&Path>,
    gpu: bool,
    stop: &Stop,
    send: impl Fn(f32, String),
) -> Res<(PathBuf, String)> {
    let started = std::time::Instant::now();
    let dest = folder(m, dir);
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let stem = m.file.file_stem().unwrap_or_default().to_string_lossy();
    let suffix = if o.preview {
        " - preview"
    } else if o.mode == HDR {
        " - SDR"
    } else {
        ""
    };
    let extn = o.fmt.to_lowercase();
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp = dest.join(format!(".flux-{}-{unique}.{extn}", std::process::id()));
    let native = o.mode == IMAGE
        && matches!(o.fmt, "JPG" | "PNG")
        && matches!(ext(&m.file).as_str(), "png" | "jpeg" | "jpg");
    let mut method = "Rust image".to_owned();
    let mut result = Err("Skipped".into());
    if native {
        send(0., method.clone());
        result = rust_image(m, o, &tmp);
    }
    if result.is_err() && !stop.load(Ordering::Relaxed) {
        let video = matches!(o.mode, VIDEO | HDR);
        let nv = video
            && (o.encoder == NVIDIA || o.encoder == PREF && gpu)
            && matches!(o.target(m), AVC | HEVC | "AV1");
        let vulkan = o.mode == HDR && o.encoder != CPU;
        let mut paths = vec![(nv, vulkan)];
        if nv && vulkan {
            paths.push((false, true));
        }
        if nv || vulkan {
            paths.push((false, false));
        }
        for (i, (n, v)) in paths.into_iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            if tmp.exists() {
                std::fs::remove_file(&tmp).map_err(|e| e.to_string())?;
            }
            let c = plan(m, o, n, v)?;
            method = match o.mode {
                AUDIO => "Audio export",
                IMAGE => "Image export",
                _ if o.target(m) == AUTO => "Video copy",
                _ if v && n => "Vulkan + NVENC",
                _ if n => "NVENC",
                _ if v => "Vulkan + CPU",
                _ => "CPU encode",
            }
            .into();
            if i > 0 {
                method += " (fallback)"
            }
            if video && o.audio != NONE {
                let mut changed = Vec::new();
                for a in m.a.iter().filter(|a| a.on) {
                    let codec = match o.audio_target(a) {
                        "MP3" if o.mode == VIDEO && o.fast_mp3 => "Fast MP3",
                        other => other,
                    };
                    if codec != "copy" && !changed.contains(&codec) {
                        changed.push(codec)
                    }
                }
                if !changed.is_empty() {
                    method.push_str(" + ");
                    method.push_str(&changed.join(" / "));
                }
            }
            send(0., method.clone());
            result = run(
                c,
                &tmp,
                stop,
                if o.preview { 5f64.min(m.secs) } else { m.secs },
                &method,
                &send,
            );
            if result.is_ok() {
                break;
            }
        }
    }
    if stop.load(Ordering::Relaxed) {
        result = Err("Cancelled".into())
    }
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    for n in 0..10000 {
        let extra = if n == 0 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let out = dest.join(format!("{stem}{suffix}{extra}.{extn}"));
        if out.exists() {
            continue;
        }
        match std::fs::rename(&tmp, &out) {
            Ok(_) => {
                if o.mode == VIDEO {
                    let elapsed = started.elapsed().as_secs_f64();
                    method.push_str(&if elapsed < 60. {
                        format!("  •  {elapsed:.1}s")
                    } else {
                        format!("  •  {}", clock(elapsed))
                    });
                }
                return Ok((out, method));
            }
            Err(_) if out.exists() => continue,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e.to_string());
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err("Too many files with the same name.".into())
}
pub fn compare(m: &Media, o: &Options) -> Res<(image::RgbaImage, image::RgbaImage)> {
    if m.hdr.is_empty() && o.input == "Detect" {
        return Err("Select a tagged HDR clip or set its input signal first.".into());
    }
    let frame = |f: &str| -> Res<image::RgbaImage> {
        let mut c = tool("ffmpeg");
        c.arg("-ss").arg(format!("{:.3}", m.secs * 0.32));
        input(&mut c, m);
        let r = c
            .arg("-map")
            .arg(format!("0:{}", m.vi))
            .arg("-vf")
            .arg(format!(
                "{f}scale=960:640:force_original_aspect_ratio=decrease"
            ))
            .args([
                "-frames:v",
                "1",
                "-c:v",
                "png",
                "-f",
                "image2pipe",
                "pipe:1",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !r.status.success() {
            return Err(String::from_utf8_lossy(&r.stderr).to_string());
        }
        image::load_from_memory(&r.stdout)
            .map(|i| i.to_rgba8())
            .map_err(|e| e.to_string())
    };
    let raw = frame("")?;
    let sdr = if o.encoder == CPU {
        frame(&(tone_filter(o, false) + ","))?
    } else {
        frame(&(tone_filter(o, true) + ",")).or_else(|_| frame(&(tone_filter(o, false) + ",")))?
    };
    Ok((raw, sdr))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn track_rules() {
        let mut m = Media {
            v: "h264".into(),
            ..Default::default()
        };
        let mut o = Options::new(VIDEO);
        assert_eq!(o.target(&m), AUTO);
        m.v = "vp9".into();
        assert_eq!(o.target(&m), AUTO);
        m.v = "vp8".into();
        assert_eq!(o.target(&m), AVC);
        let mut a = Track {
            codec: "dts".into(),
            ..Default::default()
        };
        assert_eq!(o.audio_target(&a), "AAC");
        a.codec = "aac".into();
        assert_eq!(o.audio_target(&a), "copy");
        o.fmt = "MKV";
        assert_eq!(o.target(&m), AUTO);
        o.res = "720p";
        assert_ne!(o.target(&m), AUTO);
    }
    #[test]
    fn fast_mp3_plan() {
        let mut m = Media {
            v: "hevc".into(),
            width: 3840,
            height: 2160,
            file: "test.mkv".into(),
            ..Default::default()
        };
        let mut opt = Options::new(VIDEO);
        opt.res = "2160p";
        opt.audio = "MP3";
        m.a.push(Track {
            index: 1,
            codec: "aac".into(),
            on: true,
            channels: 6,
            ..Default::default()
        });
        m.a.push(Track {
            index: 2,
            codec: "mp3".into(),
            source_bps: 192000,
            on: true,
            channels: 2,
            ..Default::default()
        });
        let args = |o: &Options| {
            plan(&m, o, false, false)
                .unwrap()
                .get_args()
                .map(|v| v.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let fast = args(&opt);
        assert!(fast.contains("-c:v copy"));
        assert!(fast.contains("-compression_level:a:0 7"));
        assert!(fast.contains("-c:a:1 copy"));
        assert!(!fast.contains("-compression_level:a:1"));
        opt.fast_mp3 = false;
        assert!(!args(&opt).contains("compression_level"));
        opt.fast_mp3 = true;
        opt.res = "1080p";
        assert_eq!(opt.target(&m), AVC);
        assert!(!Options::new(HDR).fast_mp3);
    }
    #[test]
    fn benchmark_movie_if_supplied() {
        let Some(path) = std::env::var_os("FLUX_BENCH") else {
            return;
        };
        let path = PathBuf::from(path);
        let m = probe(&path).unwrap();
        let mut o = Options::new(VIDEO);
        o.audio = "MP3";
        let (dest, method) = convert(&m, &o, None, false, &Stop::default(), |p, s| {
            if p > 0.0 && p < 0.01 {
                println!("{s}");
            }
        })
        .unwrap();
        println!("{} -> {}", method, dest.display());
        let out = probe(&dest).unwrap();
        assert_eq!((m.width, m.height, m.v), (out.width, out.height, out.v));
        assert!((m.secs - out.secs).abs() < 0.12);
        assert_eq!(m.a.len(), out.a.len());
        assert!(out.a.iter().all(|a| a.codec == "mp3"));
    }
    #[test]
    #[ignore = "requires local FFmpeg and fixtures"]
    fn fixtures() {
        let dir = PathBuf::from(std::env::var("FLUX_TEST").unwrap());
        let out = dir.join("checks");
        let stop = Stop::default();
        let gpu = has_gpu();
        println!("NVENC {gpu}");
        let go = |m: &Media, o: &Options| {
            let (p, how) = convert(m, o, Some(&out), gpu, &stop, |_, _| {}).unwrap();
            println!("{how} -> {}", p.display());
            probe(&p).unwrap()
        };
        let mut m = probe(&dir.join("movie.mkv")).unwrap();
        assert_eq!(m.a.len(), 2);
        m.a[0].on = false;
        m.a[1].primary = true;
        if dir.join("subs.mkv").exists() {
            let with_sub = probe(&dir.join("subs.mkv")).unwrap();
            let mut settings = Options::new(VIDEO);
            let output = go(&with_sub, &settings);
            assert_eq!(output.sub[0].codec, "mov_text");
            settings.audio = "MP3";
            for track in &output.a {
                assert_eq!(settings.audio_target(track), "MP3")
            }
        }
        let wav = crate::listen::sample(&m.file, m.a[1].index, m.secs).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert!(wav.len() > 10000);
        let mut o = Options::new(VIDEO);
        let f = go(&m, &o);
        assert_eq!(f.v, "h264");
        assert_eq!(f.a.len(), 1);
        assert_eq!(f.a[0].title, "Hindi");
        m.a[0].on = true;
        m.a[0].primary = false;
        o.audio = "AAC";
        let f = go(&m, &o);
        assert_eq!(f.a.len(), 2);
        assert!(f.a[1].primary);
        assert_eq!(f.a[1].codec, "aac");
        for fmt in [
            "MP3", "M4A", "WAV", "OGG", "OPUS", "FLAC", "AAC", "WMA", "AC3",
        ] {
            let mut opt = Options::new(AUDIO);
            opt.fmt = fmt;
            go(&m, &opt);
        }
        // Transcode only the AAC stream. Keep the source video and the second audio track.
        o.audio = "Auto";
        m.a[0].custom = Some("MP3");
        m.a[0].kbps = Some("256k");
        let result = go(&m, &o);
        assert_eq!(result.v, "h264");
        assert_eq!(result.a[0].codec, "mp3");
        assert_eq!(result.a[1].codec, "ac3");
        assert_eq!(result.a[0].title, "English");
        assert!(result.a[1].primary);
        m.a[0].custom = None;
        m.a[0].kbps = None;
        m.a[1].on = false;
        o.audio = "MP3";
        o.rate = "320k";
        for fmt in ["MP4", "MKV", "MOV"] {
            o.fmt = fmt;
            let f = go(&m, &o);
            assert_eq!(f.a.len(), 1);
            assert_eq!(f.a[0].codec, "mp3");
            assert_eq!(f.v, "h264");
        }
        let p = probe(&dir.join("photo.png")).unwrap();
        for fmt in ["JPG", "WebP", "AVIF", "JXL", "BMP", "TIFF", "GIF"] {
            let mut pic = Options::new(IMAGE);
            pic.fmt = fmt;
            go(&p, &pic);
        }
        let h = probe(&dir.join("hlg.mov")).unwrap();
        assert_eq!(h.hdr, "HLG");
        let mut hdr = Options::new(HDR);
        let (a, b) = compare(&h, &hdr).unwrap();
        assert_ne!(a.as_raw(), b.as_raw());
        if dir.join("portrait.mov").is_file() {
            let portrait = probe(&dir.join("portrait.mov")).unwrap();
            let converted = go(&portrait, &hdr);
            assert_eq!(
                (converted.width, converted.height, converted.rate),
                (2160, 3840, 60.)
            );
            assert_eq!(converted.a.len(), 1);
        }
        let mut ten = hdr.clone();
        ten.codec = HEVC;
        ten.depth = "10-bit";
        ten.audio = "MP3";
        let f = go(&h, &ten);
        assert!(f.ten);
        assert_eq!(f.hdr, "");
        assert_eq!(f.a[0].codec, "mp3");
        let cancelled = Stop::default();
        let r = convert(&h, &hdr, Some(&out), gpu, &cancelled, |_, _| {
            cancelled.store(true, Ordering::Relaxed)
        });
        assert_eq!(r.unwrap_err(), "Cancelled");
        for enc in [PREF, CPU] {
            hdr.encoder = enc;
            let f = go(&h, &hdr);
            assert_eq!(f.rate, 60.);
            assert_eq!(f.hdr, "");
            assert_eq!(f.a.len(), 1);
        }
    }
}
