# Brief: shiori4-host-requests

> 起票: 2026-11-29（棚卸㊻で `shiori4-api` から分割）。`shiori4-api` の 3 本の直列の 2 本目＝① `shiori4-api` → ② この spec → ③ `shiori4-com-retire`。中身は `.kiro/specs/completed/shiori4-api/brief.md` から移したもので、SHIORI4 の正本・3 者会談の合意・開発者の決定はそちらを参照する。区分 C。版は v0.2.0。

## Problem
SHIORI からベースウェアへ問い合わせる口（プロパティの読み書き・台本の再生・イベントの依頼）は本番のどこにもつながっていない。① `shiori4-api` で v4 の helper と IPC の札が入れば、helper からの問い合わせ・post・log は親まで届くが、それに答える本体の受け側と、post の `SEND` を待たせる列がまだ無い。

## Current State
2026-11-29 の調べ（main `23083eb1`・コードは読んだだけ）。着手のときに調べ直すこと。

- **待ちの列は無い**: 再生の列は無く、トークの枠は 1 つ。SSTP の受け口は未実装（`sstp-receive`）。SEND は MCP の `sakurascript`／`raise_event` だけで、必ず割り込む（`crates/areka-kanade/src/schedule/sstp.rs` の `on_send`・`on_notify`・`on_notify_reply`・完了 spec `mcp-kanade-tools` の裁定 1〜3）。OnSecondChange 以外のイベントの応答も、再生中のトークを置き換える。`\t` は未実装（`sakura-time-critical`）。OnBalloonBreak は利用者の中断のときだけ出す（ukadoc「SSTP以外でブレイクされた際に発生」と一致）。
- **名前で書く道**: `property-query-channels` と `mcp-set-property` が着地し、名前で書く道は sylphya の `Kvs::set`（`crates/areka-sylphya/src/kvs.rs`）と鍵の表 `rule_of`（`keytable.rs`）の判定・結果の 4 区分 `WriteOutcome` にそろった。呼ぶ所は MCP の `set_property`（`crates/areka/src/mcp/set_property.rs` の `kvs.set`）と台本の `\![set,property]`（`crates/areka-ghost/src/prop_write_queue.rs`）。読む道は `\![get,property]`（`crates/areka-ghost/src/prop_get_sink.rs`）が MCP の `get_property` と同じ `SylphyaReader::resolve_dotted_str` を使う。台本の `%property[…]` は台本を組む時点で値を決める流れ。
- **安全度**: `script-security-level` が SecurityLevel を運び始めた。
- **1,000 行に近いファイル**: kanade の `schedule/steady.rs` 926・`actor.rs` 873・`schedule/mod.rs` 687・`msg.rs` 610・`schedule/sstp.rs` 169。

## Desired Outcome
- `getproperty`／`setproperty` が sylphya に届く。名前の解決と許可の判定は、入口が台本の指令・SHIORI4 の `host.request`・MCP のどれでも同じ所（`Kvs::set`・`rule_of`）を通る。別の許可の表は作らない。
- post の `SEND`／`NOTIFY` が、MCP の `sakurascript`／`raise_event` と同じ kanade の SEND／NOTIFY の口（`crates/areka-kanade/src/schedule/sstp.rs`）と安全度の扱いを通る。
- SEND は既定で割り込み、`Option: nobreak` のときだけ待つ。優先度は Owned SSTP と同じ。
- **待ちの列がある**（`nobreak` の SEND と、OnHostComplete の応答の台本の 2 つ）。
- SEND の完了は再生が終わった時に出す（`completed`／`interrupted`・一度も再生せずに捨てたら 204）。
- post から起きた要求には `SenderType: internal`・`SecurityLevel: local` を付ける（組み立ては ① の共有の組み立て器）。
- log は tracing に出る。

