# ギャップ分析: makoto-dll-host

- 対象: `requirements.md`（2026-12-23・1〜11 章は承認前の下書きに対する分析。12 章は承認後）と main `4a5ba9dd` 相当のコード。
- 調べ方: コードと文書を読んだ。Linux の環境なので、ビルド・テスト・実機の確認は 1 つもしていない。Windows でしか分からない点は「未確認」と書く。
- この文書は選択肢と材料を示す。決めるのは要件討議と設計。

## 1. 要約

- **土台はほぼ揃っている。** 補助のプロセスの起動・握手・読み込み・往復・降ろし、DLL の選び分け、文字コードの交渉、台詞の差し込み口は既にある。無いのは、MAKOTO の書き方の組み立てと読み、補助のプロセスを持つスレッド、鎖、`makoto,` の読み、終了の上限へのつなぎ、試験用の DLL。
- **要件のうち、コードか実物の DLL と合わない点が 4 つある**（4 章）。64 ビットの MAKOTO は今の補助のプロセスでは必ず読めない。読み込みに失敗した理由は親に届かない。最初の要求を Shift_JIS で送ると、UTF-8 の YAYA では最初の台詞が化ける見込みが高い。待ちの間も描画を止めないという要件は、降ろす場面では満たせない。
- **Windows の終了の 3 秒の上限は、今の見張りのままでは守れない。** 見張りが終わらせるのは SHIORI の補助のプロセスだけで、MAKOTO を待つ kanade は動き出さない。
- **実装の形は案 C（書き方は `areka-shiori-client`、接続と鎖は `areka-ghost`、小さな共通化だけ既存に手を入れる）が合う。** 規模 L、リスク中。
- 渡したメモリを解放しない仮決め 4 は、YAYA のソースで裏付けが取れた（3.4）。

## 2. 今のコード

### 2.1 差し込み口と kanade のスレッド

- 口は `Box<dyn Fn(&str, &str) -> String + Send>`（`crates/areka-kanade/src/translate.rs:20`）。本番の結線は `crates/areka-ghost/src/runtime.rs:781` の 1 行。
- 呼ばれるのは `OnTranslate` の往復の後（`crates/areka-kanade/src/actor_translate.rs:44`）。kanade のスレッドで同期に走り、返るまで kanade は次のメッセージを読まない。その間、`Tick`・マウス・`ForceQuit`・`ResourceQuery` は受信箱に溜まる。SHIORI の往復も同じく kanade を止めるので、待ち方の種類は新しくない。
- 描画は UI のスレッドなので止まらない。右クリックのメニューは項目名の返事を 1 秒だけ待ち、来なければ既定の名前で出す（`crates/areka/src/menu/captions.rs:110`）。
- 2 つ目の引数（元のイベントの ID）は、外から流した台本では空文字（`crates/areka-kanade/src/schedule/translate.rs:26-31`）。MCP の `sakurascript` などの台本も、翻訳しない印が無ければ鎖を通る。要件 2.4 の記録では、空の ID の書き方を決める必要がある。

### 2.2 補助のプロセスと親の側

| 部品 | 場所 | MAKOTO で使えるか |
|---|---|---|
| DLL と補助の exe の選び分け | `crates/areka-shiori-client/src/helper_select.rs:201` | 使える。ただし 64 ビットは 4.1 |
| 起動・Job Object・標準エラーの記録 | 同 `process_host.rs` の `spawn` | そのまま使える。要件 7.4 はこれで満たす |
| 親の窓・握手・往復 | 同 `parent_window.rs` | そのまま使える。`!Send` で、作ったスレッドが定期的にメッセージを取り出す必要がある |
| 降ろし・死活・強制終了 | 同 `lifecycle.rs`・`terminator.rs` | そのまま使える |
| 上限の値 | 同 `process_host.rs` の `request_timeout_from_env` | そのまま使える。`0` は無限待ち（要件 6.4 の「同じく従う」に含まれる） |
| 接続の手順 | `crates/areka-ghost/src/shiori_wiring.rs` の `real_connect` | 手順は同じだが、版の問い合わせ・SHIORI の記録・受信窓と 1 つの関数になっていて、部分だけは呼べない |
| 初期の文字コード | 同 `initial_charset`（`pub(crate)`） | 使える。呼ぶたびに `charset_initial` を「SHIORI 通信の」という文で記録する |
| 交渉の状態 | `charset.rs` の `CharsetNegotiator` | 使える。記録の文は SHIORI 向け |
| 応答の読み | `shiori3.rs:290` の `parse_response_with(bytes, policy, 値の見出し)`（`pub(crate)`） | 同じクレートの `makoto.rs` から `"String"` を渡して使える。1 行目が `MAKOTO/` で始まるかは見ないので、足す必要がある |

- 補助の側（`areka-shiori-host`）は `request` のバイト列を解釈しない。従来の口の DLL なら、**補助のプロセスを直さずに** MAKOTO の要求を運べる。
- 補助のプロセスは、DLL を呼べないとき、DLL が NULL を返したとき、応答の長さが確保を超えたときに `SHIORI/3.0 500 …` を返す（`window.rs` の `REQUEST_ERROR_RESPONSE`、`engine.rs` の `request`）。1 行目が `MAKOTO/` でないので、要件 2.4 の `warn` に落ちる。害は無いが、理由は「応答を読み取れない」としか書けない。
- 要求の送り方は `SMTO_ABORTIFHUNG` つき。相手が応答なしと判定されると、60 秒より前に `SendFailed` で戻ることがある（`areka-shiori-host-ipc/src/lib.rs:195-215`）。

