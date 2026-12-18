# Brief: other-ghost-talk

> **v0.4.0 の段**（2026-12-09 棚卸54で起票）。出どころは 2026-10-15 の `/kiro-discovery`（複数ゴーストの同時起動）で後へ回した覚え書き「ゴースト同士の掛け合い」（`OnOtherGhostTalk`・`\![set,otherghosttalk]`・`\![raiseother]`）。ロードマップの v0.3.0 の行が「この版で起票する」としていたが、v0.3.0 に入れるとリリースが 1 ウェーブ以上遅れうるので、開発者の承認で起票して v0.4.0 に置いた。消滅（`OnOtherGhostVanished`）は予約のまま。

## Problem

2 体以上のゴーストを同時に出せるようになった（`multi-ghost-runtime`・`ghost-call`・`multi-ghost-closing` は着地済み）が、並んだゴースト同士は互いに黙ったまますれ違う。

- あるゴーストが台本で `\![raiseother,相手の名前,イベント名,…]` と書いても、相手にイベントが届かない。利用者から見るとタグが消えたのと同じ。
- 隣のゴーストが何かを喋っても、`\![set,otherghosttalk,true]` で知らせを頼んだゴーストに `OnOtherGhostTalk` が来ない。茶々も相槌も入らない。
- 送るのに失敗したことを知らせる `OnRaiseOtherFailure`／`OnNotifyOtherFailure` も来ない。

例: ゴースト A が「焼き芋が焼けたよ」と喋りながら `\![raiseother,Emily/Phase4.5,OnRoastedPotate,sweet potato]` を書く。SSP なら同時に起きている Emily が `OnRoastedPotate`（Reference0＝`sweet potato`）を受けて返事をするが、areka では何も起きない。

## Current State（main 57d06c26＋棚卸54の手元のコミット・読んだだけ・cargo は回していない）

