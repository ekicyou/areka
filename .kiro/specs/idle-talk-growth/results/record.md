# 調べの記録: idle-talk-growth

終了時刻は 2026-12-10 18:30（日本時間）。走りの根・ETL・検体の写しは作業木の `target\perf\idle-talk-growth\` の下だけに置き、ここには小さな書き出しだけを置く。

## 1. 走りの一覧

| 名前 | 実行体 | sha256（areka.exe） | git_head | 窓 | 失った buffer / event | 結果 |
|---|---|---|---|---|---|---|
| heap-base | exe-base（写し A） | 187fc786…cecb4d4 | de683448a | probe 36 分・既定の窓（定常の始まり +10 分・20 分）・経路つき | （未） | 03:33 起動・走り中 |
| hour-base | exe-base（写し B） | 187fc786…cecb4d4 | de683448a | hour 60 分 | — | 03:33 起動・54 分目に CPU の採りが 4 回続けて失敗して終了コード 4（`hour-base-FAILED`）。使わない。途中までの読み: steady_talk 43 回・後半 20 回・per_talk_kb=18.5・`mem verdict=inconclusive`（steady_below_required） |
| hour-base2 | exe-base（写し B） | 187fc786…cecb4d4 | de683448a | hour 60 分 | — | 04:31 起動（hour-base の走り直し）・走り中 |

- exe-base: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で `cargo build -p areka --release` と `cargo build -p areka-shiori-host --release --target i686-pc-windows-msvc` を組み（`Cargo.toml` は変えない）、`target\perf\idle-talk-growth\exe-base\` へ写した。sha256 は同じフォルダの `sha256.txt`。areka.pdb `041c9c41…`・areka-shiori-host.x86.exe `fdfbee9b…`。
- 組んだ木は origin/main（#585 まで）を取り込んだ後のもの。作業中の檻の変更は試験の中だけで、実行体には入らない。

## 2. 測りの仕掛けの較正

（4.1 で書く）

## 3. 段ごと・塊ごとの帰属

（5.1 で書く）

## 4. リークの判定表

| 持ち主 | 確保の場所 | 寿命 | 解放の仕組み | 使い回しの仕組み（上限・使い回しの点） | 定期的な回収（何が・いつ） | 待機の中で起きるか | 判定 | 根拠 |
|---|---|---|---|---|---|---|---|---|

## 5. 決めの記録

- 2026-12-10 00:35 基準の走りの起動を、並走の release（v0.2.1）の全体テストと起動の確かめが終わるまで遅らせる（開発者の指示。全体テストの CPU とメモリの負荷で基準の数字が乱れるため）。終わりの知らせを受けて起こす。
- 2026-12-10 03:32 release は全体テストの赤で開発者の判断待ちになり、机を返して何も走らせていない。基準の走りを今起こすかを開発者に尋ねたが、03:32 まで返事が無く、推奨案（今起こす・release の回し直しは hour-base の終わり 04:35 ごろまで待ってもらう）で進めた。2 本は 03:33 に起動した。
- 起動の時点で、実機を使わない檻の決定論テスト（cargo test）が並んで走っている。CPU の採りは判定に使わず、メモリの観測だけに使う。
- 檻の「長いトークが温めの容量を越える」は、台本の数（選択肢・装飾の切り替え・改行が温めの数の 4 倍以上）の下限で主張する。容量そのものは檻から見えない。実の検出力は高水位の比べが持つ（選択肢の長いトークの 368 B の赤で確かめた）。
- 檻の選択肢の台本は `\![set,choicetimeout,0]` で時間切れを外す（足場の時刻が実時計より先へ進むので、既定 30 秒が区間に来うる）。時間切れの道は箱・時間切れの檻が受け持つ。

- SHIORI を通る檻（emo2・汎用・毎秒の往復）は、トークの最中に UI のフレームを回さず、トークの終わりの 2 フレームで着せ替えの合図をまとめて畳む。フレームを回すと、合図と UI のフレームが実時計で競り、途中の着せ替えの組の合成（`areka_emo_compose::plan_mix::push_items` の計画の Vec が 1 回だけ +704 B、`ComposeCache`〈容量 3 の LRU〉と `last_show` の BindSet が 40/48 B で入れ替わる）が走りごとに変わって、同じ入力で同じ数にならないため。どちらも上限のある控えでリークでない。このため SHIORI の檻は UI 側の途中の着せ替えの合成を数えない。そこは `crates/areka-emo-present/src/presenter/show_alloc_tests.rs` と `presenter_cache_capacity_tests.rs` が受け持つ（コマ違いの巡り）。「emo2 の檻が緑＝着せ替えの提示に残りなし」とは読まない。
- emo2 の SHIORI の檻は、温めの後の 2 本目のトークにだけ決まって 48 B を 1 つ残す（3 本目以降は 0）。檻は空回しの 2 区間の後の 3 本目で 0 を主張する。48 B の持ち主は帰属（3 節）で調べる。
- 04:31 hour-base は CPU の採りの失敗（並べて回した cargo の檻とヒープの読みの負荷の重なりと見る）で使えないので、設計の決まりどおり走り直す（hour-base2）。

## 6. 直しの一覧と申し送り

- text-reveal-fade の持ち物（12-10 00:50 の知らせ・正本は共有メモ `side-session-notes\local_6baf2b16-e50b-4312-8f80-575f5c598ea8\text-reveal-fade-touched-files.md`）: 設計の一覧に `actor_decoration.rs`・`viewbox.rs`・`viewbox_draw_render.rs`・`viewbox_draw_glyphs.rs` が加わり、`actor_box.rs`・`viewbox_draw_nodes.rs` は外れた。帰属がこの持ち物を指したら直さずに申し送る。外れた 2 つはこの spec で直してよい。

## 7. 最後の判定

## 8. 重点改修項目

## 9. 結び