### 2.3 読み込みの口

`ShioriEngine::load` は v4 → v3 → 従来の口の順に試す（`engine.rs` の `probe`）。従来の口（`load`・`loadu`）を許すのは x86 の補助のプロセスだけで、x64 と arm64 は v4 と v3 だけ（`discover.rs:11-15`）。

読み込みの返事は 1 バイトで、`Failed`・`Legacy`・`V3Compat`・`V4` の 4 値（`areka-shiori-host-ipc/src/frames.rs:22-27`）。MAKOTO の DLL として使えるのは `Legacy` だけ。`V4` は要求の枠が違い、`V3Compat` は UTF-8 の SHIORI の口なので、この 2 つが返ったときの扱いが要件に無い。

### 2.4 終了と降ろす順

`GhostRuntime::shutdown` は `ForceQuit` を送り、kanade → dispatcher → shiori → 中継 → 刻み役 → 書きの列 → sylphya の順に待つ。kanade が終わると差し込み口の閉包も落ちる。鎖の送り端を閉包だけが持てば、「最後の台詞の翻訳の後に降ろす」（要件 7.1）は切断を合図にできる。

`shutdown_within` は `ShioriProbe` の見張りを張ってから `shutdown` を呼ぶ（`runtime.rs:309-317`）。見張りは期限で SHIORI の補助のプロセスだけを終わらせる。

### 2.5 `descript.txt` の読み手と記録の重なり

`resolve_with_shell` の本番の呼び手は 5 か所ある。

| 呼び手 | いつ |
|---|---|
| `crates/areka-ghost/src/runtime.rs:640` | 起動 |
| `crates/areka-placement/src/source.rs:143` | 起動とシェルの切り替えの配置 |
| `crates/areka-runtime/src/assets.rs:377` | 起動とシェルの切り替えの資産づくり |
| `crates/areka-session/src/reload.rs:722` | descript の読み直し |
| `crates/areka/src/offline_dump/mod.rs:168` | 窓を出さない書き出し |

1 回の起動で少なくとも 3 回呼ばれる。ここで `makoto,` の警告（要件 1.5）や `alias.txt` の `info`（要件 1.7）を書くと、同じ行が 3 回以上出る。`shiori,` の「外を指す」警告は今もそうなっている。

`resolve_with_shell` の中でシェルの `descript.txt` を読むのは `read_bindgroup_defaults` だけで、鍵の大文字と小文字を区別する `parse_kv_with_line` を使う（`resolve_bind.rs`）。要件 1.9 には、鍵を小文字にそろえる `parse_kv_lowercased` での読みが要る。空の値を「無し」とする決まりはこの関数が既に持つ。

### 2.6 ゴーストの単位

- 鎖を `GhostRuntime` に持たせれば、席ごとに分かれる（要件 4.5）。
- ゴーストの切り替え・更新の後の読み直し・SHIORI だけの読み直し（`ghost_session_runtime.rs` の `rebuild_runtime_in_place`）は、どれも `GhostRuntime` を作り直す。要件 5.7 は追加の配線なしで満たせる。SHIORI だけの読み直しは**今のシェル**で起こすので、シェルを切り替えた後にこれを行うと、鎖も今のシェルのものになる。
- シェルの切り替えは `set_shell_dir` でフォルダだけを替え、実行系は作り直さない。
- シェルは最上位の置き場（複数のゴーストで共有）のこともある。その場合、同じフォルダの同じ DLL を複数の補助のプロセスが読む。DLL が自分のフォルダへ書く記録がぶつかりうるが、これは SSP でも起きうることで、areka の側では防げない。

### 2.7 `dontloadmodule`

`ModulePolicy::Skip` は `ShioriWiring::Custom(empty_connect())` になる（`crates/areka-session/src/boot_config.rs` の `shiori_wiring_for`）。`ShioriWiring::Helper` のときだけ鎖を組めば、要件 4.6 を満たし、`boot_config.rs` にも `GhostBootOptions`（構造体を直に組む所が約 30 ファイル）にも触らずに済む。代わりに「SHIORI は偽物、MAKOTO は本物」のテストが組めなくなるので、鎖の試験用の入口が別に要る。

### 2.8 試験用の DLL・全体テスト・配布物

- 試験用の DLL は 3 つある。`areka-shiori-testdll` は環境変数で働きを変え、`-v4` はファイル名の末尾で変える。鎖は 1 体のゴーストから 2 つの DLL を同時に動かすので、プロセス全体の環境変数では DLL ごとに働きを分けられない。ファイル名か、DLL の隣に置くファイルで選ぶ必要がある。
- `tools/test-all.ps1:127` の `build i686 artifacts` に `-p` を 1 つ足せば、32 ビット版が x64 のテストより先に建つ（要件 9.6）。
- 束縛を使うクレートは `crates/tool-bindings/src/main.rs:24-36` の一覧に載せ、指示書を足す。足さないと `bindings drift check` の対象にならない。
- 配布物は許した exe と DLL の一覧を持ち（`tools/package.ps1:156`）、試験用の DLL は入らない（要件 9.5）。
- 配布物の試走は、記録に `event="connect_failed"` か `event="helper_exited"` があると SHIORI の故障と判定する（同 `:159`）。MAKOTO の記録に同じ名前を使うと、要件 6.7 に反して誤判定になる。

