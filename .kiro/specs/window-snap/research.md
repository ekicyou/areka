# ギャップ分析: window-snap

- 分析日: 2026-12-18（worktree `claude/kiro-start-window-snap-1dec52`・main `0bc5cd0c5` の上）
- 入力: `requirements.md`（要件 1〜13・未決の議題 1〜10）・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の「ウェーブ編成」C43）
- 正典: ukadoc MCP で `\![set,alignmenttodesktop,osuwari]について`（`ukadoc:list/sakura-script/surface/bang-set-alignmenttodesktop.note`）・`\![set,alignmenttodesktop,方向]`・descript の「サーフェスの位置情報」・`point.osuwaripos.x`／`.y`・`\![set,sticky-window]` を引き直した。
- この文書は分析と選択肢を並べる。決めは要件の討議と設計の段で行う。

## 1. 分析の要約

- **位置を書く道は 1 本にまとまっている**。キャラクターの窓の位置は、大きさの変化（表情の切り替え・DPI・表示倍率）・台本の吸着の指令・シェルの切り替え・作業領域の変化のどれも `resize_window_to`（`crates/areka-placement/src/follow/window_move.rs`）を通り、その中の射影 `project_anchor`（`follow/anchor.rs`）で辺へ映す。ドラッグは `on_char_drag`（`follow/drag_follow.rs`）、`\![move]` は `apply_move_directive`（`crates/areka-runtime/src/move_cue_place.rs`）が同じ `project_anchor` を呼ぶ。お座りの位置の計算をこの 3 か所の射影の位置へ足せば、要件 8 の座り直しの契機はほぼ全部そろう。
- **足りないのは「データを持つ吸着」**。今の吸着の向き `Anchor` は 5 値の `Copy` の列挙で、`Anchored(Anchor)` と `AnchorSource` の 2 つの部品が窓に付く。お座りはオプション 13 個・覚えた比率・前回置いた位置を持つので、`Anchor` に値を足すか、別の部品を足すかが設計の分かれ目になる（3 章）。
- **件 1（作業領域の変化で 4 つの辺へ沿わせ直す）は小さい**。`resnap_for_work_area_change`（`crates/areka-runtime/src/frame/work_area_sync.rs` 224 行目）の `Anchor::Bottom` だけを通す絞りを外せば、射影はすでに 4 つの辺を扱う。ただし、上端の窓を動かさないことを固定したテストが 1 本ある（`crates/areka-runtime/src/frame_work_area_resnap_tests.rs` の `a_top_anchored_char_window_is_left_alone_while_a_bottom_anchored_one_moves`）。このテストは陳腐化するので、逆の向きへ書き直す。
- **正典と今の areka の決まりが食い違う所が 3 つある**: ⑴ 窓の組（sticky-window）の「親」は areka の帳簿に無い（組は順序を持たない `BTreeSet`）⑵ 組の相手が連れ動くのはドラッグと `\![move]` だけ、と対応表 §8 に記録済みだが、正典のお座りは「親が座ると子は一緒に動く」⑶ シェルの切り替えで、台本の吸着は今は残るが、正典のお座りは止まる。
- **規模と危険度**: L（14〜18 タスクの見込みは妥当）・中。新しい技術も外部の依存も無いが、位置を書く道・記憶・組・ドラッグの書き手の 5〜6 か所に同時に手が入る。

## 2. 今のコードの調べ

### 2.1 関係するファイルと役割

