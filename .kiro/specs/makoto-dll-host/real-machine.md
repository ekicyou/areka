# 実機の確認

本物の areka と検体のゴースト `emo2` で、MAKOTO の DLL が台詞を変えることを確かめる。確認は、試験用の DLL を使う部分と、YAYA as MAKOTO の UTF-8 改良版を使う部分に分かれる。

| 確認 | 状態 |
|---|---|
| Shift_JIS で応答する試験用の DLL で化けない（要件 10.2） | 確かめた |
| 3 通りの置き方の手順を、試験用の DLL で通す | 確かめた |
| YAYA as MAKOTO の 3 通り（要件 10.1） | 未実施（配布物が無い） |

## 確かめ方

`crates/areka/tests/makoto_real_run.rs` が、DLL を置いた `emo2` の写しを起こし、MCP の `sakurascript` で次の 2 つの台詞を流す。

- `\0次の表をソースで見る能力。`
- `\0十の表をもう一度。`

`表`・`ソ`・`能`・`十` は、Shift_JIS の 2 バイト目が `\` と同じ 0x5C になる字である。`sakurascript` の台詞も、`OnTranslate` の後に MAKOTO の鎖を通る（`crates/areka-kanade/src/actor_translate.rs`）。

判定に使うのは、MCP の `get_log` の `script`（翻訳の後に再生へ渡された台本）と、宛先が `ghost-makoto` の記録である。走りごとに次の点も確かめる。

- 置いた DLL のすべてに `makoto_loaded` と `makoto_unloaded` が在る
- MAKOTO の記録に `WARN` と `ERROR` が無い（応答を代替文字で直したことを知らせる `charset_invalid_bytes_replaced` も `WARN` に当たる）
- 再生へ渡された台本に U+FFFD（代替文字）が無い
- 利用者と同じ閉じ方で終わり、終了コードが 0 になる

回し方は `doc/testing.md` の「MAKOTO の DLL の実機の確かめ」に在る。

## 試験用の DLL の結果

2027-01-02 に、debug ビルドの areka を 4 回起こした。4 回とも上の判定をすべて満たした。DLL は `crates/areka-shiori-makoto-testdll` の i686 の debug ビルドである。

| 走り | 置き方 | 足す語 | 再生へ渡った 1 つ目の台本 |
|---|---|---|---|
| `shift-jis` | ゴースト側の `makoto.dll`（応答は Shift_JIS） | `だソ十表` | `\0次の表をソースで見る能力。だソ十表` |
| `testdll-ghost` | ゴースト側の `standin.dll`（`descript.txt` に `makoto,standin.dll`） | `【甲】` | `\0次の表をソースで見る能力。【甲】` |
| `testdll-shell` | シェル側の `makoto.dll` | `【乙】` | `\0次の表をソースで見る能力。【乙】` |
| `testdll-both` | 上の 2 つの両方 | `【甲】` と `【乙】` | `\0次の表をソースで見る能力。【甲】【乙】` |

どの走りでも、`emo2` の最初の挨拶（`OnFirstBoot`）の末尾にも同じ語が付いた。`shift-jis` では、最初の要求を UTF-8 で送り、応答の後に `charset_switched`（`from="UTF-8" to="Shift_JIS"`）が 1 件出た。

| 走り | 台詞 1 つの往復（1 つ目・2 つ目） | DLL の降ろし | 閉じてから終わるまで |
|---|---|---|---|
| `shift-jis` | 1.14 ミリ秒・0.84 ミリ秒 | 34 ミリ秒 | 3,027 ミリ秒 |
| `testdll-ghost` | 0.44 ミリ秒・0.44 ミリ秒 | 26 ミリ秒 | 5,176 ミリ秒 |
| `testdll-shell` | 0.35 ミリ秒・0.35 ミリ秒 | 26 ミリ秒 | 2,980 ミリ秒 |
| `testdll-both` | 0.52 ミリ秒・0.48 ミリ秒 | 2 つとも 21 ミリ秒 | 3,122 ミリ秒 |

- 台詞 1 つの往復: `OnTranslate` の応答の記録（`translate_reply`・`source=sstp-send`）から、変換の済んだ台詞を返す記録（`translate_resume`）までの時間。`target\makoto-real-run\*.log` の行の時刻から求めた。この 4 回の `*.txt` の `translate_ms` は、1 つ目に挨拶の往復が入っているので使わない。その後、台詞の往復を測るようにテストを直した
- DLL の降ろし: SHIORI が終わった記録（`unload_clean`）から `makoto_unloaded` までの時間。DLL 自身の降ろしより長めに出る
- 閉じてから終わるまで: 閉じる要求を送ってから areka のプロセスが終わるまでの時間（`*.txt` の `close_ms`）。終わりの台詞の再生を含む

## YAYA as MAKOTO の確認

### 開発者が渡すもの

配布物を展開したフォルダのパスを渡す。配布物はリポジトリに入れず、置き場はリポジトリの外か `target\` の下にする。

### 配布物の説明書から読むこと

配布物を見ていないので、次の点は分かっていない。

- 版と配布元
- DLL のファイル名と、32 ビットの DLL であること
- DLL と同じフォルダに置く設定ファイルと辞書の名前、辞書の文字コード
- 台詞を受け取る辞書の関数の名前と、引数、返す値
- 台詞を変えないときの返し方（204 を返すか）
- 要求の `Charset` を見るか、応答をどの文字コードで書くか
- 記録をファイルに書くか

### 手順

1. 展開したフォルダを 2 つに写す。DLL・設定ファイル・辞書は、写したフォルダの直下からの配置を説明書のとおりにする。DLL が `load` で受け取るのは、ゴースト側では `ghost\master`、シェル側では `shell\master` のパスである。
2. 1 つ目の辞書は台詞の末尾に `【甲】` を、2 つ目の辞書は `【乙】` を足すだけのものにする。
3. 排他テストの机を借り、次のコマンドを回す。所要の見込みは約 3 分である。

   ```powershell
   $env:AREKA_MAKOTO_REAL_RUN_DIRS="<1 つ目のフォルダ>;<2 つ目のフォルダ>"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --locked -p areka --test makoto_real_run -- --ignored gui_distribution --test-threads=1 --nocapture
   ```

4. `target\makoto-real-run\distribution-*.txt` の値を下の表に写す。
5. 降ろしの時間が 1 秒を超えたとき、台詞が化けたとき、`doc/compat-architecture.md` §8 の説明と動きが違ったときは、設計の「Windows で測る値」の「外れたら直す所」に従う。

### 結果

使った版: 未実施。DLL と辞書の名前: 未実施。

| 置き方 | 再生へ渡った台本 | 使った文字コード（`charset`・`charset_switched`） | 台詞 1 つの往復 | 降ろしの時間 |
|---|---|---|---|---|
| ゴースト側 | 未実施 | 未実施 | 未実施 | 未実施 |
| シェル側 | 未実施 | 未実施 | 未実施 | 未実施 |
| 両方 | 未実施 | 未実施 | 未実施 | 未実施 |

| 測る値 | 仮の答え | 結果 |
|---|---|---|
| 降ろしの時間 | 100 ミリ秒まで | 未実施 |
| 1 秒の猶予で応答が間に合うか | 間に合う | 未実施 |
| 要求の `Charset` を見るか | UTF-8 で話す | 未実施 |
| 台詞を変えないときの返し方 | 決めていない | 未実施 |

## Windows の終了の時間

Windows の終了は実機で行っていない。DLL が止まっているときの動きは、偽の SHIORI と偽の DLL を使う次のテストで確かめた（2027-01-02・debug ビルド）。時間は、1 本だけで走らせたテスト全体の長さで、足場を作る時間を含む。

| テスト（`crates/areka-session/src/`） | 確かめること | 時間 |
|---|---|---|
| `session_end_makoto_tests.rs` の `a_hung_unload_does_not_cost_the_next_seat_its_shiori_or_the_mark_at_session_end` | 1 体目の DLL の降ろしが止まっても、2 体目が降りて起動中の印が消える。DLL を待つ期限は、上限の 0.2 秒前になる | 1.17 秒 |
| 同 `hung_unloads_are_ended_once_after_the_mark_and_before_the_end_is_recorded` | 期限が来ると、止まった 2 つの DLL が 1 回ずつ終わらされ、その後に終わりの記録が書かれる | 1.20 秒 |
| 同 `the_makoto_grace_leaves_at_least_half_of_each_limit` | 応答を待つ 1 秒が、上限の半分以下である | 0.01 秒未満 |
| `seat_reaper_makoto_tests.rs` の `every_hung_unload_is_cut_at_the_unload_deadline_and_not_before` | 止まった降ろしが、期限で切られる | 1.02 秒 |

本番の上限は 3 秒なので、止まった DLL は後始末を始めてから 2.8 秒で切られる。1 つ目と 2 つ目のテストは上限を 60 秒にして順と期限の値を確かめるもので、`on_os_session_end` 全体が 3 秒で終わることを実測したものではない。
