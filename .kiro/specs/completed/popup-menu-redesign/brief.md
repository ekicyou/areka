# Brief: popup-menu-redesign

> 起票: 2026-12-22 `/kiro-discovery`。区分 A・v0.4.0（次の `/release` の前に最優先で着地させる）。

## Problem
キャラクターの右クリックメニュー（通知領域のアイコンも同じメニュー）が使いにくい。

- 行の間隔が広く、メニューが縦に長い。
- 16 個の項目がほぼ平らに並び、たまにしか使わない「置き場」の 3 項目が、毎日使う「ゴースト」「終了」と同じ段にある。
- 文字だけでアイコンが無く、目当ての項目を探しにくい。

## Current State

### 行の高さ
- メニューは WinUI3 の `MenuFlyout`（`crates/areka-reactor/src/reactor_thread/menu.rs`）。余白やスタイルは指定していない。
- 上流のソース（`microsoft/microsoft-ui-xaml` の main・2026-12-22 に読んだ）では、項目の上下の余白に 2 通りある（`MenuFlyout_themeresources.xaml`）。
  - 広い版 `MenuFlyoutItemThemePadding`＝`11,8,11,9`
  - 狭い版 `MenuFlyoutItemThemePaddingNarrow`＝`11,4,11,5`
  - どちらにも、項目の外側に `MenuFlyoutItemMargin`＝`4,2,4,2` が付く。
- 狭い版になるのは、`ShowAt` のときに「最後の入力の種類」がマウス・ペン・キーボードのどれかだったときだけ（`MenuFlyoutItemBase::GetShouldBeNarrow`・`MenuFlyout::CacheInputDeviceTypeUsedToOpen`）。種類は、メニューの親になる XAML の島が受けた入力から取る。
- **見立て（実機で確かめていない）**: areka の右クリックはキャラクターの窓（wintf）が受け、島の窓は入力を受けない。種類が「なし」のままなので、広い版で出ている。
- エクスプローラーのメニューの行の高さは測っていない。

### 並び
`crates/areka/src/menu/mod.rs` の `Frame::ORDER`（16 枠）と `menu/plan.rs` の `group_of`（区切り線の群）で決まる。

```
ゴースト ▸ / 他のゴーストを呼ぶ ▸ / 交代モード / シェル ▸ / バルーン ▸ / シェル位置初期化 / バルーン位置初期化
──
ネットワーク更新 / インストール… / 置き場を追加… / 置き場を先頭へ ▸ / 置き場を外す ▸
──
設定… / 情報 ▸（説明書・バージョン情報）
──
終了 / すべて終了
```

- 1 枠に 1 項目（葉か見出し）を登記する形で、枠をまたいで 1 つの見出しにまとめる仕組みは無い。`Frame` の判別値は登記と `FRAME_CAPTIONS` の添字にも使う。
- 項目名はゴーストが SHIORI のリソース（`*.caption`）で差し替えられる。置き場の 3 枠・交代モード・すべて終了にはリソース名が無い。

### アイコン
- `MenuItem`・`PlanEntry`・`areka-reactor` の記述（`api.rs`）のどれにも絵の欄が無い。
- 上流の型では、項目・チェックつきの項目・見出しのどれにもアイコンの場所（16×16）がある。チェックの印とアイコンは並べて出せる。
- アイコンの型と `Icon` の口は、束縛の指示書 `crates/tool-bindings/src/areka-reactor.txt` にまだ無い。元になる `Microsoft.UI.Xaml.winmd` はリポジトリにあり、`PathIcon` を含む。依存は増えない見込み。
- アプリのアイコン（✅ `app-icon`）は fal の Recraft V3 で作った。利用条件の確かめ方と記録の形は `completed/areka-P0-app-icon/` にある。

## Desired Outcome
- 行の間隔が、同じ PC・同じ拡大率のエクスプローラーの右クリックメニューと同じくらいに詰まる。サブメニューも同じ。
- よく使う項目は 1 段目からすぐ選べ、たまに使う項目は意味の分かる見出しの下にまとまる。1 段目の行の数が減る。
- 原則としてすべての項目にアイコンが付き、画風がそろい、明るいテーマでも暗いテーマでも見える。
- 今のメニューでできることは、1 つも減らない。

