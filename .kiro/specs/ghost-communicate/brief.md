# Brief: ghost-communicate

> 2026-12-22 `/kiro-discovery` で起票。SSP で動いている「悪役令嬢クローディア」（検体 `claudia`）が使うイベントとタグを areka と突き合わせ、担当の無いものから選んだ 6 本の 4 本目。開発者が 6 本の起票を承認した。

## Problem

- **利用者**: areka で 2 体を同時に出しても、ゴースト同士が会話しない。クローディアのメニューの「他のゴーストと話す」を選んでも、相手に届かない。
- **ゴーストの作者**: 正典の「コミュニケート」（SHIORI の応答に宛先を書くと、相手の `OnCommunicate` に届く仕組み）で書いた掛け合いが動かない。

## Current State

起票のときの実測（main `bd05caa76`）:

- 応答の宛先を読んでいない。helper の道の応答の型 `ValueReply`（`crates/areka-shiori-client/src/request_headers.rs`）が持つのは `Value` と `SecurityLevel` だけで、`Reference0` 以降を捨てる。
- `OnCommunicate`・`otherghostname` は `crates/` に 0 件。網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の行は `absent`・担当なし（優先度 D2・D4）。
- クローディアの側:
  - `otherghostname` の知らせで、起動中のゴーストの一覧を作る（`yaya_tmpl_util.dic` の `On_otherghostname`）。
  - メニューか、ランダムトークの一部の確率で話しかけを始め、応答に `Reference0` を付ける（`yaya_communicate.dic`・`system/yaya_base/shiori3.dic`）。
  - `OnCommunicate` の Reference0 が `user` なら利用者への返事、ほかならゴーストへの返事を選ぶ。
- 土台になるもの:
  - 2 体以上を同時に動かす仕組みと、他のゴーストへイベントを届ける口（`crates/areka-kanade/src/other_ghost.rs` の `OtherGhostEvent`・`crates/areka-session/src/other_ghost_talk.rs`）。
  - トークの出どころの語に `communicate` がある（`crates/areka-talk/src/origin.rs` の `SenderWord::Communicate`）。
- 隣の spec は、どれもこの部分を範囲外にしている。
  - `balloon-communicatebox`: 利用者が打った文字の `OnCommunicate` だけを持ち、ほかのゴーストからの分を外している。
  - `sstp-receive`: SSTP の `COMMUNICATE` を外している。

正典（ukadoc を 2026-12-22 に引いた・要旨）:

- SHIORI/3.0 の応答（https://ukatech.shillest.net/ukadoc-spec/spec_shiori3.html#response ）:
  - `Reference0`: コミュニケートを送る相手の `\0` 側の名前。
  - `Reference1` 以降: 追加の情報。応答の Reference1 が、受け手の `OnCommunicate` の Reference2 になる（番号が 1 つずれる）。
  - `Age`［SSP 拡張］: やりとりの世代。初回は 0 で、重ねるたびに 1 増える。
  - `MarkerSend`［SSP 拡張］: 相手のバルーンのマーカーに出す文字列。
- `OnCommunicate`: Reference0＝送り手の本体側名（入力欄からは `user`）、Reference1＝台本の内容、それ以降＝拡張の情報。
- 応答の Reference0 で送るときは、台本を再生し終えた時点で送る（SSTP の `COMMUNICATE` の頁）。
- `otherghostname`［NOTIFY］: 他に起動しているゴーストごとに、本体側名・本体側のサーフェス番号・相方側のサーフェス番号をバイト値 1 で区切って Reference に並べる。

## Desired Outcome

- 応答に宛先があるトークを再生し終えると、起動中の相手に `OnCommunicate` が届き、相手の返事が再生される。相手の応答にも宛先があれば、会話が続く。
- 起動中のゴーストの顔ぶれが変わると、残りのゴーストに `otherghostname` が届く。
- 宛先のゴーストが居ないときは、記録を残して何も送らない。
- クローディアともう 1 体を areka に出し、「他のゴーストと話す」から会話が往復することを実機で確かめる。

## Approach

提案（未決）:

- 応答の型に、宛先と追加の情報を足す。in-process の SHIORI と helper の両方の道で同じ値になるようにする。
- 宛先はトークの控えに載せ、再生し終えた知らせを受けたときに `OtherGhostEvent` で相手へ送る。相手へ届ける道は、`\![raiseother]` と同じものを使う。
- `otherghostname` は、起動・終了・切り替えで顔ぶれが変わった所から送る。

採らなかった分け方: `otherghostname` を別の spec にする。標準テンプレートの辞書は、この知らせで話しかける相手を選ぶ。片方だけでは会話が始まらない。

## Scope

