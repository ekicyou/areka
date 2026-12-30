# 設計レビュー: text-reveal-keyframe

> 2026-12-30。`design.md` の主張を、作業ブランチ（`bdadf4d`）のソースで確かめた。
> Linux で読んだだけなので、組み立て・テスト・画素・時間・SSP の動きは**未確認**である。パスの `crates/` は省く。
> 上流の `keyframe-definition` は実装が無いので、その `design.md` の型と比べた。

## まとめ

名前を解かずに持ち、字の場所ごとに定義を引く設計は、今の作りに無理なく入る。定義の受け渡し・期限とフレームの起こし方・行の鍵・依存の向きは、どれもコードと合っていた。要件と食い違う所が 1 つ在り、タスクを作る前に直す必要がある。骨組みには影響しない。

**判定: GO**（重大な指摘 1 を、タスクを作る前に `design.md` へ反映する）

## 重大な指摘

### 🔴 指摘 1: 長さ 0 を書いても、`delay` の在る定義は動く

- **問題**: 要件 2.6 は、長さに 0 が書かれていれば「字を動かさずに現れる時刻に定位置へ出す」と定める。設計は 0 を `time` にだけ入れ（「AuthorMotion」の手順 4）、`end` が 0 以下のときだけ外す（手順 5）。`delay` は残るので、`delay,200ms` の定義に 0 を書くと `end` は 200ms になり、外れない。
- **例**: `fill-mode,backwards`・`delay,200ms`・`frame,0%,-1em` の定義に `\![text,reveal,ぽよん,0]` と書くと、字は 200ms の間 1 字分上に出て、その後に定位置へ跳ぶ。`fill-mode,none` なら見た目は動かないが、200ms の間フレームを起こし続ける。
- **影響**: 要件 2.6 を満たさない。作者が動きを切るために書く 0 が効かない。今の `hop,0` は動き無しなので、`hop` とも揃わない。テストの一覧に在る「長さ 0」は `delay` との組み合わせを挙げていないので、この誤りを見つけられない。
- **直し方**: `AuthorMotion::build` で、上書きの長さが `Some(0)` なら、`target` などの検査と理由の記録だけを済ませ、動きは `None` で返すと書く。`Named` の 0 を残して「名前が無い」の記録を失わない決めは、そのまま使える。`reveal_keyframe_tests` に「正の `delay` と `backwards` の定義に長さ 0」を、単独と合成の 2 つで足す。
- **対応する要件**: 2.6（2.4・2.5・6.12 と関係する）
- **設計の場所**: 「AuthorMotion（定義を字の動きに直す）」の手順 4・5、「Testing Strategy」の `reveal_keyframe_tests`

## 良い点

1. **値を求める式と重ねる式を、1 つずつに保っている。** 段階の後ろ半分と `PointTrack` を今の再生と共に使い、無作為な頼みで今の再生と突き合わせるテストを残す。`em` と `px` を別の数として運ぶので、字の大きさを知らないまま、間をつなぐ計算も重ねる計算も正しくなる。
2. **変わらないことの確かめを、作り替えより前に置いている。** 期待する値を式でなく、今のコードから採った数で固定する。使う支え `play_at` は実在し（`areka-emo-text/src/actor_reveal_motion_tests.rs:73`）、期限の直前とちょうども見る。

## 確かめた点