## Approach
今の作り（登記 → 計画 → 記述 → 描画）を保ち、足りない所だけを足す。

1. **行を詰める**: WinUI が持つ狭い版の余白を当てる。まず実機で上の見立てを確かめ、エクスプローラーのメニューと行の高さを測り比べてから、当て方を決める。候補は、項目ごとに `Padding` を渡す・スタイルかリソースで渡す・島に入力の種類を伝える、の 3 つ。狭い版でもまだ広ければ、外側の余白も詰める。
2. **並びをまとめる**: `Frame` は動作の単位として残し、計画の段で見出しの下へ束ねる。並びと束ね方を決める場所は 1 か所に保つ。
3. **アイコンを付ける**: 項目に「どの絵か」を表す名前だけを持たせ、絵そのものは描く側が持つ。fal で画風と図柄の案を作り、開発者が選ぶ。16×16 でつぶれない単色の線画に仕上げ、テーマの文字色に合わせて塗る形を第一候補にする。

採らなかった案:
- **Segoe Fluent Icons の字形をそのまま使う**: 手間は最も少ないが、アイコンをデザインする指示を満たさない。画風の手本としては見てよい。
- **オーナードローで描く**: roadmap の「生きている決まり 6」で、しないと決めている。
- **行・並び・アイコンの 3 本に分ける**: 3 つとも `menu/plan.rs`・`describe.rs`・`reactor_thread/menu.rs` を触るので並べて進められず、見た目の確かめも 3 回要る。

### 並びのたたき台（要件の討議で決める）

```
ゴースト ▸
他のゴーストを呼ぶ ▸
交代モード
──
シェル ▸
バルーン ▸
位置を戻す ▸        シェル位置初期化 / バルーン位置初期化
──
ネットワーク更新
インストール…
置き場 ▸            置き場を追加… / 置き場を先頭へ ▸ / 置き場を外す ▸
──
設定…
情報 ▸              説明書 / バージョン情報
──
終了
すべて終了
```

1 段目は 16 行から 13 行になる。

## Scope
- **In**:
  - 行の間隔（項目・見出し・区切り線・サブメニュー）
  - 1 段目の並び・見出し・区切り線の見直し
  - 固定の項目と見出しのアイコンのデザイン・取り込み・表示
  - 一覧の中の項目（ゴースト・シェル・バルーン・置き場の名前）にアイコンを付けるかの決め
  - Windows App Runtime が無い PC の Win32 のメニューも、同じ計画から同じ並びで出ること
  - 並びや行の位置に頼る試験・`dist/README.txt` の「■ 右クリックメニュー」・`doc/settings-map.md` の 5.6 の更新
- **Out**:
  - Win32 のメニューの余白とアイコン
  - シェルの `menu.*` と着せ替えのメニュー（`popup-menu-shell-look`）
  - 選択中のサムネイル（`menu-thumbnail-preview`）
  - アクセスキーと窓の重なり（`reactor-popup-menu-followup`）
  - 新しい働きの項目を足すこと
  - 余白や並びを利用者が変える設定

## 要件の段で決めること
1. **並びと見出し**: 上のたたき台をもとに、何を 1 段目に残すか。新しい見出しの名前。見出しに当たる SHIORI のリソース名が正典にあるかを ukadoc で引く。
2. **アイコンのデザイン**: アイコンの絵は要件に当たる。要件の討議で fal の案を出し、開発者が選ぶ。間に合わない分は設計の段で出し、実装へは持ち越さない。
   - 先に画風の案（2〜3 種）を、代表の項目を並べて実寸と拡大の両方・明暗の両方のテーマで見せる。画風が決まってから全項目の図柄を出す。
   - 案を出す前に、使うモデルの利用条件（商用・再配布・MIT で配る物に入れてよいか）を確かめる。
