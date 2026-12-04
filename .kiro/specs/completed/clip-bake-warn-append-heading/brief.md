# Brief: clip-bake-warn-append-heading

> 2026-12-03 起票（`element-clipping-option` の完了の棚卸・`/kiro-discovery` の Path C）。直し方が 3 通りあり、開発者の裁定が要るので、その場で直さなかった。

- 優先度の区分: C（記録の文言だけのずれ。描画は正しい）。

## Problem

element定義の `--clipping` の矩形が画像と重ならないとき、焼く段（`areka-emo-atlas`）は使い場所ごとに `warn!` を 1 件出す。その見出しが、`surface.append*`ブレスの行でも `surface5` の形になり、`surface.append5` と出ない。ゴーストの作者は、記録の見出しから直す行を探せない（`surface5` のブレスを探しても行が無い）。

## Current State

- 見出しは `crates/areka-emo-atlas/src/clip.rs` の `heading` が、`SurfaceSet.surfaces` の面の記述子（`AppendTarget`）だけから組む。
- 焼く一覧は `crates/areka-emo-present/src/shell_target.rs` が組み、`surface.append*`ブレスを素の `Surface` に写して `surface*` の面の後ろへ足す。atlas に渡る `Surface` には、元の面と append を見分ける印も、並びの切れ目も無い。
- 読み手の記録（`areka-parsers` の `ShellIssue::ElementOption`）は、原文の見出しを持つので `surface.append5` と正しく出る。ずれているのは焼く段の記録だけ。
- 要件の根拠: `element-clipping-option` の要件 3.6（重ならない矩形の記録は「シェルのファイル・サーフェスの見出し」を示す）。設計の決め 4 は見出しを「面の記述子から `surface0,1` の形に組む」と決めたが、`surface.append*` の行を考えていなかった。

## Desired Outcome

- `surface.append*`ブレスの行の重ならない矩形の記録が、`surface.append5` の形の見出しで出る。または、今の形を受け入れることに決め、互換の記録に残す。
- どちらに決めたかを記録する。

## Approach

直し方は 3 通り。要件の討議で選ぶ。

- **A**: `SurfaceSet` に、append の範囲を示す項（例: append が始まる位置）か append の一覧を足し、atlas が見出しを `surface.append…` で組む。公開の型に項が増え、`SurfaceSet {` を組む約 18 か所・6 crate（atlas・compose・present・text・placement・runtime）を機械的に直す。記録の持ち主（atlas）は変わらない。
- **B**: atlas は重ならない使い場所を `BakeResult` で返すだけにし、`warn!` は焼く一覧を組んだ present が、自分の知る見出しで出す。公開の返り値が増え、記録の持ち主が atlas から present へ移る。
- **C**: 今の `surface5` の形を受け入れ、`doc/COMPAT_ARCHITECTURE.md` §8 の「element定義の `--clipping`」の節に書き足す。コードの変更は 0。

完了の棚卸の調べでは A を推す（記録の持ち主が変わらず、変更が機械的）。

## Scope

- **In**: 焼く段の重ならない矩形の `warn!` の見出し（`surface.append*` の行）。選んだ案に要る型・呼び手の直し。テスト。互換の記録。
- **Out**: 読み手の記録（`ShellIssue::ElementOption`・正しく出ている）。`--clipping` の描画。焼く段のほかの `warn!`。

## Boundary Candidates

- 焼く段の記録の見出しの組み立て（`areka-emo-atlas` の `clip.rs`）。
- 焼く一覧の組み立て（`areka-emo-present` の `shell_target.rs` の焼く一覧の数行）。

## Out of Boundary

- `shell_target.rs` の記録の繰り返し（読み手の記録を 1 件 1 行で出す所）。
- `--clipping` の読み・束縛・描画。

## Upstream / Downstream

- **Upstream**: ✅ `element-clipping-option`（焼く段の記録と焼く一覧の `surface.append*` の取り込み）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし（完了済みの spec の後始末）。
- **Adjacent**: `surface.append*` や `SurfaceSet` を触る spec（案 A のとき、`SurfaceSet {` を組む所と重なる spec とは同じウェーブに置かない）。

## Constraints

- 描画を変えない。記録は 1 件 1 行・使い場所ごとに 1 件のまま。
- 外のクレートはそのまま使う。