## 3. 外の資料

### 3.1 ukadoc

- 「トランスレータ」: 置き場所は master の直下とシェルのフォルダの直下、ゴースト側 → シェル側、SHIORI → MAKOTO、表示の直前。要件と合う。
- `makoto,ファイル名`: 既定値は `makoto.dll`。仮決め 1 を支える。
- 「DLL共通仕様」: 渡したメモリは DLL が解放し、返したメモリはベースウェアが解放する。204 の例外は書かれていない。「失敗した場合は FALSE」とあるが、`unload` の戻り値は「現在は使用されていない」。

### 3.2 materia の原典

`web.archive.org` へつながらず、読めなかった。`brief.md` の写しに頼る点は要件と同じ。

### 3.3 YAYA の文字コード

`YAYA-shiori/yaya-shiori` の `master` の `basis.cpp`（`CBasis::ExecuteRequest`・2026-12-23 に取得）は、受け取った要求を**要求の `Charset` を見ずに**、自分の出力の文字コード（`output_charset`）で読む。ここから 4.3 の問題が出る。

### 3.4 YAYA のメモリの扱い

同じ関数は、応答が要求より短いか同じ長さなら、**渡されたメモリをそのまま応答として返す**（`if (oldlen >= copylen) r_h = h;`）。長ければ解放して新しく確保する。

- 補助のプロセスは応答を 1 回だけ解放するので、どちらの場合も正しい。
- 「204 のときだけ areka が要求を解放する」（brief の推奨）にすると、この DLL では同じメモリを 2 回解放する。仮決め 4 のとおり、解放しないのが安全。
- YAYA は辞書に `request` が無いときなどに NULL を返す。補助のプロセスは `SHIORI/3.0 500` に替えて返すので、元の台詞へ落ちる。

YAYA as MAKOTO の UTF-8 改良版がこのソースと同じ作りかは未確認。

## 4. 要件とコードが合わない点

### 4.1 64 ビットの MAKOTO は読めない（要件 4.2・仮決め 7）

`helper_select` は x64 の機械で `makoto.x64.dll` → `makoto.dll` の順に探し、DLL の種類に合う補助のプロセスを選ぶ。ところが x64 と arm64 の補助のプロセスは `load`・`request` だけの DLL を必ず断る（`discover.rs:12`、`engine_tests.rs:200` の `legacy_only_dll_is_refused_outside_x86` が固定）。

- 64 ビットの MAKOTO は、置いても必ず要件 6.1 の `error` になる。
- `makoto.x64.dll` と 32 ビットの `makoto.dll` を両方置くと、先に選んだ 64 ビットで失敗し、32 ビットへは戻らない。
- 要件 1.3・1.4 は `makoto.dll` の有無だけを見るので、`makoto.x64.dll` だけを置いた場合は 0 本になる。4.2 の選び方と食い違う。

x64 の補助のプロセスで従来の口を許すと SHIORI の動きが変わり、要件 8.2 に反する。

### 4.2 失敗の理由が親に届かない（要件 6.1・仮決め 8）

読み込みの失敗の返事は 1 バイトの `0` だけ。`request` が無いこと（`EntryNotFound("request")`）は補助のプロセスの標準エラーにだけ書かれ、親では `helper_stderr` という別の `warn` の行になる（`process_host.rs:463-468`）。「パスと理由を `error` で 1 件」はこのままでは書けない。返事に理由を足すと、通信の書き方を変えない要件 8.2 に反する。

加えて、補助のプロセスの行の文は「SHIORI を読めない」「LOAD 失敗」のように SHIORI と書く。MAKOTO の失敗で利用者が見ると誤解する。

### 4.3 最初の要求の文字コード（要件 3.1・3.5・10.1）

SHIORI で最初に Shift_JIS を名乗っても困らないのは、応答で文字コードを採るまでの要求が英数字だけだから（`shiori_wiring.rs` の `real_connect` の中の説明）。MAKOTO では**最初の要求に台詞が入る**。

- 検体の `emo2`・`claudia`・`konnoyayame` は `charset,UTF-8` で、`shiori.encoding` を書いていない。要件 3.1 のとおりなら、最初の要求は Shift_JIS になる。
- UTF-8 で動く YAYA は要求の `Charset` を見ないので（3.3）、最初の台詞（起動の挨拶）を化けた字で受け取る。200 を返せば、化けた台詞が表示される。2 回目からは応答の `Charset: UTF-8` に従うので直る。
- 要件 3.5 により、Shift_JIS で表せない字がある台詞は DLL を呼ばない。最初の台詞に絵文字があれば素通しになり、文字コードを採る機会も 1 回遅れる。

要件 10.1 の実機の確認は `emo2` の写しで行う見込みなので、ここで赤になる可能性が高い（未確認）。

### 4.4 降ろす間は窓が止まる（要件 6.6）

アプリの終わり（`ghost_seats_shutdown.rs:109-112`）、ゴーストの切り替え（`ghost_switch_boot.rs:319`）、SHIORI だけの読み直し（`ghost_session_runtime.rs:130`）は、UI のスレッドで `shutdown` を待つ。上限は無い。DLL の応答を待っている最中にこれらを行うと、その間は描画もマウスも止まる。SHIORI でも同じことが起きるが、要件 6.6 の「応答を待っている間は止めない」を文字どおりには満たさない。