## Approach
- **本体の受け側**は、① が作る「親が受けた問い合わせ・post・log を渡す口」の中身を書く（プロパティ → sylphya・post → kanade の SEND／NOTIFY の口・log → tracing）。
- **語の解析と組み立ては `shiori4::protocol`**（`Headers`・`HeaderWriter`・`ID_GETPROPERTY` などの定数・OnHostComplete の組み立て）を使う。`shiori4_host` の芯は中身を解釈しないので、語を守らせる（SEND の割り込み・Reason を返す）のは areka の仕事。拒否は 400＋`Reason: forbidden`。
- **`getproperty`／`setproperty` は `mcp-set-property`・`property-query-channels` と同じ口を呼ぶ**（`Kvs::set`・`rule_of`・`WriteOutcome`）。
- **post は「同じプロセスからの SSTP」として通す**。`SEND`／`NOTIFY` は MCP が使う kanade の口（`schedule/sstp.rs` の `on_send` など）へ渡し、安全度は新しい規則を作らずに今の扱いに乗せる。post の SEND は SSTP の Option の `nobreak`・`notranslate`・`strict` を ukadoc どおり読む。`nodescript` は読まない。知らない語は無視する（論点 C）。NOTIFY のイベント名に制限は掛けないが、安全上の理由で 400＋`Reason: forbidden` で断れる（論点 D）。`Reason` の語は当面 `forbidden` だけ（論点 E）。
- **待ちの列を kanade に作る**。親が Request の応答を待つ間に答える問い合わせからは SHIORI を呼び返さない（ABI の再入禁止と同じ）。
- **host-32 は後付け**。kanade の変更は、切り離す向きでだけ行う。

## Scope
- **In**:
  - 本体の受け側（getproperty／setproperty → sylphya・post の SEND／NOTIFY → kanade・log → tracing）。
  - post の SEND を待たせるための待ちの列（`Option: nobreak` のときと OnHostComplete の応答のとき）と、再生の終わりで出す完了（`completed`／`interrupted`・204）。
  - post から起きた要求の `SenderType: internal`・`SecurityLevel: local`。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- 本体の受け側（① の口の中身）。
- プロパティの口（`Kvs::set`・`rule_of` を呼ぶだけ）。
- kanade の待ちの列と完了の知らせ（`schedule/`・`msg.rs`・`actor.rs`）。

## Out of Boundary
- SHIORI4 の ABI と host-protocol の中身を決めること（正本は shiori4 リポジトリ）。
- helper の v4 の読み方・IPC の札・`ShioriBackend` の v4 版・要求の組み立て器（① `shiori4-api`）。
- COM の面の撤去・封筒と文書の書き換え（③ `shiori4-com-retire`）。
- SSTP の受け口そのもの（`sstp-receive`）。
- 台本の指令によるプロパティの読み書き（`\![get,property]` など・着地済みの `property-query-channels`）。
- 32bit の SHIORI/3.0 の DLL からの台本を通さないプロパティの読み取り（`property-ipc-transport`）。
- pasta を v4 に対応させること・SSP を動かして挙動を確かめること。

## Upstream / Downstream
- **Upstream**: ① `shiori4-api`（札と、親が受けたものを渡す口）。✅ `property-query-channels`・✅ `mcp-set-property`（名前で書く口）・✅ `script-security-level`（SecurityLevel の運び）・✅ `mcp-kanade-tools`（kanade の SEND／NOTIFY の口）。shiori4 の `host-protocol`（v0.1.0 で公開済み）。
- **Downstream**: ③ `shiori4-com-retire`（順だけ）・`sstp-receive`（`nobreak` の「終わるまで待つ」はこの spec の待ちの列に乗る）・v4 の pasta を本番で読むこと。

## Existing Spec Touchpoints
- **Extends**: 完了 `mcp-kanade-tools`（SEND は必ず割り込む＝裁定 1〜3 の上に `nobreak` の待ちを足す）・完了 `property-query-channels`・完了 `mcp-set-property`。
- **Adjacent**（同じファイルを触る＝同時に走らせない）:
  - `sstp-receive`: 同じ kanade の口（`schedule/sstp.rs`・`msg.rs`）と待ちの列。
  - `sakura-time-critical`: kanade の `schedule/`（`steady.rs` の `on_reply`・`schedule/mod.rs`）。
  - ③ `shiori4-com-retire`: 受け側を `crates/areka-ghost` に置いて `runtime.rs`・`lib.rs` で結線するなら、または `Cargo.lock` を触るなら重なる。
  - `instant-to-interrupt-ticks`: 重ならない（あちらの kanade は `shiori/probe.rs` だけ・`parent_window.rs` は ① の持ち分）。受け側を `crates/areka-runtime`・`crates/areka-session`・本体の「今」の読み取りのファイルに置くなら照らし直す。

## Constraints
- **優先度**: 区分 C（`shiori4-api` を開発者が 10-10 に区分 C と決めた）。版は v0.2.0。
- **着手の条件**: ① `shiori4-api` の着地。
- **host-32 は後付け**。進行役（kanade）の変更は、切り離す向きでだけ行う。
- 挙動の意味は ukadoc から決める。
- `schedule/steady.rs` は 926 行で上限の近く＝足す分は別のファイルへ。
- 要件定義のモデル: Fable（下の測定の節）。

