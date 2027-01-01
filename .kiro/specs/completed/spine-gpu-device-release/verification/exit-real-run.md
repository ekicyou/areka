# 実機の終了にかかる時間と、残るプロセス

測った日: 2027-01-01。コミット `fd161f337` の `areka.exe`（debug ビルド）、実のハードウェア GPU（コードの読み。`wintf/src/ecs/graphics/core.rs` の本番の道は `D3D_DRIVER_TYPE_HARDWARE` で装置を作る。走りの記録には装置の種類の行が無い）、Windows 11、論理 CPU 22。実の窓を出した走りを 1 回した。

結論: 終了は止まらなかった。areka は字を出した後に自分で閉じ、終了の指示から 450 ミリ秒でプロセスが消えた。終了コードは 0 で、残ったプロセスは無い。本番のコードは変えていない。

## 時間

時刻は UTC。

| 時刻 | 出来事 | 指示からの時間 |
|---|---|---|
| 10:07:49.486 | areka を起こした | ― |
| 10:07:50.376 | 自動終了のタイマーを仕掛けた行（30,000 ミリ秒） | ― |
| 10:07:52.331 | 起動の台詞が始まった（`boot_talk`） | ― |
| 10:08:09.522 | 起動の台詞が終わった（`boot_talk_ended`） | ― |
| 10:08:21.030 | 終了の指示（`event="app_exit" origin=Smoke closed=4`） | 0 |
| 10:08:21.124 | 席のゴーストを降ろした（`seat_shut_down`、`shiori_cut=false`） | 94 ミリ秒 |
| 10:08:21.293 | WinUI3 の部品のスレッドが止まった（`reactor_stop`、待ち 167 ミリ秒） | 262 ミリ秒 |
| 10:08:21.335 | MCP の待受を閉じた | 305 ミリ秒 |
| 10:08:21.481 | areka のプロセスが終わった | **450.1 ミリ秒** |

`app_exit` の行は、窓を閉じた後、終了を頼む直前に出る。窓を閉じる時間は 450.1 ミリ秒に入らない。その時間も含む値として、タイマーを仕掛けた行の 30 秒後からプロセスが終わるまでも出した。1,104.6 ミリ秒だった。

この値のうち 654 ミリ秒は `app_exit` の行より前である。コードを読むと、30 秒はタイマーの仕事が初めて動いた時から数える（`smoke_exit.rs` の `arm` は、仕事の中で `Timer::after` を作る）。654 ミリ秒の多くは、仕掛けてから仕事が動き出すまでの待ちと考えられる。これは読みであり、測っていない。

## プロセス

| プロセス | 番号 | 親 | 終わった時刻 |
|---|---|---|---|
| `areka.exe` | 39352 | 測るスクリプト | 10:08:21.481 |
| `areka-shiori-host.x86.exe` | 11540 | 39352 | 10:08:21.097 |
| `conhost.exe` | 46664 | 11540 | 10:08:21.109 |

- 3 つとも終わった。子は areka より先に終わった。
- 終わった後に、実行ファイルが `target\debug` に在るプロセスも探した。0 件だった。
- 走りの前に、ほかの `areka.exe` と `ssp.exe` は動いていなかった。

## 字が出ていたこと

MCP の `dump_balloon` で、バルーンの絵を 4 枚採り、全部を目で見た。この道具は、文字の面を GPU から読み戻して背景に重ねる（コードの読み）。

| 採った時 | スコープ 0 | スコープ 1 |
|---|---|---|
| 台詞の始まりの約 4 秒後 | 「はじめましてや！！うちは、むらさき。」 | 「僕はエモ。クール系の可愛い娘。」 |
| 終了の指示の約 4 秒前 | 「OK？ まあ、これから、よろしゅうに！」（上の行は送られて切れている） | 「ちがうよう。よろしくね。」 |

## 通った経路

`AREKA_APP_SMOKE_EXIT_MS` の自動終了は、本番と同じ `quit_app` を呼ぶ。メッセージループが戻った後の片付けも本番と同じ関数で、`shutdown_all_seats` を通る（コードの読み）。違うのは起動中の印の始末だけで、下の「確かめていないこと」に書く。記録にも、`quit_app` の `app_exit` と、`shutdown_all_seats` の `seat_shut_down` の行が在る。

## 測り方