| 場所 | 役割 | お座りとの関係 |
|---|---|---|
| `crates/areka-placement/src/resolver.rs`（687 行） | `enum Anchor { Top, Bottom, Left, Right, Free }`（`Copy`）・`Anchor::from_alignment`・`from_word`・起動の位置 `resolve_placement_in`・`joins_chain`／`x_effective`／`y_effective` | お座りの語の受け口。起動の位置（要件 9.3）と、横の連なり（鎖）に入るかの決まり |
| `crates/areka-placement/src/config.rs`（713 行） | descript の `seriko.alignmenttodesktop` の 4 段の優先と `enum Alignment { Bottom, Free, Seam(String) }` | `osuwari,--…` は今 `Seam` へ入り、`from_word` が読めずに `Bottom`＋警告になる。descript の値はカンマを含めて保たれる（`areka-parsers` の `kv/parse.rs` は最初のカンマ 1 つで分ける） |
| `crates/areka-placement/src/script_alignment.rs`（190 行） | `AlignmentWord`・`parse_alignment_word`（最初の引数だけ読み、2 つ目からは `debug!`）・`apply_script_alignment` | 台本の `osuwari` は今 `Unknown("osuwari")` になり、`free` と同じに外れる（対応表 §8 の 144 行目の決まり）。オプションは捨てている |
| `crates/areka-placement/src/follow/anchor.rs`（162 行） | 射影 `project_anchor(anchor, raw, size, snapshot)`・部品 `Anchored`・`AnchorSource { descript, by_script }` | お座りの位置の計算をつなぐ所。今の引数（向き・生の位置・大きさ・作業領域）では、お座りのオプション・比率・モニタの全体の矩形が足りない |
| `crates/areka-placement/src/follow/window_move.rs`（920 行） | `resize_window_to`（大きさの変化の一本道・べき等の書き飛ばし・バルーンの追従・遷移の守り） | 要件 8.1〜8.3・8.5・8.7。1,000 行の手前なので、足す分は新しいファイルへ |
| `crates/areka-placement/src/follow/drag_follow.rs`（531 行） | `on_char_drag`／ドラッグの終わり（`policy_mapped_position` で生のドラッグの位置を戻して射影・ドラッグの終わりに記憶へ書く） | 要件 6.3（カーソルのモニタ）・7.1〜7.4（動かせる範囲と比率）・9.1（記憶に書かない） |
| `crates/areka-placement/src/follow/sticky_follow.rs`（448 行） | 組の相手の連れ動き・`wintf_moves_window`（Free で組に無い窓だけ Windows に動かさせる）・`sync_drag_writer`・`drag_anchor` | お座りの窓は動かせない向きを縛るので areka が書く側。要件 10 |
| `crates/areka-placement/src/sticky_group_ledger.rs`（331 行） | 窓の組の帳簿。`StickyGroup.members: BTreeSet<u32>`（「並び順に意味を持たせない」） | 要件 10.1 の「親」がこの帳簿に無い |
| `crates/areka-placement/src/reseed.rs`（566 行） | シェルの切り替えで `replace_anchor`（`by_script` の窓は向きを残す） | 要件 1.7（台本のお座りは止める）・2.3 |
| `crates/areka-placement/src/persist.rs`（733 行）・`persist_save.rs`（480 行） | 立ち位置の記憶（下端だけ原点を中央に移す `char_pos_to_origin_x`・復元の可視性の寄せ・起動の終わりの書き込み `persist_unremembered_char_positions`） | 要件 9 |
| `crates/areka-placement/src/reset_pos.rs` | 並べ直し（`\![execute,resetwindowpos]` とメニューの「シェル位置初期化」。メニューは `crates/areka/src/menu/reset_pos_frame.rs` → `areka-runtime` の `request_reset` → ここ） | 要件 7.10。メニューのファイルには触らずに済む |
| `crates/areka-placement/src/follow/work_area.rs`（310 行） | `MonitorSnapshot`（作業領域だけ）・`MonitorDpiTable`（モニタの矩形 `bounds` と DPI）・`work_area_for_window`（窓の中心が居るモニタ） | 要件 6.1・6.2。`--area=desktop` のモニタの矩形は `MonitorDpiTable.entries[].bounds` にある |
| `crates/areka-runtime/src/frame/work_area_sync.rs`（273 行） | モニタ表の同期と `resnap_for_work_area_change` | 件 1・要件 8.3 |
| `crates/areka-runtime/src/move_cue.rs`（426 行） | 台本の指令の読み。`("set", "alignmenttodesktop"|"alignmentondesktop")` が `parse_alignment_word(&tokens[1..])` を呼ぶ | 要件 1.1・1.2・3 |
| `crates/areka-runtime/src/frame/drain_resnap.rs`（910 行） | `PositionCue::SetAlignment` を `apply_script_alignment` へ渡す | 経路だけ。1,000 行の手前 |
| `crates/areka-runtime/src/move_cue_place.rs` | `\![move]` の適用。移動先を `project_anchor` に通してから `move_window_to` | 要件 7.4・7.9。**brief の触るファイルの一覧に無い** |
| `crates/areka-runtime/src/move_cue_geometry.rs` | `BaseposResolver`／`CanonDefaultBasepos`（x＝幅÷2・y＝下端）と 9 点の参照点の計算 | 要件 5.3。基準位置の既定がここ（`areka-runtime`）にしか無い |

### 2.2 守られている決まり（新しいコードも従う）

- 座標と大きさは物理 px だけ。演算は `saturating_*` で panic しない。
- 計算は World に触れない純粋な関数に置き、World の側の薄い関数が記録を出す（`move_cue_geometry.rs`・`sticky_group_ledger.rs`・`project_anchor` が先例）。要件 13 はこの形でそのまま満たせる。
- テストは実装と同じディレクトリの兄弟ファイル（`*_tests.rs`）へ置く。ファイルは 1,000 行を超えない（`window_move.rs` 920 行・`drain_resnap.rs` 910 行は足さずに新しいファイルへ）。
- 記録は `warn!(event = "…", seat, ghost, scope, …)` の形（`script_alignment.rs`）。ログの無い縮退の道を作らない。
- 依存の向き: `config` ← `resolver` ← `measure` ← `spawn`／`follow`。`areka-placement` は `areka-runtime` に依存できない（逆向き）。
- 位置を書く前のべき等の書き飛ばし（`resize_window_to` の手順 4）が、要件 8.5「何も変わっていなければ動かさない」をすでに担う。

### 2.3 位置を書く道（お座りが差し込む所）

