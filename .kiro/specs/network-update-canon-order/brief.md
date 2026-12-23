# Brief: network-update-canon-order

> 2026-09-30 起票（`/kiro-discovery`・`areka-P0-network-update` の完了時の棚卸）。段は **α 後**（開発者指示「ネットワーク更新イベント関係で最新資料が入手できた。本仕様に関しては α 後の対応とし、実装完了時の申し送りのみ」）。

## Problem

ゴーストの作者は、ネットワーク更新の間にゴーストへ届くイベントの順と間合いを前提に台詞を書く（「ダウンロードします」「照合します」「更新したで！」）。完了した `areka-P0-network-update` は、当時の正典（各イベントの定義だけ）と開発者の確定（2026-09-30）で流れを決めた。その後、正典 ukadoc に**イベントの発生順序**が明文化された（コミット https://github.com/ukatech/ukadoc/commit/1ea881a40f9a99821c92b69ded742986de0755b0 ・`manual/list_shiori_event.html#caption_updateorder`）。areka の流れはこれと 5 点で食い違い、SSP 向けに書かれた辞書では台詞が途中で切られる・取り直しが効かない・総括が期待と違う形で届く。

## Current State

`areka-P0-network-update`（完了）の実装（正本はその spec の tasks.md の Implementation Notes の末尾と `doc/COMPAT_ARCHITECTURE.md` §8）:

- 手続き `crates/areka/src/update/procedure.rs`（`run_order`・`run_target`）がエンジン `areka_update::run` を 1 周回し、進捗をイベントへ写して送る。台詞の再生は待たない（kanade が単一 slot で置き換える）
- ゴーストの成功の `OnUpdateComplete` と総括は「後送りの列」に入り、何か変わっていれば読み直し（同じゴーストへの知らせなしの切替）の後、新しいゴーストの起動の知らせ（kanade `BootOrigin::Updated`）と切替の終わりに送る。シェル・バルーンの `OnUpdateOther*` は読み直しの前に古いゴーストへ送る
- 総括は入口が `Current` なら `OnUpdateResult`、`Other` なら `OnUpdateResultEx` の片方だけ
- エンジンは MD5 が合わなければその場で失敗（取り直さない）
- 自動更新（理由 `auto`）は無い（入口は `manual`・`script` だけ）

正典の発生順序との差（5 つ）:

1. MD5 が合わなければ同じファイルを `OnUpdate.OnDownloadBegin` から取り直し、上限を超えたら `OnUpdateFailure(md5 miss)`
2. `OnUpdateReady`・各ファイルの処理の後・置き換えの前に、それまでのイベントの台詞の再生が終わるまで待ってから次へ進む（台詞を返すと更新はその再生が終わるまで進まない）
3. 対象ごとに一連のイベントが揃う（シェル・バルーンもそれぞれの読み直しの後に `OnUpdateOtherComplete`）。まとめて更新するときの順はゴースト → シェル → バルーン（→ 推奨バルーン）
4. 総括は全ての更新の後に 1 回 `OnUpdateResultEx`、それが台本を返さなかったときに限り続けて `OnUpdateResult`
5. 自動更新（理由 `auto`）では `OnUpdateBegin` は更新ファイルの有無が分かった時点（`OnUpdateReady` の直前）。更新なし・確認前の失敗ではイベント 0

## Desired Outcome

- 正典の発生順序どおりの順・間合いでイベントが届く（1〜4。5 は自動更新を持つかの裁定しだい）
- 既知の制限「`OnUpdateResult` が `OnUpdateComplete` の台詞の終わりを待たない」が解ける（2 と同根）
- `doc/COMPAT_ARCHITECTURE.md` §8 の該当行と網羅台帳の備考が新しい流れに揃う

## Approach

要件の段で決める（候補）:

