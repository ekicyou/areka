# ギャップ分析: bottom-row-text-clip

> 2026-12-03・main `85f5cd9c` の上のワークツリー（`claude/kiro-start-bottom-row-text-clip-461b51`）で読んだ。行番号はこの時点のもの。実機（`areka.exe`）は回していない。

## 1. 分析の要約

- **件 1 の数え方の材料はもう揃っている**: 「行が収まるか」は `layout.rs:410` の `visible_window` が行の矩形（`rect.bottom`＝行の上端＋その行の em の最大値・`layout_scan.rs:491-496`）で数える。字の箱の下端（基線＋descent）は計測器の既存の口 `GlyphMetrics::horizontal_char_box_top`＋`line_box_height`（`layout.rs:139-190`・本番は `draw_metrics.rs:413-446` の実測の比）で、行の字ごとのインクは `draw_line_store.rs:231-263` の `GetOverhangMetrics` で既に測っている。新しい DirectWrite の呼び出しは要らない。
- **件 1 の ㋐ は同梱のバルーンの見える行の数を変える**: 書体の descent で数えると（㋐-②）、emo2-kakukaku の本体側は 4 行→3 行、相方側は 3 行→2 行になる見込みで、相方側は `kero_menu_capacity_test.rs` が「メニューの先頭の選択肢が描かれない」不具合の再発を止めている形そのものに当たる。しかも本番の数え方を `actor_present.rs` の中で変えると、`visible_window` を直に呼ぶ純粋な檻（12 か所）は緑のまま本番と食い違う。
- **件 2 は今のコードでは起きない**: 差し込み口の entity が描画資源の付いたまま替わる道は、再追従（`actor_attach.rs:323-415`）と箱の同期（`actor_box.rs:347-368`）でどれも資源を捨てるか退役させ、外すのは資源が覚えた持ち主（`surface.rs:263-284` の `self.owner`）。残るのは「公開の `register_actor` を装着済みの actor へ別の差し込み口で直に呼ぶ」形だけで、本番の呼び手は無い。
- **件 3 は檻の置き場と突き合わせ方に決めが要る**: 右から左の横書きの線は、行内の軸だけを `HitTestTextRange` と比べる檻が既にある（`viewbox_draw_underline_tests.rs:162-185`・GPU 無し）。実 GPU で D2D 自身の下線と比べる縦書きの檻（同 `:493-588`）の兄弟に足すのが自然だが、横書きの線は `balloon-text-bugs` の決めで上端をベースラインに置く（D2D の `offset` を使わない）ので、行送りの軸は D2D の線と合わない。本番は右から左の段落を作らない（`draw.rs:293`）ので、右から左の腕に本番で届くかも未確認。
- **ウェーブの約束（C31 ⑥ の触るファイルの一覧）から外れうるファイル**: `scroll_marker.rs`（件 1 で `visible_window` の口を変える場合）・`actor_attach.rs`／`actor_box.rs`／`actor_decoration.rs`（件 6 の警告を登録口に置く場合）・`viewbox_draw_underline_tests.rs`（件 3 の実 GPU の檻）・`viewbox_draw_decoration_tests.rs`（件 5 で引数を外す場合）・`draw_metrics.rs`／`draw_line_store.rs`（件 1 を字ごとのインクで数える場合）。同じ C31 の他の 5 本は emo-text に触らないので、実際にぶつかる相手は居ない（一覧に足す記録の扱いだけ）。

## 2. 今のコードの姿

### 2.1 件 1（最下行の字の下の部分の欠け）

| 所 | 中身 |
|---|---|
| `layout.rs:410-455` `visible_window` | 横書きは `far = rect.bottom`・`boundary = region.bottom()`。`last_far <= boundary` なら送らない。送るときは `last_far - (near(line) - origin) <= boundary` を満たす最小の先頭行（`:439-442`）。純粋・計測器を受け取らない |
| `layout_scan.rs:472-511` `finish_line` | 行の矩形の行送りの軸の丈は `line_height`＝その行の字の em の最大値（装飾が無ければ `font_height`）。descent も行間も入らない |
| `actor_present.rs:225-245` | 文字の面は validrect（遠い辺は画像で切った `clip`）ちょうど。面の下端＝`clip.1 - region.top()` |
| `actor_present.rs:478` | 本番の見える範囲は `scroll_marker::window_for` → `LayoutEngine::visible_window`（`scroll_marker.rs:220-226`）。`window_for` は手動の送りの位置と `page_lines` も同じ答えから作る |
| `actor_present.rs:677-718` `arrange_lines` | 字の大きさは `resolved.font.height`（`ResolvedFont::height`・画像の画素）、計測器は `render.metrics`（`DWriteMetrics`・束縛した書体） |
| `layout.rs:139-152` `line_box_height` | 字の箱の丈＝`ascent + descent`。Yu Gothic UI は 1.3301em（28 画素で 37.24）・ＭＳ ゴシックは 1.0em（`draw_metrics.rs:413-421` の注記） |
| `layout.rs:179-190`・`draw_metrics.rs:443-446` `horizontal_char_box_top` | 字の箱の上端（基線 − ascent）の、行の矩形の上端からの量。書体の行間の無い書体は 0 |
| `choice.rs:226-239` | 上の 2 つの口の今の本番の使い手（選択肢の強調の帯の厚みと置き場）だけ |
| `draw_line_store.rs:231-263` | 行の TextLayout の `GetOverhangMetrics` で行の箱からのインクのはみ出しを実測（描く段・`visible_window` より後）。下線は行の TextLayout に焼かないので入らない（`:151`） |
| `viewbox.rs:127-151` `LineOverhang` | 上の実測の写し。注記に「Yu Gothic UI 28px は descent 側へ実測 3px」 |

**欠けの量の見立て（数で確かめる・実機の測りは Requirement 1）**: 本体側（面 0・validrect の上 46／下 168・Yu Gothic UI 28・行送り 30）は行の上端 46／76／106／136、行の矩形の下端 164 で 4 行目は「収まる」。基線は 136＋ascent 30.2≒166.2（`horizontal_char_box_top` は 0 の見込み）、字の箱の下端は 136＋37.24＝173.2 で、面の下端 168 から約 5 画素が欠ける。仮名だけの行のインクの下端は「行の箱＋3 画素」≒167 で 1 画素だけ内側に収まる見込み（`viewbox.rs` の注記の 3 画素を当てた推定）。

**相方側（`kero_menu_capacity_test.rs:1-17`）**: 描画範囲 (24,40)-(240,133)・同じ書体と寸。3 行目の上端 100・行の矩形の下端 128。字の箱の下端は 100＋37.24＝137.2 で 133 を越える。この檻は 10 月の不具合（行送りの旧式で 3 行目が 133 をあふれ、メニューの先頭の選択肢が送り出された）の再発を止めるもので、`visible_window` を直に呼んで「送らない」を固定している。

### 2.2 件 2（差し込み口の付け替え）

| 道 | 差し込み口が替わるとき資源はどうなるか |
|---|---|
| 再追従 `refresh_actor_binding`（`actor_attach.rs:323-415`） | 判定の鍵は binding 全体（`slot`・`window` を含む・`:342`・`:370`）。替われば下の段へ落ち、潰れていなければ資源を `retired_renders` へ退役（`:405-407`）→ 次の提示の頭で `discard`（`actor_present.rs:75`）。潰れていれば資源を残し、同じフレームの提示の潰れの枝（`actor_present.rs:230-236`）が `discard` |
| 箱の同期 `sync_boxes`（`actor_box.rs:347-368`） | `routing` の binding が違えば `unregister_box`（`:486-503`）で `discard` してから登録し直す |
| 箱の表の差し替え `set_box_layout`（`actor_box.rs:45-75`） | 箱の資源を全部 `discard` |
| 装置の作り直し（`actor_present.rs:145-178`） | 全部 `discard` |
| 装着 `connect_balloon_text`（`areka-runtime/src/frame/attach.rs:452-475`） | 装着の相（`wiring.attached` で 1 回）か、装着で繋げなかった scope の後追い（`scale_text.rs:180-188`）だけ。どちらも描画資源がまだ無い |
| `discard` の外し方（`actor.rs:193-198` → `surface.rs:263-284`） | 外すのは資源が覚えた `self.owner`。今の結線の写し（`binding.slot`）は使わない |

