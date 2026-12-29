#![windows_subsystem = "windows"]
mod listen;
mod media;
mod paint;
use eframe::egui::*;
use media::Options;
use media::*;
use paint::*;
use rfd::FileDialog;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::Ordering,
        mpsc::{channel, Receiver, Sender},
    },
    thread,
    time::Duration,
};
enum Msg {
    Sound(u64, Res<Vec<u8>>),
    Gpu(bool),
    Found(Vec<PathBuf>),
    Scanned(usize, Res<Media>),
    Progress(usize, f32, String),
    Done(usize, Res<(PathBuf, String)>),
    End,
    Compare(Res<(image::RgbaImage, image::RgbaImage)>),
}
struct Item {
    id: usize,
    path: PathBuf,
    m: Option<Media>,
    err: String,
    status: String,
    output: Option<PathBuf>,
    progress: f32,
}
struct App {
    player: listen::Player,
    items: Vec<Item>,
    seq: usize,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    scanner: Sender<(usize, PathBuf)>,
    gpu: Option<bool>,
    o: Options,
    dir: Option<PathBuf>,
    active: bool,
    stop: Stop,
    tracks: Option<usize>,
    error: String,
    busy: bool,
    preview: Option<(TextureHandle, TextureHandle)>,
    split: f32,
    closing: bool,
    scan_dirs: usize,
}
fn open(p: &Path) {
    if p.exists() {
        let _ = std::process::Command::new("explorer.exe").arg(p).spawn();
    }
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn region(ui: &mut Ui, r: Rect, id: impl std::hash::Hash) -> Ui {
    let mut u = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .id_salt(id)
            .layout(Layout::top_down(Align::Min)),
    );
    u.set_clip_rect(r.intersect(ui.clip_rect()));
    u
}
fn choice(ui: &mut Ui, key: &str, value: &mut &'static str, items: &[&'static str]) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        let (label_rect, _) = ui.allocate_exact_size(vec2(100., 32.), Sense::hover());
        text(
            ui.painter(),
            label_rect.left_center(),
            Align2::LEFT_CENTER,
            key,
            14.,
            SOFT,
        );
        ComboBox::from_id_salt(key)
            .width((w - 115.).max(110.))
            .selected_text(*value)
            .show_ui(ui, |ui| {
                for &i in items {
                    ui.selectable_value(value, i, i);
                }
            });
    });
}
fn heading(ui: &mut Ui, s: &str) {
    ui.add_space(3.);
    ui.label(RichText::new(s).size(12.).color(PURPLE).strong());
    ui.add_space(1.);
}
fn tip(ui: &mut Ui, s: &str) {
    ui.add_space(4.);
    Frame::new()
        .fill(Color32::from_rgb(31, 35, 47))
        .corner_radius(9)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(s).size(13.).color(SOFT));
        });
}
fn formats(o: &mut Options, ui: &mut Ui, gpu: bool, items: &[Item]) {
    let fmt = o.fmt;
    let supported: &[&str] = match o.mode {
        IMAGE => &["JPG", "PNG", "WebP", "AVIF", "JXL", "TIFF", "BMP", "GIF"],
        AUDIO => &[
            "MP3", "WAV", "M4A", "FLAC", "OPUS", "AAC", "OGG", "AC3", "WMA",
        ],
        HDR => &["MP4", "MOV"],
        _ => &["MP4", "MKV", "MOV", "WebM", "AVI"],
    };
    choice(ui, "Format", &mut o.fmt, supported);
    if fmt != o.fmt {
        o.codec = o.codecs()[0];
        o.audio = "Auto";
    }
    if o.mode == IMAGE {
        choice(ui, "Resize", &mut o.scale, &[ORIGINAL, "50%", "25%"]);
        if matches!(o.fmt, "WebP" | "JPG" | "AVIF" | "JXL") {
            ui.add_space(8.);
            ui.label("Image quality");
            ui.spacing_mut().slider_width = ui.available_width() - 58.;
            ui.add(Slider::new(&mut o.quality, 10..=100).suffix("%"));
        }
        tip(ui,"Exports one still image per file. Use PNG or WebP to keep transparency. Animated files and videos export their first frame.");
        return;
    }
    if o.mode != AUDIO {
        let list = o.codecs();
        choice(ui, "Video codec", &mut o.codec, list);
        let list = o.audio_choices();
        choice(ui, "Audio codec", &mut o.audio, list);
        if !matches!(o.audio, "Auto" | "PCM" | "ALAC" | "FLAC" | NONE) {
            choice(
                ui,
                "Audio bitrate",
                &mut o.rate,
                &["96k", "128k", "160k", "192k", "256k", "320k"],
            );
        }
        let per_track_mp3 = o.audio != NONE
            && items
                .iter()
                .filter_map(|item| item.m.as_ref())
                .any(|m| m.a.iter().any(|a| a.on && a.custom == Some("MP3")));
        if o.mode == VIDEO && (o.audio == "MP3" || per_track_mp3) {
            ui.checkbox(&mut o.fast_mp3, "Fast MP3")
                .on_hover_text("Keeps the selected bitrate and can reuse matching MP3 tracks. Turn off for standard LAME encoding.");
            if o.fast_mp3 {
                ui.label(
                    RichText::new(
                        "Faster encoding at the same bitrate. Audio quality may vary slightly.",
                    )
                    .size(12.5)
                    .color(SOFT),
                );
            }
        }
        if o.codec == HEVC {
            choice(ui, "Color depth", &mut o.depth, &["8-bit", "10-bit"]);
        }
        choice(
            ui,
            "Resolution",
            &mut o.res,
            &[ORIGINAL, "2160p", "1440p", "1080p", "720p", "480p", "360p"],
        );
        choice(
            ui,
            "Frame rate",
            &mut o.fps,
            &[ORIGINAL, "24", "25", "30", "50", "60", "120"],
        );
        if o.mode == HDR {
            heading(ui, "TONE MAPPING");
            choice(
                ui,
                "Input signal",
                &mut o.input,
                &["Detect", "Force HLG", "Force PQ"],
            );
            choice(ui, "Look", &mut o.tone, &["Natural", "Soft", "Contrast"]);
        }
        if o.codec == AUTO && o.res == ORIGINAL && o.fps == ORIGINAL {
            let encodes = items
                .iter()
                .filter_map(|e| e.m.as_ref())
                .filter(|m| !m.v.is_empty() && o.target(m) != AUTO)
                .count();
            if encodes > 0 {
                tip(ui,&format!("{encodes} file(s) need video encoding for {}. This can take longer than 5 minutes. MKV can keep the original video.",o.fmt));
            } else {
                tip(ui,"Smart copy skips video encoding. Use Tracks to keep only the languages you need.");
            }
        } else {
            choice(
                ui,
                "Quality",
                &mut o.speed,
                &["Fast", "Balanced", "High quality"],
            );
        }
        if matches!(o.codec, AUTO | AVC | HEVC | "AV1") || o.mode == HDR {
            choice(
                ui,
                "Encoder",
                &mut o.encoder,
                if gpu {
                    &[PREF, NVIDIA, CPU]
                } else {
                    &[PREF, CPU]
                },
            );
        }
    }
    if o.audio != NONE {
        if o.mode == AUDIO && !matches!(o.fmt, "FLAC" | "WAV") {
            choice(
                ui,
                "Bitrate",
                &mut o.rate,
                &["96k", "128k", "160k", "192k", "256k", "320k"],
            );
        }
        if o.audio == "MP3" || o.fmt == "MP3" {
            ui.label(
                RichText::new("MP3 converts surround sound to stereo.")
                    .size(13.)
                    .color(SOFT),
            );
        } else {
            ui.checkbox(&mut o.stereo, "Mix down to stereo");
        }
    }
    if o.mode == AUDIO {
        tip(ui,"The default track of each file is exported. Click Tracks on a movie to choose a different language.")
    }
    if o.mode == HDR {
        tip(ui,"Rec.709 SDR output. Detect reads HLG, PQ and Dolby Vision tags. Use Force only if you know the source signal.")
    }
    if o.mode == VIDEO {
        ui.label(
            RichText::new(
                "Use Tracks to set a different codec for each language or select subtitles.",
            )
            .size(13.)
            .color(SOFT),
        );
    }
}
fn collect(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(list) = dir.read_dir() {
        for p in list.flatten().map(|e| e.path()) {
            if p.is_file()
                && [MOVIES, SOUNDS, PICS]
                    .iter()
                    .any(|a| a.contains(&ext(&p).as_str()))
            {
                files.push(p)
            }
        }
    }
    files.sort();
    files
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme(&cc.egui_ctx);
        let (tx, rx) = channel();
        let (scanner, recv) = channel::<(usize, PathBuf)>();
        let t = tx.clone();
        let ctx = cc.egui_ctx.clone();
        thread::spawn(move || {
            while let Ok((id, path)) = recv.recv() {
                if t.send(Msg::Scanned(id, probe(&path))).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        let t = tx.clone();
        let ctx = cc.egui_ctx.clone();
        thread::spawn(move || {
            let _ = t.send(Msg::Gpu(has_gpu()));
            ctx.request_repaint();
        });
        let mut app = Self {
            player: Default::default(),
            items: vec![],
            seq: 0,
            tx,
            rx,
            scanner,
            gpu: None,
            o: Options::new(VIDEO),
            dir: None,
            active: false,
            stop: Stop::default(),
            tracks: None,
            error: String::new(),
            busy: false,
            preview: None,
            split: 0.5,
            closing: false,
            scan_dirs: 0,
        };
        let paths = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .filter(|p| p.exists())
            .collect();
        app.add(paths);
        app
    }
    fn add(&mut self, paths: Vec<PathBuf>) {
        if self.active || paths.is_empty() {
            return;
        }
        if self.items.is_empty() && self.o.mode == VIDEO && !paths.is_empty() {
            if paths.iter().all(|p| kind(p) == IMAGE) {
                self.o = Options::new(IMAGE)
            }
            if paths.iter().all(|p| kind(p) == AUDIO) {
                self.o = Options::new(AUDIO)
            }
        }
        for path in paths {
            if path.is_dir() {
                let tx = self.tx.clone();
                self.scan_dirs += 1;
                thread::spawn(move || {
                    let _ = tx.send(Msg::Found(collect(&path)));
                });
                continue;
            }
            if self.items.iter().any(|e| e.path == path) {
                continue;
            }
            self.seq += 1;
            let _ = self.scanner.send((self.seq, path.clone()));
            self.items.push(Item {
                id: self.seq,
                path,
                m: None,
                err: String::new(),
                status: "Reading file…".into(),
                output: None,
                progress: 0.,
            });
        }
    }
    fn browse(&mut self) {
        if let Some(files) = FileDialog::new()
            .add_filter("Media", &[MOVIES, SOUNDS, PICS].concat())
            .add_filter("All files", &["*"])
            .pick_files()
        {
            self.add(files)
        }
    }
    fn scan(&mut self, ctx: &Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Sound(key, r) => {
                    if key == self.player.generation {
                        self.player.play(r)
                    }
                }
                Msg::Gpu(g) => self.gpu = Some(g),
                Msg::Found(p) => {
                    self.scan_dirs -= 1;
                    if p.is_empty() {
                        self.error = "No supported files in this folder.".into()
                    } else {
                        self.add(p)
                    }
                }
                Msg::Scanned(id, r) => {
                    if let Some(e) = self.items.iter_mut().find(|e| e.id == id) {
                        match r {
                            Ok(m) => {
                                e.m = Some(m);
                                e.status.clear()
                            }
                            Err(s) => {
                                e.err = s;
                                e.status = "Cannot read file".into()
                            }
                        }
                    }
                }
                Msg::Progress(id, x, s) => {
                    if let Some(e) = self.items.iter_mut().find(|e| e.id == id) {
                        e.progress = x;
                        e.status = s
                    }
                }
                Msg::Done(id, r) => {
                    if let Some(e) = self.items.iter_mut().find(|e| e.id == id) {
                        match r {
                            Ok((out, method)) => {
                                e.progress = 1.;
                                e.status = format!("Saved  •  {method}");
                                e.output = Some(out)
                            }
                            Err(s) => {
                                e.progress = 0.;
                                e.status = if s == "Cancelled" {
                                    "Cancelled"
                                } else {
                                    "Failed • View details"
                                }
                                .into();
                                e.err = s
                            }
                        }
                    }
                }
                Msg::End => {
                    self.active = false;
                    for e in &mut self.items {
                        if e.status == "Waiting" {
                            e.status.clear()
                        }
                    }
                    if self.closing {
                        ctx.send_viewport_cmd(ViewportCommand::Close)
                    }
                }
                Msg::Compare(r) => {
                    self.busy = false;
                    match r {
                        Ok((a, b)) => {
                            let load = |id: &str, i: image::RgbaImage| {
                                ctx.load_texture(
                                    id,
                                    ColorImage::from_rgba_unmultiplied(
                                        [i.width() as _, i.height() as _],
                                        i.as_raw(),
                                    ),
                                    TextureOptions::LINEAR,
                                )
                            };
                            self.preview = Some((load("source", a), load("sdr", b)))
                        }
                        Err(e) => self.error = e,
                    }
                }
            }
        }
        self.player.tick();
        if self.active || self.busy || self.scan_dirs > 0 || self.player.selected.is_some() {
            ctx.request_repaint_after(Duration::from_millis(90))
        }
    }
    fn start(&mut self, preview: Option<usize>) {
        let mut files = vec![];
        for e in &mut self.items {
            if let Some(m) = &e.m {
                if preview.is_some_and(|i| i != e.id) {
                    continue;
                }
                e.err.clear();
                e.status = "Waiting".into();
                e.output = None;
                e.progress = 0.;
                files.push((e.id, m.clone()));
            }
        }
        if files.is_empty() {
            return;
        }
        let mut opts = self.o.clone();
        opts.preview = preview.is_some();
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        self.stop = Stop::default();
        let stop = self.stop.clone();
        self.active = true;
        let gpu = self.gpu.unwrap_or(false);
        thread::spawn(move || {
            for (id, m) in files {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let r = convert(&m, &opts, dir.as_deref(), gpu, &stop, |f, s| {
                    let _ = tx.send(Msg::Progress(id, f, s));
                });
                let _ = tx.send(Msg::Done(id, r));
            }
            let _ = tx.send(Msg::End);
        });
    }
    fn bar(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let y = r.center().y;
        p.rect_filled(r, 0, PANEL);
        p.hline(r.x_range(), r.bottom(), (1., EDGE));
        logo(&p, rect(28., y - 16., 32., 32.));
        text(
            &p,
            pos2(69., y),
            Align2::LEFT_CENTER,
            "FluxConvert",
            21.,
            WHITE,
        );
        let mut x = (r.width() * 0.5 - 221.).max(209.);
        for (mode, w) in [(VIDEO, 94.), (AUDIO, 94.), (IMAGE, 98.), (HDR, 141.)] {
            let selected = self.o.mode == mode;
            if action(
                ui,
                rect(x, y - 19., w, 38.),
                mode,
                mode,
                if selected { 2 } else { 3 },
            )
            .clicked()
                && !selected
            {
                self.o = Options::new(mode)
            }
            x += w + 5.;
        }
        let (g, label) = match self.gpu {
            Some(true) => (MINT, "NVENC ready"),
            Some(false) => (SOFT, "CPU ready"),
            None => (SOFT, "Detecting GPU"),
        };
        let x = r.right() - 142.;
        icon(&p, pos2(x, y), "chip", g, 17.);
        text(&p, pos2(x + 16., y), Align2::LEFT_CENTER, label, 13., g);
    }
    fn queue(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let (x, y, w) = (r.left(), r.top(), r.width());
        boxy(&p, r, 15, PANEL, EDGE);
        icon(&p, pos2(x + 29., y + 29.), "queue", PURPLE, 19.);
        text(
            &p,
            pos2(x + 49., y + 29.),
            Align2::LEFT_CENTER,
            "File queue",
            16.,
            WHITE,
        );
        let count = self.items.len();
        let chip = rect(x + 130., y + 17., if count > 99 { 48. } else { 32. }, 24.);
        boxy(&p, chip, 8, HOVER, HOVER);
        text(&p, chip.center(), Align2::CENTER_CENTER, count, 13., SOFT);
        if count == 0 {
            let a = rect(x + 18., y + 58., w - 36., r.height() - 76.);
            boxy(
                &p,
                a,
                12,
                Color32::from_rgb(19, 21, 30),
                Color32::TRANSPARENT,
            );
            let hov = ui
                .interact(a, ui.id().with("drop"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let line = if hov.hovered() || ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) {
                PURPLE
            } else {
                Color32::from_rgb(65, 69, 91)
            };
            for (u, v) in [
                (a.left_top(), a.right_top()),
                (a.right_top(), a.right_bottom()),
                (a.right_bottom(), a.left_bottom()),
                (a.left_bottom(), a.left_top()),
            ] {
                let d = (v - u).normalized() * 8.;
                p.extend(Shape::dashed_line(
                    &[u + d, v - d],
                    Stroke::new(1.3_f32, line),
                    6.,
                    5.,
                ));
            }
            let c = a.center();
            artwork(&p, c - vec2(0., 56.), self.o.mode);
            text(
                &p,
                c + vec2(0., 32.),
                Align2::CENTER_CENTER,
                "Drop files or a folder here",
                21.,
                WHITE,
            );
            let hint = match self.o.mode {
                IMAGE => "HEIC, JPG, PNG, WebP, AVIF and more",
                HDR => "iPhone MOV, Dolby Vision, HLG and HDR10",
                AUDIO => "Audio files or videos with sound",
                _ => "MKV, MP4, MOV, WebM, AVI and more",
            };
            text(
                &p,
                c + vec2(0., 64.),
                Align2::CENTER_CENTER,
                hint,
                14.,
                SOFT,
            );
            text(
                &p,
                c + vec2(0., 109.),
                Align2::CENTER_CENTER,
                "Browse files",
                15.,
                PURPLE,
            );
            if hov.clicked() {
                self.browse()
            }
        } else {
            if !self.active
                && action(
                    ui,
                    rect(r.right() - 99., y + 11., 80., 34.),
                    "",
                    "Clear all",
                    3,
                )
                .clicked()
            {
                self.items.clear();
                return;
            }
            let mut list = region(
                ui,
                rect(x + 12., y + 56., w - 24., r.height() - 68.),
                "files",
            );
            let mut remove = None;
            let mut sample = None;
            let mut compare_id = None;
            {
                let ui = &mut list;
                let h = if self.o.mode == HDR { 146. } else { 108. };
                let count = self.items.len();
                let scroll = ScrollArea::vertical().auto_shrink([false, false]);
                scroll.show_rows(ui, h, count, |ui, rows| {
                    for e in &self.items[rows] {
                        ui.push_id(e.id, |ui| {
                            let (row, _) = ui
                                .allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                            let (x, y, b) = (row.left(), row.top(), row.right());
                            let p = ui.painter().clone();
                            boxy(&p, row, 10, Color32::from_rgb(19, 21, 29), EDGE);
                            boxy(&p, rect(x + 13., y + 13., 40., 40.), 9, TINT, TINT);
                            icon(&p, pos2(x + 33., y + 33.), kind(&e.path), PURPLE, 21.);
                            let title = e.path.file_name().unwrap_or_default().to_string_lossy();
                            let mut nu = region(
                                ui,
                                rect(x + 66., y + 10., row.width() - 116., 24.),
                                "title",
                            );
                            nu.add(
                                Label::new(RichText::new(title.as_ref()).size(15.).color(WHITE))
                                    .truncate(),
                            )
                            .on_hover_text(e.path.display().to_string());
                            if !self.active
                                && action(ui, rect(b - 40., y + 8., 32., 30.), "x", "", 3).clicked()
                            {
                                remove = Some(e.id)
                            }
                            let info = if let Some(m) = &e.m {
                                let mut v = vec![];
                                if !m.v.is_empty() {
                                    v.push(format!(
                                        "{}{}  {}×{}",
                                        m.v.to_uppercase(),
                                        if m.ten { " 10-bit" } else { "" },
                                        m.width,
                                        m.height
                                    ));
                                }
                                if !m.hdr.is_empty() {
                                    v.push(m.hdr.clone())
                                }
                                if m.rate > 0. && kind(&m.file) == VIDEO {
                                    v.push(format!("{:.2} fps", m.rate))
                                }
                                if m.secs > 0.1 {
                                    v.push(clock(m.secs))
                                }
                                v.push(bytes(m.size));
                                v.join("   •   ")
                            } else {
                                String::new()
                            };
                            let mut detail =
                                region(ui, rect(x + 66., y + 35., row.width() - 82., 22.), "meta");
                            detail
                                .add(
                                    Label::new(RichText::new(&info).size(12.5).color(SOFT))
                                        .truncate(),
                                )
                                .on_hover_text(&info);
                            let mut left = x + 13.;
                            if let Some(m) = &e.m {
                                if !self.active
                                    && self.o.mode != IMAGE
                                    && (!m.a.is_empty() || !m.sub.is_empty())
                                {
                                    let n = if self.o.mode == AUDIO {
                                        usize::from(self.o.primary(m).is_some())
                                    } else if self.o.audio == NONE {
                                        0
                                    } else {
                                        m.a.iter().filter(|a| a.on).count()
                                    };
                                    if action(
                                        ui,
                                        rect(left, y + 62., 103., 32.),
                                        "tune",
                                        &format!("Tracks {n}"),
                                        2,
                                    )
                                    .clicked()
                                    {
                                        self.tracks = Some(e.id)
                                    }
                                    left += 113.;
                                }
                                if self.o.mode == HDR && !self.active {
                                    if action(
                                        ui,
                                        rect(x + 13., y + 101., 128., 32.),
                                        "Image",
                                        "Compare",
                                        0,
                                    )
                                    .clicked()
                                    {
                                        compare_id = Some(m.clone())
                                    }
                                    if action(
                                        ui,
                                        rect(x + 149., y + 101., 152., 32.),
                                        "play",
                                        "5s test export",
                                        0,
                                    )
                                    .clicked()
                                    {
                                        sample = Some(e.id)
                                    }
                                }
                            }
                            let mut right = b - 12.;
                            if let Some(out) = &e.output {
                                right -= 99.;
                                if action(ui, rect(right, y + 62., 99., 32.), "folder", "Show", 0)
                                    .on_hover_text(out.display().to_string())
                                    .clicked()
                                {
                                    open(out.parent().unwrap())
                                }
                            }
                            let (s, col) = if !e.err.is_empty() {
                                (e.status.clone(), PINK)
                            } else if !e.status.is_empty() {
                                (
                                    e.status.clone(),
                                    if e.output.is_some() { MINT } else { PURPLE },
                                )
                            } else if let Some(m) = &e.m {
                                let t = match self.o.mode {
                                    IMAGE => format!("Still image  →  {}", self.o.fmt),
                                    AUDIO => self
                                        .o
                                        .primary(m)
                                        .map(|a| format!("{}  →  {}", a.title, self.o.fmt))
                                        .unwrap_or("No audio selected".into()),
                                    HDR => format!(
                                        "{}  →  SDR • Rec.709",
                                        if m.hdr.is_empty() {
                                            "Check input"
                                        } else {
                                            &m.hdr
                                        }
                                    ),
                                    _ if !m.hdr.is_empty() && self.o.target(m) != AUTO => {
                                        "Use iPhone HDR to convert to SDR".into()
                                    }
                                    _ => {
                                        let a = if self.o.audio != NONE {
                                            self.o
                                                .primary(m)
                                                .map(|a| {
                                                    let target = self.o.audio_target(a);
                                                    let codec = if target == "copy" {
                                                        a.codec.to_uppercase()
                                                    } else {
                                                        format!(
                                                            "{} → {target}",
                                                            a.codec.to_uppercase()
                                                        )
                                                    };
                                                    format!("   •   {}   •   {codec}", a.title)
                                                })
                                                .unwrap_or("   •   Silent".into())
                                        } else {
                                            "   •   Silent".into()
                                        };
                                        format!(
                                            "{}  →  {}{a}",
                                            if self.o.target(m) == AUTO {
                                                "Copy video"
                                            } else {
                                                self.o.target(m)
                                            },
                                            self.o.fmt
                                        )
                                    }
                                };
                                (t, SOFT)
                            } else {
                                (String::new(), SOFT)
                            };
                            let mut u = region(
                                ui,
                                rect(left, y + 68., (right - left - 4.).max(10.), 25.),
                                "status",
                            );
                            if u.add(
                                Label::new(RichText::new(&s).color(col).size(13.))
                                    .truncate()
                                    .sense(Sense::click()),
                            )
                            .on_hover_text(if e.err.is_empty() { &s } else { &e.err })
                            .clicked()
                                && !e.err.is_empty()
                            {
                                self.error = e.err.clone()
                            }
                            if e.progress > 0. {
                                p.rect_filled(
                                    rect(
                                        x + 3.,
                                        row.bottom() - 4.,
                                        (row.width() - 6.) * e.progress,
                                        3.,
                                    ),
                                    2,
                                    if e.output.is_some() { MINT } else { ACC },
                                );
                            }
                        });
                    }
                });
            }
            if let Some(id) = remove {
                self.items.retain(|e| e.id != id)
            }
            if let Some(id) = sample {
                self.start(Some(id))
            }
            if let Some(m) = compare_id {
                self.busy = true;
                let t = self.tx.clone();
                let o = self.o.clone();
                thread::spawn(move || {
                    let _ = t.send(Msg::Compare(compare(&m, &o)));
                });
            }
        }
    }

    fn body(&mut self, ui: &mut Ui, r: Rect) {
        let old = self.o.clone();
        let w = r.width();
        let h = r.height();
        let p = ui.painter().clone();
        let mut top = region(ui, rect(0., 0., w, 70.), "header");
        if self.active {
            top.disable()
        }
        self.bar(&mut top, rect(0., 0., w, 68.));
        let title = match self.o.mode {
            HDR => "iPhone HDR to SDR",
            AUDIO => "Audio converter",
            IMAGE => "Image converter",
            _ => "Video converter",
        };
        text(&p, pos2(28., 106.), Align2::LEFT_CENTER, title, 26., WHITE);
        if !self.active {
            if action(
                ui,
                rect(w - 298., 88., 133., 38.),
                "folder",
                "Add folder",
                0,
            )
            .clicked()
            {
                if let Some(path) = FileDialog::new().pick_folder() {
                    self.add(vec![path])
                }
            }
            if action(ui, rect(w - 155., 88., 127., 38.), "plus", "Add files", 2).clicked() {
                self.browse()
            }
        } else {
            let done = self.items.iter().filter(|e| e.output.is_some()).count();
            text(
                &p,
                pos2(w - 30., 106.),
                Align2::RIGHT_CENTER,
                format!("{} of {} saved", done, self.items.len()),
                15.,
                MINT,
            );
        }
        let sw = (w * 0.321).clamp(314., 407.);
        let sx = w - sw - 28.;
        let area = rect(28., 146., sx - 46., h - 246.);
        self.queue(ui, area);
        let right = rect(sx, 146., sw, h - 246.);
        boxy(&p, right, 15, PANEL, EDGE);
        icon(&p, pos2(sx + 29., 175.), "tune", PURPLE, 19.);
        text(
            &p,
            pos2(sx + 49., 175.),
            Align2::LEFT_CENTER,
            "Export settings",
            16.,
            WHITE,
        );
        let reset =
            !self.active && action(ui, rect(w - 109., 158., 68., 34.), "", "Reset", 3).clicked();
        if reset {
            self.o = Options::new(self.o.mode)
        }
        p.hline((sx + 18.)..=(w - 46.), 201., (1., EDGE));
        let mut opts = region(ui, rect(sx + 19., 216., sw - 33., h - 328.), "settings");
        if self.active {
            opts.disable()
        }
        ScrollArea::vertical()
            .id_salt(self.o.mode)
            .auto_shrink([false, false])
            .show(&mut opts, |ui| {
                ui.set_width(ui.available_width() - 4.);
                formats(&mut self.o, ui, self.gpu.unwrap_or(false), &self.items);
            });
        if reset || old != self.o {
            for e in &mut self.items {
                if e.m.is_some() {
                    e.err.clear();
                    e.output = None;
                    e.status.clear();
                    e.progress = 0.;
                }
            }
        }
        if reset || (old != self.o && matches!(self.o.mode, VIDEO | HDR)) {
            for e in &mut self.items {
                if let Some(m) = &mut e.m {
                    for a in &mut m.a {
                        if reset
                            || a.custom
                                .is_some_and(|c| !self.o.audio_choices().contains(&c))
                        {
                            a.custom = None;
                            a.kbps = None
                        }
                    }
                }
            }
        }
        let foot = rect(0., h - 80., w, 80.);
        p.rect_filled(foot, 0, PANEL);
        p.hline(foot.x_range(), foot.top(), (1., EDGE));
        let y = h - 40.;
        icon(&p, pos2(39., y), "folder", PURPLE, 21.);
        text(
            &p,
            pos2(61., y - 11.),
            Align2::LEFT_CENTER,
            "Save to",
            12.5,
            SOFT,
        );
        let dest = self
            .dir
            .as_ref()
            .map(|s| s.display().to_string())
            .unwrap_or("Converted folder beside each source".into());
        let mut d = region(ui, rect(61., y - 1., w - 461., 30.), "destination");
        d.add(Label::new(RichText::new(&dest).size(14.5)).truncate())
            .on_hover_text(dest);
        if self.active {
            let completed: f32 = self.items.iter().map(|e| e.progress).sum();
            let progress = (100. * completed / self.items.len().max(1) as f32).round();
            if action(
                ui,
                rect(w - 243., y - 23., 215., 46.),
                "x",
                &format!("Cancel   •   {progress}%"),
                4,
            )
            .clicked()
            {
                self.stop.store(true, Ordering::Relaxed)
            }
        } else {
            if action(ui, rect(w - 355., y - 18., 93., 36.), "", "Change", 0).clicked() {
                if let Some(dir) = FileDialog::new().pick_folder() {
                    self.dir = Some(dir)
                }
            }
            if self.dir.is_some()
                && action(ui, rect(w - 395., y - 16., 32., 32.), "x", "", 3)
                    .on_hover_text("Restore default folder")
                    .clicked()
            {
                self.dir = None
            }
            let scanning =
                self.items.iter().any(|e| e.m.is_none() && e.err.is_empty()) || self.scan_dirs > 0;
            let button = if scanning {
                "Reading files…"
            } else if self.items.is_empty() {
                "Choose files"
            } else if self.items.len() > 1 {
                "Convert all"
            } else {
                "Convert"
            };
            if action(ui, rect(w - 243., y - 23., 215., 46.), "arrow", button, 1).clicked()
                && !scanning
            {
                if self.items.is_empty() {
                    self.browse()
                } else if self.items.iter().all(|e| e.m.is_none()) {
                    self.error = "No readable files. Click a failed item for details.".into()
                } else {
                    self.start(None)
                }
            }
        }
    }
    fn dialogs(&mut self, ctx: &Context) {
        let modal = |s: &str| {
            Modal::new(Id::new(s)).frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(24)
                    .corner_radius(16)
                    .stroke((1., EDGE)),
            )
        };
        if let Some(id) = self.tracks {
            let Some(m) = self
                .items
                .iter_mut()
                .find(|e| e.id == id)
                .and_then(|e| e.m.as_mut())
            else {
                self.tracks = None;
                return;
            };
            let prev = (m.a.clone(), m.sub.clone());
            let mut close = false;
            let resp=modal("tracks").show(ctx,|ui|{
 ui.set_width(646.);ui.heading("Audio & subtitles");ui.add(Label::new(RichText::new(name(m)).color(SOFT)).truncate());
 ui.separator();
 ScrollArea::vertical().max_height(ctx.screen_rect().height()*0.56).show(ui,|ui|{
 let only=self.o.mode==AUDIO;
 if m.a.is_empty(){ui.label("No audio tracks");}else{
 heading(ui,if only{"SELECT ONE TRACK TO EXPORT"}else{"KEEP TRACKS   /   CHOOSE DEFAULT"});
 if !only&&self.o.audio==NONE{ui.colored_label(PINK,"Audio is disabled under Export settings.");}
 else if !only{ui.label(RichText::new(format!("These tracks stay inside the {} movie. Choose a codec below to override the main audio setting.",self.o.fmt)).size(13.).color(SOFT));}
 if self.o.mode==VIDEO&&m.a.len()>1&&self.o.audio!=NONE{
 ui.horizontal(|ui|{
 if ui.button("Keep default only").clicked(){
 let id=self.o.primary(m).map(|a|a.index).unwrap_or(m.a[0].index);
 for t in &mut m.a{t.on=t.index==id;t.primary=t.on;}
 }
 if ui.button("Keep all").clicked(){for t in &mut m.a{t.on=true;}}
 ui.label(RichText::new("Fewer audio tracks can reduce conversion time.").size(12.5).color(SOFT));
 });}
 let mut select=None;
 let mut listen_to=None;
 for (i,t)in m.a.iter_mut().enumerate(){
 ui.push_id(t.index,|ui|{ui.horizontal(|ui|{
 if !only{ui.checkbox(&mut t.on,"");}
 if ui.radio(t.primary&&t.on,if only{"Export"}else{"Default"}).clicked(){select=Some(i)}
 let ch=match t.channels{1=>"Mono".into(),2=>"Stereo".into(),6=>"5.1".into(),8=>"7.1".into(),n=>format!("{n} ch")};
 let mut info=format!("{}  •  {}",t.codec.to_uppercase(),ch);
 let target=self.o.audio_target(t);
 if target!="copy"&&target!=NONE{info+=&format!(" → {target}")}
 ui.label(RichText::new(format!("#{}",i+1)).color(SOFT));
 ui.add_sized([176.,32.],Label::new(&t.title).truncate().halign(Align::Min)).on_hover_text(&t.title);
 ui.label(RichText::new(info).size(12.5).color(SOFT));
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{let on=self.player.selected==Some(t.index);
 if ui.button(if on{"Stop"}else{"Listen"}).on_hover_text("Preview up to 8 seconds").clicked(){listen_to=Some(t.index);}
 });
 });
 if !only && self.o.audio!=NONE{
 ui.add_enabled_ui(t.on,|ui|{ui.horizontal(|ui|{
 ui.add_space(21.);
 ui.label(RichText::new("Output audio").color(SOFT));
 let label=t.custom.map(str::to_owned).unwrap_or_else(||format!("Main • {}",self.o.audio));
 ComboBox::from_id_salt("track-codec").selected_text(label).width(138.).show_ui(ui,|ui|{
 if ui.selectable_value(&mut t.custom,None,format!("Main • {}",self.o.audio)).changed(){t.kbps=None}
 for &codec in self.o.audio_choices(){if codec!=NONE&&(codec!="Auto"||self.o.audio!="Auto")&&ui.selectable_value(&mut t.custom,Some(codec),codec).changed(){t.kbps=None}}
 });
 let codec=self.o.audio_target(t);
 if matches!(codec,"AAC"|"MP3"|"Opus"|"Vorbis"|"AC3"){
 ui.add_space(6.);ui.label(RichText::new("Bitrate").color(SOFT));
 ComboBox::from_id_salt("kbps").width(113.).selected_text(t.kbps.unwrap_or(self.o.rate)).show_ui(ui,|ui|{
 ui.selectable_value(&mut t.kbps,None,format!("Main • {}",self.o.rate));
 for rate in ["96k","128k","160k","192k","256k","320k"]{ui.selectable_value(&mut t.kbps,Some(rate),rate);}
 });
 }
 if codec=="MP3"&&t.channels>2{ui.colored_label(PURPLE,"Stereo output");}
 if codec=="copy"{ui.colored_label(MINT,"Keep original audio");}
 });});
 }
 ui.separator();});
 }
 if let Some(index)=listen_to{
 let toggle=self.player.selected==Some(index);
 self.player.stop();
 if !toggle{
 self.player.selected=Some(index);
 let key=self.player.generation;let path=m.file.clone();let secs=m.secs;let tx=self.tx.clone();
 thread::spawn(move||{let _=tx.send(Msg::Sound(key,listen::sample(&path,index,secs)));});
 }
 }
 if !self.player.error.is_empty(){ui.colored_label(PINK,&self.player.error);}
 if let Some(i)=select{m.a[i].on=true}
 let primary=select.or_else(||m.a.iter().position(|t|t.on&&t.primary)).or_else(||m.a.iter().position(|t|t.on));
 for(i,a)in m.a.iter_mut().enumerate(){a.primary=Some(i)==primary}
 if primary.is_none(){ui.colored_label(PINK,"No audio selected.");}
 }
 if !only&&!m.sub.is_empty(){
 ui.separator();heading(ui,"SUBTITLES");
 for (i,s)in m.sub.iter_mut().enumerate(){let ok=self.o.sub_ok(s);ui.add_enabled(ok,Checkbox::new(&mut s.on,format!("#{}   {}    •    {}{}",i+1,s.title,s.codec,if ok{""}else{"   •   Skipped for this format"})));}
 if matches!(self.o.fmt,"MP4"|"MOV"){ui.label(RichText::new("Text subtitles are converted to timed text. Styling may change.").color(SOFT));}
 }
 });
 ui.separator();if ui.add_sized([646.,39.],Button::new("Done").fill(ACC)).clicked(){close=true}
 });
            if prev.0 != m.a || prev.1 != m.sub {
                if let Some(e) = self.items.iter_mut().find(|i| i.id == id) {
                    e.err.clear();
                    e.status.clear();
                    e.output = None;
                    e.progress = 0.;
                }
            }
            if close || resp.should_close() {
                self.player.stop();
                self.tracks = None
            }
        } else if self.busy {
            modal("wait").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Rendering HDR comparison…");
                });
            });
        } else if let Some((a, b)) = &self.preview {
            let mut close = false;
            let resp = modal("preview").show(ctx, |ui| {
                ui.heading("HDR to SDR  /  Rec.709");
                ui.label(
                    RichText::new(
                        "Left   •   Uncorrected on SDR                 Right   •   Tone mapped",
                    )
                    .color(SOFT),
                );
                let raw = a.size_vec2();
                let max = ctx.screen_rect().size() - vec2(110., 230.);
                let size = raw * (max.x / raw.x).min(max.y / raw.y).min(1.);
                let (r, drag) = ui.allocate_exact_size(size, Sense::click_and_drag());
                if let Some(pt) = drag.interact_pointer_pos() {
                    self.split = ((pt.x - r.left()) / size.x).clamp(0., 1.);
                }
                let x = r.left() + self.split * size.x;
                let p = ui.painter();
                let uv = rect(0., 0., 1., 1.);
                p.image(b.id(), r, uv, Color32::WHITE);
                p.with_clip_rect(Rect::from_min_max(r.min, pos2(x, r.bottom())))
                    .image(a.id(), r, uv, Color32::WHITE);
                p.vline(x, r.y_range(), (2., WHITE));
                p.circle_filled(pos2(x, r.center().y), 7., WHITE);
                ui.label("Drag the divider to compare the two frames.");
                if ui.button("Close preview").clicked() {
                    close = true
                }
            });
            if close || resp.should_close() {
                self.preview = None
            }
        } else if !self.error.is_empty() {
            let mut close = false;
            let resp = modal("error").show(ctx, |ui| {
                ui.set_width(500.);
                ui.heading("Conversion details");
                ScrollArea::vertical().max_height(320.).show(ui, |ui| {
                    ui.label(&self.error);
                });
                if ui.button("Close").clicked() {
                    close = true
                }
            });
            if close || resp.should_close() {
                self.error.clear()
            }
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.scan(ctx);
        if self.active && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = true;
            self.stop.store(true, Ordering::Relaxed)
        }
        if !self.active && self.tracks.is_none() && !self.busy && self.preview.is_none() {
            let paths = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect()
            });
            self.add(paths);
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::O)) {
                self.browse()
            }
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                self.body(ui, r);
            });
        self.dialogs(ctx);
    }
}
fn main() -> eframe::Result<()> {
    let viewport = ViewportBuilder::default()
        .with_title("FluxConvert")
        .with_inner_size([1120., 780.])
        .with_min_inner_size([906., 615.])
        .with_drag_and_drop(true)
        .with_icon(IconData {
            rgba: include_bytes!(concat!(env!("OUT_DIR"), "/brand.rgba")).to_vec(),
            width: 64,
            height: 64,
        });
    let opts = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "FluxConvert",
        opts,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
