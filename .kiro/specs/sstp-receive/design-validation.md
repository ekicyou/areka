# 設計の検証: sstp-receive

2026-12-30 に、クラウドの Linux で `design.md`・`requirements.md`・`research.md` を `main` 相当のコードと隣の spec の文書に照らした。ビルド・テスト・Windows での実行・SSP での測りはしていない。パスの省略は `design.md` と同じである。

## 判定

**GO（条件付き）。**クレートの分け方・受け口・UI の入口・kanade の依頼は今の作りに乗り、作り直しは要らない。ただし、下の重大な点 3 つをタスク文書を作る前に `design.md` で直す。3 つとも文と表の直しで済む。

## まとめ

要件の 150 項目は全部が対応表に在り、抜けは無い。難しい項目を選んで中身も追い、多くは今のコードで成り立った。足りないのは、要求の値が kanade の検査で断られたときの扱い、応答の番号の決め方の細部、段とタスクの見積もりである。

## 重大な点

### 🔴 1. 要求の値の 1 つで、ゴーストが終了しうる

- **問題**: `areka-sstp` の検査は、kanade の検査より緩い。次の要求は、読みの段を通るが kanade の側で断られる。設計には、断られたときの扱いが無い。
  - `Event` の値が全角の空白だけの要求。読みの段は半角の空白とタブだけを削って「空なら 400」とする。kanade の `validate_notify` は `str::trim` で空とみなす（`kanade/sstp.rs`）。
  - `X-SSTP-PassThru-*` の値に、単独の CR・LF・NUL が在る要求。設計の「字の検査」の並びに、運ぶヘッダの値が無い。`PassThru::new` は `LineBreak` で組の全体を断る（`kanade/pass_thru.rs:30-58`）。
  - 名前に制御文字が在る運ぶヘッダと、`X-SSTP-PassThru-X-SSTP-PassThru-A` のように頭が 2 つ重なる運ぶヘッダ。`PassThru::new` は `UnusableName` か `HasPrefix` で断る。
- **影響**: `on_receive` の手順 3 は「`EventId::PassThru` の GET を送り」とだけ書き、`validate_notify` を通すと書いていない。検査を省いて送ると、送出の檻（`actor.rs` の `refuse_unless_allowed`）が `Failed(Internal)` を返し、`on_shiori_reply` が `to_unloading_fault` へ進む（`kanade/schedule/mod.rs:701-706`）。ゴーストが終了するので、要件 10.7 に反する。今の `on_notify` は、この道へ入れないために先に検査している。
- **直し方**:
  1. 読みの段で、`Event` の空の判定を `str::trim` に替える。
  2. 運ぶヘッダの名前は `is_ascii_graphic` で `:` を除いた字だけとし、頭が重なる名前と、値に CR・LF・NUL が在る行を捨てて `Note::PassThruDropped` を残す。
  3. `on_receive` の手順 3 の前に「`validate_notify` を通す。断られたら送らずに `Invalid` を返す」を足す。`SstpOutcome` に `Invalid` を足し、応答は 400 とする。
  4. テストに「上の 4 つの要求の後もゴーストが動いている」を足す。
- **要件**: 7.6・9.10・10.7
- **設計の場所**: 「request・method・option」の「字の検査」「運ぶヘッダ」、「ReceiveArm」の手順 3

### 🔴 2. 応答の番号と、10 秒を過ぎた後の動きに穴が在る

- **問題**: 結果を `State::sstp_result` に置いて殻が読む形（D4）は、次の 3 つの場面で誤る。
  - **前の結果が残る。**`on_send` と `on_notify_reply` は、MCP と post も通る共有の腕である。MCP の依頼では殻が結果を取り出さないので、残った `Started` を次の SSTP の依頼が読みうる。例えば、台本を返さなかったイベントの応答に、前の MCP の台本が載る。
  - **受け付けなかった台本が 204 になる。**`nobreak` で先頭が `\![parallel]` の台本は、手順 2 の `is_live_phase` を起動の途中でも通る。その後の `on_send` は列へ入れず、`accepts` が偽なので何も始めない（`kanade/schedule/sstp.rs` の `on_send` の先頭）。結果は `Nothing` になり、503 でなく 204 が返る。
  - **`Option: notify` のタグが実行されない。**タグはイベントの NOTIFY の後に実行する。kanade の返事が 10 秒を過ぎると、`poll_later` は待つ側の居ない組を覗かずに捨てる（`app/mcp/mod.rs`）。道具には 408 が返り、イベントだけが届いてタグは消える。`later_to_end` を使うと書いているのは `DumpSurface` だけである。