**残る形**: `register_actor`（`actor_attach.rs:149-169`・`pub`）は `routing` を上書きするだけで資源に触れない。装着済みの actor へ別の差し込み口でこれを直に呼ぶと、提示の「付けた区画は位置と寸だけを合わせる」枝（`actor_present.rs:249-261`）が古い差し込み口へ描き続ける。本番の呼び手は `register_actor_view` 経由の装着 1 回だけで、ここへは来ない（呼び手は `register_actor_binding` → `finish_registration`・`actor_attach.rs:178-226`）。

### 2.3 件 3・件 5（右から左の下線・`origin`）

- `underline.rs:59-81` `stroke_rect`: 横書きは左から右も右から左も同じ腕で `left = x`・`right = x + width`（「右から左でも DirectWrite が渡す原点は線の左端」）。brief の「原点から左へ幅を伸ばして写す」は今のコードに当たらない（古い記述）。行送りの軸は上端＝ベースライン（`offset` を使わない）。
- 檻: `underline_tests.rs:40-48`（純粋・右から左の写し）、`viewbox_draw_underline_tests.rs:162-185`（実 DirectWrite・アラビア文字を `SetReadingDirection(RIGHT_TO_LEFT)` で組み、線の左右の端が `HitTestTextRange` と 0.5 画素で合う・GPU 無し・行送りの軸は見ない）。実 GPU で D2D 自身の下線と画素で比べるのは縦書きだけ（`viewbox_draw_underline_tests.rs:493-588`・`shoot_d2d` `:429-466`・許し 4/255）。
- 本番の段落の向き: `draw.rs:279-301` の `DirectionRecipe` は横書きに左から右だけを使う。右から左の読みの向きが `DrawUnderline` に届くのは、左から右の段落の中のアラビア文字などの区間で DirectWrite が `RIGHT_TO_LEFT` を渡す場合だけで、渡すかどうかはまだ確かめていない（下の「調べること」）。
- `origin`: 本番の呼び手 2 か所（`viewbox_draw_render.rs:264`・`:345`）はどちらも `(0.0, 0.0)`。行の原点は `collect_underlines` の第 4 引数で `baseline_origin` に焼かれている（`:258`）。ほかの呼び手は檻だけ（`underline_tests.rs` の 5 か所は 0 でない原点を使う・`viewbox_draw_underline_tests.rs:141,180,537,649`・`viewbox_draw_decoration_tests.rs:876`）。
- `underline_tests.rs` は `lib.rs:403` の `PURE_SOURCES` に載る＝`windows` を使えない。実 GPU の檻は純粋でないファイルに置くしかない。`viewbox_draw_render.rs` には自分の兄弟の試験のファイルが無い（試験は `viewbox_draw.rs:322-366` の `viewbox_draw_*_tests.rs` 群）。

### 2.4 件 4（箱の押下の後の「済み」）

- `crates/areka-input/src/balloon.rs:113-158` `dispatch_selection`: 送れた後 `if let Some(runtime) = runtime { settle_after_selection(...) }`（`:138-140`）。`None` は記録なしに進み、その後の `info!`（選択の記録）は今どおり出る。借用の失敗の側（`settle_after_selection` `:94-110`）は `error!(event = "balloon_runtime_borrow_failed", …)` を既に出す。
- 呼び手: バルーン（`balloon_pressed.rs:133-139`）はいつも `Some`。箱（`shell_box_handler.rs:296-311` の `send_selection`）は `runtime_of(world)`（`:64-68`＝`RuntimeWiring` が無ければ `None`）。本番では押下の入口の写し（`read_point` `:71`）が同じ `runtime_of` を要るので、`None` のまま選択に届く道は無い。
- **檻の側の注意**: `shell_box_handler_tests.rs:1-10` は「world に `RuntimeWiring` を置かない」形で箱の押下を確かめる。この形は件 4 の `None` の道そのもので、記録を足すと箱の選択肢の押下の檻（`:649-656` など）のたびに新しい記録が出る。今の檻は記録を名前で数える（`events_named`）ので赤にはならないが、「本番では通らない道」を檻が毎回通る形になる。アンカーの押下は済みにしない（`settle_after_selection` `:99-101` が `Choice` 以外を返す）ので、記録はアンカーでは出さないのが筋。
- 記録の決まり（`logging.md`）: `error!`＝回復できない失敗、`warn!`＝回復できる失敗・縮退。近くの前例は借用の失敗の `error!`＋`event = "balloon_runtime_borrow_failed"`（構造の欄で `actor`）。

### 2.5 件 6（validrect の近い辺）

- `region.rs:236-245` `TextRegion::resolve`: 左と上は `resolve_or` → `resolve_coord`（`:372-375`・負は `extent + v`）。`validrect.left` が画像の幅より大きい負の値だと左が負になる（上も同じ）。遠い辺は `resolve_far_edge`（`:391-396`）で、画像で切るのは提示の側（`actor_present.rs:225-228` の `clip`）。
- 書き始めの角（`region.rs:248-251`）・折り返し・`visible_window` の境界（縦書き右から左は `-region.left()`・`layout.rs:426`）・送りの原点（`region.start()`）はみな解いた値をそのまま使う。
- 左上を引く所は全部 `TextRegion` の口を通る: `actor_present.rs:230,244-245,249-250`・`canvas.rs:336-337,346-347`・`choice.rs:308,383,425,527-528`（5 か所）。
- 記録の前例: `origin` の範囲外の宣言は、純粋層が値を `TextRegion::ignored_origin`（`region.rs:333`）に載せ、登録口（`actor_attach.rs:156-161` と箱の `actor_box.rs:446-452`）が前の値と比べて `warn!` を 1 回（`actor_decoration.rs` の `warn_ignored_origin`）。§8 の行（`doc/COMPAT_ARCHITECTURE.md:200`）が「毎フレーム呼ばれる解決関数には件数の出る記録を置かない」と書く。

## 3. 要件ごとの対応表