- **`\![raiseother]`・`\![notifyother]` は読み取れているが、受け取り手がいない。** 台本の中の `\![…]` は名前つきの荷物として最後まで運ばれ、受け取り手がそれぞれ名前で自分の担当かを選ぶ。`\![raise]`・`\![notify]` の受け口（`crates/areka-ghost/src/script_raise_sink.rs`）は `raise`／`notify` の名前だけを受け、`raiseother`・`notifyother` は担当外として `debug!` で読み飛ばす（試験 `crates/areka-ghost/src/script_raise_sink_tests.rs` の `other_commands_are_skipped_without_warning` がそれを固定している）。`\!` の名前の表（`crates/areka-runtime/src/consumer_ledger.rs` の `CANONICAL_ROWS`）にも行が無い。台本の検査（MCP の `check_script`）は `\![raiseother]` を「担当の無い命令」と報告する（`crates/areka/src/mcp/check_script_judge_tests.rs` の `ordinary_script_reports_only_the_raise_nobody_handles` がそれを固定している）。
- **`\![set,otherghosttalk,…]` も同じく担当が無い。** 表に `("set", Some("otherghosttalk"))` の行が無い。
- **`OnOtherGhostTalk`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure` は組み立てる所が無い。** kanade の許可表（`crates/areka-kanade/src/schedule/events.rs` の `ALLOWED_EVENT_IDS`）に名前が無い。網羅の台帳（`doc/ukadoc-coverage/ledger/shiori.toml`・`sakura-script.toml`）はどれも `status = "absent"`・`owner = ""`・優先度 D4（「交わり」）。
- **使える前例（どれも着地済み）**:
  - 台本から UI のスレッドへ頼みを送る形: `\![call,ghost]` の受け口（`crates/areka-runtime/src/call_cue.rs` の `CallCueSink`）が名前を字面のまま送り、席ごとの受け口（`crates/areka-session/src/ghost_call_progress.rs` の `CallRx`）で UI のスレッドが受けて、`crates/areka-session/src/ghost_call.rs` が名前を席に突き合わせる。配線は `crates/areka-session/src/runtime_boot.rs`。
  - 周りのゴーストへイベントを配る形: `crates/areka-session/src/other_ghost_notice.rs`（受け手の絞り＝止まりかけ・切り替え中・呼ばれて起動中の席を外す・起きた順に送る・Reference の組み立て）。`OnOtherGhostBooted`／`Closed`／`Changed` はこの形で送っている。
  - kanade が UI へ「台詞を終えた」と知らせる形: `crates/areka-kanade/src/change.rs` の `KanadeNotice::BootTalkEnded { script }`（起動の台詞だけ・台本の字面つき）。受けは `crates/areka-session/src/ghost_switch_notice.rs`。
  - 名前を書いたイベントを自分の SHIORI へ送る形: `crates/areka-kanade/src/schedule/script_raise.rs`（任意のイベント名を許す唯一の道・`SenderType: internal,raise`・外から来た台本なら `SecurityLevel: external`・今のトークの番号で古い台本からの依頼を捨てる）。
  - 外から kanade へイベントを送る口 `KanadeMsg::RaiseEvent`（`crates/areka-kanade/src/msg.rs`）は許可表の名前だけを受ける＝相手が決めた任意のイベント名はこの口では送れない。
- **ゴーストの UUID はどこにも無い。** crates の中に UUID を計算する所も、MD5 のクレートも無い（`Cargo.lock` に `base64` はある）。
- **状態の出どころ**: 失敗の理由のうち `timecritical`・`passivemode`・`inductionmode`・`minimized` に当たる状態は、kanade の実行状態（`crates/areka-kanade/src/status.rs`）に語彙だけあり、出どころは未着地（「SEAM」の印）。今の areka で起きうる失敗は「見つからない」と「返事が 204 など」だけ。
- **文書の誤り**: `doc/shiori/fragments/events/10.send_failure.toml` の `OnNotifyOtherFailure` の行は、説明が別のイベントの文（`\a` の話）になっていて、`category` と Reference の欄も欠けている。

## 正典（ukadoc・2026-12-09 に ukadoc の MCP で読んだ）

- `\![raiseother,ゴースト名,イベント名,r0,r1,r2...]` — 「起動している他のゴーストへイベントを通知する」。第 4 引数以降が Reference。ゴースト名を `__SYSTEM_ALL_GHOST__` にすると起動している全てのゴーストへ。ゴースト名は直接指定のみで、バイト値 1 区切りで複数指定できる。SSP 2.9.35 からゴースト名の代わりに起動しているゴーストの UUID も書ける（同じ UUID が複数起きていれば、表示中のもの、無ければ起動中の並びの先頭）。対応: SSP / Ninix。
  https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-raiseother-r0-r1-r2
- `\![notifyother,ゴースト名,イベント名,r0,r1,r2...]` — raiseother と同じで、違いは返した値が反映されない（バルーンに何も出ない）ことだけ。UUID も同じ。対応: SSP。
  https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-notifyother-r0-r1-r2
- `\![set,otherghosttalk,true|false|before|after]` — `OnOtherGhostTalk` を知らせるか。初期値 false。false 以外で、同時に起きている他のゴーストが喋ったときに知らせる。before＝喋る前・after＝喋った後・true＝after と同じ。ゴーストの終了まで有効。対応: SSP / Ninix。
  https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-set-otherghosttalk-true-false-before-after
- `OnOtherGhostTalk` — 他のゴーストが話した際に発生。Reference0＝ゴースト名・1＝本体側名・2＝喋りの種類（中断＝`break`・`communicate`・`sstp-send`・`owned`・`remote`・`notranslate`・`plugin-script`・`plugin-event` の当てはまるものをカンマ区切り）・3＝話したイベント ID・4＝話した台本・5＝そのイベントに渡された Reference（バイト値 1 区切り）。対応: SSP / Ninix。
  https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnOtherGhostTalk
- `OnRaiseOtherFailure`／`OnNotifyOtherFailure` — それぞれの失敗で発生。Reference0＝`notfound`・`timecritical`・`passivemode`・`inductionmode`・`minimized`、ほかは 204 など実行結果（`__SYSTEM_ALL_GHOST__` などではバイト値 1 区切りの列）・1＝ゴースト名または `\0` 名（同じく列）・2＝実行しようとしたイベント ID・3 以降＝その Reference。対応: SSP。
  https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnRaiseOtherFailure
  https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnNotifyOtherFailure
- UUID の作り方 — descript.txt の metainfo（無ければ githubrepo から導いた URL）→ homeurl → name の順に値を選び、`uuid_base` があれば後ろに足し、UTF-8 の MD5 を base64 にしたもの。名前と一致しないときに、UUID の形（base64 の 22 文字と `==`）のものだけを照合する。`\![call,ghost]`・`\![change,ghost]`・`\![change,shell]`・`\![change,balloon]`・raiseother の一族・プロパティ・SSTP の宛先・起動オプション `--ghost` が同じ決まりで UUID を受ける。対応: SSP 2.9.35。
  https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#uuid
- 近い一族（この spec の外に置くもの）: `\![timerraiseother]`／`\![timernotifyother]`（待ち時間つき）・`\![raiseplugin]`／`\![notifyplugin]`（プラグイン宛）・プラグインの descript.txt の `otherghosttalk`。
- ukadoc に書いていないこと（要件の段の前に SSP の MCP で測る）: raiseother で届いたイベントの `SenderType`、`__SYSTEM_ALL_GHOST__` が自分を含むか、知らせの返事で喋った台本がさらに `OnOtherGhostTalk` を呼ぶか（ゴースト同士の言い合いが止まらなくなるか）、before のとき喋る側が返事を待つか。

## Desired Outcome

- `\![raiseother,名前,イベント名,…]` で、名指しした起動中のゴースト（バイト値 1 区切りの複数・`__SYSTEM_ALL_GHOST__` の全員）へイベントが GET で届き、相手の返事の台本が相手のバルーンで再生される。`\![notifyother]` は NOTIFY で届き、返事は捨てる。
- 送れなかった相手があれば、送った側へ `OnRaiseOtherFailure`／`OnNotifyOtherFailure` が正典の Reference で届く。
- `\![set,otherghosttalk,true|false|before|after]` を書いたゴーストには、同時に起きている他のゴーストが喋る前（before）または喋った後（after・true）に `OnOtherGhostTalk` が Reference0〜5 つきで届く。値はそのゴーストの終了まで有効。
- 台本の検査は `\![raiseother]`・`\![notifyother]`・`\![set,otherghosttalk]` を担当のある命令として扱う。網羅の台帳の該当の行は owner を持ち、present になる。

## Approach（推す形・要件の段で覆してよい）

1. **台本の受け口**: `CallCueSink` と同じ形の受け口を areka-runtime に足し、`raiseother`／`notifyother` の名前と引数を字面のまま、GET か NOTIFY かと台本の安全度とともに UI のスレッドへ送る。`\![set,otherghosttalk,…]` も同じ受け口で受け、席ごとの値として UI 側で持つ（kanade に新しいモードを足さない）。`\!` の名前の表に 3 行を足す。
2. **宛先を引く**: UI のスレッドが席の集まり（`GhostSeats`）から宛先を引く。名前の突き合わせは `ghost_call.rs` の解き方にそろえる。受け手の絞りは `other_ghost_notice.rs` の `recipients` を使う。
3. **相手の kanade へ送る口**: 許可表の外の任意のイベント名を、送った側のトークの番号で捨てずに受ける新しい口を kanade に足す（`script_raise.rs` の判断の順を写す）。結果（送れた・204・断られた）を返し、それで失敗のイベントを組む。
4. **喋った知らせ**: kanade が台本の再生を始める直前と終えた直後に、イベント ID・Reference・台本・喋りの種類を UI へ知らせる（`BootTalkEnded` を一般にした形）。UI は `otherghosttalk` が before／after の席へ `OnOtherGhostTalk` を配る。台本の字面は受け手の数だけ写さず、共有で持つ。
5. **喋りの種類（Reference2）**: 今の areka に出どころがあるのは利用者の中断（`break`）だけ。`communicate`（`balloon-communicatebox`）・`sstp-send`／`owned`／`remote`（`sstp-receive`）・プラグインの 2 つは出どころの spec が着地したときに足す。

## Scope

- **In**: `\![raiseother]`・`\![notifyother]`（名前・複数名・`__SYSTEM_ALL_GHOST__`）・`\![set,otherghosttalk,true|false|before|after]`・`OnOtherGhostTalk`（Reference0〜5）・`OnRaiseOtherFailure`・`OnNotifyOtherFailure`・台本の検査の扱い・網羅の台帳の行・`doc/shiori/fragments/events/` の 2 つのファイルの誤りの直し・`doc/COMPAT_ARCHITECTURE.md` §8 の登記。
- **Out**: UUID での宛先（議題 1）・`\![timerraiseother]`／`\![timernotifyother]`（自分宛の `\![timerraise]` もまだ無い＝待ち時間つきの一族が来るときに一緒に）・`\![raiseplugin]`／`\![notifyplugin]` とプラグインの `otherghosttalk`（プラグインが無い）・`OnOtherGhostVanished`（予約のまま）・裏に常駐する SHIORI への知らせの扱い（`resident-ghost-rotation` が決める）・`\![set,othersurfacechange]`（同じ「交わり」の群だが別の知らせ）。

## Boundary Candidates

- 台本の受け口（areka-runtime・新しいファイル）と、席の側の宛先の解決と配り（areka-session・新しいファイル）。
- kanade の新しい口（相手の決めたイベント名を受ける）と、喋った知らせ（`KanadeNotice` の新しい腕）。
- 失敗のイベントと `OnOtherGhostTalk` の Reference の組み立て（`other_ghost_notice.rs` の隣）。

## Out of Boundary

- 名前の突き合わせの決まりそのもの（`ghost-call` の持ち物。使うだけ）。
- 実行状態の出どころ（`timecritical`・`passivemode` などは、それぞれの spec が着地したら失敗の理由に自動で載る形にしておく）。

## Upstream

- 着地済み: `multi-ghost-runtime`（席の集まり）・`ghost-call`（名前の突き合わせ・周りへの知らせの形）・`multi-ghost-closing`・`sakura-raise-directive`（`\![raise]`／`\![notify]` の道）。働きの上で待つものは無い。

## Downstream

- `resident-ghost-rotation`（v0.4.0）: 裏の席へこの知らせを送るかを決める。
- `balloon-communicatebox`・`sstp-receive`: 着地したら `OnOtherGhostTalk` の Reference2 に種類を足す。
- 待ち時間つきの一族（`\![timerraiseother]` ほか）と UUID の宛先は、この spec の宛先の解き方を使う。
- UUID の宛先は `ghost-uuid` が持つ（この spec の宛先の解き方の `notfound` の手前に、UUID の照合を 1 段足す）。

## Existing Spec Touchpoints

- `resident-ghost-rotation`（v0.4.0）と触るファイルが重なる: `crates/areka-session/src/{ghost_seats.rs, other_ghost_notice.rs}`・`crates/areka-kanade/src/{msg.rs, schedule/events.rs}`。同じウェーブに置かない。順はどちらでもよく、後に来た方が相手の知らせの扱いを決める。
- `text-reveal-fade`（C39）: `\!` の名前の表（`consumer_ledger.rs`・`consumer_ledger_test_support.rs`）に行を足す＝同じ表に行を足すだけだが、同じウェーブに置かない。

## Constraints

- 失敗は記録を残して黙らない（`error!`／`warn!`）。メッセージボックスは出さない。
- 台本の大きさを甘く見ない: `OnOtherGhostTalk` の Reference4 は相手の台本の全文。上限で断らず、UI のスレッドで重い処理をしない。写しは共有で軽くする。
- 外から来た台本（`SecurityLevel: external`）が書いた raiseother は安全度を上げずに運ぶ。
- イベントを投げて台本が返ったら再生する、という今の仕組みを壊さずに足す。ベースウェアに判断やモードを足す案を先に出さない（言い合いが止まらない件も、まず SSP の振る舞いを測る）。
- `steady.rs`（924 行）は 1,000 行の手前＝足す分は新しいファイルへ。

## 2026-12-09 棚卸54の起票の見積もり

- **触るファイル**: `crates/areka-runtime/src/{consumer_ledger.rs, consumer_ledger_test_support.rs, lib.rs}`＋新しい受け口のファイルと試験・`crates/areka-session/src/{runtime_boot.rs, switch_seat.rs, other_ghost_notice.rs, ghost_seats.rs, ghost_session_handle.rs, ghost_switch_notice.rs}`＋新しい宛先と配りのファイルと試験（2 体の試験の支え `ghost_seats_pair_*_test_support.rs` を使う）・`crates/areka-kanade/src/{msg.rs, change.rs, request_origin.rs, schedule/events.rs, schedule/steady.rs}`＋新しい口のファイル（`schedule/script_raise.rs` の隣）・`crates/areka/src/mcp/check_script_judge_tests.rs`・`doc/ukadoc-coverage/ledger/{sakura-script.toml, shiori.toml}`・`doc/shiori/fragments/events/{10.send_failure.toml, 28.other.toml}`・`doc/COMPAT_ARCHITECTURE.md` §8。約 25 ファイル。依存のクレートは足さない（UUID を入れるなら MD5 のクレートが要る）。
- **規模**: 22〜27 タスク（受け口と表 3・宛先と配り 4・kanade の新しい口と結果 4・失敗のイベント 2・`otherghosttalk` の値 2・喋った知らせ 3・`OnOtherGhostTalk` の配り 3・試験と 2 体の通し 3・文書と台帳 2）。30 の内。UUID を入れると 3〜4 増えて上限に届くので、分割は出さず議題 1 で外に出す案を推す。
- **先に要るもの**: 無し（上流は全部着地）。
- **優先度の区分**: C（ukadoc の拾い残し）。根拠: 網羅の台帳の 6 行（`\![raiseother]`・`\![notifyother]`・`\![set,otherghosttalk]`・`OnOtherGhostTalk`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure`）がどれも absent・owner 無し・D4。開発者が機能そのものを頼んだのではなく、複数ゴーストの起票で後へ回した覚え書きを、版の段（v0.3.0 の行）に置いていたもの。版の行に入るので版の門は通る。
- **要件定義のモデル**: Opus。体をまたいで配る形は `other_ghost_notice.rs` が先例で、送りっぱなしで順の約束を作らない。Fable に上がる条件: before の知らせで「喋る側が、受け手の返事が出るまで自分の台本の再生を待つ」と決めたとき（体をまたぐ順の約束を新しく作ることになり、先例が無い）。推す形は待たない（SSP で測ってから決める）。
- **議題**:
  1. UUID での宛先（推し: この spec では作らず、名前に一致しない UUID の形の宛先は `notfound` と記録にする。UUID の計算は `\![call,ghost]`・`\![change,*]`・プロパティ・起動オプションが同じ決まりで使うので、全部をまとめる別の spec として `/kiro-discovery` で起票する。代わり: ここで計算を作り raiseother の一族だけが使う＝3〜4 タスク増え、他のタグとちぐはぐになる）。
  2. 言い合いが止まらない件: 知らせの返事で喋った台本が、さらに相手へ `OnOtherGhostTalk` を呼ぶか（推し: SSP で測って同じにする。ベースウェアの側で止める仕組みは、SSP が止めていると分かったときだけ）。
  3. before のときの順（推し: 喋る側は待たない。受け手の返事は受け手のバルーンで並んで出る）。
  4. `__SYSTEM_ALL_GHOST__` に自分を含むか、raiseother で届いたイベントの `SenderType`・`SecurityLevel`（推し: SSP で測って同じにする。測れなければ自分を含まない・`internal,raise`）。
  5. 知らせを配る「喋った」の範囲: 204 や空の台本、MCP の `sakurascript` から来た台本、起動・終了の台詞を含むか（推し: 再生した台本は出どころを問わず全部・Reference2 は出どころのある種類だけ埋める）。
  6. 失敗の理由: 止まりかけ・切り替え中・呼ばれて起動中の席に送ったときの Reference0（推し: `notfound`。実行状態の出どころが着地したら、その状態の語を返す）。
  7. `otherghosttalk` の値を持つ所と寿命（推し: UI 側の席ごとに持ち、ゴーストの終了・切り替え・読み直しで false に戻す＝ukadoc の「ゴースト終了まで有効」）。