- **kanade に「今の台詞が終わってから次へ」の口を足す**（2 と既知の制限の根）。形は `pending_change` と同じ「控え 1 枠」か、送出の側で台詞の終わりの知らせ（新しい `KanadeNotice`）を受けて背景スレッドを進めるか。記憶 areka-host32-is-bolt-on-no-special-casing-in-kanade（kanade の改変は疎結合化の方向でのみ）と、完了 `kanade` の運行表を崩さないことが制約
- **エンジン `areka-update` の MD5 の取り直し**（1）。取り直しの上限と、取り直しのたびに進捗 `Progress` をどう出すか（`OnUpdate.OnDownloadBegin` を同じファイルで再び出す）
- **対象ごとの読み直し**（3）。シェル・バルーンの読み直しの口（完了 or 進行中の `shell-balloon-switch` の入口）を使うか、最後に 1 回の読み直しのまま `OnUpdateOtherComplete` だけを後送りにするか
- **総括の 2 段送り**（4）。`OnUpdateResultEx` の返事を見てから `OnUpdateResult` を送る（`RaiseOutcome` の返事を待つ）

## Scope

- **In**: 上の差 1〜4 を正典どおりにすること・そのための kanade の口・エンジンの取り直し・`network-update` の手続きと窓口の順の組み替え・テストの書き換え（消さない）・COMPAT §8 と台帳の備考・実機（emo2 の配布サイトで差分を置いて 1 周）
- **Out**: 自動更新そのもの（差 5 は自動更新を足す spec が持つ。本仕様で足すかは要件で決める）・更新オプション（`checkonly` など・`OnUpdateCheck*`）・`other_homeurl_override`・推奨バルーンの更新（持つかは要件で決める）

## Boundary Candidates

- kanade の「台詞の後に進む／送る」口（運行表への追加・背景スレッドへの知らせ）
- エンジンの MD5 の取り直し（`crates/areka-update`）
- 手続き・窓口の順の組み替え（`crates/areka/src/update/`）

## Out of Boundary

- 切替の入口の判定・`switch_to_default`（完了 `ghost-shell-balloon-switch`）
- インストールの手続き（`install/`）
- 網羅台帳の生成器

## Upstream / Downstream

- **Upstream**: 完了 `areka-P0-network-update`・完了 `areka-P0-update-engine`・完了 `areka-P0-kanade`・`shell-balloon-switch`（シェル・バルーンの読み直しの口を使うなら）
- **Downstream**: 自動更新を足す spec（未起票）・`mcp-kanade-tools`（台詞の終わりの知らせを使える）

## Existing Spec Touchpoints

- **Extends**: 完了 `areka-P0-network-update`（流れ）・完了 `areka-P0-update-engine`（取り直し）
- **Adjacent**: `shell-balloon-switch`（切替の入口・シェル・バルーンの読み直し）・`coverage-roadmap-refresh`（台帳の数）

## Constraints

- 意味論は ukadoc から輸入する（SSP の実測で合わせない・記憶 no-ssp-measurement-import-semantics-from-ukadoc）。根拠は上のコミットの `caption_updateorder` 節
- 1 フレーム遅らせる解は取らない（記憶 no-frame-delay-fixes-change-the-state-shape）
- 決定論のテストで順を固定する（完了 `network-update` の `worker_path_tests.rs`・`desk_reload_tests.rs` の形を引き継ぐ）
- 規模の見立て: M（10〜15 タスク）。Fable で要件定義（kanade の口の形・読み直しの単位の裁定がある）


---

## 2026-10-02 棚卸⑳の再測定（main `03e8d7d6`・α 完成宣言の後）

- 優先度 中。規模 M（10〜15 タスク）。brief は新しく、記述はすべて実物と一致（MD5 が合わなければすぐ失敗・理由は `manual` と `script` だけ・総括はどちらか片方）。前提はすべて完了（`shell-balloon-switch` も完了済み＝本文の「完了 or 進行中」は完了）。
- **設計の前に見る物**: `KanadeMsg::AwaitTalkGap`（台詞の切れ目の口・`areka-kanade/src/msg.rs`）が「前の台詞の終わりを待つ」に使えるかもしれない。新しい口を作る前に確かめる。
- **本 spec が持たない物（引受先なし＝roadmap の覚え書き）**: 更新のオプション（`checkonly` など）と `OnUpdateCheck*` の 4 語・`other_homeurl_override`。
- **触るファイル**: kanade の `schedule/steady.rs`・`crates/areka/src/emo2_boot/{ghost_switch.rs 891, mod.rs 878, update_cue.rs}`・`crates/areka/src/ghost_session.rs`・`crates/areka/src/update/`。`emo2_boot` を触る spec とは同時に走らせない。