- **影響**: 道具が、別の台本の成功や、実際には起きていない成功を受け取る。要件 10.6 の「渡した要求は取り消さない」も `notify` で破れる。
- **直し方**:
  1. `on_receive` の始めに `sstp_result` を空にする。書くのは `SstpAsk` の送り手が `TalkSender::Sstp` のときだけとする。
  2. 手順 2 の条件を「イベントが在るか、`nobreak` が無いか、台本が `is_parallel_script` なら `accepts` を見る」に替える。判定には、`on_send` と同じく改行を除いた台本を使う。
  3. `Option: notify` の待ちは `later_to_end` で預け、408 の後もタグを実行する。
  4. 3 つの場面をテストに足す。
- **要件**: 3.3・3.4・8.6・10.3・10.6
- **設計の場所**: 「ReceiveArm」の手順 2 と「結果の決め方」、「NotifyTags」、「SstpDesk」

### 🔴 3. 段の着地の手順が決まりと合わず、23 タスクは少なすぎる

- **問題**:
  - 設計は 3 つの段で順に `main` へ着地できると書く。しかし `workflow.md` は「1 feature = 1 branch = 1 PR」と「main への統合は `/kiro-complete` だけ」を定め、`/kiro-complete` は spec を `completed/` へ移す。段ごとに着地する手順が無い。設計は「未決の点」の 4 で「どちらでも成り立つ」と書いている。
  - `research.md` の見積もりは 41〜54 である。D3 と D6 で減るのは多くて 4〜6 で、残りの差は 1 つのタスクに詰め込んだ分である。10 は、UI の入口・宛先・断り・記録・本体の結線を持つ。1 は、送る道具と M1〜M23 の測りを持つ。
  - どのタスクにも書かれていない仕事が在る。`sstp.*` の読み取りと `SstpSettings` を写す 3 か所、`GetACP` の束縛、影響の記録の呼び名、`X-SSTP-PassThru-` の頭での組の組み立てである。
- **影響**: 今のままタスク文書を作ると、レビューできない大きさのタスクができる。段で切るつもりで進めて、着地の所で手が止まる。
- **直し方**:
  1. **1 本の PR で着地すると決める。**段は、作業の順と確かめの区切りとして残す。段で着地したいなら、`-methods` などの別の spec に分けるしかない。要件の「1 本で持つ」という指示に合うのは前者である。
  2. 1 を「送る道具」と「測り」に、7 を「腕の移し」と「出どころと種類の語」に、8 を「依頼と結果」と「要求の台本への切り替え」に、10 を「設定の読み取りと席の部品」「宛先の事実と断り」「`SEND` の結線と記録」に、16 を「命令の表」と「値を返す命令」に分ける。合計は 29、幅は 28〜33 とする。
- **要件**: 18.4〜18.8（進め方の全体に関わる）
- **設計の場所**: 「段の分け方」「未決の点」の 4

## 良い点

1. **今の仕組みを写さずに使っている。**`/api/sstp/v1` を `dispatch::handle` の腕にしたので、`Origin` と `Host` の検査は 1 つの関数のままになる。橋・後から答える組・翻訳・待つ列・中断の判断も同じである。MCP の動きを変えないこと（18.2）を守りやすい。
2. **正典に無い決めを、測る事・今の答え・直す所の表にまとめている。**測った結果で直すファイルと関数まで分かる。

## 小さい直し

どれも設計の文の直しで済む。