### 4.5 小さな食い違い

- 要件 3.6 は化けた応答を「`warn` で記録する」と書くが、`CharsetNegotiator` の警告は同じ種類につき初回だけで、2 回目からは `debug`（`charset.rs` の `warn_then_debug!`）。「SHIORI の通信と同じく」の側に合わせるなら文を直す。
- 要件 6.3 と 6.5 は、補助のプロセスの終わりと上限だけを挙げる。補助のプロセスが生きているのに送れないとき（`SendFailed`・壊れた枠）の扱いが無い。
- 要件 6.5 は上限に達した DLL を呼ばないとだけ書く。補助のプロセスを残すと、降ろすときに `UNLOAD` の返事をさらに 30 秒待つ（DLL の中で止まった窓は受け取れない）。
- 要件 2.2 の値は、共通の読み手では先頭の半角の空白とタブが落ちる（`shiori3.rs:353`）。空白で始まる台詞は、DLL が変えていなくても空白を失う。
- 要件 10.5 は台帳の 2 行だけを挙げるが、同じ `assets.toml` の「全体の構成」「ゴースト」「シェル」の行（8152・8170・8227 行付近）と、`shiori.toml` の「DLL共通仕様」の行（15396 行付近）にも、`makoto.dll` を読む経路が無いという説明がある。「トランスレータ」の行の `owner` は `areka-P0-translate-pipeline` のまま。
- Boundary Context の「SSTP の受け口がまだ無い」は、SSTP の通信については正しい。ただし kanade には外からの台本の入口と「翻訳しない」の印が既にある（`schedule/sstp.rs`）。MAKOTO が MCP の台本にも効くことは書いておくとよい。

## 5. 要件ごとの資産と不足

記号: **有**＝今の部品で足りる／**不足**＝作る／**制約**＝今の作りが縛る／**未知**＝調べが要る。

| 要件 | 使える物 | 状態 |
|---|---|---|
| 1 使う DLL | `parse_kv_lowercased`・`points_outside`・`decode` | 不足: ゴーストとシェルの `makoto,`、`[a,b]` の分け方、`alias.txt` の読み、既定値。制約: 記録の重なり（2.5） |
| 2 要求と応答 | `parse_response_with`・`Charset::encode` | 不足: 組み立て、`MAKOTO/` の確かめ、204 とそのほかの振り分け |
| 3 文字コード | `CharsetNegotiator`・`initial_charset` | 有。不足: 表せない字で呼ばない判定（`encode` の置換数で足りる）。4.3 の問題 |
| 4 補助のプロセス | `spawn`・`helper_select`・`helper_load_dir`・`ParentMessageWindow` | 有。不足: 窓を持つスレッド。制約: 64 ビット（4.1）、`V4`・`V3Compat` の扱い |
| 5 鎖 | `MakotoChain` | 不足: 鎖と入れ替えられる入れ物 |
| 6 失敗 | `HelperLifecycle::status_within`・`HelperTerminator` | 不足: 外す状態。制約: 理由（4.2）、降ろす間の UI（4.4） |
| 7 終わり | `request_clean_shutdown`・Job Object | 不足: 上限へのつなぎ（7 章） |
| 8 変えない | 既存のテスト | 0 本なら閉包は素通しのまま。検体の `.nar` のどれにも、`makoto` の行・`makoto.dll`・`ghost/master/alias.txt` が無いことを確かめた |
| 9 テスト | `areka-shiori-testdll`・`shiori4_fixture.rs`・`test-all.ps1` | 不足: 新しいクレートと通しのテスト。制約: DLL ごとの選び方（2.8）、上限をテストから短くする口 |
| 10 実機と文書 | — | 未知: YAYA as MAKOTO の説明書と、呼ばれる関数の名前 |

`ShioriBackend` の窓と同じく、親の窓は作ったスレッドから動かせず、閉包は `Send` でなければならない。よって**窓を持つ専用のスレッドが要る**。kanade のスレッドで窓を作る形は、手空きのときにメッセージを取り出す口が kanade に無いので使えない。

## 6. 実装の形

### 案 A: 今ある部品を広げる

`ShioriBackend`・`Shiori3Client`・`real_connect` に MAKOTO の種類を足し、`spawn_shiori_actor` を DLL の数だけ起こす。

- 良い点: 受信ループ・手空きの保守・見張りがそのまま使える。
- 悪い点: SHIORI の部品が、イベントや NOTIFY の無い相手の分かれ道を持つ。`shiori3.rs`・`client.rs` に触らないという brief の約束に反する。SHIORI の死の知らせ（`ShioriDown`）を止める分かれ道も要り、要件 6.7・8.2 を壊しやすい。

### 案 B: 全部を新しく作る

`areka-shiori-client/src/makoto.rs`（書き方）と `areka-ghost/src/makoto_wiring.rs`（接続・スレッド・鎖）を作り、既存は `runtime.rs` の結線だけを変える。

- 良い点: SHIORI の道に触れない。テストを分けやすい。
- 悪い点: 選び分け → 窓 → 起動 → 握手 → 読み込みの約 50 行が `real_connect` と二重になる。

### 案 C: 新しい部品と、小さな共通化

案 B に加えて、`real_connect` の「窓 → 起動 → 握手 → 読み込みの返事」だけを関数に切り出して両方から呼ぶ。`makoto_wiring.rs` が大きくなるなら、接続と鎖で 2 つのファイルに分ける。