## 申し送り（resident-ghost-rotation より）
- 交代モード（1 体だけ窓を出し、ほかは窓を隠して動かす）が入った。隠れているゴーストへもほかのゴーストの知らせを普通の決まりで送り、返った台本は待ち行列に並ぶ。台本が順番待ちの間だけ、時刻のほかのイベントを送らず `ghost_swap_event_withheld` を記録する。
- 判定は 1 つの問い `ghost_swap::withhold_event(world, seat, name)`（問いと記録）で、今は `other_ghost_notice::send_get` と MCP の振り分けが通る。`raiseother` の一族の新しい送り口も同じ問いを通すかを決める（論点）。
- 参照: `.kiro/specs/completed/resident-ghost-rotation/design.md` の「決め d」。

## 2026-12-18 棚卸57の再測定（main 94a0b0fa3）

- **前提の変化**: 先に置いた `resident-ghost-rotation` が着地した。⑴ ほかのゴーストの知らせの送り口 `other_ghost_notice::send_get` は、台本が順番待ちの隠れている席へは送らない（問い `ghost_swap::withhold_event`・`crates/areka-session/src/ghost_swap/mod.rs` 91 行目）＝raiseother の一族の新しい送り口も同じ問いを通すか、通して止めたときに送った側へ `OnRaiseOtherFailure` を返すか（理由の語）を要件で決める。⑵ 交代モードでは、隠れている席の再生は dispatcher の門（`crates/areka-ghost/src/talk_gate.rs` の `TalkGate::admit` が `Hold`）で番が来るまで持たれる＝kanade が再生を始めた時と画面で喋った時がずれる。`OnOtherGhostTalk` の before／after を kanade の開始と終わりで出すか、門を通った時で出すかを要件で決める。⑶ 返事の台本の始め方に種類が入った（`crates/areka-kanade/src/schedule/start_kind.rs`・`StartKind::{Replacing, WhenIdle}`）。名前の決まっていないイベントの返事は `events::value_replaces_active_talk` で今のトークを置き換える側に入る＝raiseother で届いたイベントの返事をどちらにするかを SSP で測って決める。⑷ 席を持たない注文の宛先 `orderless_target_seat` は交代モードの表示中の席が先になった。
- **触るファイル**: 棚卸54の見積もりのとおり（`crates/areka-session/src/{ghost_seats.rs(318), other_ghost_notice.rs(142), runtime_boot.rs(229), switch_seat.rs, ghost_session_handle.rs, ghost_switch_notice.rs}`・kanade の `msg.rs`(675)・`change.rs`・`request_origin.rs`・`schedule/{events.rs(986), steady.rs(927)}`・`consumer_ledger.rs`(424)）。kanade に `KanadeMsg` の腕を足すので `crates/areka-kanade/src/{actor.rs(896), lib.rs}`・`schedule/{mod.rs(760), types.rs(433)}` も必ず触る。新しい受け口は `runtime_sinks` の末尾に足し、新しいモジュールは `crates/areka-session/src/lib.rs` で宣べる（`ghost_session.rs` は触らない）。⑴ は `ghost_swap/mod.rs` の問いを呼ぶだけ。`events.rs`・`steady.rs` は 1,000 行の手前＝足す分は新しいファイルへ。
- **規模**: 23〜29 タスク（宛先の門・知らせの時・返事の始め方の決めで 1〜2 増えた）。30 の内。**分割の案**: 無し（UUID は議題 1 で外に出す案のまま）。**まとめ**: 無し。
- **先に要るもの**: 無し（先頭）。
- **重なり**（同じウェーブに置けない）: `end-task-helper-tree`（`schedule/mod.rs`＝今も重なる・こちらは `route` に腕を足し、あちらは `to_unloading_fault` を直す）・`parallel-visual-script`（kanade の `steady.rs`・`mod.rs`・`types.rs`・`actor.rs`、`consumer_ledger.rs`・`runtime_boot.rs`）・`mouse-hover-event`（`msg.rs`・`events.rs`）・`window-timed-directives`（`consumer_ledger.rs`）。`window-snap`・`taskbar-thumbnail`・`scope-currentmonitor-property`・`version-info-menu` とは 0。
- **優先度の区分**: C（網羅の台帳の 6 行が absent・owner 無し）。**要件定義のモデル**: Opus（体をまたいで配る形は `other_ghost_notice.rs`、順番待ちの判定は `withhold_event` が先例）。Fable に上がるのは、before で「喋る側が受け手の返事まで自分の再生を待つ」と決めたときだけ。
- **議題**: 棚卸54の 1〜7 に、上の ⑴ 宛先の門・⑵ 知らせの時・⑶ 返事の始め方の 3 つを足す。
