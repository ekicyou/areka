# 設計の検証: taskbar-button

- 対象: `design.md`（2026-12-11 の生成）・`requirements.md`（承認済み）・`research.md`・`brief.md`
- やり方: `kiro-validate-design` の手順（分析 → 重大な指摘 → 良い点 → GO／NO-GO）。対話なしで判定まで行った。
- 基準のコード: ブランチ `claude/kiro-start-taskbar-button-128ce6`（`97576d570`）

## 設計の検証のまとめ

wintf の宣言の窓を 1 枚足し、閉鎖要求を今の「すべて終了」の判定へ渡す設計は、既存の口（`OnCloseRequest`・`OnSessionEnd`・`quit_app` の標的が `GhostWindowMarker` だけ・`run()` の復帰で登録表ごと `DestroyWindow`）にそのまま乗っており、新しい窓の手続きも依存も足さない。設計が根拠にしたコードの事実は、下の「確かめた事実」のとおり全部合っていた。残る弱さは、見えない窓が前面を取る場面（起動の直後と左クリックの後）の決め方が「見込み」のままになっていることと、要件 5.5 の複数の席での読みの 2 点で、どちらも設計討議で決めれば実装へ進める。

## 確かめた事実（コードと照合）

| 設計の主張 | 照合の結果 |
| --- | --- |
| wintf は `create_windows` で作り `ShowWindow(SW_SHOW)` で出す・`compute_ex_style` が `WS_EX_NOREDIRECTIONBITMAP` を足し `WS_EX_LAYERED` だけを落とす | 合う（`crates/wintf/src/runtime/window_factory.rs` の `compute_ex_style`・`create_window`）。`WS_EX_APPWINDOW` は作る時点の拡張スタイルにそのまま渡る。スタイルは作った後に `SetWindowLongPtrW(GWL_STYLE)`＋`SWP_FRAMECHANGED` で入るが、`SW_SHOW` の前なのでボタンの登録の時点では目的のスタイルになっている |
| 0×0 の窓は大きさをレイアウトに上書きされない・描画の面を作らない | 合う。`window_pos_sync_system` は幅か高さが 0 以下で飛ばす（`window_pos_systems.rs`）。`BoxStyle` の無い窓は taffy の木に入らない。面の大きさは `calculate_surface_size_from_global_arrangement` が 0 で `None` を返す（`graphics/systems/init.rs`） |
| `quit_app` は `GhostWindowMarker` の窓だけを消す・切替の `close_windows_for_restart` は席の窓だけ | 合う（`app_exit.rs` の `despawn_app_windows`・`despawn_seat_windows`） |
| `run()` の復帰で残った窓を登録表ごと壊す | 合う（`crates/wintf/src/runtime/mod.rs` の `run`）。以後この `info!`（`windows remained open`）は毎回の終了で出る。これを異常として数える道具・試験は無かった（完了 spec の文書だけ） |
| 1 体の「終了」も `UserAll` を送る・重なりは `refusal_all`／`close_all_duplicate` | 合う（`seat_closing.rs` の `request_close`・`request_close_all`・`refusal_all`） |
| 切替の「降ろした後・起こす前」の席は今の `request_close_all` で閉じられなくなる | 合う。`take_down` は `GhostSeats` からセッションを抜くが、`close_windows_for_restart` は `MouseWiring` を外さない（説明に「起こすたびに差し替わる」）。今の `request_close_all` は古い送り口へ送って「止まりかけ」に数え、止まりの知らせが来ないまま残る。設計の「生きた kanade の無い席は `close_unwired`」はこの穴を塞ぐ |
| その段が見えるのは待たせた切替（`hold_between`）の間だけ | 合う。`switch_to` の `take_down` → `boot_or_hold` は 1 回の World の借用の中で同期に進むので、閉鎖要求が割り込めるのは `BetweenHold` の待ちの間だけ。3 つの条件の論理積（席の表が在る・セッションが無い・予約が在る）は、ほかの道の振る舞いを変えない |
| `OsClose` で終えても次の起動は正規の終了の扱い | 合う（`session_mark.rs` の判定で `OsClose` は印を消す側） |
| `main.rs` は 700 行・`areka.txt` に `PostMessageW` は在る | 合う。呼び出し 2 行と `mod` 1 行で 703 行前後（上限 1,000 行の内） |
| `X::install` が系を足す前例 | 在る（`mcp::install` が `Input` へ系を足す）。`taskbar_button::install` が `FrameFinalize` へ系を足すのは今の型に沿う |
| ウェーブ C40 の約束 | 守っている。`crates/areka/src/menu/`・`crates/areka-reactor/`・`Cargo.toml`・`Cargo.lock`・`thread_roles.rs` は触るファイルに無い。表に無いファイル（`crates/areka-session/src/app_exit.rs`・`ghost_switch_between.rs`・`crates/areka/icon/README.md`）は、C40 のほかの 5 本の触るファイルと重ならない（roadmap.md の C40 の行と照合） |