| 設計の主張 | 結果 | 根拠 |
|---|---|---|
| バルーンの表は書き手 1 つで、全部の道に届く | 合っている | `select_balloon_face` を呼ぶ本番の所は、装着（`areka-runtime/src/frame/attach.rs:550`）・バルーンの切り替え（`switch.rs:866`）・面の変化（`balloon_face.rs` の `after_drain`）だけ。装着と切り替えは、定義の束を入れた直後に呼ぶ。スコープの追加は装着と同じ関数を通る |
| 忘れた後に表が欠けない | 合っている | `forget_actor` の呼び手（`scope_add.rs:192`・`:526`・`:548`）は、スコープを外す・作れなかった・作成待ちの取り消しだけ。作り直すときは装着を通る |
| シェルの表は `hand_to` 1 つで届き、箱はその表だけを引く | 合っている | `attach.rs:267`・`switch.rs:709`。`PlaceKey` で箱と普通のバルーンを見分けられる |
| 期限までフレームを起こし、期限で待機に戻る | 合っている | `wants_next_frame` と提示の門は、どちらも `gate_time` を通る（`actor_fade.rs:121-147`・`actor_frame_whole.rs:170`）。場所の既定と台本の指示の両方を `fade_window` と `has_motion` が見るので、`PlaceReveal` に替えれば足りる |
| 倍率は `GlyphPose` に足すだけで `LineKey` に入る | 合っている | `LineFade` は `PosedGlyph` を持ち、`==` は欄から作られている（`viewbox_fade.rs:9-36`）。`same_pictures` は姿を見ない（同 `:99`） |
| `needs_exact` に足す物は無い | 合っている | 受ける `LineDraw` に姿は無く（`viewbox_draw_render.rs:609`）、呼ぶのは焼く前の 2 か所（`viewbox_draw_record.rs:302`・`viewbox_draw_fade.rs:376`）。姿は `place` で初めて使う |
| 今の再生と同じ値になる | 式は合っている。突き合わせの試しはやり直していない | 1 回の時間が 0 の有限の回数で間を無しにする所（`facade_keyframe.rs` の `keyframe_storyboard`）と、回の進め方（`loop_controller/mod.rs:69-154`）を読んだ |
| 表を別のスレッドから渡せる | 見込みは妥当 | `CssEasing` に `Rc` も `Cell` も無い。上流の型は `Arc`・文字列・数だけ。`Rc` を持つ `KeyframeTrack` は画面のスレッドで作る |
| 依存を足さずに済み、向きも守る | 合っている | `areka-emo-text` は `areka-emo-compose`・`areka-emo-present`・`dola` に、`areka-ghost` と `areka-placement` は `areka-parsers` に、もう依存している |
| 純粋層の一覧と数 | 合っている | 今の数は 135。新しいファイルを一覧に載せないと、`every_source_file_is_either_scanned_or_explicitly_excluded` が落ちる |
| 面ごとの設定ファイルは変えない | 合っている | `read_face_override_layer` は `read_descript_layer` と別の関数で、`split_keyframes` を通らない |

## 軽い指摘

1. **バルーンの `descript.txt` の読み手が、もう 1 つ在る。** `areka/src/menu/readme_load.rs:151-156` の `warn_if_key_missing` は、`catalog` を通さずに本文を読み、`parse_kv_lowercased` に直に掛ける。ブレスの中に、選ばれた説明書と違う名前の `readme,…` が書かれていると、誤った警告 `readme_key_missing` が出る。「5 つとも通す」を 6 つに直し、ここにも `split_keyframes` を通すか、記録だけの読み手なので除かないと書く。問い 2 の選択肢の数も変わる。
2. **`ShellBoxAssets` の組み立ての直し先が違う。** 設計が挙げる 2 か所は `..ShellBoxAssets::default()` を使うので、直さなくても組み立てが通る。欄を全部書いていて直しが要るのは、`areka/src/runtime_tests/` の `frame/switch_finish_box_tests.rs:42`・`spine_text_scale_tests.rs:228`・`frame_shell_box_integration_tests.rs:95` の 3 か所である。
3. **`load_balloon_keyframes` が使う読み口を書く。** `read_descript_layer` を使うと、ブレスを除いた後の本文が来て、表がいつも空になる。`read_decoded`（`areka-emo-present/src/balloon.rs:426`・今は非公開）を使うと書けば、文字コードの決まりも揃う。
4. **1 回の時間が 0 のとき、割る数が 0 になる。** この場合は間も無しになるので、`t` を割る前に「`t` が 0 以上なら終わり」と答える必要がある。`time` を書かない定義も長さ 0 なので、起こりやすい。「段階の求め方」に 1 行足す。
5. **`KeyframeRejection` に腕を足すと、crates.io の利用者の `match` が通らなくなりうる。** `#[non_exhaustive]` が付いていない（`dola/src/runtime/keyframe_types.rs`）。受け入れてよいが、版の上げ方に関わるので設計に書く。`dola/README.md` の「Rejected requests」の一覧（`:228` から）にも足す。
6. **問い 1（`both` の、回と回の間の値）は、話し合いで決める。** 今の設計は要件 6.8 の文字どおりで、誤りではない。ただし、`forwards` は間に 100% の値を持ち、`both` は持たないので、文法の表と食い違う。別の案（文法の表どおり）を勧める。採るなら、6.8 の「`both` は `backwards` と同じに効かせる」を「期限の後は」に限る直しが要る。

## 最終判定

**GO。** 重大な指摘は 1 つで、`AuthorMotion::build` の決まり 1 つとテストを足せば直る。クレートの境目・受け渡しの道・描き方は変わらない。

次にすること:
1. 重大な指摘 1 と、軽い指摘 1〜5 を `design.md` に反映する。
2. 設計の「Open Questions」3 つを、設計の話し合いで決める。
3. 承認の後に `/kiro-spec-tasks text-reveal-keyframe` でタスクを作る。SSP の測りは、設計のとおり最初のタスクに置く。読めないと分かれば、定義の置き場が変わるためである。