| 番号 | 問題と根拠 | 直し方 |
| ---- | ---- | ---- |
| S1 | `Command::local_only` に当たる命令の一覧が無い。正典がリモート不可とするのは `SetTimeShift`・`Quiet`・`CompressArchive`・`ExtractArchive`・`DumpSurface`・`MoveAsync`・`SetTrayIcon`・`SetTrayBalloon`・`SetProperty` の 9 個（`Restore` には印が無い）、`GetFMO` は制限つきである | 一覧を「execute」の節に書く |
| S2 | 15.7 はリモート不可の命令を `external` の要求で 420 とするが、設計は `Quiet` などを `read` の段で 501 と答える。`read` はレベルを知らない | 「働きの無い命令はレベルを見ずに 501」と明記するか、`local_only` を先に見る。前者は 15.7 の文の直しが要るので、後者を勧める |
| S3 | `EXECUTE` の `SetProperty` と `DumpSurface` は、影響の記録を残さない。MCP の `set_property` は、次の起動まで残る値を `record_if_kept` で記録する（`app/mcp/set_property_impact.rs`）。`doc/impact-tiers.md` では `dumpsurface` も「中」である | `ImpactCaller` に SSTP の作り口を足し、`sstp:<送り主>` で同じ記録を残す。`Option: notify` の `\![set,property]` は段が「低」なので記録しない |
| S4 | `THIRD-PARTY-NOTICES.md` は、ワークスペースのクレートも並べる（3282 行から）。`areka-sstp` を足すと変わるが、「記録と文書」の表に無い | 表に `Cargo.lock` と `THIRD-PARTY-NOTICES.md`（`cargo about generate` で作り直す）を足す |
| S5 | `app/tick_gate_config_producers_tests.rs` の `DELIVERY_REPORTERS` は、`areka_actor::delivered()` を呼ぶファイルと回数を固定している。`SstpPort` が要求を送るときも、呼ばないと UI スレッドが起きない | 送ることと `delivered()` を `bridge.rs` の共有の関数に置き、回数を 1 のままにする。`sstp_port.rs` に置くなら、名簿に行を足す |
| S6 | 要求の台本へ切り替えるとき、`SstpAsk::fallback` を `on_send` へ渡すだけでは、`ask.origin` がイベントの値（`external,sstp`・送り主）のままになる。「OriginWords」の表の 3 行目は `areka`・`internal` を求める | `fallback` に台本と、台本用の `RequestOrigin` の両方を持たせる |
| S7 | HTTP で 4 MiB を超えたとき、本文を読み終えずに 200 を返して切る。応答が失われる危険は M21 と同じだが、読み捨てるのは Socket だけである（3.9） | HTTP の腕でも、`LINGER_BYTES`・`LINGER_WAIT` の内で残りの本文を読み捨ててから答える |
| S8 | `request_end(buf)` は、読むたびに先頭から探す。1 バイトずつ届く大きな要求では手間が長さの 2 乗になり、1 本しかない `mcp` スレッドを使い続ける（1.5） | 探し始めの位置を引数に足し、前回の終わりの 3 バイト前から探す |
| S9 | `ghost-communicate` が先に着地していると、`marker_show` の「ほか」の行が、送り主を空、`visible` を真で上書きする（同 spec の設計「MarkerShow」）。設計は同 spec の文書へ足す文だけを書き、この spec がコードを直すとは書いていない（12.3） | 「隣の spec との約束」の左の欄に「`marker_show` に SSTP の行を足す」を書く |
| S10 | `areka-mcp-bridge` は `areka-mcp` に依存するので、中継の exe も `areka-sstp` を引く。`structure.md:457` は、`areka-mcp` のワークスペース内の依存を `areka-actor` だけと書く | 依存の節に書き、`structure.md` の直す文に含める |
| S11 | 「隣の spec との約束」の `ReloadInFlight`・`SwitchInFlight` は、印が在っても実行系が残る時が在る（切り替えの送り出しの台詞の間など）。設計は印だけの席を `busy` とするが、両方在る席の扱いが書かれていない | 「実行系が在る席は `busy` とせず、kanade の `NotAccepted` に任せる」と 1 文足す |

## 開発者の答えが要る点

設計が、承認済みの要件と違う答えを採っている。どちらも設計の答えを勧める。