| 要件 | 今ある物 | ギャップ | 種別 |
|---|---|---|---|
| R1.1〜1.3 実機の撮り直し・3 つの位置と欠けの量 | 実機の撮り方は `balloon-text-bugs` の `real-machine-signoff.md` 7.4。実 GPU の読み戻しの形（面の高さ 122・Yu Gothic UI 28・4 行）は `actor_underline_present_tests.rs` の「実機の形」に既にある | 実機の撮り直しは未実施。欠けの量は、面を validrect より高くした対照の読み戻しと比べれば実 GPU の檻の中でも測れる（字の下端の行と欠けた画素の数） | Missing |
| R1.4 根は `target\` の下 | 決まりのとおり | — | Constraint |
| R2.1 数え方（【仮置き】㋐） | `visible_window`・`GlyphMetrics` の 2 つの口・`GetOverhangMetrics` の実測 | 数え方の選びと、どこで数えるか（純粋層か提示か）。下の 4 節 | Unknown（議題） |
| R2.2・2.7 欠けた画素 0 の檻 | 「実機の形」の檻の作り（`actor_underline_present_tests.rs`・771 行） | 最下行に `g`・`y` を置いた台詞で、字の下端が面の内側にあることの檻 | Missing |
| R2.3 面を広げない | `actor_present.rs:225-245` | — | Constraint |
| R2.4 下線の有無で行の位置・数を変えない | 下線は行の TextLayout に焼かず（`draw_line_store.rs:151`）、寄せは線だけ（`underline.rs:83-139`） | 字ごとのインクで数えるなら下線のインクを入れない形にする（今の実測は既に入れていない） | Constraint |
| R2.5・2.6 行の数が変わる台詞の記録 | — | ㋐ では同梱のバルーンで変わる（2.1 節の見立て）。檻の期待値（下記）の書き換えも伴う | Missing |
| R3 件 2 | 2.2 節 | 記録して閉じる根拠は揃った。守りを足すなら提示の枝に持ち主と差し込み口の突き合わせ | 閉じられる |
| R4 件 3 | 2.3 節 | 実 GPU で D2D と比べる右から左の檻・行送りの軸の比べ方・本番で右から左の腕に届くか | Missing／Unknown |
| R5 件 5 | 2.3 節 | 引数を外すと檻の 3 ファイル（うち 2 つは一覧の外）が変わる | Missing |
| R6 件 4 | 2.4 節 | `None` の道の記録と、その檻。箱の檻の形（`RuntimeWiring` 無し）との噛み合わせ | Missing |
| R7 件 6 | 2.5 節 | 近い辺の切り方の選び・どこで切るか・警告の置き場 | Unknown（議題） |
| R8.1〜8.3 範囲と試験の置き方 | — | 一覧の外のファイル（1 節の最後の項） | Constraint |
| R8.4 今の檻を緑に保つ | — | 件 1 ㋐ で期待値が変わる檻: `actor_underline_present_tests.rs` の「実機の形」（4 行が見える前提）・`kero_menu_capacity_test.rs`（3 行が送られない）・`scale_invariance_test.rs`・`pipeline_test.rs`・各 fixture の `wrapping.rs`（いずれも `visible_window` を直に呼ぶ） | Constraint |

## 4. 件 1 の直し方の選び

### 4.1 「塗りうる下端」の候補

| | ① 行の字が実際に塗る下端 | ② 書体の descent（字の箱の下端） |
|---|---|---|
| 値 | 行の TextLayout の `GetOverhangMetrics().bottom`（行の箱からのはみ出し） | `rect.top + horizontal_char_box_top(em) + line_box_height(em)`（em＝その行の丈） |
| 今の測り | 描く段（`draw_line_store.rs:231-263`）で測っている。`visible_window` より後 | 計測器の生成時に 1 度測った比（`draw_metrics.rs:150-200`）。配置の時点で使える |
| 本体側 4 行 | 最下行に `g`・`y` があるときだけ送る（仮名だけなら 167≦168 で送らない見込み） | いつも送る（173.2＞168）＝見える行が 4→3 |
| 相方側メニュー 3 行 | 3 行目に descent の字が無ければ送らない見込み | いつも送る（137.2＞133）＝先頭の選択肢が送り出される（10 月の不具合と同じ見え方） |
| 字で行の数が揺れるか | 揺れる。1 字ずつ出す途中で最下行に `g` が届いた瞬間に 1 行送る | 揺れない（書体と寸だけで決まる） |
| 装飾で寸の違う字の行 | 実測なので正しい | 束縛した書体の比を当てる近似（`\f[name]` で書体の違う字は外れうる） |
| 足す仕事 | 配置の時点で最下行のインクを知る手段（計測器へ「行の文字列のインクの下端」を問う口を足すか、提示の中で最下行だけ試しの TextLayout を作る）。1 フレーム遅らせる形は取らない（開発者の決まり） | `visible_window` へ行ごとの下端を渡すか、提示の中で数え直す |

### 4.2 ㋐ ㋑ ㋒ と、どこで数えるか

**案 A（㋐・純粋層で数える）**: `visible_window` に「行の遠い側の下端」を問う引数（閉包か計測器）を足し、横書きの `far` をそれにする。送りの量の式（`block_offset_at`）は変えない。
- 触る: `layout.rs`・`scroll_marker.rs:226`（一覧の外）・`actor_present.rs:478`・試験の呼び手（`layout_test_support.rs:203`・`viewbox_draw_test_support.rs:159,269`・`tests/` の 9 か所・example 2 か所）。
- ✅ 純粋な檻（`kero_menu_capacity_test.rs` など）が本番と同じ数え方を見張り続ける。縦書きの将来の拡張も同じ口で済む。
- ❌ 呼び手が多い。新しい引数を持たない形（今の関数を 0 の下端で残し、新しい関数を足す）にしても `scroll_marker.rs` は 1 行変わる。

**案 B（㋐・提示の中で数える）**: `actor_present.rs` で、送りを決めるときだけ下端を descent の分だけ内側に寄せた描画範囲を `window_for` へ渡す（`region.rs` に「行送りの遠い辺だけを内側へ寄せた写し」を作る口を足す）。
- 触る: `region.rs`・`actor_present.rs`（一覧の中だけ）。
- ✅ ファイルが少ない。
- ❌ 寄せる量が行ごとに違う（装飾で寸の違う行）と表せない＝②の束縛の書体の近似に限られる。純粋な檻は直に `visible_window` を呼ぶので、本番の数え方が変わっても緑のまま食い違う（`kero_menu_capacity_test.rs` が本番の回帰を捕まえなくなる）。

**案 C（㋑・最下行を内側へ寄せる）**: 描く段で、面の下端を越える最下行だけを越えた分だけ上へずらす（下線の `pull_inside_at`〔`underline.rs:97-139`〕の字の行の版）。
- 触る: `viewbox_draw_render.rs`（行の原点）・`canvas.rs`／`choice.rs`（当たりと強調の帯を同じ量だけずらす）・寄せの量を決める所。
- ✅ 見える行の数は変わらない（相方側のメニューも 3 行のまま）。
- ❌ 最下行の位置が字の有無と行の数で変わる（新しい行が届くと前の最下行が元の位置へ戻る）。1 つ上の行の descent と重なりうる（本体側で約 5 画素寄せると行間 2 画素を越えて上の行の字の下の部分に触れる）。送りの差分の描き直し（`viewbox_diff.rs`）と寄せが噛み合うかの確かめが要る。

**案 D（㋒・今のままにして決まりとして記録する）**: コードは変えず、§8 に「最下行の字の箱は validrect の下端で切れうる」を登記し、檻で今の欠け方を固定する。
- ✅ 見える行の数も位置も変わらない。
- ❌ 利用者に見える欠け（`g`→`q`）が残る。

### 4.3 `text-typesetting` との関係

`text-typesetting` の brief は禁則・ぶら下げ・縦中横・字の向きで、行の高さと行送りを変えない（`.kiro/specs/completed/text-typesetting/brief.md`）。行送りを変えるのは `text-ruby`（バルーンのキー `line_height`・行送りの持ち主を `ResolvedBalloonText` へ移す・`text-ruby/brief.md:52,71,91`）。`visible_window` を変える予定の spec は `balloon-scroll-fade`・`balloon-markers`・`text-align-shadow-canon`（各 brief）。要件の Boundary Context の「`text-typesetting` は行の高さと行送りを変える」は相手の取り違えで、相手は `text-ruby`（行送り）と上の 3 本（`visible_window`）になる。案 A の口を「行ごとの下端」で作れば、`line_height` が入っても同じ口で済む。

## 5. 件 6 の直し方の選び

**案 甲（解く所で切る）**: `region.rs` の `resolve` で `left = left.max(0)`・`top = top.max(0)`。全部の引き算が `TextRegion` の口を通るので、面の位置・面の中の座標・書き始めの角・縦書きの送りの境界が 1 か所でそろう。
- 見た目: 画像の外に置かれていた字の頭（今は窓で切れて見えない）が画像の端から書き始められて見える。縦書き右から左で左が負のバルーンは、送りの境界が画像の左端になり、今は画像の外へ出て見えない列が送りで見えるようになる。
- §8 の「縦書きで列が並ぶ範囲の上限＝`validrect.left`」の行（`COMPAT_ARCHITECTURE.md:203`）に「画像の外へ解けたときは画像の端」の但し書きが要る。

**案 乙（面の側でだけ切る・配置は今のまま）**: 配置は負の値のまま、面の位置と面の中の座標の引き算だけを切った値（`max(0, …)`）にする。`region.rs` に「面の原点」の口を足し、`actor_present.rs`・`canvas.rs`・`choice.rs` の 5＋2＋4 か所をその口へ替える。
- 見た目: 今と同じ（画像の外の字は描かない）。面が画像の外へはみ出さない。
- ❌ 画像の外に置かれた字・行は見えないまま送られもしない（横書きで上が負なら最初の行が見えない）。引き算の口が 2 本（validrect の左上と面の原点）になり、取り違えの余地が増える。

**案 丙（今のまま・記録だけ）**: 作者の誤りとして警告し、面がはみ出すのは窓が切るに任せる。

**警告（R7.2）の置き場**: 前例どおりにするなら、純粋層が「切った」事実を `TextRegion` に載せ、登録口（`actor_attach.rs`・箱の `actor_box.rs`）が前の値と比べて 1 回だけ `warn!`＝一覧の外の 2〜3 ファイル。一覧の中だけで済ませるなら、提示（`actor_present.rs`）で場所ごとの覚え（`actor.rs` の `TextLayerRuntime` の欄・`collapsed_regions` と同じ形）を見て 1 回出す形になるが、§8 の「毎フレーム呼ばれる所に件数の出る記録を置かない」と前例の層の分け方からは外れる。

## 6. 件 2〜5 の選び

- **件 2**: (a) 根拠を記録して閉じる（2.2 節の表がそのまま根拠）。(b) 加えて、提示の「位置と寸だけを合わせる」枝で、差し込み口の区画（`Kind::Slot`）の持ち主が今の `binding.slot` と違えば捨てて作り直す 1 行の守りを足す（箱の区画の持ち主は箱の entity なので比べない）。(b) は `actor_present.rs` と `surface.rs`（種類を問う口）で済む。
- **件 3**: (a) 縦書きの檻（`viewbox_draw_underline_tests.rs:493-588`）の兄弟として、左から右の段落の中のアラビア文字の行で、行内の軸の画素の範囲を D2D 自身の下線と比べ、行送りの軸は「上端＝ベースライン」の決めと比べる。(b) D2D の線を `offset` だけ戻して画素で丸ごと比べる。(c) 本番で右から左が `DrawUnderline` に届かないと分かれば、檻は今の `HitTestTextRange` の檻を実 GPU の画素の比べに上げるだけにし、届かない事実を記録する。どれも `viewbox_draw_underline_tests.rs`（703 行・一覧の外）に足すのが自然。一覧の中の兄弟（`underline_tests.rs`）は純粋層で使えない。
- **件 5**: (a) 引数を外す（`underline.rs`・`viewbox_draw_render.rs` の 2 か所・檻の `underline_tests.rs`〔原点を足した値で期待している 5 か所を書き直す〕・`viewbox_draw_underline_tests.rs` の 4 か所・`viewbox_draw_decoration_tests.rs:876`）。(b) 引数を残して本番の使い道を作る（行の原点を `collect_underlines` へ渡さず `stroke_rect` で足す）——今の焼き方と二重になるだけで利点は見当たらない。
- **件 4**: (a) `None` の枝に、`kind == Choice` のときだけ `error!`（`event` 名・`actor`・`box`・`scope`）を 1 行。(b) `warn!`。どちらも `balloon.rs` だけで済み、檻は `balloon_pressed_tests.rs:265-290` の形（`None` を渡す）で書ける。箱の檻が `RuntimeWiring` 無しで回る形（2.4 節）は、記録が出ても赤にならないが、「本番で通らない道を檻が毎回通る」ことは残る。

## 7. 規模と危うさ

| 件 | 規模 | 危うさ | 一言 |
|---|---|---|---|
| 件 1 | M（案 A＋檻と期待値の書き換え）／S（案 B・D） | 中 | 同梱のバルーンの見える行の数が変わりうる・相方側のメニューの不具合の形と重なる |
| 件 2 | S（記録だけ）〜S（守りの 1 行） | 低 | 本番で起きない根拠は揃った |
| 件 3＋件 5 | S | 中 | 本番で右から左に届くか未確認・行送りの軸の比べ方が決めに依る |
| 件 4 | S | 低 | 1 行＋檻 1 本 |
| 件 6 | S〜M | 中 | 案 甲は見た目と §8 の行が変わる・警告の置き場が一覧の外 |
| 全体 | 7〜12 タスク（brief の見込みのとおり） | 中 | — |

## 8. 設計へ持ち越す調べ（Research Needed）

1. **本体側・相方側の欠けの量の実測**: 最下行が仮名だけ・`g`／`y` を含む・下線の区間の中の 3 通りで、字の下端と面の下端の差（Requirement 1）。実機に加え、実 GPU の檻で面を validrect より高くした対照と比べれば決定論で測れる。
2. **相方側のメニュー 3 行の 3 行目の実際のインクの下端**（案 A の①で送られないことの確かめ）。
3. **右から左の読みの向きが本番の左から右の段落で `DrawUnderline` に届くか**（アラビア文字・ヘブライ文字の区間で `readingDirection` に何が来るか）。檻の中で測れる。
4. **SSP の見え方**: 最下行の字の下の部分を validrect の下端で切るのか、送るのか。近い辺が画像の外へ負に解ける validrect をどう描くか。測るなら SSP の MCP で（議題の前に。areka 専用でない正典の振る舞いの比べ）。
5. 案 C を採る場合: 寄せた最下行と送りの差分の描き直し（`viewbox_diff.rs`）の噛み合わせ。

## 9. 設計の段への勧め（決めは討議で）

- 件 1 は、議題として「① 実際のインク か ② 書体の descent か」と「㋐ ㋑ ㋒」を、2.1 節と 4.1 節の数（本体側 4→3 行・相方側 3→2 行の見込み）を添えて出す。㋐ を採るなら、本番と純粋な檻が同じ数え方を見張れる案 A を軸に、`scroll_marker.rs` を一覧へ足す扱いを決める。
- 件 2 は閉じられる。守りの 1 行を足すかだけを決める。
- 件 3 は檻を `viewbox_draw_underline_tests.rs` に置く扱いと、行送りの軸の比べ方（ベースラインの決めか D2D の offset か）を決める。先に調べ 3 を済ませる。
- 件 5 は外す（使い道の案が無い）。檻の 2 ファイルが一覧の外になる。
- 件 4 は `error!`（前例の借用の失敗と同じ重さ）で、選択肢のときだけ。
- 件 6 は案 甲／乙／丙を見た目の違い（画像の外の字が見えるようになるか）と §8 の行の但し書きを添えて出す。警告の置き場（登録口か提示か）も一緒に決める。
- 要件の Boundary Context の「`text-typesetting` は行の高さと行送りを変える」は、相手を `text-ruby`（行送り）と `balloon-scroll-fade`・`balloon-markers`・`text-align-shadow-canon`（`visible_window`）に直すのがよい。brief の件 3 の「原点から左へ幅を伸ばして写す」も今のコードに当たらない。

## 10. 設計の段で決めること（要件の討議で設計へ回した事項）

1. **件 1 をどこで数えるか**: 案 A（`visible_window` に行ごとの下端を渡す・純粋な檻が本番と同じ数え方を見張る）か案 B（提示の中で範囲の下端を寄せる）。4.2 節。討議の推奨は案 A の向き（純粋な檻が本番の回帰を捕まえ続ける・`text-ruby` の `line_height` も同じ口で済む）。
2. **件 1 で行の実際のインクを配置の時点で知る手段**: 計測器へ「行の文字列のインクの下端」を問う口を足すか、提示の中で最下行だけ試しの TextLayout を作るか。1 フレーム遅らせる形は取らない。
3. **件 1 の期待値が変わる檻の書き換え**（3 節の R8.4 の行の 5 つ）と、欠けの量を測る実 GPU の対照（面を validrect より高くした読み戻しとの比べ）の作り。
4. **件 3 の行送りの軸の比べ方**（「上端＝ベースライン」の決めと比べるか、D2D の `offset` を戻して画素で比べるか）と、本番の左から右の段落の中の右から左の区間が `DrawUnderline` に右から左として届くかの確かめ（8 節の調べ 3）。
5. **件 4 の檻の形**: `balloon_pressed_tests.rs` の形で `None` を渡す檻と、箱の檻（`shell_box_handler_tests.rs`）が `RuntimeWiring` 無しで回る形をそのままにするか。
6. **件 6 の警告の置き場**: 前例どおり純粋層が切った事実を `TextRegion` に載せ、登録口（`actor_attach.rs`・`actor_box.rs`）で 1 回だけ `warn!` するか、提示で場所ごとの覚えを見るか。5 節の最後。
7. **件 2 の守りの形**（討議で守りを足すと決めた場合）: 提示の「位置と寸だけを合わせる」枝で、差し込み口の区画の持ち主と今の `binding.slot` を比べる口（`surface.rs`）。

## 11. SSP の見え方

ukadoc は validrect を「テキスト描画範囲」「テキストを描画してよい範囲」（`descript_balloon.html#validrect.bottom`・`#vertical`）とだけ書き、字の下の部分や負に解ける近い辺には黙っている。

