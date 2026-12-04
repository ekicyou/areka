# 設計の検証: multi-ghost-runtime

- 対象: `design.md`（969 行）・`requirements.md`（確定事項 1〜11）・`research.md`
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 良い点 → GO／NO-GO）。対話なしで判定した。
- コードとの突き合わせ: `GhostSlot(Some(` 51 か所・40 ファイル、`GhostWindows` を Resource で読む本番 26 ファイル、`SessionHooks` 10 本、`boot_with_balloon(…, Option<Sender<KanadeNotice>>, …)`、wintf の `apply_zorder_chain`／`nudge_round`、窓の印を全部回す読み手、行数の見張り（`crates/log-capture-kit/tests/file_length_guard_test.rs`）を実物で確かめた。

## 設計の要約

席の識別子 `GhostSeatId` を鍵にして、器を 3 つに分けている。`Send` な窓の側の値は席の entity の Component、`!Send` の結線は `GhostSeatMap<T>`（NonSend）、窓の entity は `GhostWindowMarker { seat }` に置く。操作を起こした席は入口（窓の entity・席の繰り返し・MCP の宛先・台本・注文）で決め、引数で下へ渡す。暗黙の「今の席」は置かない。kanade の知らせは起動ごとの channel にして、送り主を構造で決める。wintf の重なりの鎖は鍵つきの複数の鎖に広げる。要件 1〜11 はどれも、追跡表で部品と口に結ばれている。

型の制約（`Rc`・`Box<dyn FnMut>`・`Receiver` は Component にできない）に合った本質的な形になっている。取り違えは型と組み立ての誤りで防げる。1 フレーム遅らせる解も、中継スレッドも使っていない（11.3）。黙って捨てる道も、表の上ではどれも `warn!`／`error!` に結ばれている（11.2）。

## 重大な指摘

🔴 **重大な指摘 1: 同じウェーブの約束（試験ファイルを変えない）と、設計の仮定がぶつかっている**
- **問題**: requirements.md の Adjacent expectations は「本 spec は `session_tests/boot_config_module_policy_tests.rs` を変えない」と決めている。一方、設計の未決事項 1 は「外す」を仮定にしている。この仮定では `install_boot_context` の送り口の引数を外すので、同じファイルの 74〜75 行が変わる。並走中の `shiori4-com-retire`（ブランチ `claude/kiro-start-shiori4-com-retire-2c85a2`）は、brief で同じファイルに `ShioriWiring` の腕を数える試験を足すと書いており、「`multi-ghost-runtime` はこの試験 2 本に触らない約束」を前提にしている。
- **影響**: 決めた境界を設計が黙って越える。相手のセッションは触られない前提で進んでいるので、着地の順や競合の解き方が決まっていない。
- **提案**: あるべき形（process の channel と送り口の引数を外す）は保つ。そのうえで、設計の議論の前に `shiori4-com-retire` のセッションへ「74〜75 行の呼び方を 1 か所だけ変える」ことを相談する。同意が取れたら、requirements.md の Adjacent expectations を「この 1 か所を除いて変えない・着地は `shiori4-com-retire` の後」に改める。同意が取れないときだけ、開発者に裁定を仰ぐ。送り口を受けて捨てる引数を残す回避の形は推さない。
- **追跡**: 要件の Boundary Context（Adjacent expectations の 2 つ目）・1.7・6.3
- **根拠**: design.md「Open Questions / Risks」1、「SessionSeats」の Implementation Notes（Integration）

🔴 **重大な指摘 2: 全部の席を降ろす順と、起動中の印の始末の順が決まっていない**
- **問題**: 今の `main` の後始末はこの順で動いている。
  - `after_run` が置き場の単位を 1 つ取り出す。降ろす前に、告知の名前と `logsink_fallback` もここで読む。
  - `finish_after_run` の閉包の中で、①〜③ の順に降ろす。
  - その `down.is_ok()` を材料に、`settle_session_mark` で起動中の印を消すか残す。

  設計にはこの順についての書き方が 2 通りある。「`after_run` は `ghost_seats_shutdown` を呼ぶ」（Modified Files の main.rs）と、「終わりの道 2 本が `shutdown_all_seats` を共有」（SeatsShutdown）である。どちらの段で降ろすのかが読み取れない。さらに、次の点がどれも書かれていない。
  - 2 席のとき `down_ok` をどうまとめるか（1 席でも失敗なら印を残すのか）。
  - 印の始末が全部の席を降ろした後に来ること。
  - `logsink_fallback` と告知のゴースト名を、どの席（`Startup` の席か `QuitSeat` か）から読むか。
- **影響**: 10.1 は「終了の握手から終わりまで今と同じ」を求めている。降ろす段が `after_run` へ移ると、`run()` が失敗した後の後始末と、`late`（書き込みの失敗の受け手）の取り出しとの前後が変わる。印の判定が 1 席分の結果だけで決まると、2 体の検査の後に誤った Ref6／7（`halt`）が出るか、落ちたのに印を消す形になる。
- **提案**: SeatsShutdown に次の 3 点を明記する。
  - ⑴ `AfterRun` は、降ろす順（`QuitSeat` → 起きた順）に並べた席の `GhostSession` の列を持つ。降ろすのは今と同じ `finish_after_run` の閉包の中にする。
  - ⑵ `down_ok` は全部の席の成否の論理積にし、印の始末は全部の席を降ろした後に 1 回だけ行う。
  - ⑶ `logsink_fallback` と告知のゴースト名は、由来が `Startup` の席から読む。

  加えて、1 席の World でこの順が今と同じであることを `main_finish_after_run_tests`／`main_session_mark_tests` で固定する。
