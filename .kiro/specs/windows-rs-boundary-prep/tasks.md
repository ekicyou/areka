# Implementation Plan

> 組み立ての単位: ipc（1）と executor（2）の口を替えると、使い手の crate（wintf・client・host・pilot の例）は 3・4 が終わるまで組めない。各タスクの終わりでは、そのタスクが触った crate が組めて試験が緑であることを守り、workspace 全体が組めるのは 4 の終わりからとする（ipc と executor の口は client・host が両方を使うので、片方ずつ替えると間が空く）。

- [x] 1. `areka-shiori-host-ipc` の公開の口を生の値にする
  - 公開の関数の取っ手を生のポインタに、`WM_COPYDATA` の `lparam` を整数に替え、送りの旗を返す関数を crate の中だけへ下げる。名前と引数の並びは変えない
  - 取っ手を窓の取っ手の型へ戻すのは、非公開の送りの本体の中の 1 か所だけにする。`unsafe` の読みの関数の doc に、呼び手が守る前提を書く
  - 札（下 32 ビットの little-endian）の写し方を変えず、札の往復と旗の今の試験、期限切れ・相手の窓が無いときの試験を新しい型に合わせる
  - 完了の状態: ipc の試験が緑で、ipc の公開の口に windows の束縛の型が 1 つも出ていない（client・host はこの時点では組めなくてよい）
  - _Dispatch: mechanical — 設計が公開の口の形を全部与えている_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.6, 1.7, 3.4, 6.2_

- [x] 2. `wintf-winmsg-executor` の公開の口を生の値と整数にする
  - 振り分けの受け手へ渡すメッセージを、取っ手は生のポインタ・番号と `wparam`・`lparam` は整数の形にし、窓の取っ手・インスタンスの取っ手を返す口を生のポインタに、窓の手続きの閉包の戻りと窓の拡張の様式を整数に替える
  - 中では窓の取っ手の型を持ち続け、外へ出すときだけ中の値を渡す（executor の中で生の値から取っ手を作り直さない）
  - メッセージループの振り分けの閉包には、中のメッセージを写した同じ形のメッセージを渡す。モーダルの間の道も同じにする。`WM_CLOSE`・`WM_NCDESTROY`・再入・終了の頼みの扱いは変えない
  - executor 自身の例を合わせる。閉包の引数を読まない使い手のうち executor だけに依存する `areka-actor` が手を入れずに組めることを確かめる（wintf に依存する `areka-emo-text` は 3 の後、`areka-runtime` は 4 の後に組める）
  - 版の番号と公開の設定は触らない
  - 完了の状態: executor の中の試験（窓の作り・壊しのメッセージの順・再入）と例の組み立て、`areka-actor` の UI の pump の実走の試験が緑
  - _Dispatch: standard — 中の型から生の値への写しを窓の手続きとループの両方の道で書く_
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.5, 3.4_

- [x] 3. wintf の窓の手続きを executor の新しい口へつなぐ
  - 取っ手の型に、生の値から取っ手を作る crate の中だけの関数を足す（wintf の本番で取っ手を組む唯一の所）
  - 窓の手続きの中に、executor の生の値を束縛の型の欄へ写す wintf の中だけのメッセージの型を置き（`ecs/mod.rs` で crate の中へ再び出す）、配送表と借用中のドラッグの扱いはこの型を受ける。写すのはこの型の 1 つの関数だけで、取っ手は上の関数を通す
  - 橋渡しの窓の手続きは入りで写し、戻りを整数へ戻す。安全スキップと警告の記録は今と同じ順で行う
  - 窓を作る所は拡張の様式を整数で渡し、作った窓の取っ手を上の関数で受ける。Z の順の親の取っ手の作り直しも上の関数へ替える
  - 窓の手続きの試験群・ドラッグの再入の試験・ツールチップと Z の順の対の試験・橋渡しの試験の足場の `use` の行と閉包の形を合わせる（構造体の字面はそのまま）。`window/command.rs` は触らない
  - 完了の状態: wintf の試験（窓の手続き・ドラッグの再入・実の窓を作る試験を含む）が緑で、`areka-emo-text` が手を入れずに組め、wintf の本番で生の値から取っ手を組む所が取っ手の型の 1 つの関数だけになっている
  - _Depends: 2_
  - _Dispatch: standard — 写しの型を新しく置き、配送の道と試験の足場をつなぎ替える_
  - _Requirements: 2.3, 2.5, 6.1, 8.6_

