# ギャップ分析: makoto-reload-directives

- 対象: `requirements.md`（承認前の下書き）と、2026-12-30 の作業ツリー（`cbd333f`）のコード。
- 上流の `makoto-dll-host` は設計とタスクまで承認済みで、**コードにはまだ無い**。この文書では「上流の設計」と「今のコード」を分けて書く。行番号は今のコードのもの。
- 調べ方: コードと文書を読んだ。Linux の環境なので、ビルド・テスト・実機の確認はしていない。
- この文書は選択肢と材料を示す。決めるのは要件の討議と設計。

## 1. 要約

> 今の形: `ReloadInFlight`・`ReloadOrigin`・`ReloadTarget` と `skin_is_reload` は `areka-interface` の `reload_in_flight.rs` に在る。`set_shell_dir` は `areka-runtime` の `frame/switch.rs`（988 行）の関数で、`hooks` は無い。付け直しは `areka-runtime` の新しい `makoto_reattach.rs` から `MakotoControl` を直接呼ぶので、`switch.rs` には呼び出しだけを足す。

- **命令の通り道は既にある。** `\![reload,…]` の受け口・席ごとの受信端・断りの判定・MCP の答えを使える。足りないのは `load`・`unload` の綴り、状態、続けて来た命令を順に行う仕組みである。
- **シェルの付け直しは 1 か所で済む。** シェルの切り替えも読み直しも `finish_shell` を通り、`OnShellChanged` を送る前に実行系の `set_shell_dir` を呼ぶ。
- **更新は、読み込み中の DLL を別の場所へ移してから新しいファイルを置き、その後でゴーストを起こし直す。** `shiori.dll` と同じ扱いで、`makoto.dll` のための処理は要らない。ただし、読み直しが起きない場合が残る（3.3）。
- **`ReloadInFlight` の印をそのまま使うと、要件 5.1 と 8.2 を満たせない。** MAKOTO の操作には別の印か待ち行列が要る。
- **`runtime.rs` は 940 行ある。** 上流が 60 行足すと 1,000 行ちょうどになり、この spec が足す余地が無い。
- 規模は M（9〜11 タスク）、リスクは中。

## 2. 今のコードと上流の設計

| 部品 | 今のコード | 上流の設計が足すもの |
|---|---|---|
| 差し込み口 | `Box<dyn Fn(&str, &str) -> String + Send>`（`crates/areka-kanade/src/translate.rs:19`）。本番は素通し（`crates/areka-ghost/src/runtime.rs:817-820`） | いつも `MakotoHost::translate` を呼ぶ閉包 |
| 鎖の入れ替え | 無い | `MakotoHost::swap(側, plans)`。待たずに戻り、片付けに入った後は断る |
| DLL の決め方 | 無い | `plan_side(SideSource)` |
| 外した DLL の待ち | 無い | `RetiredLinks::wait(until)`。戻り値なし |
| 「付いている・外してある」の状態 | 無い | 無い（この spec が持つと明記） |
| 載せ直しの材料 | 起動の関数の中で使い切る（3.4） | `GhostRuntime` に残さないと明記 |

## 3. 調べた結果

### 3.1 台本の命令が窓口へ届くまで

1. `ReloadCueSink::emit` が `parse_script` で綴りを選ぶ。拾わない綴りは `debug` で読み飛ばす（`crates/areka-runtime/src/reload_cue.rs:42-86`）。`parse_script` は `reload,makoto` に `None` を返し、`load`・`unload` は名前から拾わない（`reload_args.rs:64-91`）。
2. 要求は席ごとの受信端 `ReloadRx` に入る（`reload_cue.rs:89-103`）。
3. UI の入力の段の系 `drain` が全件を届いた順に取り出し、1 件ごとに `request_reload` を呼ぶ（`crates/areka-session/src/reload.rs:153-187`）。

**断りの判定**（`reload.rs:238-351`）は次の順で行う。

| 順 | 条件 | 記録 | 出どころ |
|---|---|---|---|
| 1 | 終了の途中 | `debug` | 両方 |
| 2 | 同じ席の読み直し（`ReloadInFlight`） | `warn` | 両方 |
| 3 | 同じ席のゴーストの切り替え | `warn` | 両方 |
| 4 | 同じ席のシェル・バルーンの切り替え | `warn` | 両方 |
| 5 | 更新・インストール | `warn` | **MCP だけ** |
| 6 | kanade か起動の文脈が無い | `warn` | 両方 |