- 良い点: 握手の決まり（送り手の確かめの順など）が 1 か所に残る。kanade は変えない。後続の `makoto-reload-directives` が触る先も `makoto_wiring.rs` にまとまる。
- 悪い点: SHIORI の起動の道を 1 回だけ組み替える。既存の接続のテストで守れるが、Windows でしか走らない。

**比べた結果**: 案 C を勧める。組み替えを避けたいなら案 B でもよく、後から共通化できる。

### スレッドの分け方

| 形 | 良い点 | 悪い点 |
|---|---|---|
| DLL ごとに 1 本 | 読み込みと降ろしを並べて進められる。1 つが止まっても、ほかの窓の保守が続く | スレッドが DLL の数だけ増える |
| 鎖に 1 本 | 鎖の順序と入れ替えが 1 本の中で済む | 読み込みと降ろしが順番になる。1 つの往復の間、ほかの窓が応答なしに見える |

DLL ごとに 1 本を勧める。読み込みの上限は握手 5 秒＋返事 30 秒、降ろしの上限は返事 30 秒＋終わり 10 秒で、2 本を順に待つと倍になる。

### 起動のとき

`boot_wired` で待つと UI のスレッドが最長 35 秒止まる。スレッドを起こしてすぐ戻り、最初に鎖を呼んだときに読み込みの結果を待つ形なら、SHIORI の読み込みと並んで進み、要件 5.5 も満たす。この場合、最初の台詞は最も遅い DLL を待つ。

### 鎖の入れ物

閉包が `Arc<Mutex<…>>` の中の「今の鎖」を呼ぶたびに読む形で足りる。鍵を持ったまま応答を待つと、入れ替えや終了がその分だけ待つので、鎖の写し（`Arc`）を取り出してから鍵を放す。後続が要るのは、シェル側だけの付け直し・全部を降ろす・載せるの 3 つなので、入れ物はゴースト側とシェル側を分けて持つとよい。シェルのフォルダだけから `makoto,` を読む関数も、後続がそのまま使える。

### `makoto,` を読む場所

| 形 | 良い点 | 悪い点 |
|---|---|---|
| `areka-parsers` は書かれた値を写すだけ。既定値・ファイルの有無・`alias.txt`・記録は `makoto_wiring` | 記録が 1 回で済む。「推測しない・写すだけ」というモデルの決まりに合う | 決まりが 2 つのクレートに分かれる |
| `resolve_with_shell` で最後まで決める | 1 か所で済む | 記録が 3 回以上出る。ほかの 4 つの呼び手も余分に読む |

前者を勧める。

## 7. Windows の終了の 3 秒（要件 7.3）

### 今のままだと起きること

MAKOTO を待っている最中に Windows の終了が来ると、次の順に進む。

1. `shutdown_within` が見張りを張り、`ForceQuit` を送る。kanade は鎖の中にいるので読まない。
2. 3 秒後に見張りが発火する。SHIORI は待っていない状態なので段は `idle`（`probe.rs:270`）で、**何も悪くない SHIORI の補助のプロセスを終わらせる**。SHIORI は `OnClose` も `unload` も受けない。
3. kanade は MAKOTO の応答を待ち続け、`shutdown` は最長 60 秒戻らない。
4. `shiori_cut` が立ち、起動中の印が残る。次の起動は「前回落ちた」扱いになる。

SHIORI が降りた後（`Unloaded`）は見張りが何もしない。鎖をその後で降ろすなら、その待ちには上限が無い。

### つなぎ方

| 形 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| S1 `ShioriProbe` に MAKOTO を足す | 解く手を複数持たせる | 期限が 1 つで済む | kanade の部品と `ShioriCut` の意味が変わる。`Unloaded` の後は切らない決まりも変える |
| S2 MAKOTO 用の見張りを別に持つ | `shutdown_within` が同じ予算で 2 つ張る | SHIORI の見張りを変えない | 同じ時刻に切るので、SHIORI が降りる時間は残らない |
| S3 S2＋早めに切る | 終わりに入ったら、待っている MAKOTO をすぐか短い猶予で切り、残りを SHIORI に使う。降ろしは予算の残りで行う | SHIORI の保存が守られる | 翻訳の途中の台詞は元の台詞になる。猶予の長さを決める必要がある |

S3 を勧める。どの形でも次が要る。

- 切った後は、鎖の残りの DLL も呼ばない。呼ぶと次の DLL でまた待つ。
- 強制終了の手は**読み込みの返事を待つ前に**据える。SHIORI は接続が済んでから据えるので（`real.rs:614`）、読み込みの途中では切れない。
- MAKOTO を切っただけなら、`ShioriCut` を返さず、起動中の印も残さない（要件 6.7）。
- 複数の席は 1 つの予算を順に使う（`ghost_seats_shutdown.rs`）。先の席の MAKOTO が使った時間だけ、後の席の SHIORI の時間が減る。
- 背景で降ろしている途中の席（`SeatReaper`）は見張りを持たない。待ちの側が期限で切り上げ、残った補助のプロセスは areka の終わりに Job Object が終わらせる。

上限の無い終わり方でも、終わりに入ったら待っている MAKOTO を切る形にそろえると、4.4 の止まる時間も短くなる。

## 8. 規模とリスク