- [x] 4. SHIORI の client・helper と pilot の例を新しい口へ合わせる
- [x] 4.1 (P) `areka-shiori-client` を生の値の取っ手で回す
  - 中の取っ手を生の値で持ち、Win32 を呼ぶ所（Hello の断りのスレッドの照合・心拍の送り・受け箱の `Drop` の送り）でだけ取っ手を組む関数を 1 つ置いて通す
  - メッセージの `wparam` から取っ手を作り直していた所は生の値のまま渡し、作り直しを消す
  - 失敗の記録と戻り値を変えない
  - 完了の状態: client の試験（受け箱・親の窓・失敗の道・in-process の v4）が緑で、client で取っ手を組む所が 1 か所だけになっている
  - _Boundary: ShioriHandleSites（client）_
  - _Depends: 1, 2_
  - _Dispatch: standard — 生の値の取っ手を中で回し、作り直しを 1 か所へ寄せる_
  - _Requirements: 1.5, 2.5, 6.2, 8.8_

- [x] 4.2 (P) `areka-shiori-host` を生の値の取っ手で回す
  - 中の取っ手を生の値で持ち、自分の窓を起こす関数の中だけで取っ手を組む。メッセージの扱い・応答の送り・読み込み・遅らせた解放は生の値を回す
  - スレッドをまたぐ所は今のまま u32 の札で運ぶ
  - 失敗の記録と戻り値を変えない
  - 完了の状態: host の試験（中継・上り・読み込みの確認・ループバック・応答の型の固まりの檻・v4）が緑で、i686 と aarch64 の helper が組め、host で取っ手を組む所が 1 か所だけになっている
  - _Boundary: ShioriHandleSites（host）_
  - _Depends: 1, 2_
  - _Dispatch: standard — 生の値の取っ手を中で回し、作り直しを 1 か所へ寄せる_
  - _Requirements: 1.5, 2.5, 6.2, 8.8_

- [x] 4.3 (P) pilot の例を新しい executor と ipc の口で組めるようにする
  - クリック透過の例・32 ビットの host の例（窓・ipc・親の窓とその試験）・executor の例を、動きを変えずに新しい口へ合わせる
  - 完了の状態: pilot の例がすべて組め、pilot の例の試験が緑
  - _Boundary: PilotExamples_
  - _Depends: 2_
  - _Dispatch: mechanical — 公開の口の型の変更に合わせる追従だけ_
  - _Requirements: 2.5, 8.3_

- [x] 5. 自前の型の `Send`／`Sync` を明示の impl と SAFETY の形にそろえる
- [x] 5.1 新しく明示の `Send`／`Sync` が要る 3 つの wintf の型に impl を付ける
  - タイプライターの文字の配置の写しと、ビットマップの源の描画の資源に、型ごとの明示の `Send`・`Sync` を付ける
  - WARP の装置を持つ専用の型を作り、`static` の WARP の装置と試験の足場の `static` の装置をこの型にする（束縛の型そのものや汎用の包みには付けない）
  - 各 impl の直前に設計の SAFETY の形（作る・使う・捨てるスレッドと健全な理由、`Sync` は共有の参照を誰が持つか）を書く。スレッドの根拠（スケジュールの UI スレッドへの固定・係が作業スレッドへ仕事を出さないこと）をコードで確かめてから書く
  - 同じファイルにある今の `BitmapSourceResource` の SAFETY も同じ形へ書き直し、作業スレッドで作られ mpsc で UI スレッドへ移る例外を名指す
  - 完了の状態: 3 つの型に明示の impl と形のそろった SAFETY があり、wintf の試験が緑
  - _Boundary: SendSyncLedger（typewriter/mod.rs・bitmap_source/resource.rs・graphics/offscreen.rs・visual/draw/emit_test_support.rs）_
  - _Depends: 3_
  - _Dispatch: standard — スレッドの事実をコードで確かめて SAFETY を書く_
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 4.5, 4.7_

