# Brief: direct-sstp

> 2026-12-23 に `ghost-fmo` の要件の話し合いで切り出した。開発者が、brief だけを起こして渡し先にすることを承認した。区分 C・版に縛らない。

## Problem

- **SSP と areka を同時に動かす利用者**: `ghost-fmo` が入ると、2 つのベースウェアのゴーストが同じ FMO（起動中のゴーストの一覧を置く共有メモリ）に並ぶ。名前は互いに見えるのに、話しかけても届かない。
- **外のアプリの利用者**: FMO から窓の番号を引いて Direct SSTP を送る道具は、areka のゴーストから返事を受けられない。
- **ゴーストの作者**: 里々・YAYA・華和梨は、`hwnd` で知った自分の窓へ Direct SSTP を送り、プロパティを読み書きする。areka では値が返らない。

## 受け口が無い間の見え方（`ghost-fmo` の実装の後）

- SSP のゴーストや外のアプリが areka のゴーストへ送ると、窓はすぐ 0 を返し、返事の SSTP は届かない。送り手は止まらない。
- areka のゴーストが SSP のゴーストを相手に選ぶと、台詞は再生されるが相手に届かない。ログには「相手が居ない」（`communicate_target_missing`）と残る。

## Current State

2026-12-23 に `main` のコードを読んだ。Windows でも SSP でも動かしていない。

- ゴーストの窓に届く `WM_COPYDATA` は配送表に無く、`DefWindowProcW` が 0 を返す（`crates/wintf/src/ecs/window_proc/mod.rs`）。表に無いメッセージなので、届くたびに tick が 1 回回る（`crates/wintf/src/ecs/world/tick_wake.rs`）。
- SSTP の要求を読み書きするコードは無い。`sstp-receive` が作る予定で、同 spec は brief だけである。
- 台本を再生させる入口と通知の入口は、kanade に在る（`KanadeMsg` の SSTP の分）。
- FMO の中身を読み書きする関数は `ghost-fmo` が作る。SSP の組も読めるが、使い道は作らない。

正典（ukadoc を 2026-12-23 に引いた）:

- [Direct SSTP](https://ukatech.shillest.net/ukadoc-spec/spec_sstp.html#direct): `WM_COPYDATA` を SendMessage 系の関数で送る。`dwData` は 9801、宛先は FMO の `hwnd`、`wParam` は返事を受ける自分の窓。返事も `WM_COPYDATA` で返す。
- [COMMUNICATE](https://ukatech.shillest.net/ukadoc-spec/spec_sstp.html#method_communicate): ゴースト間は COMMUNICATE/1.2。応答の Reference0 による送信は「SakuraScriptを再生し終わった時」。
- [SAORI over DirectSSTP](https://ukatech.shillest.net/ukadoc-spec/spec_saori_ex.html#directsstp): 同じ入れ物で SAORI/1.0 の要求が届きうる。

## Desired Outcome

- areka のゴーストの窓に届いた Direct SSTP が、番号で届いた SSTP と同じに扱われ、返事が送り手の窓へ返る。
- areka のゴーストと SSP のゴーストが、FMO で互いを見つけて会話を往復できる。
- 送り手が止まっていても、areka の描画と入力は止まらない。

## Approach

提案（未決）:

- 要求の読み書きとメソッドの扱いは `sstp-receive` の物を使い、この spec は `WM_COPYDATA` の入れ物・窓から席を引くこと・返事の送りだけを足す。
- 宛先の本体側名が areka の席に無いときに限り、FMO のよその組を引いて COMMUNICATE を送る。
- 返事を待つ送りは UI スレッドの外で、上限つきで行う。

採らなかった案: `ghost-fmo` で引き受ける。クローディアから areka のゴーストへ話しかける分まで `sstp-receive` を待つことになり、待たずに作れば SSTP の読み手が 2 つになる。

## Scope

- **In**: ゴーストの窓への `WM_COPYDATA`（`dwData` = 9801）で届く SSTP の受け取りと返事。SSP のゴーストへの COMMUNICATE の送信と、その返事の扱い。よそから来た値の検査。決定論のテスト。SSP と組み合わせた実機の確かめ。網羅台帳の Direct SSTP の行。
- **Out**: SSTP の要求の読み書き・SEND・NOTIFY（`sstp-receive`）。FMO を書くことと `hwnd` の通知（`ghost-fmo`）。

## Boundary Candidates

- 入れ物の読み書き（純粋な関数）。
- 窓の受け口と、返事の送り。
- 相手のベースウェアのゴーストを引く所と、COMMUNICATE の送信。

## Upstream / Downstream

- **Upstream**: `sstp-receive` の実装。`ghost-fmo` の実装。COMMUNICATE の受け取りの持ち主＝**まだ居ない**（`sstp-receive` の brief が、仮の名前 `sstp-receive-methods` で分ける案を書いている）。会話の分は、この持ち主が決まるまで始められない。
- **Downstream**: `property-ipc-transport`（SHIORI からのプロパティの同期読み。EXECUTE の `GetProperty`／`SetProperty` が Direct SSTP で届く形になる見込み）。

## Existing Spec Touchpoints

- **Extends**: `ghost-communicate`（宛先を引く所に、よそのベースウェアの分を足す）。
- **Adjacent**: `sakura-time-critical`・`surface-restore-event`（受け手の断り方）。

## Constraints

- 規模の見立て: 9〜11 タスク（受け口 5〜7・SSP のゴーストへの送信 3〜4）。要件の段で測り直す。
- 同じ PC のどのアプリからも届く。長さと形を確かめてから読む。
- 窓が残ったまま UI スレッドが SHIORI を待つ間（OS のセッションの終了）に、その SHIORI が自分の窓へ送ると互いに待つ。`ghost-fmo` の設計の扱いを引き継ぐ。

## SSP で測ること

1. SSP のゴーストが、FMO に在る別のベースウェアのゴーストを相手に選んだとき、何をどの窓へ送るか（要求の全文）。
2. SSP が Direct SSTP に返す返事の全文と、返すまでの待ち。返事が無い相手をどう扱うか。
3. COMMUNICATE への返事の台本に宛先が在るとき、会話がどう続くか。
4. Direct SSTP で届いた要求の `SecurityLevel` の扱い。

## 要件の段で決めること（議題の候補）

1. COMMUNICATE の受け取りを、この spec で持つか、`sstp-receive` の分割した側に任せるか。
2. SSP のゴーストと areka のゴーストの本体側名が同じとき、どちらへ送るか。
3. プロパティの EXECUTE（`GetProperty`・`SetProperty`）と、SAORI over DirectSSTP をここで受けるか。
4. `WM_COPYDATA` が届くたびに tick が回るのを止めるか。
5. 相手が答えないときの上限の長さ。

## 申し送り（script-impact-tiers より）

- 影響の大きいタグの記録（`areka::impact`）は、送り手を `TalkSender`（`crates/areka-talk/src/meta.rs`）から決める。`TalkSender::Tool` は `mcp:<道具名>` と書くので、SSTP の台本に使い回すと MCP と書かれる。
- SSTP の送り手は `TalkSender` の新しい種類にし、`ImpactCaller::of_talk`（`crates/areka-runtime/src/script_impact.rs`）と `doc/impact-tiers.md` の呼び名の表に足す。新しい種類を足すと、`of_talk` の `match` でコンパイルが止まるので忘れない。
