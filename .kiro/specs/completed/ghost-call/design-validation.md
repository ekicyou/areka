# 設計の検証: ghost-call

- 対象: `.kiro/specs/completed/ghost-call/design.md`（要件は承認済み・設計は未承認）
- 検証日: 2026-12-06
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 良い点 → GO/NO-GO）。対話なしで実行した。設計の主張のうち土台になるものをコードで確かめた。

## まとめ

設計は既存の部品（`boot_extra_seat`・`boot_into`・`take_down_seat`・`AwaitTalkGap`・起動の根の表・`resolve_special_name`）の実際の形に正しく乗っており、要件 1〜13 の受け入れ基準はすべて追跡の表で部品と試験に結ばれている。件 1 の「起きる時点の 1 つの判定」は、席にゴーストが起きる同期の点 2 か所（`boot_into`・`boot_extra_seat`）に置く形で筋が通っている。残る大きな問題は、同じウェーブの `mcp-ssp-catch-up` と kanade のファイルが重なる点と、呼び出しの起き終わりの控えの片付けの穴の 2 つ。どちらも設計の討議で直せる。

## コードで確かめた主張

| 設計の主張 | 確かめた所 | 結果 |
|---|---|---|
| `boot_extra_seat` は由来を `BootOrigin::Plain` に固定し、二重の断りは絶対パス（`seat_of_folder`） | `areka-session/src/ghost_seat_extra.rs` 36〜116 行 | 合う |
| 席にゴーストが起きる点は `boot_into` と `boot_extra_seat` だけ（どちらも同期） | `boot_ghost_strict`／`boot_extra_strict` の呼び手は各 1 か所。`boot_into` の呼び手は `switch_to_default` と `ghost_switch_between.rs` | 合う（1 体目の `boot_first_ghost` はほかの席が無いので対象外でよい） |
| 既定が切り替え先の起動に失敗したら `fatal`、切り替え先なら `switch_to_default` | `ghost_switch_boot.rs` 15〜215 行 | 合う |
| 判定 3 か所の比べ方がばらばら（`other_seat_of`＝絶対パス・`default_elsewhere`＝`seat_current` のフォルダ名） | `ghost_switch_entry.rs` 337 行・`seat_closing.rs` 391 行 | 合う |
| 切り替え先の二重で既定へ戻ったとき、名簿は迎え入れ（既定）の定常で直る | `ghost_switch_notice.rs` 261〜263 行（`replace` → `running`） | 合う（名簿に同じゴーストが 2 行残る心配は無い） |
| `KanadeNotice::Steady` は basewareversion の完了で出る・起動の台詞は `ActiveTalk{origin:"boot"}` で追跡 | `areka-kanade/src/schedule/boot.rs` 255〜325 行 | 合う |
| 台詞の切れ目の見張りは kanade ごとに 1 つ・新しい依頼が置き換える | `schedule/talk_gap.rs` 18〜50 行 | 合う |
| `TalkGap::Reached` の照合の腕は `frame/switch.rs` と `reload.rs`（`{ .. }`） | grep | 合う |
| `random`／`sequential` を、絞った目録と `current: None` で `resolve_special_name` に渡せば要件 3.3〜3.5 になる | `areka-runtime/src/special_name.rs` 67〜110 行 | 合う |

## 重大な指摘

🔴 **重大な指摘 1**: kanade で同じウェーブの `mcp-ssp-catch-up` とファイルが重なり、しかも一部は避けられる

**問題**: 設計は kanade の `msg.rs`（`KanadeStopped.last_script`）・`actor.rs`・`actor_stop.rs`・`schedule/mod.rs`・`schedule/types.rs`・`schedule/talk_gap.rs` に触る。roadmap の C35 の約束では、このうち `msg.rs`・`actor.rs`・`schedule/` のキューの持ち主は `mcp-ssp-catch-up` の持ち場で、本 spec は触らないと決めている。さらに、新しい型 `CalledBy` は kanade の `lib.rs` の `pub use change::{…}` に足さないと外から使えない。この `lib.rs` も約束で触らないファイルなのに、設計の変更ファイルの一覧にも未決の点 1 にも載っていない。

**影響**: 並走の 2 本が同じ行の近くを書き換えるので、着地の順の取り合いと競合が起きる。`KanadeStopped` の欄を足すと、構造体を書いている約 25 か所（試験を含む）も一緒に動く。

**直し方**: 重なりを次の 2 つで減らし、残りだけ相手のセッションと着地の順を決めて設計に書く。
- `CalledBy` を作らず、欄が同じ（`sakura_name`・`script`・`name`・`dir`）既存の `ChangedFrom` を `BootOrigin::Called(ChangedFrom)` に使い回す。`lib.rs` に触らずに済み、新しい型も要らない。
- 最後の台本は `KanadeStopped` に載せず、運行表が `StopSelf` の前に `Action::Notice(KanadeNotice::…{script})` を出す形にする。`actor.rs` の `Action::Notice(notice) => send_notice(stop_sink, notice)` と、`StopSelf` の `notify_stop(stop_sink, …)` は同じ mpsc の線を使うので、届く順は線の上で決まる。D6 が退けた理由（「2 通の順に頼る」）はこの線では当たらない。これで `msg.rs`・`actor.rs`・`actor_stop.rs` に触らずに済み、構造体を書く約 25 か所も動かない。
- 残る `schedule/mod.rs`（2 行）・`types.rs`（1 欄）・`talk_gap.rs`・新しい `talk_record.rs` は、`mcp-ssp-catch-up` の「キューの持ち主」と重なるかを相手のセッションに確かめ、触る行と着地の順を設計に書く。

