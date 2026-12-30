# 設計の検証: popup-menu-shell-look

> 2026-12-30。対象は `design.md`（`main` に入れる前・コミット `89167ce`）。要件・`research.md`・今のコード・隣の 4 つの設計（`dressup-change-events`・`dressup-state-save`・`start-menu-entry`・`crate-tangle-interface`）と照らした。
> Linux でコードと文書を読んだだけで、ビルド・テスト・SSP の測り・実機の確かめは行っていない。上流の `dressup-change-events` は未実装なので、その口は向こうの設計の文書だけで確かめた。
> パスの略し方は `design.md` と同じ。

## まとめ

**判定: GO**。要件の全部に受け持ちの部品が在り、UI のスレッドが待たずに一覧を組む道（D1）は、今のコードに在る値だけで成り立つ。上流の口とも食い違わない。

重大な指摘は 1 件で、連れとしてだけ着ている `mustselect` の項目を選んだときの動きが、要件の決めと合わない。骨組みは変わらないので、設計の話し合いで決めれば直せる。

## 重大な指摘

### 🔴 1. 連れとしてだけ着ている `mustselect` の項目を選ぶと、姿が変わりうる

- **問題**: 「選んだときに渡す値」の表は、`MustSelect` の印ありに `Some(true)` を渡す。連れだけの項目について設計が書いているのは `Some(false)` の場合だけである。`mustselect` のカテゴリで A をじかに、B を連れとして着ていると、両方に印が付く。B を選ぶと B がじかに着た物になり、A が脱げる。
- **影響**: 要件の Q11 は「印は付ける。選んでも姿は変わらず、記録だけを残す」と決めた。Q11 の対象は要件 4.1〜4.3 で、4.4 はこの場合に触れていない。4.4 の「着たままにし」は満たすが、A が消えるので Q11 の文には反する。テスト 14（4 種 × 印の有無）は連れだけの場合を分けていないので、気づけない。
- **根拠**: `design.md:361`・`design.md:367`・`design.md:441`、`requirements.md:104`・`requirements.md:177-179`。脱げることは、上流の設計 `dressup-change-events/design.md:404` と、今の当て方 `seriko/bind.rs:592-593`（`multiple` でなければ `apply_bind_exclusive`）で確かめた。
- **直し方の案**: 次のどちらかを選ぶ。
  - **案ア（推奨）**: 今の設計のまま、「連れだけの `mustselect` の項目を選ぶと、じかに着た物になり、じかに着ていた別のパーツは脱げる」と決める。要件 4.4 と Q11 に例外として書き、テスト 14 に連れだけの行を足す。利用者は B を選んだので、B が残って A が外れる動きは自然である。新しい欄も要らない。
  - 案イ: 姿を変えない。`dress_list_from_copy` はじかに着ている組も読むので、項目に「じかに着ているか」を持たせ、連れだけなら `Some(false)` を渡す。じかに着ていない項目への `Some(false)` は `seriko/bind.rs:589` の断りに当たらず、着ている組は変わらない（合成シェルでは「脱いだ」という名前の控えだけが残る）。`DressItem` か `DressMenuView` の欄が 1 つ増える。
- **関係する要件**: 4.1・4.3・4.4・7.2

## 軽い指摘

どれも骨組みに関わらない。設計の文を直せば済む。

1. **`ItemBody` を全部の腕で分けるテストの一覧が足りない**（`design.md:478`）。次の 4 か所も、`Separator` を足すとコンパイルが通らなくなる: `menu/mod_wiring_tests.rs:83`・`:91`、`menu/seat_pair_tests.rs:146`、`menu/roots_frame_tests.rs:82`。
2. **`layout_tests.rs` の期待値の一覧が足りない**（`design.md:466-470`）。識別子が 1 つずつずれるので、`grouped_items_keep_their_frame_and_action` の `[6, 7, 10, 11, 12]`、`the_guide_goes_above_the_first_section` の「19 案内」、`group_labels_are_never_asked_nor_replaced` の問い合わせる名前の列・`[10..17]`・行の番号も変わる。
3. **カンマの無い `menuitemex*` の扱いが決まっていない**（`design.md:252-254`）。`sakura.menuitemex0,-` や `sakura.menuitemex0,5` は、最後のカンマで切れない。5 つの理由のどれで記録するかを書く。「メニュー名が空」に入れれば、理由は増えない。
4. **拾うキーの形があいまい**（`design.md:127`）。「`menu`・`menuitem` で始まるキー」を文字どおり作ると、`sakura.menufoo` のような知らないキーも拾う。「`menu` ちょうどか、`menuitem` で始まるキー」と書く。
5. **使えない行の記録から、どのシェルかが分からない**（`design.md:290`）。ゴーストが 2 体以上のとき、`scope`・`key`・`line` だけでは絞れない。`build_shell_assets_with_limits` は `shell_dir` を持つので、欄に足す。