- `\![reload,shiori]` は、kanade へ `AwaitTalkGap`（印は `OnDestroy`）を送って返事の受け手を印に置き、`poll_destroy` が毎回 `try_recv` で覗く（`reload.rs:451-481`・`193-235`）。UI のスレッドは待たない。仮定 6 を採るなら、MAKOTO の命令はこの待ちを使わない。
- **続けて書いた命令は、今の窓口では行えない。** 受信端は順に全件を渡すが、1 件目が印を置くと 2 件目は `ReloadInFlight` で断られる（`reload.rs:329-331`）。要件 5.1 には、印を分けて列に積む仕組みが要る。
- **印を共有すると、ほかの動きも変わる。** `ReloadInFlight` は次の 4 か所も読む。
  - 後に続く `\![reload,shell]` などの断り（`reload.rs:329`）
  - MCP の `get_status` の答え（`crates/areka/src/mcp/get_status.rs:45`）
  - ゴーストの呼び出しの断り（`crates/areka-session/src/ghost_call.rs:157-161`）
  - 交代モードの表示の切り替え（`ghost_swap/director.rs:146`）
- `request_reload` は受理のときに `ghost_swap::drop_own_held` を呼び、交代モードで再生を待っている台本を捨てる（`reload.rs:315`・`ghost_swap/mod.rs:321-340`）。台詞を待たない MAKOTO の命令がここを通ると、理由なく台本が消える。
- **`\![change,shell,X]\![unload,makoto]` の結果は、今の形では決まらない。** 2 つは別の受信端に入り、取り出す系はどちらも `after(dispatch_pointer_events)` だけで、互いの順が無い（`shell_balloon_switch.rs:69`・`reload.rs:147`）。同じ回に届くと、断られる場合と通る場合がありうる。
- シェルの切り替えの入口は `ReloadInFlight` を見ない（`shell_balloon_switch.rs:164-207`）。MAKOTO の操作の途中でもシェルは切り替わるので、要件 5.3 の場合は実際に起きる。
- パラレルの流れには `ReloadCueSink` が入っていない（`runtime_boot.rs:126-141`）。その中に書いた MAKOTO の命令は、今の `\![reload,…]` と同じく読み捨てられる。

### 3.2 シェルが替わる所と、付け直せる時点

シェルの資産の差し替えは、全部 `crates/areka-runtime/src/frame/switch.rs` の `finish_shell` を通る。

| きっかけ | 道 | `OnShellChanging` | `OnShellChanged` |
|---|---|---|---|
| `\![change,shell,…]`・メニュー | `request_skin_switch` → `accept_skin_with` | メニューと `raise-event` つきだけ | 送る |
| `\![reload,shell]`・`\![reloadsurface]`・MCP の `shell` | `request_reload` → `advance_skins` → `accept_skin` | 送らない | 送らない |
| `\![reload,descript]`・MCP の `descript` | 同上（名前 → シェル → バルーンの順） | 送らない | 送らない |
| `\![reload,descript,ghost]` | 同上。**`ghost` だけでもシェルの段を含む**（`reload.rs:580-586`） | 送らない | 送らない |
| `\![reload,descript,balloon]`・バルーン | `finish_balloon` | — | — |

`finish_shell` の順は次のとおり。

1. 見た目と配置を入れ直す。
2. `(hooks.set_shell_dir)(…)` を呼ぶ（`switch.rs:796`）。`GhostRuntime::set_shell_dir`（`runtime.rs:264-279`）が、今のシェルのフォルダを書き換える。
3. 読み直しならここで戻る（`switch.rs:806`）。
4. 記憶を書き、`OnShellChanged` を kanade へ送る（`switch.rs:809-817`）。

