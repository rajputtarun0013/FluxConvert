//! Previews use a short PCM buffer entirely in memory.
use crate::media::{tool, Res};
use std::{
    path::Path,
    ptr,
    time::{Duration, Instant},
};

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(wave: *const u16, module: usize, flags: u32) -> i32;
}
#[derive(Default)]
pub struct Player {
    pub selected: Option<usize>,
    pub generation: u64,
    pub error: String,
    data: Vec<u8>,
    until: Option<Instant>,
}
impl Player {
    pub fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.until.take().is_some() {
            // A null sound stops the application's asynchronous playback before releasing its data.
            unsafe {
                PlaySoundW(ptr::null(), 0, 0);
            }
        }
        self.data.clear();
        self.selected = None;
        self.error.clear();
    }
    pub fn play(&mut self, result: Res<Vec<u8>>) {
        match result {
            Err(e) => {
                self.stop();
                self.error = e;
            }
            Ok(bytes) => {
                self.data = bytes;
                let seconds = (self.data.len() - 44) as f64 / 88200.;
                // SND_ASYNC | SND_NODEFAULT | SND_MEMORY. Player owns the buffer through stop().
                let ok = unsafe { PlaySoundW(self.data.as_ptr().cast(), 0, 7) };
                if ok == 0 {
                    self.stop();
                    self.error = "No audio output available.".into()
                } else {
                    self.until = Some(Instant::now() + Duration::from_secs_f64(seconds + 0.08));
                }
            }
        }
    }
    pub fn tick(&mut self) {
        if self.until.is_some_and(|end| end < Instant::now()) {
            self.stop()
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop()
    }
}
pub fn sample(path: &Path, index: usize, secs: f64) -> Res<Vec<u8>> {
    let start = (secs * 0.25).min((secs - 8.).max(0.));
    let result = tool("ffmpeg")
        .args(["-nostdin", "-protocol_whitelist", "file,pipe", "-ss"])
        .arg(format!("{start:.3}"))
        .arg("-i")
        .arg(path)
        .arg("-map")
        .arg(format!("0:{index}"))
        .args([
            "-t", "8", "-ac", "1", "-ar", "44100", "-f", "s16le", "pipe:1",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() || result.stdout.is_empty() {
        return Err("Could not preview this audio stream.".into());
    }
    let n = result.stdout.len() as u32;
    let mut v = b"RIFF".to_vec();
    v.extend((36 + n).to_le_bytes());
    v.extend(b"WAVEfmt ");
    for word in [16u32, 65537, 44100, 88200, 2 + (16 << 16)] {
        v.extend(word.to_le_bytes())
    }
    v.extend(b"data");
    v.extend(n.to_le_bytes());
    v.extend(result.stdout);
    Ok(v)
}