```
台本 \![set,alignmenttodesktop,…]
  → move_cue.rs（読み）→ PositionCue::SetAlignment → drain_resnap.rs → script_alignment::apply_script_alignment
      → Anchored／AnchorSource を書き換え → resize_window_to(今の大きさ, MoveCue)
表情の切り替え（大きさの変化）→ drain_resnap.rs → resize_window_to(Resnap)
DPI・表示倍率 → frame/rescale.rs → frame/dpi.rs → resize_window_to
シェルの切り替え → reseed.rs（replace_anchor）→ resize_window_to(Restore)
作業領域の変化 → work_area_sync.rs::resnap_for_work_area_change（Bottom だけ）→ dpi.rs::reproject_char_window_at_current_size → resize_window_to
ドラッグ → drag_follow.rs::on_char_drag → policy_mapped_position → project_anchor（areka が書く窓だけ）
\![move] → move_cue_place.rs::apply_move_directive → project_anchor → move_window_to
```

`resize_window_to` の呼び手は 7 か所（`sticky_follow.rs`・`window_move.rs`・`reseed.rs`・`script_alignment.rs`・`frame/dpi.rs` 2 か所・`frame/drain_resnap.rs`）で、全部が上の道に入っている。

## 3. 要件ごとの対応表（ギャップの印: Missing＝無い／Constraint＝今の決まりとぶつかる／Unknown＝調べが要る）

