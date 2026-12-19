# 設計の検証: reactor-settings-window

- 検証した日: 2026-12-19
- 対象: `design.md`（`672dcadf9`）・`requirements.md`・`research.md`・steering（product・tech・structure・roadmap の C44 の表）
- 確かめたコード: `crates/areka-sylphya/src/{kvs.rs, reader.rs}`・`crates/areka/src/mcp/{set_property.rs, get_property.rs}`・`crates/areka-runtime/src/scaling_write.rs`・`crates/areka-placement/src/display_scaling.rs`・`crates/areka/src/reactor/seat_icons.rs`・`crates/areka-session/src/ghost_seats.rs`・`crates/areka-emo-atlas/src/limits.rs` とその呼び手・`crates/areka-runtime/src/consumer_ledger.rs`・bevy_ecs 0.20.1 の `world/entity_access/world_mut.rs`・windows-reactor 0.101.0 の `generated_declarations.rs`・`application.rs`・`component/context.rs`

## 設計の検証の要約

設計は、windows-reactor の公開の宣言だけで窓を組み、reactor 側は記述を描いて操作を知らせるだけにし、値の検査と書きを本体に置いている。境界の分け方と要件の対応はそろっている。使う上流の口（`Slider`・`NumberBox`・`RadioButtons`・`ComboBox`・`NavigationView`／`NavigationViewItem::tag`・`is_selected`・`Border` のポインタとフォーカスの知らせ・`ApplicationView::window`・`show_window`・`close_window`）は、0.101.0 の宣言にすべて在ることを確かめた。直すべき点は、記述を組むときの値の読み方（UI スレッドで番人を待つ）と、席の observer から送り直す時点、触るファイルの一覧の漏れとウェーブの約束の 3 つ。どれも設計の討議で直せる。

## 重大な指摘

### 指摘 1: 記述を組むたびに UI スレッドで記憶の番人の返事を待つ

- **問題**: `settings::apply` の「今の値の読み」は、記述を組むたびに `Kvs::get_in(PersistScope::Ghost, ..)` で表示倍率と連携を読む。`areka.scaling.shell`・`areka.scaling.balloonsync` は鍵の表で `file_default`（ファイルの住み場所）なので、`SylphyaReader::lookup` が番人へ問い合わせ、`ask` の `rx.recv()` で返事を待つ（`reader.rs` 167〜175・189〜201 行）。番人は書きの列の書き込みも受け持つ。バーを動かしている間は書けるたびに記述を組み直すので、UI スレッドが書き込みの後ろで待つ。`write_scaling` の doc も「置き場の書きを待つので UI スレッドの外で呼ぶ」と書いている。また Data Contracts の「値そのものを運ぶ・置き場を読み直さない」と食い違う。
- **影響**: 要件 6.6（書いている間も窓・メニュー・ゴーストの描画を止めない）を、バーの操作のたびに危うくする。読みの結果が書き込みの途中の値と食い違う余地もある。
- **直し方**: 記述の値は、席の部品 `DisplayScaling`（`areka_placement::display_scaling::seat_display_scaling`・描いている値そのもの）と、書きの列が返す `SettingsWritten` の値から組む。番人へは問い合わせない。こうすると 4.10（覚えた値と描いている大きさがそろう）も、席の値を正本にして確かめられる。
- **要件**: 4.1・4.2・4.10・6.5・6.6
- **設計の箇所**: 「settings::apply」の「今の値の読み」・「Data Contracts & Integration」

### 指摘 2: 席の observer から送り直す時点が、新しいゴーストの値の揃う前になる

- **問題**: 設計は `seat_icons.rs` と同じく `Insert<(GhostSeatNames, GhostSeatCurrent)>` の observer で仕事を積む。bevy 0.20.1 では `EntityWorldMut::insert` の終わりで `world.flush()` が走り、observer が積んだ仕事はその場で行われる（`world_mut.rs` 1097 行）。ゴーストの切り替えの `reseat_session` と席を足す `seat_session` は、`GhostSeatCurrent` を入れた後に `put_session` で新しいセッションを置く（`ghost_seats.rs` 184・218 行）。`seat_icons` は部品だけを読むので困らない。設定の窓の仕事が席のセッションの実行系（`Kvs`）や新しいゴーストの値を引くと、切り替えでは前のゴーストの値、席を足したときは値なし（既定の 100・入）を出す。
- **影響**: 3.5（切り替わった先のゴーストを出す）・3.7・4.1 が、決定論のテストを通っても実機で外れる。1 フレーム遅らせて読み直す直しは開発者の決まりで取れない。
- **直し方**: 送り直しの引き金を、新しいゴーストの値が席に揃った時点に結ぶ。たとえば指摘 1 の形で記述を部品だけから組み、その値の部品（`DisplayScaling` など）の差し替えも observer で拾う。設計の「SettingsDesk」の節に、どの出来事の後に何を読むかを書き、`settings_tests.rs` に「切り替えた直後の記述が新しいゴーストの値を出す」を足す。
- **要件**: 3.5・3.6・3.7・4.1・4.2
- **設計の箇所**: 「SettingsDesk」の責任と制約（observer の行）・「出しているゴーストの移り変わり」