- **2 で `swap` を済ませれば要件 4.2 を満たす。** `OnShellChanged` の返事の翻訳は、必ずその後に始まる。`OnShellChanging` の台詞は 2 より前なので、前のシェルの DLL を通る。
- 取りやめと失敗は `finish_shell` に着く前に戻る（`switch.rs:223-341`・`558-572`）。要件 4.6 は、付け直しを 2 に置くだけで満たす。バルーンは 2 を通らないので、要件 4.9 も同じである。
- `set_shell_dir` は UI のスレッドで走る。`plan_side` は `descript.txt` を 1 回読み、`makoto.dll` の有無を見るだけで、DLL は読み込まない（上流の設計）。
- 同じフォルダかどうかは、書き換える前の `mount.shell.dir` と比べれば分かる。同じフォルダなら、降ろし終わるのを待つ必要がある（要件 4.8）。
- 読み直しの印は `finish_shell` と同じフレームで消える（`reload.rs:780-801`）。付け直しは、`reload_done` が記録された後も続く。

### 3.3 更新は読み込み中の `makoto.dll` を置き換えられるか

- **実行系を降ろすのは、ファイルを置き換えた後である。** 背景のスレッドが、ゴーストの動いている間に置き換え（`worker.rs:244-282`）、対象が 1 つでも変わったら最後に読み直しを頼む（`procedure.rs:177-191`）。
- 置き換えは 1 件ずつ、古いファイルを作業用のフォルダへ `rename` してから新しいファイルを置く（`crates/areka-update/src/commit.rs:110-119`）。上書きも削除もしないので、読み込み中の DLL でも進む作りである。消せなかった古い DLL は、次の機会に消す（`work.rs` の `sweep` のコメント「写像中の DLL の古い写しなど」）。
- 読み直しは、同じゴーストへの切り替え（`desk.rs:200-209`）→ `take_down` → `boot_into`（`ghost_switch_boot.rs:75`・`121`）と進む。前の実行系を降ろした後に起動の関数を通るので、鎖は起動と同じに組まれる（要件 5.6）。`\![reload,shiori]` も、降ろしてから起動の関数を通る（`ghost_session_runtime.rs:187-223`）。
- **更新の処理は `shiori.dll` と `makoto.dll` を区別しない。更新のための新しいコードは要らない。**

残る点:

| 場合 | 今の動き | MAKOTO への影響 |
|---|---|---|
| 起動の引数で直に開いたゴースト | 読み直さない（`desk.rs:372-374` の `argv`） | 前の DLL が効き続ける。SHIORI も同じ |
| 複数のゴーストが共有するシェルを、1 体が更新した | ほかの席は記録だけで読み直さない（`desk.rs:166-168`） | ほかの席は前の DLL を使い続ける |
| シェルのフォルダの古い DLL の後始末 | 読み直しの後に消すのはゴーストのフォルダの残りだけ（`desk.rs:310`） | シェルの残りは、そのシェルの次の更新まで残る。働きには影響しない |
| 更新の途中に台本から `\![reload,makoto]` が来た | 断らない（3.1 の 5 番は MCP だけ） | `rename` の間に当たると、`file_missing` で読み込みに失敗しうる。更新が成功すれば、読み直しで直る |

### 3.4 載せ直しに要る材料

| 材料 | 起動のときの場所 | 起動の後 |
|---|---|---|
| 補助のプロセスの置き場 | `ShioriWiring::Helper { helper_dir }`（`runtime.rs:767-775`） | 残らない。`HelperSet` は `Clone` できる（`helper_select.rs:102`） |
| 既定の文字コード | `options.default_encoding`（`runtime.rs:109`・`777`） | 残らない |
| 待つ上限 | 上流の `MakotoLimits::production()`。環境変数から作る | 作り直せる |
| `--option dontloadmodule` | `shiori_wiring_for` が `Custom` にする（`boot_config.rs:769-778`） | 残らない。**偽の SHIORI とも区別が付かない** |
| ゴースト側のフォルダと `shiori.encoding` など | `mount.shiori` | 残る。ただし**起動時の値のまま** |
| 今のシェルのフォルダ | `mount.shell.dir` | 残る。`set_shell_dir` が更新する |

- `Helper` の腕でだけ「材料あり」を `GhostRuntime` に残せば、`dontloadmodule` は「材料なし」で表せる。要件が挙げる不足 1 と 2 は、これで一緒に解ける。
- **`mount.shiori` は読み直されない。** `\![reload,descript]` も名前と readme しか替えない（`runtime.rs:295-302`・`reload.rs:737-748`）。上流の `plan_side` は `shiori.forceencoding` と `shiori.encoding` をここから読む。作者がこの 2 つを書き換えて `\![reload,makoto]` すると、`makoto,` は新しく、文字コードは古い値になる。要件 2.2・3.1 の「その時点の `descript.txt`」と合わない。