- [x] 5.2 (P) wintf の描画の系統の今ある SAFETY を書き直す
  - グラフィックスの係（クリップ・コマンドリスト・Component・合成・中核・ID の描画先・WUC の資源・Visual の描画の中身と木）と WIC の中核の今ある明示の impl の SAFETY を、設計の形へ書き直す
  - `// SAFETY 条件:` の形のものは `// SAFETY:` の形へ替え、古くなった中身は今のコードに合わせる。`propagate_parent_transforms` の `par_iter_mut` の例外を要る所で名指す
  - 完了の状態: 対象のファイルのすべての明示の impl の直前に形のそろった SAFETY があり、impl の数は変わらず、wintf の試験が緑
  - _Boundary: SendSyncLedger（graphics の clip・command_list・components・composite・core・id_target・wuc_resource・visual/draw_content・visual/draw_tree と bitmap_source/wic_core）_
  - _Depends: 3_
  - _Dispatch: standard — 各 impl のスレッドの事実をコードで確かめて書き直す_
  - _Requirements: 4.3, 4.5, 4.7_

- [x] 5.3 (P) wintf の窓・カーソル・dola・ドラッグ・配置の今ある SAFETY を書き直す
  - 窓の Component・取っ手・Z の順の鎖と対（確立・保守を含む）・窓の位置・カーソルの絵・dola・ドラッグの文脈・taffy の配置の今ある明示の impl の SAFETY を、設計の形へ書き直す
  - SAFETY の無いドラッグの文脈の 2 個は新しく書き、dola の「スケジュールは既定でマルチスレッド」のような古い中身は今のコードに合わせる
  - Z の順の対のファイルを 1,000 行以下に保つ
  - 完了の状態: 対象のファイルのすべての明示の impl の直前に形のそろった SAFETY があり、impl の数は変わらず、wintf の試験が緑
  - _Boundary: SendSyncLedger（ecs/window・cursor・dola・drag・layout）_
  - _Depends: 3_
  - _Dispatch: standard — 各 impl のスレッドの事実をコードで確かめて書き直す_
  - _Requirements: 4.3, 4.5, 4.7, 8.6_

- [x] 6. `areka-emo-text` の COM の受け手を `'static + Send + Sync` にする
- [x] 6.1 (P) 下線の記録の受け手を `Arc`／`Mutex`／`AtomicBool` で持つ
  - 受け手の中の記録・失敗・ビットマップの字面の旗を共有の錠と原子の旗で持ち、記録する下線の型に明示の `Send` と SAFETY を付ける
  - 錠は `try_lock` で取り、毒と再入をどちらも「読み書きできない」として受け手の中で error を記録して失敗を返す。呼び手は描画の後にも状態を読み、取れなければ error を記録して描画の失敗を返す。毒から中身を取り戻さない
  - 兄弟の試験に、受け手が `Send + Sync + 'static` を満たすことのコンパイルの確かめと、錠を取れないときに error の記録と失敗が出る試験を足す
  - 完了の状態: 今の下線の幾何の試験と新しい試験が緑で、受け手の中に `Rc`／`RefCell`／`Cell` が無い
  - _Boundary: ComReceivers（viewbox_draw_underline）_
  - _Depends: 3_
  - _Dispatch: standard — 錠の取り方と失敗の道を受け手と呼び手の両方に書く_
  - _Requirements: 4.2, 4.3, 5.1, 5.2, 5.3, 8.8_