| 要件 | 今ある物 | ギャップ |
|---|---|---|
| 1.1・1.2 台本で始める | `move_cue.rs` の受け口（綴り 2 つ）・`apply_script_alignment` | **Missing**: `parse_alignment_word` が `osuwari` と後ろのオプションを読まない。`AlignmentWord` にお座りの腕が無い |
| 1.3・1.6 既定の値・指定し直し | — | **Missing**: オプションの型と既定の値。指定し直しで比率を消す（7.7 と同じ所） |
| 1.4・1.5 ほかの向き・`default` で止める | `apply_script_alignment` の `Default` の腕（`source.descript` へ戻す） | **Missing**: descript が `osuwari` のとき、`AnchorSource.descript` が `Anchor` 1 値なのでオプションを持てない。`default` で descript のオプションへ座り直すには、descript のお座りのオプションを窓かゴーストの席に控える所が要る |
| 1.7 シェルの切り替えで台本のお座りを止める | `reseed.rs::replace_anchor`（`by_script` の窓は向きを残す） | **Constraint**: 今は台本の `top` などがシェルの切り替えを越えて残る。お座りだけ止める非対称を作るか、台本の吸着の全部を止めるかの決めが要る（議題の候補 3） |
| 1.9 `\0`・`\1` を別に | 部品は窓ごと | なし |
| 2.1〜2.3 descript の `osuwari` | `config.rs` の 4 段の優先・`Alignment::Seam` | **Missing**: `Alignment` にお座りの腕が無い。`resolve_placement_in` の起動の位置にお座りの計算が無い |
| 2.4・3.6 読めないオプションの警告 | `move_cue_args.rs` の `MoveNote` の型（読みの置き換えを値で返し、受け口が 1 件ずつ `warn!`） | **Missing**: お座りのオプションの読み。先例の `MoveNote` の形が使える。descript の解決は起動・シェルの切り替え・並べ直しのたびに走るので、同じ警告が何度も出ないかを設計で確かめる |
| 2.5 警告なしで受ける | `resolve_placement_in` が知らない値で `warn!` | **Missing**: お座りを知らない値の警告から外す |
| 3.1〜3.8 13 個のオプション | `move_cue_args.rs` の名前付きの形の読み（大小を問わない・後勝ち・知らないキーは記録して無視） | **Missing**: お座り専用の読み。`move_cue_args.rs` は `areka-runtime` にあり、`areka-placement` から使えない。descript の値（`areka-placement` の `config.rs`）と台本（`areka-runtime`）が同じ読みを通るには、読みを `areka-placement` に置く |
| 4.1〜4.7 原点の書き方 | `move_cue.rs` の `RefX`／`RefY`（`left`・`right`・`base`・`center`／`top`・`bottom`・`base`・`center`） | **Missing**: 語が違う（`osuwari` が無い・`tl` などの 2 文字が無い）。1 語だけの書き方の意味も違う（`\![move]` は両軸に同じ語、お座りは `base`・`osuwari` 以外なら X だけで Y は `top`）。流用せず別の読みにするのが正典に合う |
| 5.1・5.2 位置の式 | `move_cue_geometry.rs::compute_move_target`（`枠の上の点 + ずれ − 窓の中の点`）が同じ形の式 | **Missing**: お座りの純粋な計算。式の形は先例と同じだが、`--x=`／`--y=` に拡大率を掛けない（要件 13.3）点が `\![move]`（`scale_signed(d, k)`）と違う |
| 5.3・5.4 足元の中央 | `CanonDefaultBasepos`（`areka-runtime` の `move_cue_geometry.rs`） | **Constraint**: 基準位置の既定が `areka-runtime` にしか無い。`areka-placement` へ移すか、同じ式を 2 つ持つか（議題の候補 6）。`surfaces-basepos` はこの trait を差し替える前提で brief を書いている |
| 5.5・13.2 正典の数値の例 | — | 純粋な関数ならそのまま固定できる。正典の `--target=fix` の行は 3 本（(860,740)・(0,740)／(1720,740)・(860,270)）と、`--side=bottom` で `--origin=osuwari --target-origin=center.top` の (860,790) がある。(860,270)・(860,790) はお座りの点 (100,250) を入力として与える |
| 6.1・6.2 `--area=` | `MonitorSnapshot`（作業領域）・`MonitorDpiTable.entries[].bounds`（モニタの全体） | **Missing**: 2 つの資源を同じモニタの番号で引く口。今の射影は `MonitorSnapshot` しか受けない |
| 6.3 ドラッグ中はカーソルのモニタ | `on_char_drag` は `ev.position`（カーソル）を持つ。今の射影は窓の中心でモニタを選ぶ | **Missing**: お座りのときだけカーソルの位置でモニタを選ぶ引数 |
| 6.4・6.5 `--side=` と仮の矩形 | — | **Missing**: 純粋な計算（厚さ 100 の矩形を辺の外へ置く） |
| 6.7 相手なしの記録 | — | **Missing**: 記録の 1 行 |
| 6.8・6.9 はみ出しの判定と前後の順を変えない | `resize_window_to` の手順 3c の遷移の守り（`apply_visibility_guard`）・3d の `clamp_grown_free_default` | **Constraint**: 遷移の守りは「見えていた窓が全部の作業領域から外れる」書き込みを横に寄せる。正典の (860,-250) のような画面の外の位置へお座りが書くとき、この守りが位置を変える。お座りの窓を守りの外にするかの決めが要る（議題の候補 7） |
| 7.1〜7.3 動かせる範囲 | `drag_follow.rs` の areka が書く道・`sticky_follow.rs::partner_target` の「縛った軸の量を捨てる」形 | **Missing**: 軸ごとの範囲の寄せ。`DragConfig.move_window` は `anchor.is_free()` で決まる（`spawn.rs` 553 行目・`wintf_moves_window`）ので、お座りの窓を areka が書く側に入れる |
| 7.4〜7.8 比率 | — | **Missing**: 窓ごとの状態（向きごとの比率・前回置いた位置）。「前回の配置から動かされた」を見分けるには、お座りが最後に書いた位置を控える |
| 7.9 動かせない向きへの `\![move]` | `move_cue_place.rs` が `project_anchor` に通す（吸着した軸は台本の値を使わない＝対応表 §8 の 139 行目） | **Missing**: `move_cue_place.rs` のお座りの腕。brief の触るファイルの一覧に無いので、一覧へ足す |
| 7.10 シェル位置初期化 | `reset_pos.rs::reset_window_positions`（並べ直しの位置へ `move_window_to`） | **Missing**: お座りの窓は並べ直しの位置でなくお座りの既定の位置へ座り直す腕 |
| 8.1・8.2 大きさの変化 | `resize_window_to` の一本道 | お座りの腕を足すだけ。今の下端の「原点＝下端中央を保つ付け替え」（手順 3b）はお座りには当てない |
| 8.3 基準の矩形の変化 | `resnap_for_work_area_change` | **Constraint**: 渡される差分 `SnapshotChange` は作業領域（`MonitorSnapshot`）だけを持つ。モニタの全体の矩形だけが変わったとき（`--area=desktop` で解像度だけ変わる等）を見分けるには、差分に `MonitorDpiTable` を足すか、お座りの窓は差分を見ずに全部求め直す（べき等の書き飛ばしで書き込みは出ない） |
| 8.4 別のモニタで離す | ドラッグの終わり `finish_char_drag` | **Unknown**: 基準のモニタを「窓が居るモニタ」として毎回求めるか、状態として控えるか（下の 4 章の調べ 2） |
| 8.6 間隔で見張らない | 変化を受けて動く今の道 | なし（areka の決まりと合う。対応表 §8 へ記録） |
| 8.7 バルーン | `resize_window_to` の手順 6 `follow_balloon` | なし |
| 9.1 記憶に書かない | ドラッグの終わりの書き込み（`drag_follow.rs`）・`persist_unremembered_char_positions`（`persist_save.rs`）・隣り合いの印（`chain_finalize.rs`） | **Missing**: お座りの窓を書き込みから外す門。外し漏れがあると記憶に座った位置が残る |
| 9.2 前の記憶を残す | `forget_entries`（`persist_save.rs`） | お座りの間に消さないことを確かめる |
| 9.3・9.4 次の起動 | `resolve_placement_in`・`persist.rs` の復元 | **Missing**: descript がお座りなら記憶の復元を当てない腕。**Unknown**: 起動のとき窓はまだどのモニタにも居ないので、基準のモニタをどれにするか（主モニタ・記憶の位置のモニタ） |
| 10.1 組の子には当てない | `sticky_group_ledger.rs`（順序なし） | **Constraint**: 「親」が無い。正典の `\![set,sticky-window]` は「1,0 と指定すると \0（相方側）と \1（本体側）」と書くだけで、お座りの説明の「親」を定義しない（議題の候補 1） |
| 10.2 親が座ると子も動く | `follow_partners_on_drag`・`move_cue_place.rs` の連れ動き | **Constraint**: 対応表 §8 の 146 行目が「連れ動くのはドラッグと瞬間の `\![move]` だけ。吸着の当て直し・大きさの変化・作業領域の変化では相手を動かさない」と決めていて、`crates/areka-runtime/src/frame_sticky_no_follow_tests.rs` がそれを固定している。お座りで座り直すときに相手を動かすなら、この行の例外を足す（議題の候補 2） |
| 10.3 交代モードで隠れた窓 | 隠れている間も同じ道で位置を書く（brief の再測定） | なし（見込みどおり） |
| 11.1・11.2 4 つの辺で沿わせ直す | `project_anchor` は 4 つの辺を扱う。絞りは `work_area_sync.rs` 224 行目の 1 文 | **Missing**: 絞りを `Free` 以外へ広げる。上の「陳腐化するテスト」を書き直す。`Top` の窓の X、`Left`／`Right` の窓の Y は射影が保つので、追加の計算は要らない |
| 11.3・12.2 網羅台帳 | `assets.toml` の 8 行（2713・3064・3455・3485・4535・4977・5818・5833 行目あたり）・`sakura-script.toml` の 2944・2960・2980 行目あたり | 文の書き直し。8 行の「作業領域が変わったときに…沿わせ直さない」の 1 文を差し替える |
| 12.1 対応表 §8 | 139 行目（吸い付いた窓への `\![move]`）・144 行目（読めない向きは `free` と同じ）・146 行目（連れ動くきっかけ） | **Constraint**: 144 行目は今 `osuwari` を「読めない語」として `free` に倒す決まりを含む。お座りを受けると、この行の範囲を書き直す。146 行目も 10.2 の決め次第で書き直す |
| 13.1〜13.3 画面なしの検査 | `follow_test_support.rs`・`FrameHarness`・`move_cue_geometry_tests.rs` の純粋な検査 | なし（純粋な関数に置けば満たせる） |