**最下行の字の下の部分（2026-12-03 測り）**: 開発者が SSP を えも2DEBUG＋emo2-kakukaku に切り替えた上で、MCP の `sakurascript` で 7 行の台詞（`\_q` で即時・各行に `gyjpq`）を送り、`dump_balloon` で撮った（拡大前の 400×224）。SSP は 4〜7 行目を見せ、7 行目の字の下の部分の暗い画素は y=168（validrect の下端）〜171 にあった（168:6・169:7・170:19・171:13 画素・x 36〜200）。欠けず、送りも起きない＝SSP は字のインクを validrect の外まで描く。ukadoc の「描画してよい範囲」と 09-05 の裁定（面は validrect ちょうど）に反するので写さず、違いを §8 に記す（Requirement 2.9）。画像はワークツリーの `target/brtc/ssp-gyjpq.png`（残さない）。

**負に解ける近い辺**: 測っていない（負の validrect を持つバルーンを SSP に入れる必要があり、環境を変える）。推奨は ukadoc の読みから組んだ。

## 12. 設計の段の調べと決め（2026-12-03・`/kiro-spec-design -y`）

> 発見の種別: **light**（既存の文字の層の拡張・新しい依存なし・外部の調べ不要）。読んだ決まり: スキル `kiro-spec-design` の `design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`、steering の `logging.md`・`structure.md`（1 ファイル 1,000 行の目安）・`roadmap.md`（C31 ⑥）。記憶の決まり（1 フレーム遅らせない・GPU の檻は実 GPU・あるべき姿で選ぶ・作業の量を推奨の根拠にしない）を当てた。

