# 実機の記録: 縦書きのバルーンの禁則とぶら下げ（タスク 6.3・要件 11.1・11.7）

縦書きのバルーンに `line_break,strict` と `hanging_punctuation,allow-end` を書き、本物の areka で台詞を表示した。行は 12 行とも予想どおりに分かれ、行頭と行末の字と、ぶら下げた `、` `。` に欠けは見つからなかった。2 つのキーを書かないバルーンの画面は、変更前の版と全部の画素が同じだった。

**見た目の合否: 合格（2026-12-27、開発者の判定）**

## 1. 走らせ方

| 項目 | 値 |
|---|---|
| 日時 | 2026-12-27 20:56:41〜20:57:53（JST）・1 回（areka を 6 回、1 つずつ起こした） |
| 見る版 | コミット `fee4ec232` の debug 版 `areka.exe`（x64） |
| 変更前の版 | コミット `43d9f04e8`（実装の直前）の debug 版 `areka.exe`（x64） |
| 32bit の仲介 | `fee4ec232` の `areka-shiori-host.exe`（i686・debug）。両方の版で同じ物を使った |
| 画面 | 拡大率 200%（192 dpi）。バルーンの窓は 800×448 画素で、画像の 1 画素が画面の 2 画素になる |
| GPU | Intel(R) Arc(TM) Graphics・ドライバー 32.0.101.8860 |
| 検体 | emo2 の写し。自分からは話さないように辞書を替えた |
| 道具 | `real-machine-run.ps1`（起動・台詞の送信・撮影・終了）・`talk.txt`（台詞）・`balloon-vertical\`（定義） |

マウスとキーボードには触れないので、`tools/real-run.ps1` の帯は使っていない。台詞は areka の MCP の `sakurascript` で送った。撮るときは、バルーンの窓のすぐ後ろに青灰色の窓を敷き、バルーンの窓の範囲だけを写した。

### もう一度回す手順

ワークツリーの一番上のフォルダで、PowerShell 7 から順に実行する。1〜3 に机は要らない。4 は窓を出すので、排他テストの机を取ってから回す。

1. 見る版と 32bit の仲介を建て、検体を展開する。

   ```powershell
   New-Item -ItemType Directory -Force target\tt63\bin, target\tt63\base-src
   cargo build -p areka --bin areka
   Copy-Item target\debug\areka.exe target\tt63\bin\areka-new.exe
   cargo build -p areka-shiori-host --target i686-pc-windows-msvc
   cargo run -q -p sample-ghost-kit --bin nar-sample-path -- emo2
   ```

2. 変更前の版を、別の出力先で建てる。`30f9eab82` は `main` にあるコミットで、`43d9f04e8` との違いは本 spec の文書だけである。

   ```powershell
   git archive -o target\tt63\base.tar 30f9eab82
   tar -xf target\tt63\base.tar -C target\tt63\base-src
   Push-Location target\tt63\base-src
   $env:CARGO_TARGET_DIR = "$PWD\..\base-target"
   cargo build -p areka --bin areka
   Remove-Item Env:CARGO_TARGET_DIR
   Pop-Location
   Copy-Item target\tt63\base-target\debug\areka.exe target\tt63\bin\areka-base.exe
   ```

3. 2 つの exe が別の物であることを確かめる。出力先を分けないと cargo が建て直しを省き、同じ exe が 2 つできる（準備の 1 回目で起きた）。次の答えは、`areka-new.exe` が `True`、`areka-base.exe` が `False` になる。

   ```powershell
   Get-ChildItem target\tt63\bin\*.exe | ForEach-Object { "$($_.Name) $(Select-String -Quiet -SimpleMatch 'hanging_punctuation' $_)" }
   ```

4. 走らせる。撮った物は `target\tt63\<走りの名前>\out\` に出る。

   ```powershell
   pwsh -NoProfile -File .kiro\specs\text-typesetting\verification\real-machine-run.ps1
   ```

spec を `completed` へ移した後は、4 のパスを移した先に替える。

## 2. 縦書きの定義

`balloon-vertical\` の 2 つのファイルを、検体のバルーン `emo2-kakukaku`（画像は 400×224）に上書きした。

| 項目 | 値 |
|---|---|
| 書字方向・字の大きさ | `vertical_rl`・16（1 字の送り幅も 16） |
| 行の始まり | y = 46（`validrect.top,46`） |
| 折り返し基準 | y = 146（`wordwrappoint.y,-78`）。1 行に 6 字入る |
| 絶対上限 | y = 168（`validrect.bottom,-56`） |
| 基準と上限の差 | 22 画素（約 1.4 字分）。7 字目の遠端は y = 158 で、上限に入る |

「キーなし」の定義は、ここから `line_break` と `hanging_punctuation` の 2 行だけを抜いた物である。

## 3. 行の分かれ方

予想は、走らせる前に仕様から求め、画面を使わない描画でも確かめておいた。画面で見えた行は、どちらの定義でも全部が予想と同じだった。

| 見たいこと | キーあり（予想＝画面） | キーなし（予想＝画面） |
|---|---|---|
| `、` のぶら下げ | `きょうはいい、`／`てんき` | `きょうはいい`／`、てんき` |
| `。` のぶら下げ | `ありがとうね。`／`またね` | `ありがとうね`／`。またね` |
| 後ろに `」` が続く `。` はぶら下げない | `「そうです`／`ね。」と` | `「そうですね`／`。」と` |
| 小書きの仮名を行頭に置かない | `とてもいい`／`きゃくだ` | `とてもいいき`／`ゃくだ` |
| 長音符を行頭に置かない | `あついぜら`／`めーん` | `あついぜらめ`／`ーん` |
| `〜` を行頭に置かない（`strict`） | `とてもいい`／`ね〜また` | `とてもいいね`／`〜また` |

キーあり:

![見る版・キーあり](real-new-keys.png)

キーなし:

![見る版・キーなし](real-new-plain.png)

## 4. 字の欠け

画面の写しを拡大して見て、行頭と行末の字と、ぶら下げた `、` `。` に欠けは見つからなかった。

![1〜4 行目を 4 倍に拡大した写し](real-new-keys-zoom.png)

折り返しで位置が変わった字は、「キーなし」の画面で別の位置にある同じ字とも画素で比べた。

| 比べた字 | 違う画素 |
|---|---|
| ぶら下げた `、`（36 画素） | 0。字のそばにある吹き出しの枠は、差し引いて比べた |
| ぶら下げた `。` | 0 |
| 行頭の `て` `ま` `ね`（2 か所） `き` `め` | 0 |
| 行の途中へ移った `。` `」` `ゃ` `ー` `〜` | 0 |

ぶら下げた `、` の墨は画面の x 702〜710 にあり、文字の範囲の右端（x 712）の内側に収まっている。

## 5. キーを書かないバルーン

| 比べた組 | 画面の違う画素 | `dump_balloon` の違う画素 |
|---|---|---|
| 縦書き・キーなし: 見る版と変更前の版 | 0 | 0 |
| 同梱のまま（横書き・文節の折り返し）: 見る版と変更前の版 | 0 | 0 |
| 変更前の版: キーありとキーなし（変更前の版はキーを読まない） | 0 | 0 |
| 見る版: キーありとキーなし（比べ方が違いを見つけられることの確かめ） | 7,510 | 2,589 |

同梱のバルーンでは台詞が収まらずにスクロールし、上の端に前の行の下側が見えている。変更前の版も同じ表示である。

| | 見る版 | 変更前の版 |
|---|---|---|
| 縦書き・キーなし | 3 節の画像 | ![変更前の版・キーなし](real-base-plain.png) |
| 同梱のまま | ![見る版・同梱](real-new-bundled.png) | ![変更前の版・同梱](real-base-bundled.png) |

## 6. 記録

6 回とも終了コード 0 で終わり、`ERROR` と panic は 0 件だった。`WARN` は次の 2 種類で、どちらも変更前の版でも同じ数だけ出た。2 つのキーについての警告は無い。

| `WARN` | 出た走り | 理由 |
|---|---|---|
| `Windows App Runtime not installed … pretended=true` | 6 回とも 1 件 | 道具が `AREKA_REACTOR_RUNTIME=absent` を渡したため |
| `折返し基準が描画範囲の外に解決された … wrap_threshold=254.0 inline_limit=240.0` | 同梱のバルーンの 2 回で 1 件ずつ | 同梱のバルーンの定義のため |

## 7. この走りで確かめていないこと

- 拡大率 200% のほかの画面と、別の GPU
- `vertical_lr` と横書きでの禁則・ぶら下げ、相方側とシェル内バルーン、`loose` と `normal`（決定論のテストだけで確かめている）
- 2 つのキーと文節の折り返し（`budoux_newline,1`）を一緒に書いた表示
- 台詞が出る途中の画面（撮ったのは字が出そろった後だけ）
- 同梱のバルーンで、スクロールして隠れた 1〜2 行目