## 4. 調べが要る所（Research Needed）

1. **基準のモニタの選び方が計算の結果に左右されないか**。今の `work_area_for_window` は窓の中心でモニタを選ぶ。お座りは「窓が居るモニタ」を基準にして位置を決め、その位置で窓の居るモニタがまた決まる。正典の例 (860,-250) のように窓の中心が画面の外へ出る位置では、次の座り直しで別のモニタ（いちばん近いモニタ）へ移り、座り直すたびに位置が揺れるおそれがある。基準のモニタを状態として控える（ドラッグを離したときと起動のときだけ決め直す）か、毎回求めるかを設計で決める。
2. **起動のときの基準のモニタ**（要件 9.3）。窓はまだ置かれていない。主モニタ・記憶の位置のモニタ・`resolve_placement_in` の `areas.primary` のどれにするか。
3. **遷移の守り（`apply_visibility_guard`）と既定の位置の寄せ（`clamp_grown_free_default`）がお座りの位置を変えないか**。要件 6.8「求めた位置へそのまま置く」と、今の守り（見えていた窓を画面の外へ書かない）がぶつかる。
4. **descript の警告の回数**。descript の解決は起動・シェルの切り替え・並べ直しで何度も走る。要件 2.4「1 行」をどの単位（起動ごと・解決ごと）で数えるか。
5. **台本の引数の区切り**。`\![set,alignmenttodesktop,osuwari,--target=@題名]` の `@文字列` にカンマが入るとき（さくらスクリプトの引用符）。この spec では `@` の相手を探さないが、読みでは値をそのまま保つ必要がある。トークナイザがどこで引用符を外すかを確かめる。
6. **`--x=`／`--y=` と表示倍率**（議題 4）。正典の `point.osuwaripos` は「サーフェスの拡大縮小に合わせて拡大縮小される」が、`--x=`／`--y=` は「ピクセル」とだけ書く。`\![move]` の `--X=` は areka で拡大率 k を掛けている（対応表 §8 の既存の裁定）。お座りで掛けないと `\![move]` と食い違う。

## 5. 実装の選択肢

### 選択肢 A: `Anchor` にお座りの値を足し、データは別の部品に持つ

- `enum Anchor` に `Osuwari` を足す（`Copy` のまま・データを持たない印）。オプション・比率・前回置いた位置は新しい部品（例: `OsuwariState`）に持つ。descript のオプションは `AnchorSource` の隣か席の状態に控える。
- 読み（オプション・原点）と純粋な計算は `areka-placement` の新しいファイル（例: `osuwari_args.rs`・`follow/osuwari.rs`）へ置く。
- `match anchor` の全部の場所でコンパイラが腕の追加を求める: `resolver.rs`（`joins_chain`・`x_effective`・`y_effective`・起動の位置）・`persist.rs`（原点の移しと復元の寄せ）・`sticky_follow.rs`（`partner_target`・`wintf_moves_window`）・`chain_finalize.rs`・`work_area_clamp.rs`・`move_shift.rs`・`move_cue_place.rs`・`drag_follow.rs`・`work_area_sync.rs`。
- 長所: 漏れをコンパイラが見つける（開発者の方針「コンパイラの静的な検査を優先」に合う）。「お座りは、それ自体がアラインの指定」という正典の書き方と同じ形になる。
- 短所: 触るファイルが増える（brief の一覧に無い `persist.rs`・`chain_finalize.rs`・`work_area_clamp.rs`・`move_shift.rs`・`move_cue_place.rs`・`spawn.rs` が入る）。`project_anchor` の引数ではお座りを計算できないので、`Osuwari` の腕は呼び手の側で分ける（射影の関数が 2 つになる）。