### 3.5 上流の `swap` と `RetiredLinks` が約束すること

| 要件 | 上流の約束 | 足りないこと |
|---|---|---|
| 1.7 窓を止めない | `swap` は待たずに戻る | なし。待ちは UI の外で行うか、毎回覗く形にする |
| 3.1・4.8 降ろし終えてから載せる | `Gone` が「ファイルが放された合図」 | `wait` が、終わったのか期限が来たのかを返さない |
| 3.3 間の台詞は素通し | 空の列で `swap` すれば満たす | なし |
| 5.3 途中でシェルが替わる | 無い | 前の操作が古いシェルの列を後から入れないよう、番号か今のフォルダで確かめる |
| 5.4 終わりと重なる | 片付けの後の `swap` は断る。外した DLL も `wait_unloaded` が片付ける | なし。断りを受けて `info` を書くだけ |
| 6.2 降ろしの失敗 | `makoto_unload_failed` の `warn` | なし |
| 6.3 上限で終わらせる | `wait_unloaded` は残りを終わらせる。**`RetiredLinks::wait` には書かれていない** | 期限で終わらせること、`warn` を 1 件書くこと、結果を返すこと |

- **応答待ちの DLL を降ろすとき、上限が短いと台詞が元のままになる。** 降ろしの頼みは往復が終わるまで待つ（上流の状態の図の注）。応答は最長 60 秒かかるので、1 秒で終わらせると、翻訳していた台詞は元の台詞で出る。
- **`swap` で新しい DLL を入れた後の台詞は、読み込みが終わるまで待つ。** 上流の設計では、`Loading` の間は kanade が条件変数で待つ。長くて握手 5 秒と `LOAD` の返事 30 秒である。要件 3.3 の「載せ始めるまでの間」はこれと合うが、`OnShellChanged` の返事もこの分だけ遅れる。
- 載せ直しを待つスレッドが `Arc<MakotoHost>` を持つと、`shutdown` を通らない道で送り端が落ちない（上流の「持ち方の決まり」）。弱い参照にするか、短い間だけ持つ。

### 3.6 MCP の答えと記録

- `answer` の `McpTarget::Makoto` の腕を `request` の呼び出しにまとめれば、`OK:`・`NG:Cannot reload now…`・終了の途中の扱いがそろう（`crates/areka/src/mcp/reload.rs:47-66`）。道具の説明は既に `makoto` を挙げている（`crates/areka-mcp/src/tools/reload.rs:11`）。
- `OK:` の文は「`get_status` が再び答えるまで待て」と案内する。`get_status` が「読み直し中」と答えるのは `ReloadInFlight` があるときだけなので、印を分けると、読み込みが終わる前に `get_log` を読まれうる（要件 7.4）。
- `error` の記録は宛先によらず `log_type=error` に入る（`log_history.rs:157-167`）。ただし、**`get_log` に `ghost_name` を付けると、上流の `makoto_load_failed` は出ない。** ゴーストの名前を読むのは宛先が `TARGET_ERROR` の行だけで（`log_history.rs:223`）、上流の宛先は `ghost-makoto` である。

### 3.7 行数

番人は 1,000 行を超えると赤にする（`crates/log-capture-kit/tests/workspace_scan/mod.rs:239-242`）。

| ファイル | 今 | 見込み |
|---|---|---|
| `crates/areka-ghost/src/runtime.rs` | **940** | 上流の設計は 891 行として 60 行まで足す。今の 940 行に足すと 1,000 行。**どちらかの spec で分ける必要がある** |
| `crates/areka-runtime/src/frame/switch.rs` | 948 | `set_shell_dir` に置けば触らない |
| `crates/areka-session/src/reload.rs` | 847 | 状態と順は別のファイルに置く。足すのは数十行 |
| `crates/areka/src/session_tests/reload_tests.rs` | 838 | 新しいテストは別のファイルに置く |
| `reload_args.rs`・`reload_cue.rs`・`mcp/reload.rs` | 147・107・71 | 余裕がある |

