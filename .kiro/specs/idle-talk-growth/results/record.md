# 調べの記録: idle-talk-growth

終了時刻は 2026-12-10 18:30（日本時間）。走りの根・ETL・検体の写しは作業木の `target\perf\idle-talk-growth\` の下だけに置き、ここには小さな書き出しだけを置く。

## 1. 走りの一覧

| 名前 | 実行体 | sha256（areka.exe） | git_head | 窓 | 失った buffer / event | 結果 |
|---|---|---|---|---|---|---|
| heap-base | exe-base（写し A） | 187fc786…cecb4d4 | de683448a | probe 36 分・既定の窓（定常の始まり +10 分・20 分）・経路つき | （未） | （走りの後に書く） |
| hour-base | exe-base（写し B） | 187fc786…cecb4d4 | de683448a | hour 60 分 | — | （走りの後に書く） |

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

## 6. 直しの一覧と申し送り

- text-reveal-fade の持ち物（12-10 00:50 の知らせ・正本は共有メモ `side-session-notes\local_6baf2b16-e50b-4312-8f80-575f5c598ea8\text-reveal-fade-touched-files.md`）: 設計の一覧に `actor_decoration.rs`・`viewbox.rs`・`viewbox_draw_render.rs`・`viewbox_draw_glyphs.rs` が加わり、`actor_box.rs`・`viewbox_draw_nodes.rs` は外れた。帰属がこの持ち物を指したら直さずに申し送る。外れた 2 つはこの spec で直してよい。

## 7. 最後の判定

## 8. 重点改修項目

## 9. 結び
