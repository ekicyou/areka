# Brief: reactor-list-wait-cursor

> 2026-12-25 `/kiro-discovery` で起票。開発者が `reactor-compact-text` の実機の走りを見ていて気付いた。

## Problem

選択欄（`ComboBox`）を押して一覧を開くと、マウスカーソルが時計（待ちの形）に変わることがある。areka は忙しくないのに、利用者には待たされているように見える。

## Current State

2026-12-25 に実機で 14 回開いて測った。数値の正本は `reactor-compact-text` の `real-machine-check.md`。

| 窓 | 開いた回数 | 時計になった回数 |
|---|---|---|
| 説明書の窓の「拡大率」 | 9 | 3（最初の 3 回。窓を開き直した後の 6 回は 0） |
| 設定の窓の「表示倍率の候補」 | 5 | 5 |

- 時計になるのは、押してから 0.08〜0.14 秒後。一覧の窓（`Microsoft.UI.Content.PopupWindowSiteBridge`）がカーソルの下に来たのとほぼ同時である。
- 続いた長さは 0.014 秒から、測りの終わりまでの約 1.5 秒まで。測りの終わりより後は見ていない。
- 窓は忙しくない。この間の応答は、長くて 0.054 秒だった。
- 一覧の窓のクラスは、カーソルの形を持っていない。
- 設定の窓の選択欄は `reactor-compact-text` で変えていない。そこでも出るので、同 spec の変更が元ではないと見ている。変更の前の版は測っていない。

### 原因の手がかり（2026-12-25 の調べ）

- WinUI の未解決の報告と同じ症状である: [microsoft-ui-xaml #8829](https://github.com/microsoft/microsoft-ui-xaml/issues/8829)・[#12516](https://github.com/microsoft/microsoft-ui-xaml/issues/12516)。#8829 には、WinUI だけのアプリの `ComboBox` でも同じになる、という報告がある。
- `areka-reactor` には、カーソルの形を決める処理が無い。一覧の窓は WinUI が作る。
- 推測: 一覧の窓が、入力を受け取れるようになる前にカーソルの下へ来るので、誰も形を決めない。
- 分かっていないこと: 時計の形にしているのがどの部品か。説明書の窓で、開き直した後に出なくなった理由。
- `windows-reactor` 0.101.0 の `ComboBox` には、一覧が開いたことを知らせる口が無い（`on_selection_changed` だけ）。

## Desired Outcome

- 選択欄を開いても、カーソルは矢印のままになる。
- 上流（`windows-reactor`・WinUI）が元で areka から直せないときは、そのことを根拠つきで記録し、上流の直しを待つ形にする。

## Approach

### 決め

- 原因を確かめてから直す。推測で直さない。
- `windows-reactor` をフォークせず、`[patch]` も使わない。

### 提案（未決・要件の議題）

- 直す場所は、設定の窓と文章の窓の両方に効く 1 か所にする。
- 直し方の候補: 一覧の窓のクラスに矢印のカーソルを持たせ、開いたときに `SetCursor` を呼ぶ。#8829 の利用者が `MenuFlyout` で試した形で、確かめは目で見ただけである。スレッドの小窓を数える処理は `reactor_thread/menu.rs` の `thread_popups` に在る。開いた時点をどう知るかが、設計の分かれ目になる。
- 上流の誤りと分かったら、上流へ報告するか。
- 右クリックのメニューなど、ほかの WinUI3 の小窓でも同じことが起きるかを、一緒に測るか。

## Scope

- **In**: 設定の窓と文章の窓の選択欄で、一覧を開いたときのカーソルの形。原因の切り分け。
- **Out**: キャラクターとバルーンの上のカーソル。ゴーストが指定するカーソル。

## Boundary Candidates

- 原因の切り分け（areka・`windows-reactor`・WinUI のどれか）
- areka-reactor での直し

## Out of Boundary

- 選択欄の寸法と並べ方。`reactor-compact-text` と設定の窓の spec が決めた形のままにする。

## Upstream / Downstream

- **Upstream**: `reactor-compact-text`（文章の窓の選択欄の今の形）。
- **Downstream**: 選択欄を使う、これからの WinUI3 の窓。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `reactor-popup-menu-followup`（WinUI3 のメニューの小窓）、`reactor-window-reopen-growth`（同じ窓を触る）。

## Constraints

- 実機の測りは、排他テストの机と「触らないで」の帯つきで行う。
- カーソルの測り方は、`reactor-compact-text` の道具（`target\t31\check.ps1` の `list`・`list_settings`）で確かめてある。`target\` は消えうるので、要るなら `real-run-parts` へ移す。

## 2026-12-26 棚卸64の再測定（main 08c717402）

- 前提の変化: `reactor-compact-text` が着地し、選択欄は `window/settings.rs`（859）に 2 か所、`window/text.rs`（567）に 1 か所在る。窓の処理の差し替えは `window/bounds.rs`（224）に在り、設定の窓と文章の窓の両方を通る。両方に効く直しの置き場の候補になる。
- 触るファイル（直しが areka の側のとき）: `crates/areka-reactor/src/reactor_thread/window/` の `bounds.rs` か新しいファイルと `window/mod.rs`、隣の試験、`crates/tool-bindings/src/areka-reactor.txt` と生成物 `crates/areka-reactor/src/bindings.rs`（カーソルの関数はまだ束縛に無い）。一覧の窓を数える `thread_popups` は `reactor_thread/menu.rs`（575）の中だけで使う関数なので、使い回すなら `menu.rs` も触る。
- 並べられる相手: `msix-app-identity` が触る areka-reactor のファイルは `api.rs`・`runtime_check.rs`・`reactor_thread/mod.rs` と隣の試験。上のファイルとは重なり 0。それを保つため、新しいモジュールは `window/mod.rs` に登録し、`reactor_thread/mod.rs` と `api.rs` には触らない。`tool-bindings` の `main.rs` にも触らない。`reactor-window-reopen-growth` とは並べない（`window/` の同じファイル）。
- 見つけた穴: 測りの道具 `target\t31\check.ps1` は、もうどの作業木にも無い。測り方は `completed/reactor-compact-text/real-machine-check.md` から作り直す。作り直す分もタスクに数える。
- 規模: 4〜8 タスク。上流が元と分かれば、記録で終わる。先に要るもの: なし。`Cargo.lock` は触らない見込み。
- 優先度の区分: A（開発者が気付いて起票）。要件定義のモデル: Opus。クラウドは不可（原因の切り分けが実機の測り）。分割はしない。

## 要件の討議で決めたこと

`requirements.md` を優先する。上の「決め」と「提案」のうち、次は変わった。

- 原因の部品は特定しない。`windows-reactor` の口でできる小さい工夫を実機で試し、効いたものだけを採る。
- WinUI が作る一覧の窓には手を入れない（フック・クラスの書き換え・窓の処理の差し替えをしない）。どの工夫も効かなければ、記録してやめる。
- 右クリックメニューの測りと上流への報告はしない。