**追跡**: Boundary Context の Adjacent expectations（ウェーブ C35 の約束・要件討議の決め 12）、要件 5.1・7.1
**根拠**: design.md「File Structure Plan」の Modified Files（kanade の行）、「Key Design Decisions」D6・D7、「Open Questions / Risks」1

🔴 **重大な指摘 2**: 呼び出しの起き終わりの控え `ArrivalPending::Called` が、切り替えで記録なしに上書きされる

**問題**: 控えは 1 席に 1 つ（`GhostSeatMap<ArrivalPending>`）で、`switch_to` が `ArrivalPending::Changed` を置く。呼ばれた席が起動の台詞を終える前に切り替わると、`Called` は何の記録も無く消える。たとえば、利用者が呼ばれたゴーストのメニューから切り替える場合や、`OnGhostCalled` の台本が `\![change,ghost]` を含む場合がこれに当たる。このとき kanade は切替の保留を見て `BootTalkEnded` を出さず、後から起きた別のゴーストの `BootTalkEnded` が `Changed` として扱われる。その結果、呼んだ側に `OnGhostCallComplete` が届かず、`ghost_call_failed` の記録も残らない。周りのゴーストは、`OnOtherGhostBooted` を一度も受けていないゴーストについて `OnOtherGhostChanged` を受ける。いっぽう `recipients` は呼び出しの起動の途中の席を受け手から外しているので、送らない側の決めとも食い違う。

**影響**: 要件 9.6・13.2 の「記録の無い失敗の道を作らない」に反する道が 1 本残る。6.4 の「呼べなかった」の扱いからも外れる。

**直し方**: 次のどちらかを設計に書き、`seat_arrival_tests` に組み合わせを 1 本足す。
- 推奨: `ArrivalPending::Called` を持つ席への切り替えの受け付けを、先回りの断りとして断る。`CallerUnavailable` と同じ形の `ghost_switch_refused{reason: call_booting}` にする。
- もう 1 つの形: `switch_to` で `Called` を上書きするときに `warn!(ghost_call_failed{reason: switched_before_boot_talk_end})` を残し、6.4 と同じく `OnGhostCallComplete` と `OnOtherGhostBooted` を送らない扱いにする。

**追跡**: 要件 6.4・6.6・8.1・9.6・13.2
**根拠**: design.md「SeatArrival」の State Management と「止まり・席の忘れで控えが残っていたら」、「SwitchBoot」の `switch_to` の行、「OtherGhostNotice」の `recipients`

## 軽微な指摘（討議でまとめて直せばよいもの）

- `take_down_seat` の `OnOtherGhostClosed` の Ref1 の決めに `StopHow::Unwired`（kanade と結線していない席の Alt+F4・`close_unwired`）が無い。空にすると書けば足りる。
- `seat_running` の前提は「フォルダ名」だが、`boot_into` の `GhostDecision.folder` は `Option<String>`。`None` のときの扱い（`running_folder` で引く）を書いておくとよい。
- 背景で降ろしている途中の席（`SeatReaper`）は、セッションを持たないので「動いていない」と数えられる。降ろしの終わりを待たずに同じゴーストを呼べる。SHIORI の unload は `Stopped` の前に済んでいるので実害は小さいが、§8 の件 1 の行に「降ろし中は動いていない扱い」と書いておくとよい。
- `resolve_special_name` の `UnresolvedReason` の文言は「切替を無視する」なので、呼び出しの記録に使うと文が合わない。記録の `event` を呼び出し側の綴り（`ghost_call_unknown`）にしているので実害は無いが、`reason` の綴りだけ使うことを設計に書いておくとよい。

## 良い点

- **件 1 の保証の置き場所が正しい**: 二重起動の判定を `seat_running` の 1 関数にまとめ、席にゴーストが起きる同期の 2 点の先頭（窓・名簿・SHIORI の前）に置いた。受け付けの時点の確かめは、同じ関数を使う先回りの断りに格下げしている。`hold_between` や写しの待ちで起動がずれても、確かめは実際に起こす時点で走る。比べ方を絶対パスからフォルダ名に変える理由（写しと元の置き場でずれる）も、コードの事実に合っている。
- **既存の型をそのまま使い回している**: `OnGhostCalled` は起動の根の表に 1 行足すだけで、204 → `OnBoot` と初回の `OnFirstBoot` 優先は既存の腕がそのまま効く（§8 の前例どおり）。`OnGhostCalling` は `OnShellChanging` と同じ印つきの `AwaitTalkGap` に乗せる。呼び出しの控えは `SwitchStage` を広げずに別の控えに分けたので、`end_switch` と読み直しの約束を汚さない。イベントを投げ台本を再生する仕組みを壊していない。

## 最終判断

**判断: GO**

**理由**: 土台の主張はコードと合っており、要件はすべて追跡されている。指摘 2 つはどちらも設計の局所の書き足しで直せ、構成を変える必要は無い。指摘 1 は、2 つの使い回しで約束の外のファイルの多くが消え、残りは相手のセッションとの順決めだけになる。

**次の手順**:
1. 設計の討議（`kiro-design-discussion`）で指摘 1・2 と、設計の未決の点 1〜11 を議題にする。指摘 1 は未決の点 1 と合わせて 1 つの議題にする。
2. 指摘 1 の残りのファイルについて、`mcp-ssp-catch-up` のセッションと触る行と着地の順を合わせ、結果を設計の Boundary Commitments に書く。
3. 直した設計を承認してから `/kiro-spec-tasks ghost-call` に進む。