3. **「エクスプローラー並み」の物差し**: エクスプローラーの右クリックメニューの行の高さを実機で測り、何画素（96 DPI 換算）以内なら満たすとするか。
4. **一覧の中のアイコン**: ゴーストが自分の `icon` を持つときにその絵を出すか、共通の絵か、付けないか。

## Boundary Candidates
- メニューの構造（並び・見出し・どの絵か）＝`crates/areka/src/menu/`。World にも OS にも触れない計算で試験できる。
- 描き方（余白・アイコンの部品）＝`crates/areka-reactor`。何を並べるかは知らない。
- アイコンの絵の原本・生成の記録・権利の説明。

## Out of Boundary
- 項目を選んだ後の動作。
- メニューを出す・閉じる・前面を戻す流れ（`trigger.rs`・`reactor_show.rs`）。
- 設定画面のページと項目。

## Upstream / Downstream
- **Upstream**: ✅ `reactor-popup-menu`・✅ `version-info-menu`・✅ `reactor-settings-window`・✅ `app-icon`。`reactor-cycle-first-open`（`reactor_thread/menu.rs`）と `readme-viewer`（`areka-reactor` の `api.rs`・`lib.rs`）の着地。
- **Downstream**: メニューに項目を足す `start-menu-entry`・`tasktray-minimize`・`popup-menu-shell-look`、メニューの横に絵を出す `menu-thumbnail-preview`。どれもこの spec の後に置き、足す項目の置き場所とアイコンをこの spec の決まりに合わせる。`user-manual-book` のメニューの説明と画面の写しも、この spec の後の姿で作る。

## Existing Spec Touchpoints
- **Extends**: 完了 `reactor-popup-menu`・`popup-menu-minimal`・`version-info-menu`
- **Adjacent**: `reactor-popup-menu-followup`・`menu-thumbnail-preview`・`popup-menu-shell-look`

## Constraints
- **進める順**: 要件と設計はソースを触らないので、すぐ始めてよい。実装は、C45 で進んでいる `reactor-cycle-first-open` と `readme-viewer` が着地し、`main` を取り込んでから始める。
- 正本は Windows App Runtime 2.6.4 が入った PC の見え方。上流の main のソースと 2.6.4 の中身が同じとは限らないので、数は実機で確かめる。
- ゴーストが返す項目名（`*.caption`）は、今と同じ項目に効く。
- 区切り線と見出しは、中身が空のときに出さない。
- 選べない項目とチェックの付いた項目でも、アイコンと状態の両方が見分けられる。ハイコントラストでも読める。
- アイコンを読めない・作れないときは、記録を残して文字だけで出す。メニューは必ず開く。
- 新しい依存は足さない。束縛は `tool-bindings` の指示書から作る。
- 並びに頼る試験の候補: `menu/{plan,captions,mod_registry}_tests.rs`、実機の `crates/areka/tests/reactor_menu_real_run.rs`・`reactor_real_run/{probe,tray_actions}.rs`。
  - （申し送り・reactor-cycle-first-open より）`reactor_menu_real_run.rs` の `win32_fallback_…` は「シェル位置初期化」を名前で探して押す（`downs_to`）。項目の順を変えても通るが、名前を変えるかサブメニューの中へ移すなら直しが要る。

## 起票の見積もり（main `1626df968`）
14〜20 タスク（M）。要件定義は Opus で足りる。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- 「行の間隔」は、この spec が既に要件の候補に持っている。中身は変えない。
- 行の余白と高さの数は、`areka-reactor` の中の 1 か所に名前を付けて置く。後に続く `reactor-compact-settings` が、設定の窓・文章の窓と共通の寸法の表へ移す。
- 狭い版の余白をアプリの資源で当てる形を選ぶときは、資源に辞書を足す所を、ほかの鍵も足せる形にする。`reactor-compact-settings` が、公式の密度の辞書（`Compact.xaml`）を同じ所で足す。この辞書にメニューの鍵は無いので、足してもメニューの行は変わらない。
