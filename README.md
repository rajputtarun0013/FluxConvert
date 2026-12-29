# FluxConvert

An offline media converter for Windows x64, built with Rust, egui and FFmpeg.

[**Download the Windows ZIP**](https://github.com/rajputtarun0013/FluxConvert/releases/latest/download/FluxConvert-Windows-x64.zip) · [Release notes and checksums](https://github.com/rajputtarun0013/FluxConvert/releases/latest) · [Build from source](#build-from-source)

![FluxConvert on Windows with its file queue and export settings](docs/fluxconvert.png)

## Get started

Extract the full ZIP and open `FluxConvert.exe`. Keep the `engine` folder next to the executable. Drop files or a folder into the queue, choose an output format, and select **Convert**. By default, results go into a new `Converted` folder beside the original files.

| Task | Settings |
| --- | --- |
| Move a movie from MKV to MP4 | Choose **Video → MP4 → Smart copy**. Leave resolution and frame rate on **Original**. |
| Convert one language from AAC to MP3 | Set **Audio codec** to **Auto**. Under **Tracks**, select **MP3** for that language. |
| Make an SDR copy of an iPhone clip | Choose **iPhone HDR → Detect → Natural**. Check **Compare** or **5s test export** before exporting the full clip. |
| Extract audio | Pick a default track and choose **Audio**. Export to MP3, WAV, FLAC, M4A or another supported format. |
| Convert images in bulk | Choose **Image**, set a format and resize percentage, then add a folder. Use PNG for transparency. |

### Choose which tracks to keep

Listen to an eight-second sample when a language tag is missing. Select the tracks to include, set the default language and change the codec or bitrate for individual tracks. The selected audio stays inside the movie. MP3 downmixes surround sound to stereo.

![Selecting English and Hindi audio streams in the Tracks dialog](docs/tracks.png)

### Speed and colour

- **Smart copy** keeps compatible video intact. Changing the video codec, resolution or frame rate can require a full encode. Conversion time also depends on file size, storage speed and the selected audio tracks.
- **Fast MP3** uses a faster encoder setting at the chosen bitrate. Turn it off for standard LAME encoding.
- **Hardware acceleration** uses NVIDIA NVENC for supported encodes and falls back to CPU when needed.
- **HDR to SDR** uses Vulkan tone mapping or a CPU fallback to produce Rec.709 video. Dolby Vision handling varies by profile. Test a short export first. The included automated tests use synthetic HLG footage.

## Build from source

Use Windows x64, a stable Rust toolchain and either Visual Studio C++ Build Tools or MinGW-w64 with GCC, dlltool and windres. The GNU build embeds the Explorer icon.

1. Extract the [portable release](https://github.com/rajputtarun0013/FluxConvert/releases/latest) into a folder named `FluxConvert`. The bundled FFmpeg and FFprobe executables are used for integration tests.
2. Run the following commands from its parent directory in PowerShell 7.

```powershell
git clone https://github.com/rajputtarun0013/FluxConvert.git FluxConvert-source
Set-Location FluxConvert-source
cargo build --locked --release
cargo test --locked --release
./Test-Media.ps1
Copy-Item -Recurse ../FluxConvert/engine target/release/
./target/release/fluxconvert.exe
```

To build independently of the release, place FFmpeg and FFprobe for Windows in `../FluxConvert/engine` before running the integration tests. The tested [Gyan FFmpeg full build](https://www.gyan.dev/ffmpeg/builds/) includes libplacebo, zscale, libmp3lame and NVENC support. Use `ffmpeg.exe` and `ffprobe.exe` from the same build.

The Rust application manages the interface, queue, stream selection, cancellation and progress. It handles common JPEG and PNG operations directly. FFmpeg and FFprobe run as local child processes. The portable distribution includes upstream license notices and source references in `engine` and Rust dependency notices in `Third-Party.txt`.