### 選択肢 B: `Anchor` は 5 値のまま、お座りの部品が上書きする

- 窓に `OsuwariState` が付いている間は、射影・ドラッグ・記憶・組の各所が部品の有無を見てお座りの道へ分ける。`Anchored` は descript か `Free` のまま。
- 長所: `Anchor` を使う場所を書き換えない。触るファイルは位置を書く道と記憶の門だけ。
- 短所: 部品を見るのを忘れた場所が黙って `Free` や `Bottom` として動く（記憶に座った位置が書かれる・Windows が窓を動かす・鎖に入る）。漏れをコンパイラが見つけない。不変条件（「`by_script == false` なら `Anchored.0 == descript`」）が崩れ、`AnchorSource` の意味が変わる。

### 選択肢 C: 吸着の部品をデータつきの列挙へ置き換える

- `Anchored(Anchor)` を `Anchored(Alignment)`（`Osuwari(Box<OsuwariSpec>)` などの腕を持つ `Copy` でない列挙）へ置き換える。
- 長所: 状態の置き場所が 1 つになる。
- 短所: `Anchor` は `Copy` を前提に多くの純粋な関数（`project_anchor`・`partner_target`・`char_pos_to_origin_x`・`joins_chain` ほか）とテストで値渡しされている。置き換えの量が大きく、比率など変わる状態と、オプションなど変わらない値が同じ部品に混ざる。

### 共通の部分（どの選択肢でも同じ）

- 読み: お座りのオプションと原点の読みは `areka-placement` に置く（descript の `config.rs` と台本の `move_cue.rs` の両方が使うため）。`MoveNote` と同じく、読みの置き換えを値で返し、記録は受け口が出す。
- 計算: 入力を「基準の矩形（モニタの全体と作業領域）・窓の大きさ・窓の中の点・オプション・比率」に限った純粋な関数にする。`window-snap-other-windows` が「相手の窓の矩形」を足せるよう、座る相手の矩形を引数で受ける形にしておく（要件の Adjacent expectations）。
- 件 1: 選択肢によらず `work_area_sync.rs` の絞りを外し、テストを書き直す。単独で先に着地できる小さいタスクになる。

### 比べ

| 観点 | A | B | C |
|---|---|---|---|
| 漏れの見つけ方 | コンパイラ | テストとレビューだけ | コンパイラ |
| 触るファイルの数 | 多い | 少ない | 最も多い |
| 既存の不変条件 | 保てる | `AnchorSource` の意味が変わる | 作り直し |
| 正典の書き方との近さ | 近い（アラインの 1 つ） | 遠い（上書き） | 近い |

## 6. 規模と危険度

- **規模: L**（14〜18 タスク）。読み 2〜3・計算 2・位置を書く道への接続 3〜4（大きさの変化・ドラッグ・`\![move]`・台本と descript の入口）・比率 2・記憶の門 1〜2・組 1〜2・件 1 の 1・台帳と対応表 1。
- **危険度: 中**。外部の依存も新しい技術も無く、純粋な計算は正典の数値の例で固定できる。危険は位置を書く道が多いことと、既存の決まり（対応表 §8 の 144・146 行目、組の帳簿、遷移の守り）との食い違いにある。

## 7. 同じウェーブ（C43）とのファイルの重なり

- brief と roadmap の ③ の一覧（`areka-placement` の `config.rs`・`resolver.rs`・`script_alignment.rs`・`reseed.rs`・`chain_realign.rs`・`persist_save.rs`・`lib.rs`・`follow/`、`areka-runtime` の `move_cue.rs`・`frame.rs`・`frame/{work_area_sync,dpi,drain_resnap,rescale}.rs`）は、ほかの 5 本（`shell-hover-animation`・`other-ghost-talk`・`taskbar-thumbnail`・`scope-currentmonitor-property`・`version-info-menu`）の一覧と重ならない。
- **一覧に足す必要があるファイル**（どれもほかの 5 本の一覧に無いので、重なりは生まれない）:
  - `crates/areka-runtime/src/move_cue_place.rs`（要件 7.4・7.9。選択肢によらず要る）
  - `crates/areka-placement/src/sticky_group_ledger.rs`（要件 10.1 の「親」を足すなら）
  - `crates/areka-placement/src/reset_pos.rs`（要件 7.10）・`persist.rs`（要件 9）・`follow/work_area.rs`（モニタの全体の矩形を引く口）
  - 選択肢 A なら `chain_finalize.rs`・`follow/work_area_clamp.rs`・`follow/move_shift.rs`・`spawn.rs`
  - 基準位置の既定を `areka-placement` へ移すなら `crates/areka-runtime/src/move_cue_geometry.rs`
  - テスト: `crates/areka-runtime/src/frame_work_area_resnap_tests.rs`・`frame_sticky_no_follow_tests.rs`