---

## 2026-10-04 棚卸㉑の再測定（main `634032f6`・C2 の着地の後）

- 規模: M（10〜14 タスク）。切る: なし。
- 前提の状態: すべて着地済み（`network-update`・`update-engine`・`kanade`・`shell-balloon-switch`）。`translate-pipeline` も着地＝更新のイベントの返事の台本も `OnTranslate` を通る（テストの期待に載る）。
- 崩れた前提／古くなった位置:
  - **kanade に新しい口は要らない見込み**。`KanadeMsg::AwaitTalkGap { raise: Some(GapRaise{…}), reply }` は「許可の表にあるイベントを送り、その返事の台詞が終わるまで待って 1 回返す」汎用の口で（`schedule/talk_gap.rs` の `begin`・名前の検査は `events::allowed_static` だけ）、差 2（台詞の再生が終わるまで待つ）にそのまま使える。結果 `TalkGap::Reached{ marked: Some(MarkedEnd::NoTalk) }` が「台本を返さなかった」を表す＝差 4（`OnUpdateResultEx` が台本を返さなかったときだけ `OnUpdateResult`）も同じ口か、`RaiseEvent` の返事 `RaiseOutcome::{Script, NoReply}` で書ける。`change.rs` の `GapRaise` の説明の「本仕様では `OnShellChanging` だけ」は使い手の話で、型の制約ではない。
  - よって本 spec は「kanade の進行」の列（`schedule/*`・`msg.rs`）から外せる見込み（設計で確かめる・確かめたら roadmap の列から外す）。待つ間に台詞がマウスの返事などで置き換わったときの結果（`MarkedEnd::Replaced`）をどう扱うか（置き換わったら先へ進むか）は本 spec が決める。
  - 進行中は「定常」でないと口が `GapLeft::NotSteady` を返す。読み直し（`BootOrigin::Updated`）の後は新しい kanade になる＝読み直しをまたいで待つ順は今の「後送りの列」で持つ。
- 触るファイル（並走の照合用）:
  - `crates/areka/src/update/{procedure.rs 383, worker.rs 263, desk.rs}` と兄弟のテスト（`worker_path_tests.rs`・`desk_reload_tests.rs` を書き換え）
  - `crates/areka/src/emo2_boot/update_cue.rs`（217）・`crates/areka/src/ghost_session.rs`（873）
  - 対象ごとの読み直しをするなら `crates/areka/src/emo2_boot/shell_balloon_switch.rs`（442）・`emo2_boot/ghost_switch.rs`（891）
  - `crates/areka-update/src/{lib.rs 393, error.rs}`（MD5 の取り直し・`run` の中の `md5::md5_hex` の比較）
  - `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/shiori.toml` の備考
  - kanade は触らない見込み（触るなら `schedule/talk_gap.rs`）
- 議題（答えで作業が変わるものだけ）: 前回までのまま（対象ごとの読み直しの単位・自動更新〔差 5〕を本 spec で持つか）。新しく足すものは無い。
- 見つけた穴: なし。並走の照合: `emo2_boot/{ghost_switch, shell_balloon_switch}.rs`・`ghost_session.rs` を触る spec（`makoto-dll-host` の ⒝・`mcp-reload`・`mcp-tool-entrances` の後続）と同時に走らせない。kanade を触らずに済めば、kanade の列の spec（`mouse-drag-events`・`balloon-lifecycle-events`・`property-query-channels`）とは並べられる。


## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: M（10〜14 タスク）。切る: なし。
- 前提の状態: **今すぐ着手できる**（前提の spec はすべて完了）。C5 の候補の席で、並べる相手との照合だけが要る。
- 崩れた前提／古くなった位置:
  - C3 で本 spec の触るファイルに入った変更は 0: `crates/areka/src/update/`（`procedure.rs` 383・`worker.rs` 263・`desk.rs` 703）・`emo2_boot/update_cue.rs`（217）・`ghost_session.rs`（873）・`emo2_boot/shell_balloon_switch.rs`（442）・`ghost_switch.rs`（891）・`crates/areka-update/src/lib.rs`（393）。kanade の `schedule/talk_gap.rs`（261）も 0 行＝棚卸㉑の「`AwaitTalkGap` で足りる見込み」はそのまま。
  - kanade は `mouse-drag-events` で `msg.rs`・`schedule/{events, steady, mod}.rs`・`lib.rs` が少し変わった（ドラッグの 2 イベント）。本 spec は kanade を触らない見込みなので影響なし。`steady.rs` は 947 行・`schedule/mod.rs` は 938 行＝もし kanade に手を入れるなら新しいファイルへ。
  - `crates/areka/src/update/desk.rs` は 703 行。手続きの順を組み替えて伸ばすなら、1,000 行の上限を見ながら兄弟のファイルへ出す。
- 触るファイル（並走の照合用）: 棚卸㉑のまま＝`crates/areka/src/update/{procedure.rs, worker.rs, desk.rs}` と兄弟のテスト・`emo2_boot/update_cue.rs`・`ghost_session.rs`・（対象ごとに読み直すなら）`emo2_boot/{shell_balloon_switch, ghost_switch}.rs`・`crates/areka-update/src/{lib.rs, error.rs}`・`doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/shiori.toml` の備考。
- 共有しうる相手: `update-check-options`（同じ `update/`・`update_cue.rs`＝本 spec の後に直列）・`shell-companion-balloon`（`shell_balloon_switch.rs`・`ghost_switch.rs`・`ghost_session.rs`）・`mcp-reload`（`ghost_session.rs`）・`coverage-roadmap-refresh`（台帳の `shiori.toml`）。
- 議題（答えで作業が変わるものだけ）: 前回までのまま（対象ごとの読み直しの単位・自動更新〔差 5〕を本 spec で持つか）。
- 見つけた穴: なし。


## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- 前提の変化: 前提はすべて完了のまま＝今すぐ着手できる。10-05 の後に触るファイルへ入った変更は、テスト 2 本の待ち方（`crates/areka/src/update/desk_reload_tests.rs`・`worker_path_tests.rs`＝`ghost-session-test-load-flake`）だけ。
  - 「前の台詞の終わりを待つ口」`KanadeMsg::AwaitTalkGap` は今も使える（`crates/areka-kanade/src/schedule/talk_gap.rs` は 2 行だけ変わった。結果の `MarkedEnd::NoTalk`・`Replaced` もそのまま）＝kanade に触らない見込みは変わらない。
  - `crates/areka/src/emo2_boot/ghost_switch.rs` は `ghost-standard-balloon` で 902 行になった。更新の窓口を呼ぶ 3 か所（切替の終わりの `on_switch_end` が 2 つ・定常の到達の `on_steady` が 1 つ）はここに在る。
  - エンジン（`crates/areka-update/src/lib.rs`）は今も、MD5 が合わなければその場で失敗する（取り直さない）。
- 触るファイル:
  - 必ず: `crates/areka/src/update/{procedure.rs 383, worker.rs 263, desk.rs 703, mod.rs, refs.rs}` と兄弟のテスト・`crates/areka-update/src/{lib.rs 393, error.rs}`・`doc/COMPAT_ARCHITECTURE.md` §8・台帳 `shiori.toml` の備考。
  - 対象ごとに読み直す場合だけ: `emo2_boot/ghost_switch.rs`・`emo2_boot/shell_balloon_switch.rs`。
  - 外せる見込み: `emo2_boot/update_cue.rs`（台本の受け口。順の組み替えでは変えるものが無い）・`ghost_session.rs`（更新の窓口の登記の 1 行だけ）。
