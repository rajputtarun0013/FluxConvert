$ErrorActionPreference = 'Stop'
$engine = Join-Path $PSScriptRoot '../FluxConvert/engine/ffmpeg.exe'
$fixtureDir = Join-Path ([IO.Path]::GetTempPath()) ('flux-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixtureDir | Out-Null
$previous = $env:FLUX_TEST
$env:FLUX_TEST = $fixtureDir
Write-Output "Test media in $fixtureDir"
function Invoke-FluxFixture {
    & $engine -v error -nostdin -n @args
    if ($LASTEXITCODE -ne 0) {throw 'Could not create media fixture.'}
}
Push-Location $fixtureDir
try {
    Invoke-FluxFixture -f lavfi -i 'testsrc2=size=640x360:rate=24:duration=3' -f lavfi -i 'anullsrc=r=48000:cl=stereo:d=3' -map 0:v -map 1:a -map 1:a '-c:v' libx264 -preset ultrafast '-c:a:0' aac '-c:a:1' ac3 '-metadata:s:a:0' language=eng '-metadata:s:a:1' language=hin movie.mkv
    Invoke-FluxFixture -i movie.mkv '-frames:v' 1 photo.png
    @('1','00:00:00,100 --> 00:00:02,200','FluxConvert subtitle test') | Set-Content fixture.srt -Encoding utf8NoBOM
    Invoke-FluxFixture -i movie.mkv -i fixture.srt -map 0 -map 1 -c copy subs.mkv
    foreach ($size in @('1280x720','3840x2160')) {
        $target = if ($size -eq '1280x720') {'hlg.mov'} else {'large.mov'}
        Invoke-FluxFixture -f lavfi -i "testsrc2=size=$($size):rate=60:duration=1" -f lavfi -i 'anullsrc=r=48000:cl=stereo:d=1' '-c:v' libx265 -x265-params 'log-level=error:colorprim=bt2020:transfer=arib-std-b67:colormatrix=bt2020nc' -preset ultrafast -pix_fmt yuv420p10le '-tag:v' hvc1 '-c:a' aac $target
    }
    Invoke-FluxFixture '-display_rotation:v:0' 90 -i large.mov -c copy portrait.mov
    cargo test --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml') --locked --release -- --include-ignored --nocapture
    if ($LASTEXITCODE -ne 0) {throw 'Conversion tests failed.'}
} finally {
    Pop-Location
    $env:FLUX_TEST = $previous
}