- **約束の確かめ**: ③ は `areka-runtime` の `lib.rs`・`consumer_ledger.rs` に触らない（② が触る）。お座りは `(set, alignmenttodesktop)` の既存の行を使うので `consumer_ledger.rs` の変更は要らない。`areka-runtime` に新しいファイルを足すときは、`lib.rs` でなく `frame.rs`（③ の一覧にある）か既存のモジュールの下で宣言する。
- メニュー（`crates/areka/src/menu/`）は ⑥ `version-info-menu` が触るが、要件 7.10 は `reset_pos.rs` の側で済むので触らない。
- 網羅台帳と対応表 §8 は別々の行・表の末尾への追記なので許される重なり。

## 8. 設計の段への申し送り

- 選び方の観点: 漏れをコンパイラで見つけたいなら選択肢 A、触る範囲を絞るなら B。どちらでも、読みと計算は `areka-placement` の新しいファイルに純粋な関数として置き、正典の数値の例をテストで固定する。
- 件 1 は独立した小さいタスクにでき、ほかのタスクを待たない。
- 4 章の調べ 1〜3 は設計の初めに決める（位置が揺れる・画面の外へ置けない、は実機で気づきにくい）。

## 9. 要件の討議から設計の段へ回す事項

要件の討議（カテゴリ B）で、how に当たるので設計の段で決めるとした事項。

1. 状態の持ち方（5 章の選択肢 A・B・C）。
2. お座りのオプションと原点の読みを `areka-placement` に置く形（descript の `config.rs` と台本の `move_cue.rs` が同じ読みを通る）と、`move_cue_args.rs` の `MoveNote` の形を倣うか。
3. 基準位置の既定（足元の中央）を `areka-placement` へ移すか、同じ式を 2 つ持つか。`surfaces-basepos` が `BaseposResolver` を差し替える前提を崩さない形にする。
4. descript のお座りのオプションを控える所（台本の `default` で descript のオプションへ座り直すため。`AnchorSource.descript` は `Anchor` 1 値しか持てない）。
5. `--area=desktop` のモニタの全体の矩形の変化を、作業領域の差分 `SnapshotChange` に足して見分けるか、お座りの窓は差分を見ずに全部求め直すか（べき等の書き飛ばしで書き込みは出ない）。
6. descript の読めないオプションの警告を数える単位（解決は起動・シェルの切り替え・並べ直しのたびに走る。同じ値への警告を繰り返さない形）。
7. 台本の引数に引用符つきのカンマが入るときの区切り（`@文字列` の値をそのまま保つ）。
8. 件 1（作業領域の変化で 4 つの辺へ沿わせ直す）を、ほかのタスクを待たない最初の小さいタスクにするか。
9. brief の触るファイルの一覧へ足すファイル（7 章）。

## 10. 設計の段の調べ（2026-12-18）

### 10.1 調べの種類と読んだもの