## 2026-12-03 棚卸㊼の再測定（main `75c968c7`）
- **前提の変化**: ✅ `shiori4-api` が着地した。受け側の口は `areka-shiori-client` の `HostRequestSink`（`src/host_sink.rs`・`request`／`post`／`log` の 3 つ）で、受信の専用スレッド（`src/host_inbox.rs`）から呼ばれる。今は既定の `RejectingHostSink`（問い合わせは `Reason: forbidden` で断る・post は warn で記録・log は tracing へ＝log はもう出ている）。差し替える所は `crates/areka-ghost/src/runtime.rs` の 708 行の 1 行（`ShioriWiring::Helper` の腕）と、① の設計が名指した。口の契約（shiori アクターとそれを同期で待つ者を待たない・`post`／`log` はすぐ戻る・入れ子で呼ばれうる）と運びの順の約束 G1〜G5 は ① の設計にある。PR#533 で `multi-ghost-runtime`・`ghost-call` が v0.2.0 に入った。
- **触るファイル**: `crates/areka-ghost` に受け側の新しいファイル（`prop_get_sink.rs` などの並び）・`runtime.rs`（860 行）の差し替え・`lib.rs`。kanade の `schedule/{sstp 169, mod 687, steady 926}.rs`・`msg.rs` 610・`actor.rs` 873（列と完了は新しいファイルへ）。sylphya の `kvs.rs`・`keytable.rs` は呼ぶだけ。
- **規模**: 8〜11 のまま。
- **先に要るもの**: 働きの上では無い。同じウェーブに置けない相手＝`shiori4-com-retire`（`areka-ghost` の `runtime.rs`・`lib.rs`・`Cargo.toml`＝取る順はこの spec が先のまま）・`multi-ghost-runtime`（kanade の `msg.rs`・`schedule/mod.rs`・`areka-ghost` の `runtime.rs`）・`ghost-call`（`areka-ghost` の `runtime.rs`）・`windows-rs-migration`（全部）。版の外は `sstp-receive`・`sakura-time-critical`（kanade の `schedule/`）。`instant-to-interrupt-ticks` とはファイルで重ならない（あちらは `host_inbox.rs`・`parent_window.rs`・kanade の `shiori/probe.rs`）。
- **席**: `areka-ghost` は今 `shiori4_host` を引いていない。post の解析のために `areka-ghost` へ `shiori4_host` を足すと `Cargo.lock` の席を使う＝`instant-to-interrupt-ticks` と同じウェーブにするなら、`areka-shiori-client` から要る物を公開し直して `Cargo.lock` に触らない。emo-text の席は使わない。
- **優先度の区分**: C（`shiori4-api` を開発者が 10-10 に区分 C と決めた）。版は v0.2.0。
- **要件定義のモデル**: Fable のまま＝① が作ったのは運びの順（G1〜G5）までで、kanade の待ちの列（`nobreak` の SEND と OnHostComplete の応答）と、再生の終わりで出す完了の順（`completed`／`interrupted`・204）は無い（`OnHostComplete` の語はコードに 0 件）。順の約束を新しく設計する、に当たる。
- **分割の案**: 無し。
- **見つけた穴**: ⑴ kanade の送り口（`kanade_tx`）は `runtime.rs` の 753 行で作られ、受け側を渡す 708 行より後＝受け側は kanade の口を後から受け取る形が要る。⑵ kanade の `SstpSend`／`SstpNotify`（`msg.rs`）は返事（`ReplySender`）を返す形で、NOTIFY は SHIORI を呼ぶ＝受け側の `post` の中で返事を待つと口の契約に反する。返事を待たずに渡す形が要る。⑶ `ShioriWiring::InProc` の腕には受け側が無い（`shiori4-com-retire` で消える道なのでつながなくてよい）。
- **議題の候補**: ⑴ 待ちの列の順（`nobreak` の SEND と OnHostComplete の応答の台本の並び・割り込む SEND・イベントの応答との関係）。⑵ 完了を出す時（`completed`／`interrupted`・204 の分かれ目）。⑶ 受け側の置き場は `areka-ghost` で決まった（① の設計）。⑷ `sstp-receive` が後で同じ列を使う形。
