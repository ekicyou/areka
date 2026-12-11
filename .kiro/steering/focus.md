---
inclusion: always
updated_at: 2026-10-31
---

# Focus - ロードマップ管理

arekaアルファリリースロードマップと`.kiro/specs/`配下の仕様ポートフォリオを整合させるための運用ガイド。

---

## ROADMAP 参照タイミング

- **セッション開始時**: 次に取り組む仕様を確認
- **仕様完了時**: 次の仕様を決定
- **仕様作成時**: 依存関係を確認
- **仕様の棚卸し時**: 直下・待機・完了・却下の各配置先が妥当か確認

## ROADMAP 更新タイミング

- **仕様フェーズ変更時**: phase列を更新
- **新規仕様作成時**: 実行計画に追加
- **仕様完了時**: 進捗サマリーを更新
- **仕様を却下した時**: ROADMAP対象外であることを確認し、`_rejected/`に隔離

## フォルダー配置ルール

| 状態 | 配置先 |
| ------ | ------ |
| アクティブ | `.kiro/specs/` 直下 |
| 待機（α 後など・当面着手しない） | `.kiro/specs/` 直下に brief のまま置き、段は `roadmap.md` の台帳で持つ（`backlog/` は 2026-09 時点で使っていない） |
| 完了 | `.kiro/specs/completed/` |
| 却下 | `.kiro/specs/_rejected/` |

## 件数集計ルール

進捗件数は **`spec.json` の `phase` 値ではなく、配置フォルダを基準**に数える（`phase` 値は履歴上ズレるため当てにしない）。

| 配置 | 計上区分 |
| ------ | ------ |
| `.kiro/specs/` 直下（completed/backlog/_rejected 以外） | アクティブ |
| `.kiro/specs/completed/` | 完了 |
| `.kiro/specs/_rejected/` | 却下（集計対象外・参考） |
| `spec.json` を持たないディレクトリ（例: `shape-*`） | 構想段階（Phase 0）として別掲 |

- 直下に `phase=completed` のまま残る仕様（例: 旧メタ仕様）があれば `completed/` への移動候補として棚卸しに挙げる
- **過去の棚卸しの基準実数（2026-06-28〜2026-07-29 の 26 行）は `roadmap-history.md` の末尾「旧・focus.md 棚卸しの基準実数ログ」へ退避した**（2026-09-20）。本ファイルには**最新の 1 行だけ**を置き、更新するときは古い行をそちらへ足してから置き換える（常時読み込みのファイルを履歴で太らせない）。
- **spec は名前で呼ぶ**（2026-09-26 開発者指示）: 報告・brief・コミット・PR で spec を指すときは spec 名を書き、台帳の番号（「#数字」）は使わない。台帳の番号の列は `roadmap.md` から外した。「#数字」は `PR#185` のように接頭辞を付けた PR 番号にだけ使う。
- **並走できる spec の紹介の形**（2026-09-26 開発者指示）: 挙げるのは**完全並走できるものだけ**＝要件から実装・完了まで同時に進められ、触るソースファイルの重なりが 0 で、条件（要件までで止める・先進坑の go を待つ・接触制限つき）が付かないもの。条件付きは外す。Fable 推奨を先頭に、「① Fable 推奨：`spec 名`（一言の説明）」＋`/kiro-start` のコマンドだけの短い形で並べ、前置きは 1〜2 行・注意書きや削る順は付けない（聞かれたら答える）。
- 棚卸しの基準実数（2026-12-12 更新 68・棚卸56・`main` `8db2be08` 基準・その前は 2026-12-11 更新 67＝棚卸55・`cf24ffd7`）: 完了 **439**（`completed/` 直下の実測エントリ数・C40 の 6 本が完了） / **spec.json 有りの active = 0** / **brief-only = 107**（`.kiro/specs/` 直下の実測。`roadmap.md` の spec 台帳の 107 本と一致＝棚卸55の 110 本 − 完了 6〔C40〕＋起票 3〔`end-task-helper-tree`・`reactor-popup-menu-followup`・分割の `window-snap-other-windows`〕）。open PR 0 本。M1 は 2026-09-11、M2 は 2026-10-02 に完成宣言済み（PR#210）。**公開済みは `v0.0.2`（10-06）・`v0.0.3`（10-18）・`v0.1.0`（11-04・PR#421）・`v0.2.0`（12-09）・`v0.2.1`（12-10）**。**着手の大枠は「版の段」**（今の版は v0.4.0＝最低限のアニメーション・windows-reactor を前提にする・残り 17 本＝C42〜C45 の 4 ウェーブの見込み。v0.3.0 は spec 0 本で `/release 0.3.0` を実行中）。**1 ウェーブは最大 6 本。今の版の先頭を先に取り、開発者が解くまで 1 席を windows-reactor の列〔版の行に入れずいつも割り込み〕に充て（メモリリークの調べは、在るなら原則として `/release` の直前のウェーブに 1 本だけ）、残りの席には今の版の着地とリリースを遅らせない spec を、次の版 → その次の版 → … → 版に縛らない列 → 「いつか」の順に割り込みとして入れ、1 ウェーブをなるべく 6 本にする**（2026-12-07 開発者・2026-12-09 改め・判定の正本は `/kiro-next` のスキルの「Version gate」）。**同じ版の中の並びは 4 区分＝A 開発者が起票を頼んだもの ＞ B バグ ＞ C ukadoc の拾い残し・バグでない持ち越し ＞ D 夢・据え置き・保留**（2026-10-07 開発者指示・並べ方の手順の正本は `/kiro-next` のスキル）。棚卸56のウェーブ C42＝`resident-ghost-rotation`（Fable）・`shell-balloon-scale-setting`・`seriko-interval-combinations`・`balloon-switch-missing-face`・`text-reveal-dance`＋windows-reactor の `tasktray-icon`（6 本）。始めるのはタグ `v0.3.0` の後。

## 運用上の注意

- `.kiro/specs/`直下には、進行中の仕様ディレクトリだけでなく、調査メモや戦略文書が単体Markdownとして置かれることがある
- ROADMAPと進捗集計の対象は、原則として`spec.json`を持つ仕様ディレクトリ
- `completed/`配下には履歴上の古いphase値を含む仕様が残るため、集計時は配置場所を優先して判断する

## 参照先

📍 `.kiro/steering/roadmap.md` … **ロードマップ正本**（kiro 標準テンプレート・`inclusion: manual` で非常駐。`/kiro-discovery` 再入・`/kiro-spec-batch` が標準パスで参照）
📍 `.kiro/specs/*/spec.json` … 各仕様の phase/approvals（件数は配置フォルダ基準で数える）
📍 `doc/COMPAT_ARCHITECTURE.md` … 設計判断の正本
📍 `doc/README.md` … `doc/` の案内（俯瞰の HTML の作り方と開き方・今も効く文書と歴史の書き分け）
📍 `.kiro/steering/two-tunnel.md` … 二坑モデル規律の正本（`inclusion: manual` で非常駐）
📍 roadmap.md「エンジン固有名」節 … 7エンジン⓪〜⑥の固有名正本（**ghost / shiori / parsers / kanade / sakura / seriko / emo**・2026-07-02 確定）