- **追跡**: 7.2・7.3・10.1・2.6
- **根拠**: design.md「Modified Files」の本体 `main.rs`、「SeatsShutdown」、`crates/areka/src/main.rs` 250〜300 行・515〜600 行

🔴 **重大な指摘 3: 行数の計画が、すでに 1,000 行を超えている `window_move.rs` を扱っていない**
- **問題**: 設計は areka-placement の変更先に `window_move.rs` を挙げている。このファイルは今 1,177 行で、行数の見張りの例外表 `OVER_LIMIT_ALLOWED` に入っている。795 行と 986 行で `GhostWindows` を Resource として読むので、席の識別子を通す変更で必ず伸びる。ところが「先に行う分割」は 3 本だけで、11.4 の「どのソースファイルも 1,000 行を超えない」との関係を書いていない。同じく、`spawn.rs`（791）にも「新しい手続きを足さない」としつつ、次の変更を載せている。
  - 印の席
  - on_remove の hook
  - 閉包が席の entity に状態を付けること
  - ハンドラを席の窓に絞ること
- **影響**: 例外表に載ったファイルを無計画に伸ばすと、要件 11.4 の字面に反する。また、分割してから例外表に残したままにすると、見張りの試験が赤になる（表に在るのに超えていないと赤・145 行）。この手順を知らないと、タスクの途中で止まる。
- **提案**: `window_move.rs` の扱いを File Structure Plan に書く。推すのは、席に関わる 2 つの部分を兄弟ファイルへ出す形である。
  - 既定位置の追跡（`GhostWindows::set_default_char_pos` の周り）
  - バルーンの上限の関門（`BALLOON_LIMIT_UNRESOLVED_TAG` の周り）

  この形なら変更で行が増えない。1,000 行以下に収まったら、`OVER_LIMIT_ALLOWED` とその件数 `OVER_LIMIT_ALLOWED_COUNT` から外す。`spawn.rs` は、席の状態を付ける処理を `seat_windows.rs` の側へ置くと明記する。
- **追跡**: 11.4・3.1・3.2
- **根拠**: design.md「File Structure Plan」（先に行う分割の表と、その下の「伸びる見込み」の段落）、Modified Files の areka-placement

## 重大ではない所見（議論で拾えばよい）

- **wintf の後押しの出し分け**: 今の `nudge_round` は鎖が無い巡に、結び直した組を 1 組ずつ後押しする。鍵つきにした後は、`publish(A, None)` で A の鎖が表から消えた巡に B の鎖が残っていると、どの後押しも出ないおそれがある。「動いた鍵ごと」に回すと、表に無い A は回らないからである。このとき A の結び直した組が後押しされない。結び直した組がどの鍵の `members` にも無ければ組ごとに後押しする、と書き足すとよい。それ以外の順（切り離しを全部 → 組の操作を 1 回 → 付けを全部）は、今の約束を鎖をまたいで保っており、筋は通っている。
- **`SessionHooks` のコードの塊が今の型と食い違う**: `Option<&Sender>`、`ghost_ref_name -> String`、戻り値の `bool` などが違う。注記の「型は今のまま・席の引数だけ」を正として、塊のほうを直す。
- **読み直しの channel の書き方が 2 通りある**: 「作り直しでも席の channel を使う」（ghost_session_runtime.rs の行）と「`rebuild_runtime_in_place` が起動ごとに channel を作る」（SessionSeats）がある。新しく作るなら、旧い受信端の残りを汲んで記録する（6.2・11.2）と書く。
- **`ZOrderChainPlan.dirty` の二重の持ち方**: 全体の `dirty` と鍵ごとの `dirty` の関係（全体は鍵ごとの論理和）と、`carry_announced` を鍵ごとの `Local` の表にすることを明記する。
- **席の名前の書き換え**: 1 席でゴーストを切り替えたとき（席の識別子は保つ）と、descript を読み直したときに、`GhostSeatNames` を書き直すことを明記する（MCP と `\![move]` が読むため）。

## 良い点

- **型で区別を強いる芯**: 暗黙の「今の席」を置かない。`SessionHooks`・相・閉じる口のすべてに席の引数を足すので、渡し忘れは組み立ての誤りになる。ギャップ分析が退けた案 C（差し替え）の「入口を 1 つ忘れると別の席を読み、黙って無操作に落ちる」という危うさを、構造で消している。
- **知らせの送り主を channel の構造で決める**: `runtime.rs` に触れず、中継スレッドを増やさずに 6.3・7.4・11.3 を満たす。席の中の FIFO の約束（止まりの後に何も出ない・汲み終えてから切替先を起こす）も、そのまま保っている。

## 最終判定

**判定: GO（条件つき）**

**理由**: 形の芯（席の表・席の entity・印の席・起動ごとの channel・鍵つきの鎖）は要件と型の制約に合っている。指摘 1〜3 は芯を変えずに、境界の合意・後始末の順の明記・ファイルの扱いの明記で直せる。どれも作り直しは要らない。

**次の手順**:
1. 設計の議論（`kiro-design-discussion`）で、指摘 1〜3 と「重大ではない所見」を議題に載せる。指摘 1 は、議論の前に `shiori4-com-retire` のセッションへ相談する。
2. 合意した直しを design.md（必要なら requirements.md の Adjacent expectations）へ入れる。
3. `/kiro-spec-tasks multi-ghost-runtime` でタスクを作る。