### 12.1 追加で読んだこと

- **`DWriteMetrics` の試しの TextLayout**（`draw_metrics.rs:319-353`）: 「計測鍵と字」ごとに 1 度、行と同じ生成口 `create_line_layout`（行送りの軸の箱＝その見た目の大きさ）で作り、送り幅だけを覚えている。同じ TextLayout から `GetLineMetrics` の基線と `GetOverhangMetrics().bottom` を読めば、字ごとのインクの下端が**新しい TextLayout を作らずに**手に入る。横書きの段落は `DirectionRecipe` が NEAR・既定の行間なので、基線は箱の丈に依らない（`draw.rs:270-310`・`:423-439`）。
- **`visible_window` が使うのは最後の行の `far` だけ**（`layout.rs:410-455`）。送りの量の式は `near` と `far` の差なので、`far` をインクの下端に替えれば送りもインクが収まる最小になる。
- **`PositionedLine` を字面で組む所は 4 か所**（`layout_scan.rs::finish_line`・`canvas.rs` の檻 2・`choice_test_support.rs`）。欄を足しても crate の外に字面の組みは無い。
- **`GlyphMetrics` の実装は 9 つ**（本番 1・`FixedMetrics`・試験の偽 7）。新しい口に既定の実装（インク 0）を置けば全部そのまま通る。
- **近い辺を引く所は全部 `TextRegion::left()`・`top()`**（`actor_present.rs`・`canvas.rs:336-347`・`choice.rs:308,383,425,527-528`）。解く所で切れば、この 3 ファイルは変えずに同じ値へそろう。
- **警告の前例**: `warn_ignored_origin`（`actor_decoration.rs:110-138`）は `previous == Some(region)` で同じ値を黙らせ、登録口 `actor_attach.rs:157-158` と箱 `actor_box.rs:439-442`（`box_definition_warned` の門）から呼ばれる。
- **件 2 の守りの口**: `TextSurface` は持ち主 `owner()` と種類（`Kind::Slot`／`Kind::Box`）を持つ（`surface.rs:108-121,234`）。差し込み口の区画だけを比べる口が 1 つあれば足りる。
- **件 4 の檻の置き場**: `crates/areka-input/src/balloon_choice_settle_tests.rs`（`balloon.rs:429` で繋がる兄弟）。
- **1 ファイル 1,000 行**: `viewbox_draw_line_gap_band_tests.rs` 527・`viewbox_draw_underline_tests.rs` 703・`actor_region_collapse_present_tests.rs` 206・`actor_region_warn_tests.rs` 887・`draw_format_metrics_tests.rs` 943・`draw_line_store_tests.rs` 943・`viewbox_draw_decoration_tests.rs` 973。上限の近い 3 つ（943・943・973）には檻を足さない。

### 12.2 まとめ（synthesis）

- **一般化**: 「最下行が収まるか」を行の欄（`ink_overhang`・行送りの軸の遠い側・符号つき）で表した。縦書きは今は 0 だが、同じ欄に入れれば同じ式で数えられる（口だけを一般にし、縦書きの実装はしない）。`text-ruby` が行送りを変えても欄は行ごとなので同じ口で済む。
- **作るか使うか**: インクは DirectWrite の `GetOverhangMetrics`（字の形の箱）を使う。描く段の行の TextLayout の実測（`draw_line_store.rs`）は、描く段が見える窓の後で、しかも下線のはみ出しを合わせて持つので数えに使わない。
- **削ったもの**: `visible_window` の引数を増やす形（呼び手 30 か所余りと `scroll_marker.rs` が変わる）は採らない。インクは配置の結果に載せ、見える窓の口は変えない。件 5 の「使い道を作る」は作らない。件 2 の守りに新しい覚えは持たない（区画の持ち主を問う口 1 つ）。