| 項目 | 見積もり | 理由 |
|---|---|---|
| 全体 | **L**（1〜2 週） | 4 つのクレートと新しいクレート 1 つ、通しのテスト、文書 |
| 書き方と `makoto,` の読み | S・リスク低 | 純粋な関数で、手本がある |
| 接続のスレッドと鎖 | M・リスク中 | 手本はあるが、窓の持ち主と閉包の間のやり取りが新しい |
| 終了の上限 | M・リスク**高** | SHIORI の見張りと同じ場所で競い、失敗すると SHIORI の保存と起動中の印を壊す。Windows でしか確かめられない |
| 試験用の DLL と通しのテスト | M・リスク中 | 2 つ同時の働きの選び分けと、短い上限の渡し方 |
| 実機の確認 | S・リスク中 | 本物の DLL の文字コードと関数の名前が未確認 |

`runtime.rs` は 891 行で、1,000 行の番人がある。鎖の降ろしは `makoto_wiring.rs` に置き、`runtime.rs` には持ち主の欄と呼び出しだけを足す。

## 9. 設計へ持ち越す調べもの

1. **Research Needed**: YAYA as MAKOTO の UTF-8 改良版が、要求の `Charset` をどう扱い、204 をどう返すか。配布物の説明書と辞書を開発者が見る。
2. **Research Needed**: SSP が MAKOTO への最初の要求をどの文字コードで送るか（4.3 の決め手）。
3. **Research Needed**: materia の原典の 204 の文。「受け取ったハンドルをそのまま返す」の意味なら、応答のバイト列は要求そのもの（`EXECUTE MAKOTO/2.0…`）になり、要件 2.3 の `debug` でなく 2.4 の `warn` に落ちる。表示は変わらない。
4. **Research Needed**（Windows）: 補助のプロセスを 1 体で 3 つ起こしたときの起動の時間とメモリ。
5. **Research Needed**（Windows）: 応答を返さない DLL への往復が、60 秒を待たずに `SendFailed` で戻る条件。
6. 上限をテストから渡す口。環境変数はプロセス全体に効くので、並んで走るテストでは使えない。

## 10. 要件討議で決めること

> 2026-12-23 の要件討議で、全部を「勧め」のとおりに決めた。`alias.txt` は読まない。最初の要求の文字コードは、ゴーストでなく「DLL を置いた側」の `descript.txt` の `charset` を使う。以下は決める前の材料で、本文の「仮決め」は要件の下書きの番号を指す。決めた内容は `requirements.md` の「要件討議で決めたこと」にある。

| 番号 | 議題 | 選択肢 | 勧め |
|---|---|---|---|
| 1 | 64 ビットの MAKOTO（仮決め 7・4.1） | ⒜ 32 ビットの DLL だけを対象にし、ほかは理由つきの `error` ⒝ 今の選び方のまま必ず失敗させる ⒞ x64 の補助のプロセスでも従来の口を許す | ⒜。接尾辞つきの名前も探さない |
| 2 | 最初の要求の文字コード（要件 3.1・4.3） | ⒜ 要件のまま ⒝ `shiori.encoding` が無ければ、ゴーストの `descript.txt` の `charset` を使う ⒞ 台詞を送る前に、英数字だけの試しの要求を 1 本送る ⒟ 既定を UTF-8 にする | ⒝。UTF-8 のゴーストと UTF-8 の MAKOTO の組で化けなくなる。逆に、UTF-8 のゴーストと、要求の `Charset` を見ない Shift_JIS の MAKOTO の組では最初の台詞が化けうる。⒞ は DLL の辞書が余計に 1 回動く |
| 3 | 失敗の理由の書き方（要件 6.1・4.2） | ⒜ `error` には「読み込みの返事が失敗」と書き、詳しい理由は補助のプロセスの行に任せる ⒝ 親が補助のプロセスの行を拾って `error` に載せる ⒞ 親が DLL の書き出しの一覧を先に読む | ⒜ で要件の文をゆるめる。`request` が無いことまで書くなら ⒝ |
| 4 | 終わりに入ったときの MAKOTO の待ち（要件 7.3・7 章） | ⒜ すぐ切る ⒝ 短い猶予の後に切る ⒞ 3 秒いっぱい待つ | ⒝。猶予は 1 秒ほどで、設計で決める |
| 5 | 上限の無い終わり方と切り替えで、待っている MAKOTO を切るか（要件 6.6・4.4） | ⒜ 4 と同じく切る ⒝ SHIORI と同じく最後まで待つ | ⒜。要件 6.6 の文も、降ろす場面を含むかどうかを書く |
| 6 | 上限に達した DLL の補助のプロセス（要件 6.5） | ⒜ その場で終わらせる ⒝ ゴーストの終わりまで残す | ⒜。`unload` は呼ばれない |
| 7 | 補助のプロセスが生きているのに送れないとき（要件に無い） | ⒜ 上限と同じ扱い（外して `error` 1 件） ⒝ その回だけ元の台詞にし、次も呼ぶ | ⒜ |
| 8 | SHIORI4 の口を持つ DLL が `makoto,` に書かれたとき（要件に無い・2.3） | ⒜ 読み込みの失敗として外す ⒝ v3 の口なら話してみる | ⒜。範囲の外の宣言と合う |
| 9 | 仮決め 4（渡したメモリ） | 要件のまま | 要件のまま確定。YAYA のソースが裏付ける（3.4） |
| 10 | 仮決め 1・2・3（既定値・複数の値・`alias.txt`） | 要件のまま／`alias.txt` を外す | 1・2 は要件のまま。3 は使う例が見つかっていないので、外すと読みと記録が 1 つ減る |
| 11 | 化けた応答の `warn` の回数（要件 3.6） | ⒜ SHIORI と同じく初回だけ ⒝ 毎回 | ⒜ で文を直す |
| 12 | 台詞の先頭の空白（要件 2.2） | ⒜ 区切りの空白 1 つだけを除く ⒝ SHIORI と同じく全部除く | ⒜。素通しに近い DLL で台詞が変わらない |
| 13 | 台帳の範囲（要件 10.5） | ⒜ 2 行だけ ⒝ `makoto.dll` を読めないと書いた行も直す | ⒝ |