## 重大な指摘

🔴 **重大な指摘 1**: 見えない窓が前面を取る場面の決め方が「見込み」のまま
**問題**: wintf は作った窓をどれも `ShowWindow(SW_SHOW)`（活性化つき）で出し、`create_windows` は待っている窓を問い合わせの並び（archetype の順）で作る。spawn の順で作る順は保証されないので、「ゴーストの窓より先に spawn すれば起動の直後の前面はゴーストの窓になる」は保証のない見込みである（Implementation Notes の Risks・OPEN QUESTION 5）。ボタンの左クリックの後も前面はタスクバー用の窓に移る。
**影響**: 前面がタスクバー用の窓の間、ゴーストの窓にだけ差した近道のキー（`menu::shortcut`）が届かず、Alt+F4 は「すべて終了」になる（OPEN QUESTION 7）。実機の確かめ ⑵ は「起動の直後の前面の窓も見る」と書くが、外れたときの次の手の欄はこの場面を持たない。
**提案**: 設計で決める。例: ⑴ 起動の直後はゴーストの窓が前面であることを ⑵ の合格の条件に書き、外れたときの次の手（タスクバー用の窓に HWND が付いたのをゴーストの窓より先の刻みに固定する、または wintf に活性化しないで出す小さな口を ⑵ の案 C と同じ扱いで足す）を表に足す。⑵ 左クリックの後に前面がタスクバー用の窓へ移ること自体は要件 6.2・6.4 の範囲で許すと明記し、OPEN QUESTION 7 の Alt+F4 と合わせて討議で確定する。
**対応する要件**: 1.1、3.5、6.2、6.3、6.4
**根拠**: design.md「TaskbarButton」の Implementation Notes（Risks）、Testing Strategy「実機の確かめ」⑵、Open Questions 5・7

🔴 **重大な指摘 2**: 要件 5.5 の複数の席での読みが設計と試験に無い
**問題**: 要件 5.5 は「メニューの『終了』で受け付けた後の『ウィンドウを閉じる』は重ねて受け付けない」と書く。設計の振る舞いは、席が 1 つなら送り先 0 で捨てて `close_all_duplicate`（`why="no_open_seat"`）を残すが、席が 2 つ以上でメニューの「終了」が席 A だけを閉じている最中なら、`request_close_all` は止まりかけでない席 B へ `UserAll` を送って受け付ける。試験の計画（結合テスト 2）は席 1 つの場合しか持たない。
**影響**: 振る舞いとしては「アプリを閉じたい」という操作に合っていて正しいが、要件の字面（重ねて受け付けない）とずれたまま実装に入ると、レビューで要件違反と読まれるか、逆に席 B を残す実装に寄せられる恐れがある。
**提案**: 討議で「メニューの『終了』（1 体）の後の『ウィンドウを閉じる』は、まだ閉じていない席へ『すべて終了』を送る」を確定し、要件 5.5 の文を「同じ席へ重ねて送らない」の読みに直すか、設計の決定として残す。結合テストに席 2 つの場合（席 A は `User` のまま 1 通・席 B へ `UserAll` 1 通・席 A へ重ねて送らない）を足す。
**対応する要件**: 5.1、5.5、8.2
**根拠**: design.md「閉鎖要求から終了まで」、「CloseAllGaps」、Testing Strategy の結合テスト 2

## 設計の良い点

- **既存の口だけで閉じる道が揃う**: 閉鎖要求・セッションの終了・窓の寿命・UI スレッドの World への入り口を wintf の宣言の窓の既存の部品で受け、受け手は `areka-session` の公開の関数 1 つ、判定は今の `request_close_all` に任せている。新しい終了の出所も新しい窓の手続きも足さず、後続の `taskbar-thumbnail` が同じ印で同じ窓を引ける形も残している。
- **調べで見つけた穴を根本で塞いでいる**: 「降ろした後・起こす前」の席が古い送り口のせいで閉じられなくなる穴を、コードの順序（同期の切替と `hold_between` の待ち）から段を特定し、3 つの条件の論理積で他の道を変えずに `close_unwired` へ回し、閉じた後の起こしを門で止めている。切替の段ごとの表で、別れの台詞の有無と終わりの出所まで要件 4 に対応づけている。

## 最終の判定

**判定: GO**

**理由**: 設計が依る wintf と `areka-session` の事実は全部コードと合い、要件 1〜8 はどれも部品と試験に対応している。ウェーブの約束も守っている。重大な指摘 2 件は、どちらも設計の骨格を変えずに設計討議の決めと表・試験の追記で閉じられる。

**次の手順**:
1. 設計討議（`/kiro-design-discussion taskbar-button`）で、重大な指摘 1・2 と Open Questions 1〜8 を決める（1 は前面の決め方と次の手、2 は要件 5.5 の読みと試験の追加）。
2. 決めを design.md（と要るなら requirements.md）へ入れてから `/kiro-spec-tasks taskbar-button` でタスクを作る。