### 指摘 3: 触るファイルの一覧の漏れと、同じウェーブの約束の食い違い

- **問題**: ⑴ `AnimationLimits::from_env()` の呼び手は 7 か所でなく 10 か所。`crates/areka-runtime/src/assets.rs`（273・360・516 行）が File Structure Plan と Open Questions 4 に無い。⑵ Open Questions 4 が気にしている `seriko-animation-options` との重なりは無い。`crates/areka-emo-atlas/src/lib.rs` は `Animation { .. }` を組まず、② の 35 本（emo-atlas では `animated`・`clip`・`manifest`・`table` と試験）に入らない。⑶ `crates/areka-runtime/src/consumer_ledger.rs` は、roadmap の C44 の表で ① `window-timed-directives` の触るファイルに載っている。ウェーブが許す重なり 5 つ（§8 の表の末尾・生成物・steering・網羅台帳の別の行・説明書の別の行）に入らない。
- **影響**: ⑴ は改名でビルドが通らず、タスクの見積りと「触るファイル」の約束がずれる。⑶ はウェーブの決まりに当たる。着地の順によっては ① の PR と当たる。
- **直し方**: ⑴ File Structure Plan と Open Questions 4 に `assets.rs` を足し、呼び手を 10 か所に直す（① の触るファイルに `assets.rs` は無く、重ならない）。⑵ Open Questions 4 の重なりの心配を外す。⑶ 8 の要件には台帳の 1 行が要るので、設計は変えずに、開発者の裁定と ① のセッションとの順番の取り決めを設計の討議の議題にする。
- **要件**: 5.3・8.1〜8.6・10.5
- **設計の箇所**: 「File Structure Plan」の Modified Files・「Open Questions / Risks」の 3 と 4

## 設計のよい点

1. **下書きと通し番号で、上流の「制御された入力」と主スレッドの返事の間を埋めた**: 上流が宣言の値へ戻す振る舞いを読み、1 フレーム遅らせる仕組みを使わずに、項目ごとの「受けた番号」で下書きを捨てる純粋な関数にした。`window/settings_tests.rs` で固定でき、reactor 側は値の意味を知らないまま（`reactor-foundation` の境界）である。
2. **覚える値を上流に無い「動かし終えた」の知らせに頼らせない**: 書きの列を MCP と共有して積んだ順に 1 本で行い、古い番号を飛ばす畳みを入れた。これで 4.4・4.10 の「最後の値」が知らせの届き方によらず決まる。上限も `limits.rs` が「環境変数 → 覚えた値 → 既定」を解き、emo-atlas は sylphya を知らない下の層のままである。

## 最終の判定

- **判定**: GO
- **理由**: 上流の口の使い方・層の境界・要件の対応に根本の食い違いは無い。3 つの指摘は値の読み方・送り直しの時点・一覧の直しで、どれも設計の討議で直せる。
- **次の段**: 設計の討議（`kiro-design-discussion`）で指摘 1〜3 を議題にし、指摘 3 の ⑶ は開発者の裁定を取る。直した後に `/kiro-spec-tasks reactor-settings-window` へ進む。

## 討議への申し送り

- 指摘 1 と 2 は同じ直し（記述を部品の値だけから組み、値の部品の変わりも拾う）でまとめて解ける見込み。
- Open Questions 1（`Border` に「動かし終えた」が届くか）は、`Slider` のつまみがポインタの知らせを済みにする見込みが高い。覚える値には関わらないので、畳みの区切りを `Closed`・選び替え・ほかの項目の変更だけにしてもよいかを決める。
- `NavigationViewItem::tag` は文字列を取り、`on_selected_tag_changed` は `Option<Rc<str>>` を返す。`SettingsPageId(u32)` を文字にして戻す写しをタスクで書き落とさない。