- 種類: 既存の機能の拡張なので軽い調べ（`design-discovery-light.md`）。外の依存は足さない。
- 読んだもの: 正典 `ukadoc:list/sakura-script/surface/bang-set-alignmenttodesktop.note` の全文・`Anchor` を読むすべての場所（`resolver.rs`・`chain_finalize.rs`・`chain_rule.rs`・`follow/anchor.rs`・`follow/move_shift.rs`・`follow/sticky_follow.rs`・`follow/window_move.rs`・`follow/work_area_clamp.rs`・`persist.rs`・`reseed.rs`・`spawn.rs`・`frame/work_area_sync.rs`・`move_cue_place.rs`）・`follow/drag_follow.rs`・`follow/work_area.rs`・wintf の `Monitor`・`default_pos.rs`・`seat_windows.rs`・`reset_pos.rs`・`script_alignment.rs`・`config.rs`・`move_cue.rs`・`move_cue_geometry.rs`・`lib.rs` の `scope_scaling`・`follow/offset_space.rs`。
- 使ったスキルの決まり: `kiro-spec-design`（`design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）・`japanese-writing`。

### 10.2 9 章の 9 件の決め

| 件 | 決め | 理由 |
|---|---|---|
| 1 状態の持ち方 | 選択肢 A。`Anchor::Osuwari` を足し、データは部品 `OsuwariSeat` に持つ。`Anchor` を読む判定は網羅の `match` に書き直す | お座りを決めていない場所がコンパイルで止まる。`Anchor` は `Copy` のまま |
| 2 オプションの読みの置き場所 | `areka-placement/src/osuwari_args.rs`（純粋・記録なし・`OsuwariNote` を値で返す） | descript の読み（`config`・`resolver`）と台本の読み（`script_alignment`）が同じ読みを通る |
| 3 基準位置の既定 | `BaseposResolver`・`CanonDefaultBasepos` を `areka-placement/src/basepos.rs` へ移し、`move_cue_geometry.rs` は再輸出 | 2 か所に同じ式を書かない。`surfaces-basepos` が差し替える口は 1 つ |
| 4 descript のオプションの持ち方 | 2 つ目の置き場を作らず、席の `DefaultPlacementBasis` から読み直す | 値の持ち主を 1 つにする |
| 5 作業領域の変化 | 辺の 4 つは前後の射影を比べる。お座りは差分を見ずにいつも対象にし、書き込みはべき等の書き飛ばしで止める | `--area=desktop` の全体の矩形の変化とモニタの消滅を差分から見分ける処理が要らない |
| 6 descript の警告の単位 | descript を当てるとき（起動・後から足した窓・シェルの切り替え）だけ出し、`default` と並べ直しの読み直しでは出さない | 同じ値への警告を繰り返さない |
| 7 引用符つきのカンマ | さくらスクリプトの読み手が区切った値をそのまま受け、ここで再び区切らない | 区切りは上流の 1 か所 |
| 8 件 1 を最初のタスクにするか | タスクの段で決める（設計は件 1 を `work_area_sync.rs` の対象の選び方の書き直しとして独立に置いた） | 依存が無い |
| 9 brief へ足すファイル | 設計の File Structure Plan のとおり | — |

### 10.3 まとめ方（synthesis）

- 一般化: 位置を書く道（大きさの変化・ドラッグ・`\![move]`・面の `move`）が同じ射影 `project_anchor` を呼んでいたので、振り分け口 `place_anchored` を 1 つ置き、原因（`PlaceCause`）だけを渡す形にした。お座りの計算は「座る相手の矩形」を引数で受け、`window-snap-other-windows` がほかの窓の矩形を渡せる形にした。
- 作るか採るか: 新しい依存は無い。拡大率は `scope_scaling`、ずれの丸めは `scale_signed`、モニタの選び方は `monitor_containing` と同じ半開区間の規則を使う。
- 簡素化: 比率は小数でなく整数の組（ずれ・範囲）で持つ。descript のオプションは保存せず読み直す。作業領域の変化でお座りの窓だけは差分を見ない。

### 10.4 調べで分かった事実

- `MonitorDpiTable` にモニタの同一性（HMONITOR）と主モニタの印が無い。`MonitorDpiEntry` に `handle`・`is_primary` を足す（組み立ての 5 ファイルが変わる）。
- `resize_window_to` は 920 行のファイルにあり、行を増やせない。手順 3 の 2 文と手順 6 の `follow_balloon` を、新しいファイルの関数の呼び出しに置き換える。
- 起動の窓の位置は `ghost_session.rs` の `spawn_ghost_windows` の前に決まる。同じウェーブの ⑤ がこのファイルを触るので、お座りの起動の座り方は `seed_seat_windows_state` の最後で、まだ作られていない窓の `WindowPos` を書き換える形にした（設計の OPEN QUESTION 3）。
- `\![move]` の拡大率 k は表示層の `applied_ratio`、お座りの k は `scope_scaling` から求める。倍率の適用に失敗したときだけ食い違う（設計の OPEN QUESTION 1）。

### 10.5 危険

- HMONITOR は解像度の変更で作り直される場合があり、そのとき基準のモニタは主モニタに替わる（記録は残る）。
- `Anchor` の網羅の `match` への書き直しは振る舞いを変えない書き直しを含む。今のテストがそのまま緑であることで確かめる。

## 11. 設計の討議で決めたことの根拠

- **k の出どころ**: `drain_resnap.rs` の `\![move]` の道に「k は表示層の `applied_ratio` の 1 か所からだけ取り、モニタの DPI から計算し直さない」と決まりがある。お座りのずれも同じ真実源にしないと、倍率の適用に失敗した表情でだけ `\![move]` と食い違う。k が変わる時点は大きさの着地で分かるので、`areka-runtime` から窓の部品へ押し込む（変わった時点が分かるならプッシュ）。置き場は `frame/move_base_wait.rs` で、910 行の `drain_resnap.rs` は増やさない。brief の触るファイルの一覧に `move_base_wait.rs` が増える。
- **基準のモニタ**: 検証の重大な指摘 2。HMONITOR は表示の構成の変化で作り直されることがあり、HMONITOR だけで見分けると抜いていないモニタから主モニタへ移る。矩形を組にして、作り直しでも同じモニタを引ける。`pick_monitor` は `window-snap-other-windows` も使う口なので、この spec で形を決める。
- **記憶の門**: 検証の重大な指摘 1。呼び手ごとの門は `scope_add.rs` で漏れていた。位置を記憶へ送る口 `persist_entries` は 1 つなので、そこに門を置けば書く道が増えても漏れない。
- **組の子のドラッグ**: 正典の sticky-window は「位置に制限がある場合はその制限が優先され、X,Y のうち自由に動かせるものだけが追従」と書く。お座りの親の動かせる向きは `--xmove`・`--ymove` なので、その向きだけ付いて動く。親は前回の配置から動かされたので、正典の比率の決まりどおり覚え直す。