### 12.3 決め

| 議題（10 節） | 決め | 訳 |
|---|---|---|
| 1 どこで数えるか | 案 A（純粋層）。ただし `visible_window` の引数は変えず、配置が行に `ink_overhang` を載せる | 本番と純粋な檻（実の計測器を使う `kero_menu_capacity_test.rs` など）が同じ数え方を見張る・`scroll_marker.rs` に触らない |
| 2 配置の時点でインクを知る手段 | 計測器へ字ごとの問い `horizontal_ink`／`horizontal_ink_styled` を足し、本番は送り幅と同じ試しの TextLayout から基線とインクの下端を読む。行は「基線の最大＋下がりの最大」で組む | 新しい TextLayout を作らない・1 フレーム遅れない・同じ台詞の中は記憶に乗る。見た目の混ざる行は模型（OPEN QUESTION 3） |
| 3 期待値の変わる檻と対照 | 実 GPU の対照は「同じ見える窓で面を 16 画素高くした読み戻し」。欠けた画素＝対照の面の下端より下の字の画素（下線の行は除く）。直す前は赤で数を出す | 直す前の測り（Requirement 1）と直した後の確かめ（Requirement 2.7）が同じ檻になる |
| 4 件 3 の行送りの軸 | areka の線を DirectWrite の `offset` だけ下げて D2D の線と画素で比べる。左から右の段落の中のアラビア文字の区間も描き、右から左が `DrawUnderline` に届くかを記録する | 「線の上端＝ベースライン」の決めを戻して比べる＝Requirement 4.4 |
| 5 件 4 の檻 | `balloon_choice_settle_tests.rs` で `None` を渡す。箱の檻（`RuntimeWiring` 無し）はそのまま | 入口の形は範囲外（OPEN QUESTION 4） |
| 6 件 6 の警告の置き場 | 純粋層が `clipped_near` を運び、登録口（`actor_attach.rs`・`actor_box.rs`）が `actor_decoration.rs::warn_clipped_near_edges` で値の変わり目に 1 回 | 前例（`warn_ignored_origin`）どおり・§8 の「毎フレームの解決関数に件数の出る記録を置かない」 |
| 7 件 2 の守り | `TextSurface::slot_owner()` を足し、提示の「位置と寸だけを合わせる」枝で持ち主と `binding.slot` が違えば捨てて同じフレームで作り直す（`warn!` 1 回） | 呼び手の気配りに頼らない・1 フレーム遅れない |

### 12.4 設計の討議へ回すこと

1. 行の矩形は越えるがインクは収まる最下行（ＭＳ ゴシックのような書体）では、インクだけで数えると今の送りが無くなり見える行が増える（Requirement 2.8 の「直しの前と同じ行の数」と食い違う）。仮置き＝インクだけで数える。
2. 相方側のメニュー 3 行が実の計測器で送られると分かったら、書き換えずに止めて報告する。仮置き＝送られない（3 行目のインクの下端は約 131・境界 133）。
3. 見た目の混ざる行は字ごとの模型で組む（行の TextLayout を配置の時点で作らない）。
4. 箱の檻は `RuntimeWiring` 無しのまま（件 4 の `error!` が檻のたびに出る）。

### 12.5 要件の文の古い所（直すのは要件の持ち主）

- Boundary Context の Adjacent expectations の「`text-ruby` は行送りを変える」は正しい。`text-typesetting` は brief と roadmap に「行の高さと行送りを変える」と古い記述が残る（4.3 節）。設計の Revalidation Triggers は `text-ruby` と見える窓の 3 本を相手にした。

## 13. 字のインクの測り（2026-12-03・設計の討議の直後・開発者「測りたいことがあるなら今見てる方がいい」）

**測り方**: GDI+ の `GraphicsPath.AddString`（Yu Gothic UI・Regular・em 28 画素・`StringFormat.GenericTypographic`）で字 1 つずつの輪郭の外接矩形を取り、行の上端からの位置で比べた。基線は `GetCellAscent` 2210／em 2048×28＝30.21 画素（`draw_metrics.rs` の注記の Yu Gothic UI の ascent 2210 と同じ）。輪郭の幾何（書体の設計値）で、DirectWrite の `GetOverhangMetrics` やアンチエイリアスの縁ではない。実装の最初のタスクで `DWriteMetrics` の実測に置き換えて確かめる。

**基線より下へのインクの深さ（画素）**: 仮名の最大 1.63（ゆ）・片仮名 1.34（ク）・漢字の最大 2.38（よく使う漢字 500 字の平均 1.72・2.0 の付近に集まる）・英大文字と数字 0.34・`、` 2.35・`。` 2.43・`」` 2.67・`）` 2.99・`Q` 2.64・`,` 3.61・`(` `)` `[` `]` 4.46・`g` `j` `y` 6.59・`p` `q` 6.44。

**行の上端から見たインクの上端（最小・画素）**: 仮名 5.58（ぱ）・片仮名 5.63・漢字 6.67・`（` 5.95・英大文字 10.28・アクセントつきの大文字 4.32（Á）。

**本体側（面 0・4 行目の上端 136・基線 166.21・面の下端 168＝余白 1.79）**:
- 仮名・片仮名・英大文字・数字の最下行は収まる（仮名の余白は 0.16 画素しか無い）。
- **よく使う漢字 500 字のうち 322 字（64%）が面の下端を 0.01〜0.59 画素越える**。`、` `。` `」` は 0.56〜0.88、`）` 1.20、`,` 1.82、`(` 2.67、`g` `y` 4.80。
- ＝承認した数え方（インクの下端で数えて収まらなければ 1 行送る）では、本体側の日本語の台詞のほとんどが 4 行→3 行になる。設計の討議 1 の止まる条件に当たった。
- 今の見え方: 漢字の下の端は今も 0.6 画素まで切れている（拡大率 2.0 で画面の 1.2 画素）。読み違えるほどではなく、10 月の撮影でも気付かれていない。`g` `y` は 4.8 画素（画面の 9.6 画素）切れて読み違える。

**相方側（3 行目の上端 100・基線 130.21・境界 133＝余白 2.79）**: 漢字・句読点・`」` は収まる。`）` 0.20・`,` 0.82・`(` 1.67・`g` `y` 3.80 が越える。

**全体を上へ寄せる余地**: 最上行のインクの上端は、日本語なら行の上端から 5.58 画素以上下にある（validrect の上端＝最上行の上端のとき）。本体側の `g` の最下行に要る寄せ 4.80、相方側の 3.80 はどちらもこの余地に収まる。アクセントつきの大文字（4.32）が最上行にあると、本体側の `g` の最下行には足りない。

## 14. 直す前の測り（実の計測器と実 GPU・実装の 2.2）

**測り方**: 本番の計測器（`DWriteMetrics`・Yu Gothic UI 28・試しの TextLayout の `GetOverhangMetrics`）で配置し、行ごとの `ink_overhang`・`ink_top_inset` を読んだ。文字の領域は本体側 320×122（4 行・行の上端 0/30/60/90）、相方側 216×93（3 行・0/30/60）。領域の上端と最上行の上端は同じなので、最上行の `ink_top_inset` がそのまま寄せの余地になる。最上行は「今日はいい天気」、間の行は「ですね」「明日も」。檻は `viewbox_draw_line_gap_band_tests.rs` の `bottom_row_overshoot_fits_in_the_top_row_room_with_real_metrics`（`--nocapture` で表の数を出す）。

**最下行のインクの越えと最上行の余地（image px・越えは正が領域の外）**:

| 面 | 最下行 | 行の矩形の下端 | インクの下端 | 領域の下端 | 越え | 最上行の余地 |
|----|--------|----------------|--------------|------------|------|--------------|
| 本体側（4 行） | 漢字だけ（今日本当東京） | 118 | 122.35 | 122 | +0.35 | 6.67 |
| 本体側（4 行） | 句読点（了解。」）） | 118 | 123.21 | 122 | +1.21 | 6.67 |
| 本体側（4 行） | 英大文字と数字（ABC123XYZ） | 118 | 120.56 | 122 | −1.44 | 6.67 |
| 本体側（4 行） | `gy` | 118 | 126.80 | 122 | +4.80 | 6.67 |
| 相方側（3 行） | 漢字だけ | 88 | 92.35 | 93 | −0.65 | 6.67 |
| 相方側（3 行） | 句読点 | 88 | 93.21 | 93 | +0.21 | 6.67 |
| 相方側（3 行） | 英大文字と数字 | 88 | 90.56 | 93 | −2.44 | 6.67 |
| 相方側（3 行） | `gy` | 88 | 96.80 | 93 | +3.80 | 6.67 |

- 13 節の GDI+ の輪郭の見込み（本体側 `g` `y` 4.80・相方側 3.80）と DirectWrite の実測が一致した。
- **止まる条件には当たらない**: `g`・`y` の最下行の越え（本体側 4.80・相方側 3.80）は、どちらも最上行の余地 6.67 の内に収まり、全体を上へ寄せれば 1 行も送らずに済む。

**実 GPU の欠け（今の見える窓・送り 0・文字の領域 320×122・対照は面を下へ 16 画素高くした同じ窓）**: 檻は同じファイルの `bottom_row_ink_below_the_text_area_is_clipped_by_the_current_window`（直した後は `bottom_row_ink_is_drawn_inside_the_text_area` に名を替え、欠けた画素 0 を確かめる檻になった。下の表はこの名の前に測った記録）。欠けた画素＝対照で文字の領域の下端より下にある、どれかの成分が 4/255 を越える画素（(a) は対照の下線の行を除く）。位置は image px、下線の行は物理 px。

| 拡大率 | 台詞（最下行） | 行の矩形の下端 | 対照のインクの下端 | 文字の領域の下端 | 欠けた画素 | 下線の行（物理） |
|--------|----------------|----------------|--------------------|------------------|------------|------------------|
| 1.0 | (a) 下線の区間の中の `gy`（あのgyです・「のgyで」に下線） | 118 | 126.0 | 122 | 49 | 120〜121 |
| 1.0 | (b) 下線の無い `gyjpq`（あのgyjpq） | 118 | 126.0 | 122 | 93 | — |
| 1.0 | (c) 仮名だけ（かなだけです） | 118 | 121.0 | 122 | 0 | — |
| 2.0 | (a) | 118 | 127.0 | 122 | 194 | 240〜242 |
| 2.0 | (b) | 118 | 127.0 | 122 | 364 | — |
| 2.0 | (c) | 118 | 121.5 | 122 | 0 | — |

- (b) で欠けが起きた＝欠けの原因は下線ではなく、行の矩形（em の箱）で数える見える窓が字の下がりを数えないこと（2 節の見立てどおり）。下線は文字の領域の内側（120〜121）に引かれ、欠けていない。
- (c) の仮名は今も欠けない（インクの下端 121.53 ＜ 122）。

### 14.1 寄せで期待が変わる檻（実装の 2.5）

**期待を書き換えた檻: 無し**。寄せ（実装の 2.3）の後に `cargo test -p areka-emo-text` を回し、実の計測器で文字を見せる檻は 1 本も赤にならなかった。見える行の数が変わった台詞も無い。本体側の 4 行・相方側の 3 行が送られるようになった檻も無い（止まる条件に当たらない）。

| 檻 | 緑のままの理由 |
|----|----------------|
| `tests/scale_invariance_test.rs`・`tests/pipeline_test.rs` | 偽の計測器（`FixedMetrics`）で見える窓を呼ぶ。インクは 0 なので寄せは起きない |
| `tests/kero_menu_capacity_test.rs` | 実の計測器（Yu Gothic UI 28）。メニューの最下行は仮名と漢字で、相方側 3 行のインクの下端は境界の内側（13 節・14 節の表の「漢字だけ」−0.65）。送りの量 0 の期待のまま |
| `tests/areka_balloon_fixture/wrapping.rs` | 実の計測器だが書体は ＭＳ ゴシック 12。インクが em の箱の中に収まり、最下行は境界の内側 |
| `tests/staysee_balloon_fixture/wrapping.rs` | 実の計測器だが `font.name` が無く既定の書体へ縮退する。境界ちょうどの 5 行（非発火）と 1 画素狭めた対照（1 行送り）は、インクが行の矩形の内側なので期待のまま |
| `tests/emo2_fixture_e2e_test.rs`・`tests/shell_balloon_fixture_test.rs`・`tests/staysee_balloon_fixture_test.rs`・`tests/viewbox_scroll_test.rs` | 見える窓（`visible_window`）を直に呼ばない（本番の提示の経路 `present_frame` を通るだけ）。送りの量を期待に持つのは `viewbox_scroll_test.rs` の 1 行のあふれだけで、ＭＳ ゴシック 12 の仮名 1 字の行のインクは行の矩形の内側（8 行で収まり 9 行目で 1 行送る判定は変わらない） |
| `actor_underline_present_tests.rs` の「実機の形」（面の高さ 122） | 最下行は仮名（たちつ）。14 節の (c) のとおり仮名のインクの下端（約 121.5）も線の下端も面の中なので寄せない。檻の頭で前提を assert する |

**作り直した檻（`actor_underline_present_tests.rs`・設計の討議で決めたこと 3）**: 「収まらない形」は、最下行が仮名のままだとインクの下端（約 121.5）が面の下端 119 を越え、寄せが入って「線だけが面の外へ出る」形でなくなる。檻の意図（収まらない線は面の下端の内側へ太さを保って寄せる・字は動かない）を保つため、最下行を `H_LINES` にし、面の高さを 119 → 121 に替えた。本番の計測器の実測で、`H` のインクの下端 120.21 ≦ 面の下端 121 ＜ 線の下端 121.64（基線 120.21＋線の太さ 1.43）。この前提を檻の頭で assert する（面の高さ 119 のままだと前提の assert が赤になることを確かめた）。普通のバルーン・箱・1 字ずつの描き替えの 3 本の「収まらない形」を同じに替えた。

面の高さ 121 では寄せない線（120.21〜121.64）もはじめから大半が面の中にあるので、「線が面の下端の画素まで塗られる」「太さが保たれる」だけでは寄せの有無を見分けられない（線の行の述語は α の二値化で、寄せた線の半端な上端の行を拾わない）。そこで 3 本とも、下線の無い台詞と違う行の帯（半端な濃さの行を含む）が寄せた矩形 `[物理の下端 − 太さ×k, 物理の下端]` の上端の行から面の下端の画素までであることを確かめる（1 字ずつの檻は収まらない形の作者の下線の、1 フレームで描いた面で確かめる）。寄せた線の上端の行は拡大率 1.0 で 119・1.5 で 179、寄せない線は 120・180。拡大率 1.25 は面の物理の下端 152（121×1.25 の切り上げ）と寄せない線の下端（約 152.05）がほぼ同じで、寄せても上端の行が 150 のまま変わらない。このため檻の頭の前提は「寄せた線と寄せない線の上端の行が違う」を拡大率 1.0 と 1.5 で assert する（1.25 は位置の一致だけを確かめる）。
較正（変異）: `underline.rs` の `pull_inside_at` の `hi > far` の枝を `(lo, hi)`（寄せない）に替えると、3 本とも赤になった（普通のバルーンと箱は拡大率 1.0 で違う行の帯 (120, 120)・期待 (119, 120)、1 字ずつの檻は拡大率 1.5 で (180, 181)・期待 (179, 181)）。`underline.rs` は元に戻し、差分が無いことを確かめた。