- **机と帯**: 排他テストの机は `/kiro-impl` の進行役が別に取り、走りの後に返した。そのため `tools/real-run.ps1` は `-Desk` を付けずに走らせた。設計の書き方（`-Desk` 付き）とはここが違う。
- **検体**: `nar-sample-path emo2` が `target\nar-samples\manual\emo2` に作った emo2。
- **置き場**: 根・利用者の根・記憶の置き場・一時フォルダは、どれも `target\spine-gpu-device-release\exit-real-1` の下。MCP は空いた番号を使った。
- **WinUI3 の部品**: 実機の試験の既定では「無い」ことにするが、この走りでは本物を起こした。終了の時に止める物を本番とそろえるためである。
- **終了の指示の時刻**: 標準出力の `app_exit` の行の頭から読む（マイクロ秒まで出る）。
- **プロセスが終わった時刻**: 起こした時から持つ取っ手で、OS が記録した終了の時刻を読む。見張りの間隔（50 ミリ秒）は値に入らない。
- **ずれの幅**: OS の終了の時刻はシステムの時計の刻みで決まるので、最大で約 16 ミリ秒ずれうる。一般に知られた刻みの幅で、この機械では測っていない。
- **子のプロセス**: 1 秒ごとと終了の後に、親の番号と作られた時刻で子孫をたどり、取っ手を持つ。親子とも 1 秒の間に現れて消えた物は、見落としうる。
- **時間切れ**: 指示から 60 秒たっても残っていれば「hung」と書き、起こした areka だけを止める。

走らせた命令（`$w` は作業場の絶対パス）:

```powershell
pwsh -NoProfile -File $w\tools\real-run.ps1 -- pwsh -NoProfile -File $w\target\spine-gpu-device-release\exit-run.ps1 `
  -RunDir $w\target\spine-gpu-device-release\exit-real-1 -Exe $w\target\debug\areka.exe -ExitMs 30000 -RealReactor `
  $w\target\nar-samples\manual\emo2\ghost\emo2 $w\target\nar-samples\manual\emo2\ghost\emo2\balloon\emo2-kakukaku
```

`exit-run.ps1` の主な所（環境変数・起動・時間・子孫）。くり返しの中は短くまとめた。`Get-LineTime` は、その語を含む最初の行の時刻を返す。

```powershell
Remove-Item Env:AREKA_* -ErrorAction SilentlyContinue
$env:AREKA_ROOT = Join-Path $RunDir 'root'
$env:AREKA_USER_ROOT = Join-Path $RunDir 'user_root'
$env:AREKA_PROFILE_DIR = Join-Path $RunDir 'profile'
$env:TEMP = $env:TMP = Join-Path $RunDir 'temp'
$env:AREKA_MCP_PORT = "$port"
$env:AREKA_NO_ALERT = '1'
$env:AREKA_APP_SMOKE_EXIT_MS = "$ExitMs"
$env:NO_COLOR = '1'
$env:PASTA_DEBUG = '0'
$env:RUST_LOG = 'info'

$p = Start-Process @start   # -PassThru -NoNewWindow、標準出力と標準エラーはファイルへ
$null = $p.Handle           # 終わった後も ExitTime を読むため

while (-not $p.WaitForExit(50)) {
    # 絵を採る所と、1 秒ごとに Add-Children を呼ぶ所は省いた
    $exitAt ??= Get-LineTime (Read-Shared $stdout) 'event="app_exit"'
    if ($exitAt -and ([datetime]::UtcNow - $exitAt).TotalSeconds -gt $HungSeconds) { $hung = $true; $p.Kill(); break }
}
($p.ExitTime.ToUniversalTime() - $exitAt).TotalMilliseconds

# Add-Children の中: 親が一覧に在り、親より後に作られたプロセスを足す
if ($family.Contains([object]$id) -or -not $family.Contains([object]$up) -or $null -eq $c.CreationDate) { continue }
if ($c.CreationDate.ToUniversalTime() -lt $family[[object]$up].Created.AddMilliseconds(-1)) { continue }
$h = [Diagnostics.Process]::GetProcessById($id); $null = $h.Handle
```

スクリプトは、走りの前に窓を出さない子（`real-run-fake-areka.exe` など）で確かめた。終了の指示の後に止まる子、終了の指示が来ない子、自分の子を残して終わる子（`cmd.exe`）のどれでも、終了コード 1 になった。

## 確かめていないこと

- 終了の時に起動中の印を消すこと。この走りはゴーストを起動の引数で渡した（記録の `route=Argv`）。引数で始まった areka は印を書かない（コードの読み。`areka/src/main.rs` の `boot_first_ghost`）。
- 台詞の途中での終了。この走りでは、台詞が終わった約 11.5 秒後に終了した。
- 利用者がメニューや窓を閉じる操作で終える道。別れの台詞を待つ所が違う。
- 2 体以上を起こした時の終了と、release ビルドの時間。
- 時間の揺れ。走りは 1 回だけである。
