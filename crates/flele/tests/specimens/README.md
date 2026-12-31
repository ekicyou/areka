# 検体の作り方

読み手のテストが使う短い音声ファイルです。どれも `ffmpeg` で合成した音（`video.wma` と `video.mp4` は単色の映像も、`tags.*` の画像は単色の絵も）だけから作り、外の素材を含みません。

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

下の表は、AAC・ALAC・AIFF と曲のタグの検体です。音はどれも基準の音です。

| ファイル | 中身 | テストで確かめること |
|---|---|---|
| `tone.m4a` | 1 秒・44,100 Hz・AAC 64 kbps・題名 `tone` | 音の中身・位置 0 と長さ・シーク。テストの中で箱を書き換える元 |
| `tone.aac` | `tone.m4a` を ADTS に入れ替えた物 | ADTS の読み取り・長さが分からないこと |
| `alac.m4a` | 0.25 秒・8,000 Hz・ALAC | 値の一致 |
| `pcm.aiff` | 0.25 秒・8,000 Hz・16 ビット PCM の AIFF | 値の一致 |
| `mulaw.aifc`・`alaw.aifc` | 0.1 秒・8,000 Hz の AIFF-C（μ-law・A-law） | 読めること |
| `ima4.aifc` | 0.1 秒・8,000 Hz の AIFF-C（IMA ADPCM） | 読めない圧縮を断ること |
| `fragments.m4a` | 0.5 秒・44,100 Hz・AAC・`empty_moov` の断片 | 長さが分からないこと |
| `chapter-full.m4a`・`chapter-short.m4a` | 0.5 秒の AAC と章（章の終わりは 0.5 秒と 0.1 秒） | 章のトラックを読み飛ばすこと・シーク |
| `video.mp4` | 0.1 秒の AAC と MPEG-4 の映像 | 映像を持つファイルを断ること |
| `two-audio.m4a` | 0.1 秒の AAC を 2 本並べた物 | 2 本以上の音声を断ること |
| `opus.mp4` | 0.1 秒・48,000 Hz・Opus の MP4 | 読めないコーデックを断ること |
| `six.m4a` | 0.1 秒・AAC 5.1 | チャンネルの超過を断ること |
| `six-alac.m4a`・`eight-alac.m4a` | 0.05 秒・8,000 Hz の ALAC（5.1・7.1） | 6 チャンネルは読み、8 チャンネルは断ること |
| `tags.m4a`・`tags.flac`・`tags.ogg`・`tags.aiff` | 0.1 秒・曲のタグ 7 項目。`tags.aiff` の他は画像つき | タグと画像の読み取り・タグつきを断らないこと |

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

AAC・ALAC・AIFF と曲のタグの検体は、次を実行します（Git Bash）。上の手順とは別に、これだけで走ります。`ffmpeg` が PATH に無ければ、先に `bin` のフォルダを足します。winget の `Gyan.FFmpeg` なら次の場所です。

```
export PATH="$(cygpath "$LOCALAPPDATA")/Microsoft/WinGet/Packages/Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe/ffmpeg-9.1-full_build/bin:$PATH"
```

```sh
tone='aevalsrc=0.5*sin(2*PI*440*t)|0.25*sin(2*PI*660*t):d=1'
six='5.1|c0=c0|c1=c1|c2=c0|c3=c0|c4=c0|c5=c1'
eight='7.1(wide)|c0=c0|c1=c1|c2=c0|c3=c0|c4=c0|c5=c1|c6=c0|c7=c1'
tags='-metadata title=曲名 -metadata artist=歌手 -metadata album_artist=組 -metadata album=盤 -metadata genre=Rock -metadata date=2004-05-06 -metadata track=3/12'

ffmpeg -f lavfi -i "$tone:s=44100" -c:a aac -b:a 64k -metadata title=tone -bitexact tone.m4a
ffmpeg -i tone.m4a -c copy -bitexact tone.aac
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.25 -c:a alac -bitexact alac.m4a
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.25 -c:a pcm_s16be -bitexact pcm.aiff
for c in mulaw alaw; do ffmpeg -f lavfi -i "$tone:s=8000" -t 0.1 -c:a pcm_$c -bitexact -f aiff $c.aifc; done
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.1 -c:a adpcm_ima_qt -bitexact -f aiff ima4.aifc
ffmpeg -f lavfi -i "$tone:s=44100" -t 0.5 -c:a aac -b:a 64k -movflags +empty_moov+default_base_moof -frag_duration 200000 -bitexact fragments.m4a
for k in "full 500" "short 100"; do
  set -- $k
  printf ';FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=%s\ntitle=one\n' $2 > ch.txt
  ffmpeg -f lavfi -i "$tone:s=44100" -i ch.txt -t 0.5 -map 0:a -map_chapters 1 -c:a aac -b:a 64k -bitexact chapter-$1.m4a
done
ffmpeg -f lavfi -i "$tone:s=44100" -f lavfi -i color=size=16x16:rate=10 -t 0.1 -c:a aac -c:v mpeg4 -bitexact video.mp4
ffmpeg -f lavfi -i "$tone:s=44100" -t 0.1 -map 0 -map 0 -c:a aac -bitexact two-audio.m4a
ffmpeg -f lavfi -i "$tone:s=48000" -t 0.1 -c:a libopus -b:a 32k -bitexact opus.mp4
ffmpeg -f lavfi -i "$tone:s=44100" -t 0.1 -af "pan=$six" -c:a aac -bitexact six.m4a
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.05 -af "pan=$six" -c:a alac -bitexact six-alac.m4a
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.05 -af "pan=$eight" -c:a alac -bitexact eight-alac.m4a

ffmpeg -f lavfi -i color=size=16x16:rate=1 -frames:v 1 -bitexact cover.png
ffmpeg -f lavfi -i "$tone:s=44100" -i cover.png -t 0.1 -map 0 -map 1 -c:a aac -c:v copy -disposition:v attached_pic $tags -bitexact tags.m4a
ffmpeg -f lavfi -i "$tone:s=8000" -i cover.png -t 0.1 -map 0 -map 1 -c:a flac -c:v copy -disposition:v attached_pic $tags -metadata_header_padding 0 -bitexact tags.flac
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.1 -c:a pcm_s16be -write_id3v2 1 $tags -bitexact tags.aiff
ffmpeg -f lavfi -i "$tone:s=44100" -t 0.1 -c:a libvorbis $tags -bitexact plain.ogg

# Ogg の画像は、FLAC の画像の塊（種類 3 = 表紙・image/png・16×16・24 ビット）を Base64 にして渡す
be32() { printf "$(printf '\\x%02x' $(($1>>24&255)) $(($1>>16&255)) $(($1>>8&255)) $(($1&255)))"; }
picture=$({ be32 3; be32 9; printf image/png; be32 0; be32 16; be32 16; be32 24; be32 0; be32 $(wc -c < cover.png); cat cover.png; } | base64 -w0)
ffmpeg -i plain.ogg -c copy -metadata:s:a "METADATA_BLOCK_PICTURE=$picture" -bitexact tags.ogg

rm ch.txt cover.png plain.ogg
```

WMA と、AAC・ALAC・AIFF と曲のタグの検体は、1 つ 20 KB 未満に収めます。この README を除いた全部の検体の合計は 240,000 バイト以下に収めます。