**足した檻**: `sliding_the_window_moves_glyphs_choice_hits_bands_and_underlines_together`（実 GPU・面の高さ 122・2 行目が選択肢・最下行に作者の下線）。最下行が仮名（寄せない）と `たgy`（はみ出し 4.80）の 2 つの台詞を比べ、字の上端・選択肢の当たりの上端・選択肢の帯（hover）・下線がどれも同じ量（はみ出し×拡大率・画素への寄せの 1 画素の内）だけ上へ動くことを確かめる。測った値: 拡大率 1.0 で 5 画素、1.5 で 7 画素（字・帯・下線・当たりとも同じ）。寄せを装置の画素へ切り上げた後は、当たりの寄せは ceil(はみ出し×拡大率)＝拡大率 1.0 で 5 画素、1.5 で 8 画素で、檻はこの値ちょうどを確かめる。

## 15. 右から左の横書きの下線と D2D 自身の下線の突き合わせ（実 GPU・実装の 3.6）

- **檻**: `viewbox_draw_underline_tests.rs` の `right_to_left_paragraph_strokes_match_d2d_own_underline_drawing`（右から左の段落のアラビア文字）と `right_to_left_span_in_a_left_to_right_paragraph_matches_d2d_own_underline_drawing`（左から右の段落 `ab ＋アラビア文字 4 字＋ cd` のアラビア文字の区間だけに下線）。書体は Segoe UI 16・Arial 20（どちらも Windows の標準でアラビア文字の字形を持つ）、拡大率 1.0／1.25／1.5、原点 (10, 10)・(10.3, 10.7)。
- **比べ方**: areka の塗り方（`collect_underlines` → `stroke_rect` → 字の後に `FillRectangle`）の矩形を行送りの軸で DirectWrite の `offset` だけ下げ（「線の上端＝ベースライン」の決めを戻す）、D2D 自身の下線（`SetUnderline` を焼いた `DrawTextLayout`）と、覆う画素の範囲が同じ・各成分の差 4/255 以下で比べる。ずれたら線のインクの外接の範囲の差を行内の軸・行送りの軸ごとに失敗の文に出す。
- **結果**: 直さずに全部の組で一致した（下線の矩形を決める処理は変えていない）。行内の軸（`left = x`・`right = x + width`＝「右から左でも DirectWrite が渡す原点は線の左端」）は D2D と同じ画素を覆う。
- **較正**: `offset` だけ下げるのを外すと両方の檻が赤になり、失敗の文は「行内の軸 (0, 0)・行送りの軸 (-1, -1)」（Segoe UI 16・拡大率 1.0 で areka の線が D2D の線より 1 装置画素上）を出した＝檻は行送りの軸の 1 画素のずれを捕まえる。
- **(b) 右から左は届くか**: 届く。左から右の段落の中のアラビア文字の区間でも、DirectWrite は `DrawUnderline` の `readingDirection` に `RIGHT_TO_LEFT` を渡す（双方向の並べ替えの区間の向き・全部の組で `RightToLeft`）。本番は横書きの段落を左から右だけで作る（`DirectionRecipe`）が、台詞にアラビア文字などが混じれば `stroke_rect` の右から左の腕に本番で届く。檻はこの向きも固定する。

## 16. 直した後の実機の撮り直し（実装の 5.2）

- **走らせ方**: 2026-12-03 20:54 JST（ログは UTC の 11:54）。HEAD `8f175825e` の上で建てた debug 版 `target\debug\areka.exe`（補助は `areka-shiori-host` の x86・x64 を `tools/sync-helpers.ps1` で隣に置いた）。根は `target\brtc\root`（`nar-sample-path emo2` の検体の写し・辞書から `dispatch.pasta`・`hour.pasta` を外し、`boot.lua` を 2 本の台詞に差し替え）。道具は `target\brtc\run.ps1`（`balloon-text-bugs` の `real-machine-run.ps1` の Underline と同じ撮り方・`AREKA_MCP_PORT=39873`・`AREKA_APP_SMOKE_EXIT_MS=45000`）。コマンドは `pwsh -NoProfile -File C:\home\maz\git\areka\.claude\worktrees\kiro-start-bottom-row-text-clip-461b51\target\brtc\run.ps1`。pid 33844、自動終了・終了コード 0、ERROR 0 行。
- **拡大率**: 起動の記録 `primary_dpi=192 … k_shell=2.0 k_balloon=2.0`。
- **台詞と撮った絵**（トークの終わりの 1 秒後に areka 自身の MCP の `dump_balloon`・scope 0・400×224）:
  - (a) 10 月と同じ 4 行（最下行「下線gyぁ アンカgyぁ」に作者の下線とアンカー）: `C:\home\maz\git\areka\.claude\worktrees\kiro-start-bottom-row-text-clip-461b51\target\brtc\dump-a-underline.png`
  - (b) 14 節と同じ形（今日はいい天気／ですね／明日も／あのgyjpq・下線なし）: `C:\home\maz\git\areka\.claude\worktrees\kiro-start-bottom-row-text-clip-461b51\target\brtc\dump-b-gyjpq.png`
- **測り**（画素を読んだ。暗い＝どれかの成分 128 未満。文字の領域の下端は y=168）:

| 絵 | 最下行の `g` の縦の範囲 | 最下行の `y` の縦の範囲 | y=168 以降の字の画素（x 36〜289） | 比べる値 |
|----|--------------------------|--------------------------|-----------------------------------|----------|
| (a) | 147〜167（21 行） | 147〜167（21 行） | 0（x=36 の枠の 1 画素だけ） | 1 行目の `g`・`y` は 57〜77（21 行）＝同じ高さ |
| (b) | 147〜167（21 行） | 147〜167（21 行） | 0（同上） | (a) の 1 行目と同じ 21 行 |

- 最下行の `g`・`y`・`j`・`p`・`q` の字の下の部分は、y=165〜167 で丸く閉じている（167 行は半端な濃さの縁を含み、平らに切れた形ではない）。最下行の字の高さは、欠けない 1 行目の同じ字と同じ 21 行。
- 全部の行が同じ量だけ上へ寄った: (a) の 1 行目の `g` の上端 57 と 4 行目の 147 の差は 90＝行送り 30×3。3 行目の作者の下線は 10 月の y=136 から y=131 へ、5 画素上がった（14 節の越え 4.80 を画素へ寄せた量）。最下行の字の下端は、10 月は要る 172 付近が 168 で切れていたのが、167 で字の形のまま終わる。1 行目のインクの上端は 48 前後で、文字の領域の上端 46 の内側。
- **判定: 欠けは無い**。直す前は 14 節の実 GPU の檻で拡大率 2.0 の (a) 194・(b) 364 画素が欠け、10 月の実機の絵では最下行の `g` が `q`、`y` が `v` に見えた。直した後の実機では、どちらの台詞も最下行の字の下の部分が文字の領域の中に全部描かれ、4 行のまま送りも起きていない（Requirement 1.4）。根・検体・一時フォルダはすべて `target\brtc\` の下（Requirement 1.5）。
- 範囲外の気付き: 完了 spec `completed/areka-P0-balloon-text-bugs/real-machine-run.ps1` の `-Prepare` は、今は無いパッケージ名 `shiori-host32-helper` を組もうとして失敗する（今は `areka-shiori-host` を `--target i686-pc-windows-msvc` で組み、`tools/sync-helpers.ps1` で置く）。本タスクでは直していない。