### 3.8 書き換えるテストと台帳

- 逆の期待を持つ今のテスト:
  - `crates/areka-runtime/src/reload_args_tests.rs` の `script_not_ours`
  - 同 `reload_cue_tests.rs` の `not_ours_is_benign_skip_without_warning`
  - 同 `consumer_ledger_tests.rs:504` の `canonical_registers_reload_rows_and_leaves_makoto_open`
  - `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs:278` の `reload_makoto_and_aigraph_reach_no_sink`
  - `crates/areka/src/mcp/check_script_judge_tests.rs:128` の `row05_reload_spellings_are_known_but_makoto_and_aigraph_are_not`
  - `crates/areka/src/mcp/reload_tests.rs:64` の `makoto_answers_not_supported_yet_with_one_warn`
- brief は 5 番目の `check_script` のテストを挙げていない。4 番目の場所も、brief の後に `crates/areka/src/runtime_tests/` へ移っている。
- 消費者の台帳 `consumer_ledger.rs` に 3 行、見本の `consumer_ledger_test_support.rs` に 3 組を足す。影響の表 `impact_table.rs:288-294` には 3 命令の行が既にある。
- `sakura-script.toml` の 3 行（1712・2768・3692 行目）は `absent` で、担当は `makoto-dll-host` のまま。

## 4. 要件と資産の対応

| 要件 | 使える資産 | 足りないこと | 種別 |
|---|---|---|---|
| 1.1〜1.4 | `ReloadCueSink`・`ReloadRx`・`drain` | `load`・`unload` の綴り、MAKOTO 用の要求の型 | Missing |
| 1.5〜1.7 | 上流の `translate`・`swap` | なし | — |
| 2.1〜2.4・2.6 | 上流の `swap`・`plan_side` | 状態の持ち主 | Missing |
| 2.5 | `ShioriWiring` | 材料の有無を残すこと | Missing |
| 3.1〜3.4 | 上流の `RetiredLinks` | 待つ場所、`shiori.encoding` の読み直し | Missing・Constraint |
| 4.1〜4.9 | `finish_shell` → `set_shell_dir` | 同じフォルダか違うフォルダかの分かれ目 | Missing |
| 5.1〜5.3 | `overlap_or_context` | 順に行う列、別の印、操作の番号 | Missing・Constraint |
| 5.4・5.5 | 上流の `TeardownBegun`・終了の門 | 列に残った命令を捨てて記録すること | Missing |
| 5.6 | `take_down`・`boot_into`・`rebuild_runtime_in_place` | なし（テストで確かめる） | — |
| 6.1〜6.5 | 上流の記録の表 | 上限の結果と終わらせる働き、操作の始めと終わりの記録 | Missing |
| 7.1〜7.5 | `answer`・`request_reload` | `makoto` の腕、終わりの知らせ方 | Missing |
| 8.1〜8.3 | — | 0 本どうしの付け直しでは、列にもスレッドにも触れないこと | Constraint |
| 9.1〜9.4 | 上流の偽の相手・試験用の DLL・通しのテスト | 何度も列を作れる偽の作り口。上流の `Custom { plans }` は 1 回しか使えない | Missing |
| 10.1〜10.5 | 台帳・COMPAT・実機の手順 | 記述 | Missing |

## 5. 実装の案

### 案 A: 今の読み直しの窓口を広げる

`ReloadTarget` に MAKOTO の変種を足し、`ReloadInFlight` に段を足す。brief の申し送りが示した形である。

- ✅ 新しいファイルが少ない。断りの判定と MCP の答えがそのままそろう。`get_status` も操作の間「読み直し中」と答える。
- ❌ 続けて来た命令が断られる（要件 5.1）。後に続く `\![reload,shell]` も断られ、要件 8.2 に反する。どちらも例外の判定を足すことになる。
- ❌ シェルの付け直しは窓口を通らないので、状態を別に持つ必要が残る。

### 案 B: areka-ghost に付け外しの部品を新しく置く

状態・材料・シェルのフォルダ・命令の列を 1 つの部品（例: `makoto_control.rs`）に持たせ、`GhostRuntime` が持つ。`set_shell_dir` と命令の両方がこの部品を呼ぶ。