設計で決めれば足りること: スレッドの分け方、共通化の範囲（案 B か C）、鎖の入れ物の形、試験用の DLL の働きの選び方、記録の `event` の名前（`connect_failed`・`helper_exited` は使わない）、補助のプロセスの行にある「SHIORI」の語をそのままにするか。

## 11. 次の段階

要件討議で 10 章を決め、要件を直してから `/kiro-design makoto-dll-host` へ進む。1・2・4 は受け入れ基準の文が変わるので、先に決める。

## 12. 設計の段の調べと決定（2026-12-23）

- **Discovery Scope**: Extension（既存の部品への結線）。外の依存は増えないので、簡易の調べ（`design-discovery-light.md`）で進めた。終わりの手順だけは、呼び手を `areka-session` まで全部たどった。
- **使ったスキル**: `kiro-spec-design`（設計の原則・調べ・まとめ・確かめの関門）、`japanese-writing`（文の書き方）。
- **確かめ方**: コードを読んだだけで、ビルドもテストもしていない。

### 12.1 前の章から変わったこと

| 前の章の記述 | 調べた結果 | 設計への影響 |
|---|---|---|
| 案 C を勧める（6 章） | 支持する。ただし `real_connect` の本文を文字列で調べるテストが 3 本ある（`shiori_wiring_version_tests.rs`）。切り出すと見る先を直す必要がある | 案 C を採る。3 本の見る先だけを直し、見る順は残す |
| `areka-parsers` のモデルに書かれた値を写す（6 章） | モデルに足すと、5 か所の呼び手のうち 4 か所が使わない値を読む。後続は 1 つのフォルダだけを読みたい | `MountModel` を変えず、片側だけを読む関数 `read_makoto_decl` にする。記録も自然に 1 回になる |
| `parse_response_with` に `"String"` を渡せる（2.2） | 使えるが、値の先頭の空白とタブを全部落とす。`scan_charset_header` は非公開で、`shiori3.rs` は変えられない | 番号・`Charset`・復号の誤りだけを借り、`String` の値は `makoto.rs` で読み直す |
| 降ろしは `lifecycle.rs` をそのまま使える（2.2） | `request_clean_shutdown` は失敗のたびに `error` を書く。要件 7.2 は `warn` | 同じ手順を公開の部品（`send_request`・`status_within`）で組む |
| S3 で足りる（7 章） | 席が 2 体以上のとき足りない（12.2） | 降ろしの待ちを全部の席の後、印を書いた後へ移す |
| 根の `Cargo.toml` に触らない（brief） | 確かめた。`members = ["crates/*"]` で、除外も無い | そのまま |

### 12.2 終わりの手順で見つけた 3 つの問題

1. **降ろしが止まると、次の席の SHIORI が切られる。** `shutdown_all_seats` は席を順に降ろし、1 つの 3 秒を分け合う。1 体目の中で MAKOTO の `unload` を期限まで待つと、2 体目の番で見張りがすぐ働き、`ShioriCut` が返り、印が残る。要件 7.3 に反する。
2. **降ろしを `shutdown_all_seats` の最後で待っても、背景の席が落ちた扱いになる。** `wait_reaping` は同じ期限の残りだけ待ち、間に合わない席を名簿の「落ちた」に入れる。よって MAKOTO の待ちは、印を書いた後でなければならない。
3. **背景の席は、自分のスレッドで期限なしの `shutdown` を走らせている。** MAKOTO の猶予 1 秒と降ろし 3 秒は、アプリの終わりの 3 秒より長い。外から期限を縮める口（`hurry`）が要る。

猶予を席ごとに数えると、3 体が待っているだけで 3 秒を使い切る。よって予算の開始から数える。

### 12.3 確かめられたこと

- 補助のプロセスを終わらせると同期の送信が戻ることは、`terminator_tests.rs` の `terminate_mid_send_releases_synchronous_send` が実測つきで固定している。戻り値は「成功・応答 0」で、`send_request` では期限切れに見える。終わり方はプロセスの状態で見分ける必要がある。
- 握手の輪 `pump_until_hello_or` は、相手のプロセスが終わっても 5 秒の期限まで続く。kanade が条件変数で待てば、この 5 秒は kanade に届かない。
- 終了の握手では、kanade が別れの挨拶を翻訳し、再生を終えて自分で止まってから `shutdown` が呼ばれる。`shutdown` の始めを「片付けに入った」としても、挨拶の翻訳は切られない。
- `GhostSession::runtime()` が公開されているので、席から `MakotoHost` を取るのに新しい口は要らない。
- 束縛の見張り `tools/bindings_api_guard.py` は、試験用の DLL の `load`・`request` を許可の一覧に載せている。新しい DLL も載せないと検査が赤になる。