- **In**: 応答の `Reference0` 以降の読み取り・再生し終えた後の送り・ゴーストからの `OnCommunicate`・`otherghostname`・相手が居ないときの記録・網羅台帳の行・決定論のテスト・実機の確かめ。
- **Out**: 利用者の入力欄からの `OnCommunicate`（`balloon-communicatebox`）。areka の外のアプリや SSP のゴーストとの SSTP の `COMMUNICATE`（`sstp-receive` が分けて起票する候補に置いている）。`MarkerSend`（`balloon-markers` の後に決める）。

## Boundary Candidates

- 応答のヘッダの読み取り（areka-shiori-client と in-process の道）。
- 送る時機と相手の決定（kanade）。
- 起動中のゴーストの一覧の知らせ（areka-session）。

## Out of Boundary

- `\![raiseother]`・`OnOtherGhostTalk` の動きは変えない。

## Upstream / Downstream

- **Upstream**: `minute-hour-events`（`events.rs` の行数を減らす。ファイルの順だけの前後）。`multi-ghost-runtime`・`other-ghost-talk` は完了。
- **Downstream**: SSTP の `COMMUNICATE`（ここで作る `OnCommunicate` の組み立てを使える）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `balloon-communicatebox`（どちらも `ALLOWED_EVENT_IDS` に `OnCommunicate` の行が要る。先に着地した側が足す）。`minute-hour-events` ほか、`events.rs` に触る spec とは同じウェーブに置かない。応答の型に触る `sstp-receive`・`shiori-capability-notify`・`mcp-shiori-query` も照合する。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M（10〜15 タスク）。要件定義は Opus。
- 意味は ukadoc から輸入する。
- Rust のファイルは 1,000 行まで。`crates/areka-kanade/src/actor.rs` は 984 行、`schedule/events.rs` は 1,000 行。

## 要件の段で決めること（議題の候補）

1. 会話が終わらずに続くときの止め方。`Age` を数えて渡すだけにするか、areka が上限を置くか。推奨は数えて渡すだけにする（止めるかはゴーストが決める）。
2. 送り手のトークが途中で止められたとき（ダブルクリック・割り込み）に、相手へ送るか。
3. 相手が話している間に届いた `OnCommunicate` を、待たせるか割り込ませるか。
4. `otherghostname` を送る時機。顔ぶれが変わったときだけか、サーフェスの番号が変わるたびか。推奨は顔ぶれが変わったとき。SSP で測って確かめる。
5. 同じ本体側名のゴーストが 2 体居るときの宛先。
6. Reference1 に入れる台本を、書いたままにするか、`OnTranslate` の後のものにするか。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 着手の条件のうち `minute-hour-events` は、`events.rs` の行数だけが理由だった。今は 815 行なので、待たなくてよい。`currentghost-property-others`（`ShownSurfaces`）と `balloon-markers`（`SstpShow`・`Waiting::show`）の実装は、今も先に要る。
- 今の行数: `kanade/actor.rs` 968・`msg.rs` 770・`schedule/mod.rs` 831・`session/ghost_session_handle.rs` 224・`session/reload.rs` 789・`session/seat_closing.rs` 591。本文の「`actor.rs` は 984 行、`events.rs` は 1,000 行」は古い。
- `file-watch-directives` が先に着地していれば、送出の檻は `kanade/actor_egress.rs` へ移っている。
- 起動の並びが 1 件増える。`crate-tangle-tests-home` が先に着地し、`crates/areka/src/{runtime_tests,session_tests}/` のテストは持ち主のクレートへ移る。並びを書いたテストは移った先で直す。
- 要件の追加が残る所: タスク 8（SHIORI/2.x の分）は、測った後に開発者が続け方を決め、文書を足してから作る。1〜7 はそれを待たない。
- 規模: 32 タスク。優先度の区分: C。要件定義のモデル: 済み（実装から始める）。

## 申し送り（`shiori-error-level-keep-value` より・2026-12-31）

- 変わった事実: 状態が 204 を除く 200 番台で `Value` の在る応答は、`ErrorLevel` が付いていても値を使う（空の `Value` も在るとして扱う）。定義点は `crates/areka-shiori-client/src/client.rs` の `keeps_value`。
- 変わった事実: ふつうの NOTIFY の応答も読み、`ErrorLevel` が在れば `shiori_reply_with_error_level` を 1 行記録する（同じ中身の 2 度目からは DEBUG）。成否は変えず、`ErrorLevel` では断られたとしない。
- 見直しが要る所: `design.md` の「NOTIFY の応答は読まずに捨てる」と「`ErrorLevel` の付いた応答では値ごと `Err` になるので、宛先も届かない」の 2 か所が古い。
- 論点: 値を使う `ErrorLevel` つきの応答では、台詞が再生される。その応答の Reference0（宛先）も使うかを、設計の確かめ直しで決める。
- 参照先: `completed/shiori-error-level-keep-value/design.md`。