- ✅ 状態が 1 か所に集まり、2 状態 × 3 命令の表とシェルの付け直しを、World なしの決定論のテストで固定できる。
- ✅ 席ごとの分離（要件 1.3・9.3）が、実行系ごとの持ち物になるだけで成り立つ。実行系を起こし直すと状態も消える（要件 5.6）。
- ❌ 断りの判定と MCP の答えは `areka-session` にあるので、部品だけでは要件 5.2・7.3 を満たせない。

### 案 C: 部品は areka-ghost、入口は今の窓口（A と B の組み合わせ）

部品は案 B。台本と MCP の要求は今の受信端と判定を通し、受理した後は `ReloadInFlight` を置かずに部品へ渡す。MCP の判定にだけ「MAKOTO の操作の途中」を足す。

- ✅ 判定・記録・答えの形を今の読み直しとそろえたまま、要件 5.1 と 8.2 を満たせる。
- ✅ `frame/switch.rs` と `shell_balloon_switch.rs` を触らずに済む見込み。brief が心配した切り替え系の衝突が減る。
- ❌ `request_reload` の中で、`drop_own_held` と印を避ける分かれ目が要る。
- ❌ `get_status` に、部品の「途中」を尋ねる口が別に要る。

**材料から見た推し: 案 C。**

### 待つ場所（案 B・C の中の選択）

| 案 | 形 | 良い点 | 悪い点 |
|---|---|---|---|
| ア | ゴーストごとに 1 本のスレッドが命令を順に行う | 順が自然に守られ、`RetiredLinks::wait` をそのまま使える | シェルの付け直しまで列に並べると、`OnShellChanged` に間に合わない（要件 4.2）。前のシェルを外す `swap` だけは UI で先に行い、番号で後の操作に知らせる必要がある |
| イ | UI の入力の段で、外した DLL の終わりを毎回覗く | 今の `poll_destroy` と同じ形。新しいスレッドも鍵も要らず、シェルの切り替えと同じスレッドなので競合が少ない | 上流に、待たずに状態を尋ねる口が要る。終わったときと期限のときに UI を起こす仕組みも要る |
| ウ | 待ちが要る操作のたびに短いスレッドを起こす | MAKOTO を使わないゴーストではスレッドが増えない | 続けて来た命令の順を、別に守る必要がある |

## 6. 規模とリスク

- **規模: M（3〜7 日・9〜11 タスク）。** 命令の通り道は今の型に沿うが、状態と順の部品、上流の口の広げ直し、4 つのクレート（`areka-ghost`・`areka-runtime`・`areka-session`・`areka`）をまたぐ変更が要る。brief の見込みは 6〜9 タスクだった。
- **リスク: 中。** 触る所は分かっているが、上流が未実装で口の形が変わりうる。降ろしの時間も Windows で測っていない。

タスクの目安: ⑴ `runtime.rs` の分割と材料の保持、⑵ 上流の待つ口の広げ直し、⑶ 状態と命令の部品、⑷ シェルの付け直し、⑸ 綴りと受け口と消費者の台帳、⑹ 窓口の判定と列と終了の扱い、⑺ MCP と `get_status`、⑻ 席とシェルをまたぐテスト、⑼ 本物の補助のプロセスの通しのテスト、⑽ 網羅台帳と COMPAT、⑾ 実機の確認。

## 7. 要件の討議で決めること

1. **付け外しの部品と印の置き方**（案 A・B・C）。推し: 案 C。
2. **続けて書いた命令の範囲**（仮定 5）。MAKOTO どうしは順に行う。`\![change,shell,X]\![unload,makoto]` は、今の取り出しの順では結果が決まらない。
   - a: 取り出しの順を固定し、断ることに決める（推し。変更が小さい）
   - b: 切り替えの後まで待たせる
