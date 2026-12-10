# 設計の検証レポート: reactor-foundation

- 対象: `.kiro/specs/completed/reactor-foundation/design.md`（`requirements.md`・`research.md`・steering と突き合わせ）
- 進め方: 対話なし。設計の記述のうち土台になるものは、この作業木のコードと `windows-reactor` 0.101.0 の公開ソース（cargo の登録の写し）で確かめた。ビルド・実行はしていない。
- 判定: **GO（条件つき）** — 指摘 1 を design.md に反映し、指摘 2・3 を設計討議で決めてからタスク生成へ進む。

## レビューの要約

境界の分け方（描くことだけを `areka-reactor` に置き、判断の分岐を純粋な帳簿に集める）と、終了の 2 本の道への入れ方は、今のコードと食い違いなく成り立つ。上流の非公開の作りについての記述も、確かめた範囲では正しい。一方で、今ある常時テストと実機の試験が本物の reactor を起こしてしまう点を設計が見落としており、要件 11.2 がこのままでは成り立たない。ほかに、通知領域のアイコンが持ち込む「areka ごと止まる道」の残りと、要件 5 の芯になる実行時の前提が未確認のまま実装へ送られている点を、設計討議で決める必要がある。

## コードと突き合わせた結果

| 確かめた点 | 結果 | 根拠 |
| --- | --- | --- |
| 終了の 2 本の道の止める位置 | 成り立つ。どちらも「席を降ろす → 起動中の印の始末 → 背景の書き込みの待ち」の直後に 1 か所入る | `crates/areka/src/main.rs` 329 行（`closing.wait(exit_budget)`）と 332 行（`tell_at_close`）の間／`crates/areka-session/src/session_end.rs` 172 行（`closing.wait`）と 174 行の間 |
| 3 秒の予算の分け合い | 成り立つ。OS のセッションの終了の道は、降ろす待ちと背景の待ちが今も同じ `WaitBudget`（出発点と上限）を使っており、残りを渡す形で足し算にならない。残り 0 のときは待たずに 1 回確かめるだけ | `session_end.rs` 87〜172 行 |
| 起こした後の出口が 2 本だけか | 成り立つ。`app.run()` の直前で起こせば、早い戻り（起動の解決・窓の準備・`boot_first_ghost` の失敗）は全部それより前に在る | `main.rs` 153〜259 行 |
| 戻り道は主スレッドを起こすか | 成り立つ（起床の旗＋次の画面更新の刻み）。画面更新の起こしは毎回届き、`delivered()` が立てた旗（`APP`）で刻みが回る。遅れは最大で画面更新 1 周期 | `crates/wintf/src/runtime/tick_bridge.rs` の `vsync_once`・`tick_gate.rs` の `should_run`・`crates/areka/src/tick_gate_config.rs` の `wake_next_tick` |
| 主スレッドが塞がっているあいだの結果（要件 4.7） | 成り立つ。World を借りられない回は旗を読まずに残す（旗を読んで倒すのは借りられた後だけ）ので、空いた最初の刻みで `mpsc` の順に届く | `tick_bridge.rs` の `tick_one_frame_with` |
| 依存の向き（要件 6.3） | 成り立つ。`areka-actor` は `wintf` に依らず、配送の知らせは本体が結ぶ。`BodySystems` は関数の口の束で、`areka-session` は `areka-reactor` を知らないまま呼べる | `crates/areka-actor/Cargo.toml`・`delivery.rs`／`crates/areka-session/src/body_systems.rs` |
| `ActorHandle` を手放しても塞がらないか | 成り立つ。取っ手は待ち合わせを強いない（手放せば切り離し） | `crates/areka-actor/src/spawn.rs` の頭書き |
| 絵を読むのは 1 回だけか | 成り立つ。上流は登録のときに 1 回読み、Explorer の起こし直しの出し直しは持っているアイコンの取っ手を使う。登録は `create` の直後の最初の描き（`render`）で行われ、土台の窓の仕事より前 | `windows-reactor-0.101.0/src/native/notifyicon/mod.rs` の `Registration::recover_with`・`src/native/app/application.rs` 56〜95 行 |
| 上流の在否の呼び出し・`MessageBoxW`・要る版と族の名 | 設計の記述どおり | `windows-reactor-0.101.0/src/native/bootstrap.rs` |
| 上流の `unwrap` の場所 | 設計の記述どおり（登録 242 行・出し直し 311 行） | `src/native/app/application.rs` |
| 見張りの段に自動で入るか | 成り立つ。`bindings api guard` は「指示書が `crates/<package>/src/bindings.rs` へ書く crate」を拾う。`--dead-code` は今の指示書の作法のまま | `tools/bindings_api_guard.py` の `cmd_targets`・`crates/tool-bindings/src/*.txt` |
| 本番が OS の一時フォルダへ書くこと | 前例が在る（`%TEMP%\areka\download\`・落ちの報告）。開発者の決まり（実機の走りの置き場は `target\` の下だけ）は試験の話で、本番の一時ファイルは別の話と判断した。ただし試験の側の手当てが足りない（指摘 1） | `crates/areka/src/install/fetch_url.rs` 71 行・`panic_report.rs` 19 行 |
| 常時テストが本物の入口を呼ばないか | **成り立たない**（指摘 1） | `crates/areka/tests/smoke_boot_loop_exit.rs`・`crates/real-run-kit/src/launch.rs` |

## 重大な指摘（3 件）

### 指摘 1: 今ある常時テストと実機の試験が、本物の reactor を起こしてしまう

**懸念**: `reactor::desk::install` は `app.run()` の直前でいつも土台を起こす。`crates/areka/tests/smoke_boot_loop_exit.rs` は環境変数の入口を持たない常時テストで、`tools/test-all.ps1` の段 `x64 workspace tests` の中で本物の areka.exe を起こし、ゴーストの窓を開いて 500 ms で終える（2 方向・並んで走りうる）。Windows App Runtime の入った机では、この子が在否の確かめを通り、XAML のアプリケーション・土台の窓・通知領域のアイコンを作り、絵のファイルを本当の `%TEMP%` へ書く。`real-run-kit` の `child_command` は `TEMP`／`TMP` も `AREKA_REACTOR_RUNTIME` も渡していない。`real-run-kit` を使う今の実機の試験（`crates/areka/tests/` の `emo2_real_run.rs`・`ghost_call_real_run.rs`・`stay_on_top_real_run.rs`・`window_link_real_run.rs` ほかの `*_real_run.rs`）も同じになる。設計の「本物の入口を呼ぶテストを常時テストに置かない」は、今のテストの在り方では成り立たない。

**影響**: 要件 11.2（全体テストが WinUI3 の窓も部品も画面に出さない）に反する。要件 11.4 と開発者の絶対の決まり（実機の走りの一時フォルダは作業木の `target\` の下だけ）にも、今ある試験の側から反する。500 ms の終了は「起動中」の土台を止めることになり、止める旗を見るのが準備の頭だけで仕事を読むのが土台の窓が出来た後なので、XAML の起動が済むまで子の終了が延びる。常時テストに WinUI3 の起動と畳みの揺れが入り、要件 11.9（今までの全体テストを緑に保つ）を危うくする。

**提案**: `real-run-kit` の `child_command` の「窓口の既定」に、`AREKA_REACTOR_RUNTIME=absent` と、回の置き場（`target\` の下）へ向けた `TEMP`／`TMP` を足す（`AREKA_NO_ALERT=1` と同じ扱い）。`reactor_real_run.rs` の在る机の走りだけが `.env("AREKA_REACTOR_RUNTIME", "")` で既定を外す（空は「指定なし」の決まりを使う）。Modified Files に `crates/real-run-kit/src/launch.rs`・`launch_tests.rs` と `structure.md` の `real-run-kit` の節を足し、「全体テスト」の節の文を「`real-run-kit` が起こす子は、既定で土台を起こさない」に直す。

**Traceability**: 11.2・11.4・11.9・2.1

**Evidence**: design.md「本体 > `reactor::desk`」「Testing Strategy > 実機の確かめ／全体テスト」「Modified Files」

### 指摘 2: 何もしない通知領域のアイコンが、areka ごと止まる道を持ち込む。先の確かめが狭い

**懸念**: 上流はアイコンの登録を `builder.build().unwrap()`、Explorer の起こし直しの後の出し直しを `icon.native.recover().unwrap()` で呼ぶ（上の表で確かめた）。どちらも dispatcher の呼び戻しの中なので、失敗は areka のプロセスごと止める。設計の先の確かめは `FindWindowW("Shell_TrayWnd")` の在りかだけで、「通知領域の窓は在るが `Shell_NotifyIconW(NIM_ADD)` が断る」場合は通ってしまう。これはログオンの直後に Explorer が忙しいときと、Explorer の起こし直しの直後に起きうる。

**影響**: そのとき areka は終了の正規の道を通らずに止まる。席を降ろさない（SHIORI の unload と記憶の書き出しが無い）・起動中の印が残って次の起動が「前回落ちた」扱いになる。要件 3.7 は「呼び戻しの中の panic はプロセスごと止まる」ことを認めているが、reactor を areka の起動のときに起こす決めと重なると、Windows の起動に合わせて areka を起こす利用者の起動の時に当たる。この spec が今の機能（要件 8.5）に対して新しく持ち込む、一番大きい危うさである。

**提案**: 設計討議で次を決める。⑴ 準備（`notify_icon::prepare`）で、自分の束縛を使って隠した状態の登録（`NIF_STATE`＋`NIS_HIDDEN`）を試して消し、断られたら入口を呼ばずに「使えない（起こせなかった）」にする。起動の上限の内で試し直すかどうかも決める（試しと上流の登録のあいだの隙間は残る）。⑵ Explorer の起こし直しの道は areka の側から断れないので、「上流に頼る所の一覧」のその行に、止まったときに何が残るか（起動中の印・降ろされない席）を書く。⑶ 要件 10.5 の「上流へ返す事実」に、`unwrap` の 2 か所を足す。⑷ 残る危うさを受け入れるかどうかを開発者が決める。

**Traceability**: 2.13・3.7・8.5・10.3・10.5

**Evidence**: design.md「`notify_icon`」「上流に頼る所の一覧」（`Shell_NotifyIconW(NIM_ADD)` の行・呼び戻しの中の panic の行）「Error Strategy」

### 指摘 3: 要件 5 の芯になる実行時の前提が未確認のまま、戻る先を決めずに実装へ送られている

**懸念**: 「実装の段で最初に確かめる危うい所」6 件のうち 4 件は、崩れると部品の約束そのものが変わる。⑴ 前面を取らない・入力を通す・不透明度 0 の土台の窓（`WS_EX_NOACTIVATE`＋`WS_EX_TRANSPARENT`＋`WS_EX_LAYERED`）の上の `MenuFlyout` に、項目のクリックが届き、前面の窓が変わらないこと。⑵ areka と上流が `AddPackageDependency` を 1 回ずつ呼んでよいこと。⑶ `tray.ico` が `LoadImageW` で小さい寸法として読めること（読めなければ全部の機械で土台が「使えない」になる）。⑷ 今のマニフェストのままで `DesktopWindowXamlSource` が動くこと。設計の段の試し（`target\design-probe\`）は束縛の生成と `cargo check` までで、窓を出した試しは無い。崩れたときの答えは「旗の組を見直す」「絵の作りを見直す」で、どの決めへ戻るかが書かれていない。

**影響**: ⑴ が崩れて `WS_EX_NOACTIVATE` か `WS_EX_TRANSPARENT` を外すことになると、要件 5.2（入力を受け取らない）と 5.3（前面の窓を変えない）を同時に満たす形が今の設計に無くなり、設計か要件へ戻る判断が要る。その判断の場所と基準が決まっていないと、実装の中で要件に届かない形へ静かに寄る恐れがある。⑵ は在否の門の形（要件 8.1・8.3）を変える。

**提案**: design.md に「先に確かめる前提」の節を置き、4 件それぞれに、確かめ方（実機の 1 回の走りで出る記録）・通ったと言える条件・崩れたときに戻る先（設計の討議か、要件の改め）を書く。タスクの並びの先頭にこの確かめを置き、通るまで他の部品へ進まない決まりを design.md に書く。⑵ は、門を `TryCreatePackageDependency` だけにした形で在否の答えが上流と変わらないかを併せて書く。

**Traceability**: 5.2・5.3・5.5・2.11・8.1・8.3

**Evidence**: design.md「Open Questions / Risks > 実装の段で最初に確かめる危うい所」「`XamlHost`」「`MenuPart`」「`runtime_check`」

## 議論なしで直せる指摘

- **起動の上限の後に届いた `Ready`**: 状態の表は「捨てる」だけなので、reactor のスレッドと通知領域のアイコンが生きたまま、状態が「使えない」になる（要件 2.10・8.13 の「アイコンが出ている機械では土台が在る」と食い違う）。上限で「使えない」にした時点で止める仕事を送る（待たない）行を、状態の表に足す。
- **止める旗を見る場所**: 並びの ⑴ だけで見ている。⑵ 在否の確かめ・⑶ 絵の用意の後（入口を呼ぶ直前）にも見る。
- **絵の一時ファイルの始末**: 消すのが `Ready` の後だけで、準備の失敗・入口の失敗・起動の上限の道では残る。スレッドの本体の守り（`Drop`）で消す。置き場は今の本体の作法（`%TEMP%\areka\` の下）に揃える。
- **起動の上限の刻みの預け方**: `TickWaker::wake_after` は「最も早い 1 つ」しか預からず、先に来る別の期限が倒れると一緒に消える。`crates/areka/src/mcp/wait_user_response.rs` と同じく、汲む系が「起動中」のあいだ毎回預け直す。最小の消費者の待ちも同じ。
- **要件 4.12 の読み**: `DispatcherQueue` の控えは主スレッドが握って `TryEnqueue` を呼ぶ。「WinUI3 の物をスレッドの外へ出さない」の字面に対して、どのスレッドから呼んでもよい物であることを根拠として `Foundation` の節に書く。Traceability の 4.12 に確かめ方（線を渡る型が `Send` であることを型で固定する、など）を足す。
- **結果を読む系の並び（要件 4.3）**: 「`pump` の後に並べる」が文だけになっている。後に続く spec が同じ刻みで受け取れるように、並びを保証する仕組み（系の組の名）を `reactor::desk` の節に書く。
- **予算の残りが 0 のときの記録**: OS のセッションの終了の道で SHIORI が予算を使い切ると、止まらなかった場合と同じ `error!` になる。`reactor_stop_timeout` に、待った長さと「予算の残りが無かった」ことが分かる欄を足す。
- **「上流に頼る所の一覧」の漏れ**: プロセス全体の操作に、`AddPackageDependency` がプロセスのパッケージの並び（DLL の探し先）を変えることを足す。areka 自身の在否の確かめも同じ操作を行う。
- **`finish_after_run` の閉包と World**: 今の閉包は World を握っていない（席・印・名簿などを `move` で持つだけ）。`reactor::stop` をどう呼ぶか（閉包の前に `ReactorDesk` を World から取り出す、など）を「終了の口」に書く。
- **要件 8.3 の確かめの範囲**: 差し替え（`PretendAbsent`）は OS を呼ばないので、門の本物の答えと読み分けの道は実機で通らない。安全の側は「門が通らなければ入口を呼ばない」作りで守られているが、そのことと、Windows App Runtime の無い機械での走りは行っていないことを、実機の確かめの記録に明記する。`research.md` の未確認（areka.exe の取り込み表に何が載るか）を、実機の確かめの記録の項目に足す。

## 要件の対応の抜き取り

抜き取った受け入れ条件（2.2・2.4・2.6・2.7・2.9〜2.13・3.1〜3.7・4.3・4.7〜4.12・5.2〜5.5・6.3〜6.6・7.3〜7.5・7.8・8.1・8.3・8.8・8.12・9.3・11.1・11.2・11.5〜11.7）には、どれも設計の部品と確かめ方が在る。足りないのは上に挙げた 11.2（指摘 1）・4.12 の確かめ方・2.10 と起動の上限の後の `Ready` の 3 点。

要件に無い足し物は `StartFailure::NotificationAreaMissing`（通知領域の在りかの確かめ）と `StartFailure::AlreadyStarted` の 2 つで、どちらも上流の panic と XAML の `Application` がプロセスに 1 つであることへの守りとして筋が通る。`RuntimeCheck::PretendAbsent` は確かめの走りだけの値が公開の型に入る形だが、要件 11.7 が求める。余分な作り込みは見当たらない。

開発者の決め（フォークも `[patch]` も無し・メッセージボックス無し・ゴーストの台詞無し・Windows 11 以降・通知領域のアイコン 1 つで生かす・正規の終了・黙る失敗の道無し・1 フレーム遅らせる直し無し・束縛は crate ごとに非公開でコミット・winmd は取り寄せの段なしでリポジトリに置く）に反する記述は無い。

## 設計の強み

1. **判断の分岐を純粋な帳簿に集めた分け方**。reactor のスレッドを「順に実行して知らせるだけ」にし、状態・預かり・ちょうど 1 回・起動の上限・停止を `Ledger` の表 1 枚に置いたので、要件 11.1 が WinUI3 も Windows App Runtime も無しで固定でき、状態の表がそのままテストの表になる。
2. **上流の非公開の作りを一次情報で確かめて一覧にしていること**。在否の呼び出しを先に通して上流の窓を断つ形・絵を先に確かめる形は、上流のソースと突き合わせて記述どおりだった。終了の 2 本の道への入れ方も、今のコードの予算の持ち方（同じ出発点と上限を使い回す）をそのまま使っており、新しい待ちの作法を足していない。

## 最終判定

**GO（条件つき）**

- **理由**: 境界・依存の向き・終了の順・戻り道は今のコードと合っており、作り直しを要る食い違いは無い。指摘 1 は要件 11.2 に直に当たるが、`real-run-kit` の既定を足す直しで閉じる。指摘 2・3 は設計の形を保ったまま討議で決められる。
- **次の一手**:
  1. 設計討議（`/kiro-design-discussion reactor-foundation`）で、指摘 2・3 と design.md の Open Questions（特に 1〜4・7・8）を決める。
  2. 指摘 1 と「議論なしで直せる指摘」を design.md に反映する。
  3. タスク生成（`/kiro-spec-tasks reactor-foundation`）。先頭に「先に確かめる前提」の実機の確かめを置く。