## 良い点

1. **待たない道を、今ある値だけで作っている**。`RuntimeWiring` は `BindResolver` と `DefaultBinds` を持ち（`runtime/frame/wiring.rs:156-158`）、`SerikoSink` は着ている組と最後の面を待たずに返す（`seriko/actor_scope.rs:161-168`）。返事を待たないので画面が止まらず、`take_dress` を通らないので、待っている `OnDressupChanged` も消さない。
2. **SSP の測りが外れたときに直す所と、先に開発者へ報告するかが、1 つの表で分かる**（`design.md:376-392`）。直す所が kanade と seriko に広がる S1 と S6 も、前もって見分けている。

## 確かめて問題の無かった所

| 確かめたこと | 結果 |
|---|---|
| 一覧に要る値と型 | `bind_resolver` は `pub(crate)` だが、読む側の `dress_source.rs` は同じクレートに在る。`areka` は `areka-parsers`・`areka-seriko` に既に依存していて、`Cargo.toml` は変わらない |
| 合成シェルの借り口 | `ScopeStates::current_lender` は最後の面と `lenders()` だけで決まり（`seriko/state_dress.rs:28-32`）、写しから同じ値を出せる。面の写しは隠れている間も残る |
| 差し替えの後の写し | seriko は差し替えの処理で写しを書き直す。UI の定義は、依頼を送れた後にだけ替わる（`runtime/frame/switch.rs:500`） |
| 結線が席の表に在るか | 表から外れるのは `frame_system` の相の間だけで、入力の処理は別の段で走る（`runtime/frame/seat_loop.rs:17-39`） |
| 名前が無いときの断り | 借り口の有り無しのどちらでも `NotFound` になり、名前を `error!` に残す（`seriko/actor_bind.rs`） |
| 記録が 1 回になるか | `build_shell_assets_with_limits` を本番で通るのは、起動とシェルの差し替えの 2 つの道で、どちらも 1 回だけである |
| `BindResolver::name_of` を使えないこと（D3） | 名前表の鍵は（カテゴリ名、パーツ名）で、後の番号が勝つ（`seriko/bind.rs:237-241`）。設計の言うとおり |
| 枠・行・図形の数 | 17 → 18、(14, 4) → (15, 4)、31 → 33 行、21 → 22、29 → 30、登記の一覧 4 か所は、今のテストの値と合う。漏れは軽い指摘 1・2 だけ |
| 1 ファイル 1,000 行 | 本番で足すのは、`menu/mod.rs` 520・`seriko/bind.rs` 726・`runtime/assets.rs` 830 ほか。余裕が在る |
| `dressup-state-save` の仮定 | P1〜P6 を満たす。P4 の例外（`multiple` も書かれたカテゴリ）は「次の棚卸へ渡すこと」に在る |
| `start-menu-entry`・`crate-tangle-interface` | 枠の位置は重ならない。登記を `shell_frame::register` の中に置くので、移る先の「枠の登記 11 本」も増えない |

## 残るリスク

- S1〜S7・付 1・付 2 は未確認である。S1 か S6 の後半が外れると、kanade か seriko の当て方の決め直しになる。
- 上流が未実装なので、着地の後に設計の検証をかけ直す（`design.md` の Revalidation Triggers に在る）。

## 次にすること

設計の話し合いで指摘 1 の案を選び、軽い指摘 5 件を `design.md` に入れる。案アなら `requirements.md` の 4.4 と Q11 も直す。その後にタスクを作る。
