# Brief: balloon-element-order

> 2026-10-01 `/kiro-discovery`（シェル内バルーン）で起票。roadmap「シェル内バルーン」節。**追跡 spec**＝`shell-balloon` が最初の版で縮めた重ね順を、element定義の並び順どおりに戻す。本文の file:line は起票時（main `35209987`）の実測＝着手時に引き直すこと。

## Problem

- シェル内バルーンは `surface*`ブレスの element定義（`elementN,balloon,名前,X,Y`）で置くと決めた（`shell-balloon`）。element定義は並び順が重ね順（後ろほど手前）。ところが最初の版では「`balloon` の element定義は常に一番上に描く」に縮める。文字の層が画像の合成とは別の層で、常に一番上にあるため。
- このままだと、たとえば参考ゴーストのセキュリティボールが文字の手前を横切る、といった演出が書けない。書いた並び順と見た目が食い違う（最初の版は警告で知らせるだけ）。

## Current State

- 窓ごとの組み立て（`crates/areka-emo-present/src/mount.rs` の attach）は、窓の子として「文字の層の差し込み口（手前）」と「合成済みの面（奥）」の 2 つを持つ。面は emo-compose がアトラスから 1 枚に合成する（`areka-emo-compose`）。文字は emo-text が自分のスワップチェーンで描き、差し込み口に貼る。
- 当たり判定は合成の層とは別で、画家のアルゴリズム（後定義が手前）。

## Desired Outcome

- `balloon` の element定義を、他の element定義と同じく並び順どおりの重ね順で描く。最初の版の警告と縮めを外す。
- アニメーション（SERIKO の pattern）で上に重なる部品があっても、並び順の約束が保たれる。

## Approach（案・要件と設計で決める）

- 合成を「`balloon` の element定義の位置」で上下 2 枚（以上）に分け、その間に文字の層を挟む。あるいは文字を合成の中へ描き込む。性能（1 コマの予算・`recompose-budget` の先例）と、文字だけが変わるときに合成をやり直さないこと（今の利点）を天秤にかける。

## Scope

- **In**: 重ね順の挟み込み、最初の版の縮めと警告の撤去、SERIKO の重なりとの合わせ、性能の確かめ、決定論テスト。
- **Out**: `surface1000` などのサーフェスを element定義で置く機能（開発者の将来の希望・未起票）。本 spec の分け方はそれを妨げないこと。

## Boundary Candidates

- 合成の分割（emo-compose・emo-present）と、文字の層の差し込み位置。

## Out of Boundary

- シェル内バルーンの定義・行き先・切り替え（`shell-balloon`）。

## Upstream / Downstream

- **Upstream**: `shell-balloon`。
- **Downstream**: 将来の「サーフェスを element定義で置く」。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `present-write-coherence` の未達（性能）・`zorder-chain-residue`（窓どうしの重なり順＝別の話）。

## Constraints

- 文字だけが変わるコマで合成をやり直さないこと（今の性能を落とさない）。1 ファイル 1,000 行。決定論テスト網羅は必達。


---

## 2026-11-06 棚卸㉟で拾った申し送り（audit-emo-compose から）
- 完了した `audit-emo-compose` の tasks.md 3.6 が完了の棚卸へ渡した件: 箱の行どうしが同じ element 番号で（名前は違う）重なるときだけ、何も記録されない。`BoxIssue`（`crates/areka-emo-compose/src/boxes.rs` 96 行目付近）にこの場合の変種が無く、emo-present の `log_box_issue` も受け口を持たない。箱の element の並びを触るこの spec で、変種と記録の受け口を足すか決める。区分 B（潜在）・版に縛らない列のまま。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: `log_box_issue` は、もう `crates/areka-emo-present/src/shell_target_issue_log.rs` に在る。設計の「`shell_target.rs` から移して行を減らす」は起きず、`shell_target.rs` は 990 行のままである。`shell_target_box_log.rs` を作るかを、実装を始めるときの /kiro-validate-design で決め直す。
- 見つけた穴: `shell_weave_override_log.rs` も `BoxIssue` の種類を全部並べて見分ける。`ElementBelowImage` を外し 2 種を足すとき、ここも直す。設計の一覧に無い。
- 見つけた穴: 後から当てる値が 1 つでも在る間は絵を層に分けない決めなので、`element-keyframe-motion` の着地の後は、動きを当てたシェルで箱が絵の奥へ入らない。範囲外のままにするかを開発者に示し、対応表 §8 に書く。
- 触るファイル: `element-keyframe-motion` と、`emo-compose` の `lib.rs`・`look_apply.rs`、`presenter/{show,target}.rs`、`frame/scale_text.rs` が重なる。実装は同 spec の後にする。移すテストの 4 つの木には触らない。
- 規模: 30 タスク。1.2 と 7.3 は他の負荷の無い実機での測り。M1・M2 が見込みと違えば止めて報告する。
- 先に要るもの: 働きの上では無し。
- 優先度の区分: A（箱どうしの番号の重なりが記録されない件は B）。