1. **HTTP では、どの ID でも Owned にしない**（要件 17.2・17.6 と違う）。Web ページに ID が漏れたとき、`external` の要求がゴーストの内部と同じ強さに上がることを防ぐ。要件の直しの文は「未決の点」の 1 に在る。
2. **`Option: notify` の `\![raise]` の返事は、今の台詞を替えうる**（要件 8.6 の「今の台詞を替えずに」と違う）。8.6 に「`\![raise]` への返事の台本は、台本の `\![raise]` と同じに扱う」を足す。設計は 17.2 には直しの文を用意しているが、8.6 には用意していない。

`DumpSurface` の負の座標を切ったまま出すこと（未決の点の 3）は、正典との差として記録すれば足りる。

## 確かめたこと

| 見た所 | 結果 |
| ---- | ---- |
| `dispatch` の新しい腕 | 成り立つ。`gate::check` はパスより前に全部へかかるので、403 は今の関数で返る。405・415・411 は `dispatch.rs` に `StatusCode` を閉じたまま書ける |
| 事前の確認（`OPTIONS`） | 要らない。`text/plain` の `POST` は単純な要求である。`OPTIONS` が 405 でも、見出しを付け足さないページは送れる |
| 見分けた後に hyper へ渡すこと | 型は合う見込み。`serve_connection` が求めるのは読み・書き・`Unpin` で、`chain` と `join` で組んだ値は満たす。`TcpStream` は `net` の機能で 2 つに分けられる。組み立ては試していないので、M23 のとおり最初に確かめる |
| ブラウザが Socket の SSTP を装うこと | できない。HTTP の最初の行は、最初の空白の次が `/` か絶対の URL になる |
| 翻訳の後の台本 | 成り立つ。翻訳の結果は同じ依頼の処理の中で入れ直され、`balloon_events::settle` が最終の台本を `State::shown` に置く |
| ID が記録に出る所 | 値が出るのは `shiori_request` の trace だけで、`is_private` の 1 行で止まる。`areka-shiori-client` の符号化と補助プロセスの記録には、読んだ範囲で要求の中身を書く行が無かった。設計の表と合う |
| `Option: notify` の 6 つのタグ | 流れの受け口の並び `parallel_sinks` に無いという設計の記述は正しい。`prop_get_sink.rs`・`script_raise.rs`・`other_ghost_raise.rs` は、設計の直しで外から呼べる |
| `SetProperty` と終了の順 | 成り立つ。`seat_kvs` は書きが済むまで記憶を閉じない札を持ち、`PropWriteQueue` の複製を持たないという判断も `ghost/runtime.rs` の `join` の順に合う |
| `MoveAsync` | 成り立つ。`MoveCueSink` は流れの番号が無くても合図を送り、非同期の移動の終わりの知らせは番号を問わない |
| 交代モードと 409 | `withholds_events` は「隠れていて台本が待っている席」だけで真になり、5.10 と合う。`crate-tangle-interface` の後の名前も正しい |
| `OnSSTPBreak` | 成り立つ。`ShownTalk::sender` は、待つ列から始めた台詞と選択肢の `script:` でも元の送り手を持つ |
| 隣の spec の型の名前 | `seat_ghost`・`seat_kanade`・`SeatedSession`・`BootContext`・`SstpShow`・`Stage::Inside` は、それぞれの設計に在る |
| クレートの測りの上限 | `limits.toml` の今の行にも、`crate-tangle-interface` が足す行にも当たらない |
| 1,000 行 | 今の行数は設計の表と合う。`actor.rs`（968）は先に腕を移すので収まる。`ghost/runtime.rs`（940）は 10 行の約束を守る必要が在る |
| 段ごとの `main` | 段 1 と段 2 で止めても、まだ無い働きは 501 か 404 になり、壊れる働きは無い |

## 確かめていないこと

- ビルド・テスト・Windows での切断の動き・SSP の動き。
- `compose_alone` を大きなシェルで使ったときの時間と、`surfaces*.txt` の番号だけを集める関数が作れるか（設計の「仮定」の 1 と 2）。

## 次の作業

重大な点 3 つと小さい直しを `design.md` に入れ、上の 2 点の答えを開発者から得て要件を直す。その後に `/kiro-spec-tasks sstp-receive` へ進む。設計の作り直しと再検証は要らない。
