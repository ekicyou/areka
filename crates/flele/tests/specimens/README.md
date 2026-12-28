# 検体の作り方

読み手のテストが使う短い音声ファイルです。どれも `ffmpeg` で合成した音（`video.wma` は単色の映像も）だけから作り、外の素材を含みません。

| ファイル | 中身 | テストで確かめること |
|---|---|---|
| `pcm.wav` | 基準の音・8,000 Hz・16 ビット PCM | 値の一致（`loop.flac` の期待値も兼ねる） |
| `adpcm-ms.wav`・`adpcm-ima.wav` | `pcm.wav` を ADPCM に変換 | 最後のブロックの詰め物を長さに入れないこと |
| `loop.flac` | `pcm.wav` を FLAC に変換・`LOOPSTART=2000`・`LOOPLENGTH=5000` | 値の一致・ループのタグ |
| `loop.ogg` | 基準の音・44,100 Hz・Ogg Vorbis・`LOOPSTART=11025`・`LOOPLENGTH=22050` | ループのタグ・ページをまたぐシーク |
| `id3v2.mp3` | 基準の音・44,100 Hz・ID3v2 と LAME のタグつき | 前後の余分を除いた長さ |
| `low-rate.mp3` | 1.6 秒の無音の後に基準の音を 0.2 秒・24,000 Hz・8 kbps | 64 個より前の枠のビットを使う所へのシーク |
| `no-length.mp3` | 前半だけ高い音を重ねた 1 チャンネル・タグ無しの可変ビットレート | 長さが見積もりしか無いときに末尾まで読むこと |
| `opus.ogg` | 基準の音の先頭 0.1 秒・Opus | 読めないコーデックを断ること |
| `two-streams.ogg` | 同じ 0.1 秒の Vorbis と Opus を並べた Ogg | 2 本以上のストリームを断ること |
| `tone.wma` | 基準の音を 3 秒・22,050 Hz・WMA（wmav2） | 音の中身・シーク・ループのつなぎ目・途中で切れたファイル |
| `two-audio.wma` | 同じ 0.1 秒の WMA の音声を 2 本並べた物 | 2 本以上の音声を断ること |
| `video.wma` | 0.1 秒の WMA の音声と WMV の映像 | 映像を持つファイルを断ること |

基準の音は 1 秒の 2 チャンネルで、左が 440 Hz・振幅 0.5、右が 660 Hz・振幅 0.25 の正弦波です。

## 作り直す手順

`ffmpeg` 9.1（Windows の full 版）で作りました。このフォルダで次を実行します（Git Bash）。版が違うと、同じ音でもバイトの並びが変わることがあります。

```sh
tone='aevalsrc=0.5*sin(2*PI*440*t)|0.25*sin(2*PI*660*t):d=1'
chord='aevalsrc=0.1*(sin(2*PI*440*t)+(sin(2*PI*2500*t)+sin(2*PI*5100*t)+sin(2*PI*7300*t)+sin(2*PI*9700*t)+sin(2*PI*11900*t))*lt(t\,0.5)):s=44100:d=1'

ffmpeg -f lavfi -i "$tone:s=8000" -c:a pcm_s16le -bitexact pcm.wav
ffmpeg -i pcm.wav -c:a adpcm_ms -bitexact adpcm-ms.wav
ffmpeg -i pcm.wav -c:a adpcm_ima_wav -bitexact adpcm-ima.wav
ffmpeg -i pcm.wav -c:a flac -metadata LOOPSTART=2000 -metadata LOOPLENGTH=5000 -bitexact loop.flac
ffmpeg -f lavfi -i "$tone:s=44100" -c:a libvorbis -q:a 1 -metadata LOOPSTART=11025 -metadata LOOPLENGTH=22050 -page_duration 200000 -bitexact loop.ogg
ffmpeg -f lavfi -i "$tone:s=44100" -c:a libmp3lame -b:a 64k -metadata title=tone -id3v2_version 3 id3v2.mp3
ffmpeg -f lavfi -i 'aevalsrc=0.5*sin(2*PI*440*t)*gt(t\,1.6)|0.25*sin(2*PI*660*t)*gt(t\,1.6):d=1.8:s=24000' -c:a libmp3lame -b:a 8k -id3v2_version 0 low-rate.mp3
ffmpeg -f lavfi -i "$chord" -c:a libmp3lame -q:a 6 -write_xing 0 -id3v2_version 0 no-length.mp3
ffmpeg -f lavfi -i "$tone:s=48000" -t 0.1 -c:a libopus -b:a 32k -bitexact opus.ogg
ffmpeg -f lavfi -i "$tone:s=48000" -t 0.1 -map 0 -map 0 -c:a:0 libvorbis -c:a:1 libopus -b:a:1 32k -bitexact two-streams.ogg
ffmpeg -f lavfi -i "${tone%d=1}d=3:s=22050" -c:a wmav2 -b:a 32k -bitexact tone.wma
ffmpeg -f lavfi -i "$tone:s=22050" -t 0.1 -map 0 -map 0 -c:a wmav2 -b:a 32k -packet_size 1024 -bitexact two-audio.wma
ffmpeg -f lavfi -i "$tone:s=22050" -f lavfi -i color=size=16x16:rate=10 -t 0.1 -c:a wmav2 -b:a 32k -c:v wmv2 -packet_size 1024 -bitexact video.wma
```

WMA は 1 つ 20 KB 未満、この README を除いた合計は 120,000 バイト未満に収めます。