3. **MAKOTO の操作の途中に来た、ほかの `\![reload,…]`**。要件 8.2 のとおり断らない。MCP の `target: "makoto"` だけを断る（要件 7.3）と読んでよいか。推し: よい。
4. **同じシェルの読み直しでの付け直し**（仮定 2）。`\![reload,descript,ghost]` もシェルの段を含むので、付け直しが起きる。推し: シェルの段を通ったら必ず付け直す、と要件 4.5 に書く。
5. **降ろすのを待つ上限**（仮定 7）。応答待ちの DLL を 1 秒で切ると、その台詞は元のまま出る。推し: 上流の `MAKOTO_UNLOAD_LIMIT` と同じ 1 秒。待つのは UI の外なので、延ばしても窓は止まらない。
6. **文字コードの鍵も読み直すか**（3.4）。推し: 載せるたびにゴーストの `descript.txt` から `shiori.encoding`・`shiori.forceencoding` を読み直す。読み直さないなら、要件 2.2・3.1 に例外を書く。
7. **更新の後に読み直されない場合**（3.3 の表）。引数で開いたゴーストと、共有するシェルを使うほかの席。推し: SHIORI とシェルの絵も今そうなっているので範囲の外とし、要件に 1 行書く。
8. **更新の途中に台本から来た命令**。推し: 今の `\![reload,…]` と同じく断らない。
9. **MCP の「終わり」の知らせ方**（3.6）。操作の間、`get_status` に「読み直し中」と答えさせるか。推し: 答えさせる。MCP から始めた操作だけにすれば、台本の操作では今の答えが変わらない。
10. **`get_log` の `ghost_name` で失敗を引けるようにするか**（3.6）。推し: 上流の `makoto_load_failed` の宛先は変えず、この spec が操作の終わりに、失敗の本数を `TARGET_ERROR` で 1 件書く。
11. **ほかの仮の決まり**（仮定 1・3・4・6・8）。コードと上流の設計に反するものは無い。仮定 8 は、状態を実行系に持たせれば自然に満たす。
12. **`load` の本文の読み方**。ukadoc の「unload実行後にmakoto.dllを読み込む。」は、「`load` が先に unload を行う」とも読める。その読みなら、付いている状態の `\![load,makoto]` は `reload` と同じ動きになり、要件 2.3 と変わる。推し: 今の要件の読みを保ち、COMPAT §8 に書く。

## 8. 設計で決めること・調べること

- `runtime.rs` を上流とこの spec のどちらで分けるか。上流の実装が先なので、上流の実装の前に伝えるのがよい。
- `RetiredLinks` の口の形。結果を返す `wait` にするか、待たずに尋ねる口を足すか。上流は未実装なので、上流の設計を直すほうが、実装の後に変えるより安い。
- 待つ場所（5 章のア・イ・ウ）。イを採るなら、UI が止まっている間に誰が起こすか。（Research Needed）
- 何度も列を作れる偽の作り口を、上流の `MakotoWiring::Custom` に足すか、この spec の部品に持たせるか。
- 命令を大量に並べた台本で、列がどこまで伸びるか。上限を置くか。
- 読み込み中の DLL を `rename` できること。更新のコードはその前提で書かれているが、MAKOTO の補助のプロセスでは確かめていない。（Research Needed・Windows）
- 降ろしの時間の実測。上流のタスク 1.2 の結果を使う。（Research Needed・Windows）
- SSP の動き。片側だけに効くか、続けて書いたときの順、シェルの切り替えで付け直すか。（Research Needed・実機）

## 9. 設計で決めたこと（2026-12-30）

種別は「今ある仕組みの拡張」。上流の設計の全文と、今のコード（`720551e`）を読んだ。外部の調査は、ukadoc の命令の本文を引き直しただけである。使ったスキルは `kiro-spec-design` と `japanese-writing`。

7 章の推しのうち、要件の討議で変わったものは要件を優先した。続けて書いた命令（7 章の 2）は a でも b でもなく、「シェルとバルーンの切り替えの途中では断らずに行う」になった。

### 9.1 新しく分かったこと

