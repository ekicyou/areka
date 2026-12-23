# Brief: balloon-dpi-switch-redraw

> 起票: 2026-11-01 `alert-dialog-per-monitor-dpi` の完了の棚卸（`/kiro-discovery`・同 spec の要件 5.2＝件 2 を持ち主の決まった起票として渡す）。
> 起票の条件（完了の棚卸の手順 3）: 確かめに 2 枚のモニタの実機の走行を何度も回す必要があり、描き直しの欠けか作りどおりかで直し方と裁定が分かれる。

## Problem

拡大率の違うモニタを 2 枚つないだ利用者。ゴーストの窓を 200% のモニタから 150% のモニタへ動かした後、バルーンの窓は枠が見えず矢印（▲）だけが見えた（2026-10-31 `install-before-boot` タスク 7.2 の実機）。バルーンが描き直されていないなら、移した後のトークが読めない見込み。

## Current State

- 2026-10-31 の実機: `WM_DPICHANGED`（dpi 144）は届き、バルーンの窓は 652×338 → 489×254（0.75 倍）に縮んだ。窓の追従そのものは今どおり動いている。描かれた中身だけが疑わしい。
- 会話が終わって中身が空になっただけなのか、拡大率の切替でバルーンの描き直しが欠けたのかは見分けていない（撮り分けていない）。
- 2026-11-01 `alert-dialog-per-monitor-dpi` 3.1 の実機では逆向き（150% → 200%）に本体とバルーンを移し、窓の大きさは 489×254 → 652×338 に追った。中身は撮っていない。
- 近い spec: `dpi-transition-two-tick-bounce`（拡大率の切替で位置と寸法が 2 ティックに分かれる跳ね）＝症状が違う（跳ねでなく中身）。

## Desired Outcome

1. 再現の手順と見分けを決める: 会話の途中（バルーンに字が出ている間）で移したときと、会話が終わってから移したときを分けて撮る。
2. 拡大率の切替でバルーンの描き直しが欠けているなら直し、移した後もバルーンの枠と字がそのモニタの拡大率で描かれる。
3. 空のバルーンが矢印だけを見せるのが今の作りどおりなら、それが SSP と同じかを ukadoc と SSP の MCP で確かめ、同じなら記録して閉じ、違えば直す。

## Approach

先に見分ける（要件の段の前に、2 枚のモニタの実機で 2 通りを撮る）。見分けの結果で直し方が分かれるので、直し方は要件の段で決める。

## Scope
- **In**: モニタを移した後のバルーンの描き直しの見分けと、欠けなら直し。実機の確かめ（2 枚のモニタ・排他テストの机）。
- **Out**: 告知の画面の DPI（`alert-dialog-per-monitor-dpi` で済み）。拡大率の切替の跳ね（`dpi-transition-two-tick-bounce`）。シェルとバルーンの倍率の設定（`shell-balloon-scale-setting`）。

## Boundary Candidates
- バルーンの拡大率の切替での描き直し（`emo2_boot/frame/dpi.rs` の族・emo の再表示）
- 空のバルーンの見せ方（矢印だけを見せるか）

## Out of Boundary
- バルーンの窓の位置と寸法の追従（今どおり動いている。下の件 2 を除く）
- 告知の画面

## Upstream / Downstream
- **Upstream**: DPI 追従の基本設計（`WM_DPICHANGED` の受け取り・`emo2_boot/frame/dpi.rs`）
- **Downstream**: なし

## Existing Spec Touchpoints
- **Extends**: なし
- **Adjacent**: `dpi-transition-two-tick-bounce`・`shell-balloon-scale-setting`

## Constraints
- 実機の確かめは実の GPU と拡大率の違う実のモニタ 2 枚で、排他テストの机を取ってから行う。
- 優先度の区分: B（描き直しの欠けの疑い・未見分け）。

## 2026-11-29 棚卸㊻の再測定（main 23083eb1）
- **前提の変化**: `balloon-text-visual-tree` がバルーンの文字の層を wintf の描画の木へ移し、寸か拡大率が変わったら同じフレームで全部の行を描き直す形にした。文字の描き直しの道は起票のときと変わった。2026-10-31 の見え方がまだ出るかを、まず撮り直して確かめる。
- **触るファイル**: 見分けの結果しだい。拡大率の切替の入口は `crates/areka-runtime/src/frame/dpi.rs`・`frame/scale_notice.rs`・`frame/scale_text.rs`。直すなら emo の再表示（`areka-emo-present`・`areka-emo-text`）に及ぶ見込み。
- **規模**: 見分けの前は決められない（S〜M のまま）。
- **先に要るもの**: 働きの依存は無い。芯は 2 枚のモニタの実機での撮り分けで、排他テストの机が要る。
- **優先度の区分**: B のまま（描き直しの欠けの疑い・まだ見分けていない）。
- **要件定義のモデル**: Opus（見分けてから直すだけ・新しい決まりは作らない見込み）。
- **分割の案**: なし。
- **見つけた穴・古くなった記述**: Boundary Candidates・Upstream の `emo2_boot/frame/dpi.rs` は今は `crates/areka-runtime/src/frame/dpi.rs`。`instant-to-interrupt-ticks` が `frame/scale_text.rs` を触る＝直しがそこに及ぶなら同じウェーブに置かない。

## 2026-12-23 棚卸60の分割（main 4a5ba9dd）

- 件 2（台本が置いて利用者がずらしたバルーンが、拡大率の切替で大きくずれる）は、新しい spec `balloon-offset-rescale-fix` へ切り出した。Out of Boundary の「下の件 2 を除く」は「`balloon-offset-rescale-fix` の分を除く」と読む。
- この spec に残るのは、移した後にバルーンの枠が見えない件だけ。要件の前に 2 枚のモニタの実機で撮り分けるので、クラウドでは進められない。
