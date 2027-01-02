# 実機の確認

本物の areka と検体のゴースト `emo2` で、MAKOTO の DLL が台詞を変えることを確かめる。確認は、試験用の DLL を使う部分と、YAYA as MAKOTO の UTF-8 改良版を使う部分に分かれる。

| 確認 | 状態 |
|---|---|
| Shift_JIS で応答する試験用の DLL で化けない（要件 10.2） | 確かめた |
| 3 通りの置き方の手順を、試験用の DLL で通す | 確かめた |
| YAYA as MAKOTO の 3 通り（要件 10.1） | 確かめた |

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

### 使った物

| 項目 | 値 |
|---|---|
| 配布物 | `YAYA_as_MAKOTO_UTF-8(20250116).7z`（353,707 バイト） |
| 配布元 | NightWork <https://nightwork.sakura.ne.jp/ukagaka/tools/YAYA_as_MAKOTO_UTF-8/YAYA_as_MAKOTO_UTF-8.html> |
| 配布物の SHA-256 | `1e585185f2267fe9a082890497c20747cba66367f2ba1ebbde19a3cfe0e1ac22` |
| DLL | `makoto.dll`（32 ビット・ファイルの版は 5.71.9.0・説明書では yaya.dll Tc571-9） |

配布物はリポジトリに入れていない。展開した物は `target\yaya-as-makoto\` に置いた。

### 説明書と辞書から分かったこと

- `makoto.dll` と `makoto.txt`（設定）を置くフォルダの下に、辞書のフォルダ `makoto\` を置く。文字コードは設定の `charset, UTF-8` で決まる。
- 台詞の置き換えは `makoto\makoto.lst` に `'置換前の正規表現',"置換後"` の行で書く。
- 辞書の `request` が `EXECUTE` を受け、`OnExecute` が台詞を置き換える。台詞が変わらなければ `204 No Content` を返す。
- 要求の `Charset` は変数に入れるだけで、応答には設定の文字コード（`UTF-8`）を書く。

### 置き方

展開した `YAYA_as_MAKOTO_UTF-8` の中身を 2 つに写し、`makoto\makoto.lst` だけを次の内容に替えた。写しの中身を、ゴースト側は `ghost\master`、シェル側は `shell\master` の直下に置いた。DLL の名前が `makoto.dll` なので、`descript.txt` の宣言は要らない。

| 置く側 | `makoto\makoto.lst` |
|---|---|
| ゴースト側 | `'。$',"。【甲】"` |
| シェル側 | `'。$',"。【乙】"` と `'【甲】$',"【甲】【乙】"` |

回したコマンド（2 つのフォルダは絶対パスで渡す）:

```powershell
$env:AREKA_MAKOTO_REAL_RUN_DIRS="<ゴースト側のフォルダ>;<シェル側のフォルダ>"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --locked -p areka --test makoto_real_run -- --ignored gui_distribution --test-threads=1 --nocapture
```

### 結果

2027-01-02 に、debug ビルドの areka を 3 回起こした。3 回とも上の判定をすべて満たした。

| 置き方 | 再生へ渡った 1 つ目の台本 | 台詞 1 つの往復（1 つ目・2 つ目） | 降ろしの時間 |
|---|---|---|---|
| ゴースト側 | `\0次の表をソースで見る能力。【甲】` | 1.55 ミリ秒・1.43 ミリ秒 | 31 ミリ秒 |
| シェル側 | `\0次の表をソースで見る能力。【乙】` | 1.61 ミリ秒・1.52 ミリ秒 | 83 ミリ秒 |
| 両方 | `\0次の表をソースで見る能力。【甲】【乙】` | 3.50 ミリ秒・3.37 ミリ秒 | 105 ミリ秒・106 ミリ秒 |

記録の行の抜き書き（両方に置いた走り。`side` より後の欄だけを写し、終わりの挨拶 `OnClose` の `makoto_no_content` の 2 行は省いた）:

```text
side="ghost" dll="makoto.dll" event="makoto_loaded" order=1 charset="UTF-8" charset_source="charset"
side="shell" dll="makoto.dll" event="makoto_loaded" order=2 charset="UTF-8" charset_source="charset"
side="ghost" dll="makoto.dll" event="makoto_no_content" source_id="OnFirstBoot"
side="shell" dll="makoto.dll" event="makoto_no_content" source_id="OnFirstBoot"
side="ghost" dll="makoto.dll" event="makoto_unloaded"
side="shell" dll="makoto.dll" event="makoto_unloaded"
```

| 測る値 | 仮の答え | 結果 |
|---|---|---|
| 降ろしの時間 | 100 ミリ秒まで | 31〜106 ミリ秒。上限の 1 秒に収まるので、直す所は無い |
| 1 秒の猶予で応答が間に合うか | 間に合う | 往復は DLL 1 つで約 1.5 ミリ秒。猶予に入ってからの応答は試していない |
| 要求の `Charset` を見るか | UTF-8 で話す | 見ない。UTF-8 で話し、最初の台詞から化けない。`charset_switched` は出なかった |
| 台詞を変えないときの返し方 | 決めていない | 204 を返す。`emo2` の最初の挨拶と終わりの挨拶が元のまま再生へ渡り、`makoto_no_content` が出た |

## Windows の終了の時間

Windows の終了は実機で行っていない。DLL が止まっているときの動きは、偽の SHIORI と偽の DLL を使う次のテストで確かめた（2027-01-02・debug ビルド）。時間は、1 本だけで走らせたテスト全体の長さで、足場を作る時間を含む。

| テスト（`crates/areka-session/src/`） | 確かめること | 時間 |
|---|---|---|
| `session_end_makoto_tests.rs` の `a_hung_unload_does_not_cost_the_next_seat_its_shiori_or_the_mark_at_session_end` | 1 体目の DLL の降ろしが止まっても、2 体目が降りて起動中の印が消える。DLL を待つ期限は、上限の 0.2 秒前になる | 1.17 秒 |
| 同 `hung_unloads_are_ended_once_after_the_mark_and_before_the_end_is_recorded` | 期限が来ると、止まった 2 つの DLL が 1 回ずつ終わらされ、その後に終わりの記録が書かれる | 1.20 秒 |
| 同 `the_makoto_grace_leaves_at_least_half_of_each_limit` | 応答を待つ 1 秒が、上限の半分以下である | 0.01 秒未満 |
| `seat_reaper_makoto_tests.rs` の `every_hung_unload_is_cut_at_the_unload_deadline_and_not_before` | 止まった降ろしが、期限で切られる | 1.02 秒 |

上の 1 つ目と 2 つ目のテストは、上限を 60 秒にして順と期限の値を確かめる。本番の上限（3 秒）での全体の時間は、同じ足場に一時のテストを足して 3 回ずつ測った（測った後に外した）。2 席のゴーストの DLL を 2 つとも止め、後始末の始まりから `SessionEndDone::done` が戻るまでを数えた。

| DLL の止まり方 | 全体の時間 | 終わらせた回数 |
|---|---|---|
| 降ろしで止まる | 2.801 秒・2.801 秒・2.802 秒 | 2 つとも 1 回 |
| 応答で止まる | 1.001 秒・1.001 秒・1.002 秒 | 2 つとも 1 回 |

どちらも 3 秒に収まり、起動中の印も消えたので、直す所は無い。この値は偽の SHIORI と偽の DLL によるもので、本物の補助のプロセスを終わらせる時間と、本体の受け手が `done` の前に行う仕事（残った知らせを渡す `drain_layer_notices` と、土台を止める `stop_reactor`）は含まない。