- [x] 6.2 (P) 字の描き手の受け手を `Arc<Painter>` で持つ
  - 描き手の中の絵と失敗を錠で持ち、描き手の中身の型に明示の `Send`・`Sync` と SAFETY（`Draw` の 1 回の間、作ったスレッドでだけ同期に呼ばれる）を付ける
  - 錠の取り方と失敗の道は 6.1 と同じ形にする
  - 兄弟の試験に、受け手の `Send + Sync + 'static` のコンパイルの確かめと、錠を取れないときの失敗の試験を足す
  - 完了の状態: 今の字の位置・描いた画素の照合の試験と新しい試験が緑で、受け手の中に `Rc`／`RefCell`／`Cell` が無い
  - _Boundary: ComReceivers（viewbox_draw_glyphs）_
  - _Depends: 3_
  - _Dispatch: standard — 錠の取り方と失敗の道を受け手と呼び手の両方に書く_
  - _Requirements: 4.2, 4.3, 5.1, 5.2, 5.3, 8.8_

- [x] 6.3 (P) 試験の字の記録の受け手を `Mutex` で持つ
  - 試験の受け手の中の記録を錠で持つ。`use` の行と借用の呼び出しの置き換えだけで済ませ、ファイルの行を増やさない
  - 完了の状態: 行の積み上げの試験が緑で、試験のファイルの行数が今の 943 行を超えていない
  - _Boundary: ComReceivers（draw_line_store_tests）_
  - _Depends: 3_
  - _Dispatch: mechanical — 借用の呼び出しを錠へ置き換えるだけ_
  - _Requirements: 5.1, 8.6_

- [x] 7. `human-panic` を自前の知らせに替えて外す
- [x] 7.1 (P) 本体に panic の知らせを置く
  - どのスレッドの panic でも、版・時刻・pid・スレッドの名前・場所・中身の要の行を `%TEMP%` の panic ごとの新しいファイルへ書いて flush し、続けて積み上げを足す。名前は時刻・pid・連番で重ならない
  - ファイルの道（書けなければ理由）と場所・中身・スレッドを `event = "panic"` の error の記録に残し、そのあと前の受け手を呼ぶ。受け手の中で `unwrap`・`expect` を使わず、書く途中の失敗で二重の panic を起こさない。窓は出さず、終わり方を変えない
  - `main.rs` は新しいファイルの `mod` の宣言 1 行と、`human-panic` の呼び出しを受け手を据える呼び出しへ置き換える 1 行だけを替える
  - 兄弟の試験で、payload の写し・要の行の順と `<unknown>`／`<unnamed>`・ワークツリーの `target\` の下の一時の置き場への 1 つずつのファイルと続けて呼んだときの別の名前・置き場が無いときの `Err`・記録の写し（`log_capture_kit::capture`）に error の記録が出ることを確かめる
  - 完了の状態: 本体の知らせの試験が緑で、`main.rs` の差分が 2 行だけ
  - _Boundary: PanicReport_
  - _Depends: 3, 4.1_
  - _Dispatch: standard — 新しい受け手と書き出しの道を設計の形で組む_
  - _Requirements: 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.10, 8.5, 8.8_

- [x] 7.2 `human-panic` の依存と呼び出しを外す
  - 本体・wintf・workspace の Cargo の 3 ファイルから `human-panic` の行を消し、wintf の例 7 本から呼び出しの行だけを消す（代わりの受け手は置かない）
  - 通常の組み立てで `Cargo.lock` を作り直し（`cargo update` は使わない）、差分が `human-panic` とそれだけが引いていたパッケージの削除だけで、ほかの版が動いていないことを確かめる
  - `THIRD-PARTY-NOTICES.md` を `cargo about` で作り直し、`.kiro/steering/tech.md` の `human-panic` の行を消す
  - 完了の状態: workspace に `human-panic` と `sysinfo` が残っておらず、wintf の例 7 本が組める
  - _Depends: 3, 4.1, 4.2, 7.1_
  - _Dispatch: mechanical — 行を消して生成器で作り直すだけ_
  - _Requirements: 7.1, 7.2, 7.9, 8.2_

- [x] 8. 着地の数えと全体の確かめ
- [x] 8.1 数えのスクリプトを回して記録と申し送りを残す
  - ギャップ分析の 5 つの数え方を、標準ライブラリだけの python の 1 本にまとめる（端末へ出すのは ASCII だけ・試験のファイルと試験の mod・試験用の DLL・`examples/`・`crates/pilot/` を数えない）
  - 一族の外の crate ごとの公開の口の束縛の型の数（0 も明記）・COM を持つ自前の型と明示の impl の有る無し・`#[implement]` の数・生の値からの取っ手の作り直しの所・取っ手の `.cast()` の数を数え、期待（一族の外 0・wintf 1・ipc/client/host 各 1・`areka-session` 1 は申し送り・`.cast()` 0・`#[implement]` 3）と照らす。違えば要件の形へ直してから数え直す
  - スクリプトの全文と結果の表と申し送りの一覧を `research.md` の「着地の数え」に貼り、申し送りを `windows-rs-migration` の brief の「この spec に残るもの」へ写す
  - 完了の状態: `research.md` の節が埋まり、結果が期待と一致している（触らない crate の分は申し送りに載っている）
  - _Depends: 1, 2, 3, 4.1, 4.2, 5.1, 5.2, 5.3, 6.1, 6.2, 6.3, 7.2_
  - _Dispatch: standard — 数え方をまとめたスクリプトを書いて結果を照らす_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 4.1, 4.6, 5.4, 6.3, 6.4_