### 12.4 まとめ（一般化・借りるか作るか・削ったもの）

- **一般化**: 「応答を待つ」「読み込みを待つ」「降ろしを待つ」を、1 つの鍵の下の状態と期限にまとめた。片付けの入口は期限を早める操作だけになる。起動も後続の付け直しも `swap` 1 つで済む。
- **借りる**: 補助の exe、通信、握手、Job Object、終わらせる手、文字コードの交渉、スレッドの起こし方。外のライブラリは要らない。
- **作る**: MAKOTO の書き方、鎖の入れ物、試験用の DLL。
- **削ったもの**: MAKOTO 用の見張りのスレッド（kanade が自分の期限で起きるので要らない）、`MountModel` の欄、`GhostBootOptions` の欄、`ShioriProbe` の拡張、受信窓、鎖ごとの司会のスレッド。

### 12.5 決定

#### Decision: kanade の待ちを条件変数にする
- **Context**: 期限で MAKOTO の待ちを確実に切りたい（要件 7.3・7.5）。
- **Alternatives Considered**: ⑴ 補助のプロセスを終わらせ、送信が戻るのを待つ（SHIORI の見張りと同じ形）。⑵ kanade が入れ物の中で待ち、期限で自分で抜ける。
- **Selected Approach**: ⑵。
- **Rationale**: 読み込みの途中（握手の輪）と、終わらせる手を作れなかったときにも切れる。
- **Trade-offs**: 切った後の結果が遅れて届くので、捨てる決まりが要る。

#### Decision: 降ろしを SHIORI の後、印の後で待つ
- **Context**: 12.2 の 1 と 2。
- **Alternatives Considered**: ⑴ 各席の `shutdown_within` の中で待つ。⑵ 開始から 1 秒までだけ中で待つ。⑶ 始めるだけ始めて、最後にまとめて待つ。
- **Selected Approach**: ⑶。
- **Rationale**: ⑴ は要件 7.3 に反する。⑵ は SHIORI の保存に 1 秒より長くかかるだけで、MAKOTO が保存の機会を失う。
- **Trade-offs**: `shutdown_within` が戻った時点では MAKOTO のプロセスが残りうる。呼び手が待つ約束を文書とテストで固定する。

#### Decision: 試験用の DLL の働きを隣の設定ファイルで選ぶ
- **Context**: 1 体から 2 本を同時に読む（2.8）。
- **Alternatives Considered**: ⑴ 環境変数。⑵ ファイル名。⑶ `<幹>.testcfg`。
- **Selected Approach**: ⑶。
- **Rationale**: 既定の名前 `makoto.dll` のまま、側ごとに違う語と働きを選べる。
- **Trade-offs**: DLL がファイルを読む分だけ、試験用の DLL が大きくなる。

### 12.6 危険と手当て

- 終わりの手順の誤りは Windows でしか現れない → 競合の表の各行を、偽の相手で時計を待たずに確かめるテストにする。
- `real_connect` の切り出しが SHIORI の動きを変える → 先に切り出しだけを行い、既存の接続のテストが緑になってから MAKOTO を足す。
- `runtime.rs` が 1,000 行に近づく → 足すのは 60 行まで。待ちと鎖の中身は `makoto_chain.rs` に置く。

### 12.7 残る調べもの

9 章の 1・2・4・5 は Windows か配布物が要り、まだ分からない。3 は、どちらでも表示が変わらないので設計では扱わない。6 は `MakotoLimits` で決めた。仮の答えと外れたときに直す所は `design.md` の「Windows で測る値」にある。

## 13. 設計討議の結果（2026-12-23）

設計の検証（`design-validation.md`・判定 GO）が挙げた重大な点 2 つと、未決の点 2 つを、開発者が推奨案で決めた。中身と理由は `design.md` の「設計討議で決めたこと」にある。検証の案 ⒜ は「待ちを切ったとき」に旗を立てる形だったが、猶予の中で応答が間に合った場合も溜まった通知は同じだけあるので、「片付けに入った時点で待っていたとき」に変えた。

## 14. 実装の前の検証の結果（2027-01-01）

`main` の `d206c1c90` で設計とのずれを調べた。判定は GO で、要件は変わらない。コードを読んだだけで、ビルドとテストはしていない。決めた 3 点は `design.md` の「設計討議で決めたこと」の 5〜7 にある。根拠は次のとおり。

- **OS の終了の順**: `crates/areka/src/session_end_body.rs` の `end_session` は、`end_session_from` → `drain_layer_notices` → `stop_reactor` → `done` の順に呼ぶ。土台の停止と `os_session_end_done` は、`end_session_from` の外にある。
- **起動の入口**: `BootHooks` は `main` にまだ無い。`system-property-values` の設計が同じ名前と引数の並びを使う。`zorder-property` と `currentghost-property-others` も起動に差し込みを足す。
- **分割**: `makoto-reload-directives` の設計が、最初のタスクで同じ切り方をすると決めている。
- **申し送り**: `makoto-reload-directives` の設計は `boot_with_makoto` の名前を使う。この spec の完了のときに、`boot_with_hooks` へ変わったことと、分割が済んだことを伝える。
- **ほかの spec の状態**: `ghost-fmo` と `config-parse-diagnostics` は未着地なので、今のままならタスク 6.1 と 6.2 は確かめるだけで終わる。