- 規模: 10〜14 タスク。
- 先に要るもの: 働きの上では無し（今すぐ着手できる）。ファイルの重なりは次のとおり。
  - 重なる: `update-check-options`（後ろに直列）・`baseware-root-list`・`ghost-inner-balloon`（`update/desk.rs`）。
  - 対象ごとに読み直す場合だけ重なる: `shell-companion-balloon`・`mcp-reload`（`ghost_switch.rs`・`shell_balloon_switch.rs`）。
  - 0: `balloon-canon-residue`・`emily-ghost-verification`。
- 優先度の区分: C（ukadoc の発生順序の拾い残し。出どころの開発者の指示は「α 後の対応とし、申し送りのみ」）。
- 要件定義のモデル: Fable（台詞の終わりを待つ・読み直しをまたぐ順＝時間と並行の話）。
- 分割の案: なし。
- 見つけた穴・古くなった記述: 棚卸㉑・㉒の触るファイルの `update_cue.rs`・`ghost_session.rs` は、上のとおり外せる見込み。

## 2026-10-18 棚卸㉗の申し送り（main 2d86dbff）

- 件を 1 つ足す（持ち主が居なかった残り物・完了 `user-data-root` の tasks.md の Implementation Notes 4.4「影響小・未対応」）: ネットワーク更新で、同梱のバルーンの写しが更新の順の決め手（`run_order`）より先に走る（`crates/areka/src/update/procedure.rs`）。資源の問い合わせで更新が取り消されても、`homeurl` を持つバルーンだけは写されてしまう。同じファイルの順の話なので、この spec の順を正典どおりに並べ直すときに一緒に直す。
- 版は今のまま（いつか）。棚卸㉗の v0.1.0 の組み直しの対象ではない。

## 2026-10-22 棚卸㉘の申し送り（main 52b014de）

- 件を 1 つ足す（持ち主が居なかった残り物・完了 `mcp-reload` の research.md の 3 節 7「既存の小さな穴」）: ネットワーク更新の窓口（`crates/areka/src/update/desk.rs`）の読み直しで、後送りの列が空だと起こすイベントが無いまま（`boot_event: None`）切り替えの由来に落ち、`OnGhostChanged` を送ってしまう。ふだんは列に `OnUpdateComplete` が入るので表に出ない。同じファイルの順の話なので、この spec の順を正典どおりに並べ直すときに一緒に直す。
- 版は今のまま（いつか）。

## 申し送り（freeshell-install より）

- **件を 1 つ足す（実機で見つけた・`main` にもある）**: ネットワーク更新の読み直しは `OnBoot` を送らず、`OnUpdateResult`（か `OnUpdateComplete`）だけを送る（`network-update` の要件 5.5）。その知らせに返事をしないゴーストは、更新の後に姿が出ないまま動き続ける。窓に押せる点が無いので、メニューも開けない。最上位のシェルとゴーストの中のシェルが更新の対象に入ると、この読み直しが起きる場面が増える。
- **見直しが要る論点**: 返事が無かったときに姿を出す手段（別のイベントを続けて送る・更新の前に出ていた面を出す など）。上の差 3・4 の、読み直しの後に送るイベントの順と一緒に決める。
- **変わった事実**: 更新の対象に最上位のシェルが加わった。書いた直後と、失敗して元へ戻せなかったときに `UpdatePorts::shell_changed` が呼ばれ、同じシェルを使うほかのゴーストを記録する。
- **参照先**: `completed/freeshell-install/` の `real-machine.md` と `tasks.md` の Implementation Notes。

## 決め: 推奨バルーンも更新の対象にする（開発者）

- `recommended.balloon`・`recommended.balloon.path` を読むのは `shell-companion-balloon`。この 2 つの指定を、紐づくバルーンの決め方（`declared_balloon`）の先頭に置く。
- この spec が後に着地するなら、要件 6.4・決めの表の 18・設計の「`recommended.*` を読まない」を、読む形に直してから実装する。先に着地するなら今の要件のままでよく、段を足すのは `shell-companion-balloon`。