- [x] 8.2 workspace 全体が組めて試験が緑であることを確かめる
  - workspace の全体の試験を 1 回回す（i686 と aarch64 の helper・pilot の例・wintf の例・executor の例の組み立てを含む）。触っていない下流の crate（`areka-kanade` の `idle_pump_test.rs` を含む・`areka-session`・`areka-runtime`・`areka-emo-present`・`areka-placement`・`areka-input`・`areka-ghost`・本体）も含める
  - `windows` が 0.62 のままで依存が増えていないこと・`[patch]` が無いこと・触らない範囲（`areka-session`・`areka-kanade`・`areka-mcp`・`tools/perf`・本体の `menu/`）の差分が 0 で `main.rs` が 2 行だけであること・触ったファイルが 1,000 行以下で `window/command.rs` と `draw_line_store_tests.rs` が増えていないことを差分で確かめる
  - 完了の状態: 組み立てと試験が緑で、上の確かめがすべて満たされている
  - _Dispatch: mechanical — 組み立てと差分の確かめを回すだけ_
  - _Depends: 4.3, 8.1_
  - _Requirements: 1.5, 1.7, 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7_

## Implementation Notes

- SAFETY の「使う」は Draw に限らず、その型を引くすべての係（Update など別のスケジュール・hook の commands）を grep で洗って名指す（5.1 で Update の読み手が抜けて差し戻し）。
- SAFETY の読み手は query だけでなく `run_if` の実行の条件（`wuc_ready`・`graphics_core_ready`）と `Res` の読み手も数える（5.2 の差し戻し）。
- 申し送り（完了の棚卸で起票）: panic の知らせの `error!` は、記録の層の中で起きた panic では同じ層へ再入し得る（ファイルは先に書く。設計の残る危険）。
- 一時パスの見張り（`crates/log-capture-kit/tests/temp_path_guard_test.rs`）の例外表に、本番の panic の知らせの置き場 `crates/areka/src/panic_report.rs` を ProcessUnique で足した（全体テストの赤で判明）。
- 着地のとき roadmap の C35 の約束 ⑶ の「main.rs は 1 行」を、承認済みの要件 8.5 の 2 行に合わせて直す。