- `frame/switch.rs` の `finish_shell` は、`set_shell_dir` を呼んだ後で `reload_skin_applied` を呼ぶ。`set_shell_dir` の口の中では読み直しの印が残っているので、きっかけ（切り替えか読み直しか）を見分けられる。`switch.rs` に触らずに済む。
- `SwitchInFlight` は、迎えたゴーストが定常に入るまで残る（`ghost_switch_notice.rs:149`）。実行系の作り直しが済んだ後の、起動の台詞の間も「切り替えの途中」に数えられる。
- `TickWaker` は「この長さの後に画面更新を 1 回」を預かれる（`crates/wintf/src/ecs/world/tick_waker.rs:39`）。`ghost_swap/director.rs:84` が同じ使い方をしている。
- 台本の要求の型 `ScriptReload` は 11 のファイルで使われている。`ReloadTarget` に変種を足せば、この型と受信端は変わらない。
- 上流の `translate` の待ちの 2 段目に `Abandoned` が無い。操作の途中で応答待ちの DLL を切ると、kanade は `Gone` が書かれるまで待つ（握手の途中なら最長 5 秒）。すぐ放すために、この spec で足す（設計の U2）。
- `ShioriMount` の 2 つの文字コードの欄は公開されているので、写しを作って書き換えられる。

### 9.2 決定

| 決定 | 比べた案 | 採った案と理由 | 引き換えにしたこと |
|---|---|---|---|
| 部品の置き場 | 案 A・B・C | 案 C。状態は `MakotoControl` に集め、断りの判定は今の入口に残す | `request_reload` に MAKOTO だけの分かれ目が 4 つ増える |
| 待つ場所 | ア・イ・ウ | イ。書き手が UI だけになり、鍵・世代の番号・スレッドが要らない。UI を起こす手は `TickWaker` で足りる | UI が止まる間は操作も止まる。覗く間隔の分（20 ミリ秒まで）載せるのが遅れる |
| 次の命令を始める時 | 読み込みの終わりを待つ・待たない | 待たない。壊れた DLL の読み込みで `unload` を 35 秒遅らせない | 読み込みの途中の DLL を外すと、1 秒で切ることがある |
| 同じフォルダの判定 | 「前のシェルと同じか」だけを見る・降ろしの途中の組のフォルダを見る | 後者。S2・A → B → A・`unload` の直後の `load` が 1 つの規則で済む | S8 の間だけシェル側の翻訳が付かない |
| 載せ直しの材料 | `GhostRuntime` に欄を足す・決め方の閉包を持つ | 閉包。`dontloadmodule` を「閉包なし」で表せ、偽の作り口とも同じ形になる | 上流の `MakotoWiring::Custom` の形が変わる |
| `RetiredLinks` | `wait` に結果を返させる・待たない `poll` | `poll`。期限で終わらせる働きもここに入れる | 上流の `wait` を消す |
| 文字コードの読み直し | `resolve_with_shell` を呼び直す・2 つの鍵だけを読む | 後者。要らない欄を読まず、`makoto,` の警告も重ならない | `descript.txt` を読む回数が増える |
| 失敗をゴースト名で引く方法 | 上流の記録の宛先を変える・操作の終わりに 1 件足す | 後者。`get_status` が戻る前に必ず書き終わる | 失敗が 2 件に見える |

### 9.3 まとめたこと・作らないこと

- 命令・付け直し・起動の鎖は、「外す」と「載せる」の 2 つの手に分けて共用する。
- 新しいスレッド・鍵・世代の番号・`World` の印・画面更新の系は作らない。
- 列の上限、覗く間隔の設定、操作の結果を返す MCP の新しい道具は作らない。どれも要件に無い。

### 9.4 残るリスク

- 上流が設計と違う形で着地すると、U1〜U7 を見直す必要がある。実装の前に `/kiro-validate-design makoto-reload-directives` で確かめる。
- 読み込み中の `makoto.dll` を `rename` できなければ、更新の側に手が要り、この spec の範囲を超える。最初のタスクで測る。
- 画面更新が長く止まる場面（ほかの部品の同期の待ちなど）で、操作がどれだけ遅れるかは測っていない。

### 9.x 設計の討議の結果（2026-12-30）

検証（`design-validation.md`）の重大な指摘 3 件と、設計の未決の点を次のとおり決めた。詳しくは `design.md` の「設計の討議で決めたこと」。

- 指摘 1: 命令で載せるのは、降ろしが全部終わってから。要件 4.2 に例外を足した。
- 指摘 2: 失敗は、載せた操作ごと・側ごとに数える。側を外す直前に、その操作へ書き写す。
- 指摘 3: 台本の命令は、迎え入れの段に入ったら行う。要件 5.2 を直し、5.9 を足した。
