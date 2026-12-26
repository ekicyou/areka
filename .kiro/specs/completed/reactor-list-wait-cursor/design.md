# 設計: reactor-list-wait-cursor

## Overview

設定の窓と説明書の窓の選択欄について、一覧を開いたときにカーソルが矢印でなくなる不具合を、`windows-reactor` の公開の口と `SetCursor` だけで直せるかを実機で試す。候補は 2 つで、見込みの高い順に測る。最初に条件を満たした 1 つを採り、残りは測らない。2 つとも満たさなければコードを元に戻し、測った回数を記録して完了にする。

根拠になる調べは `research.md` の 3・9・10 にある。

### Goals
- 採るか、やめるかを、1 本 10 分以内の実機の走りで決める。
- 採るときのコードは、小さい関数と、窓か選択欄からの呼び出しだけにする。

### Non-Goals
- 待ちの形にしている部品の特定。
- 使い回せる測りの道具を `tools/` や `crates/` に足すこと。
- 候補の組み合わせと、候補 1・2 のほかの工夫。

## Boundary Commitments

### This Spec Owns
- 対象の窓の選択欄 3 つで、一覧を開いたときのカーソルの形。
- 候補の採否の記録（`real-machine-check.md`）。

### Out of Boundary
- WinUI が作る一覧の窓。フック・クラスの書き換え・窓の処理の差し替えはしない。
- 右クリックメニュー、キャラクターとバルーンのカーソル、上流への報告。
- `crates/areka-reactor/src/` の `api.rs`・`runtime_check.rs`・`reactor_thread/mod.rs`・`reactor_thread/menu.rs`、`crates/tool-bindings/src/main.rs`、`Cargo.lock`。

### Allowed Dependencies
- `windows-reactor` 0.101.0 の公開の口（`Border`・`RoutedCallback`）。
- Win32 の `SetCursor`・`LoadCursorW`・`IDC_ARROW`。候補 1 を採ったときだけ、`areka-reactor` の束縛に残す。
- 新しいクレートは 0。

### Revalidation Triggers
- `windows-reactor` か Windows App Runtime の版を上げて、症状がまた出たとき。
- 選択欄を足すとき。新しい選択欄も同じ関数で包む。
- `reactor-window-reopen-growth` は、この spec の着地の後の `settings.rs`・`text.rs`・`window/mod.rs` を読み直してから始める。

## 今のコードと候補

選択欄は次の 3 つで、どれも `ComboBox::new()` で作る。

| 選択欄 | 場所 | 置き方 |
|---|---|---|
| ゴーストを選ぶ欄 | `window/settings.rs:143` | 鍵つきの `Grid` の子。最小と最大の幅を指定する |
| 表示倍率の候補 | `window/settings.rs:266` | 鍵つきの `Grid` の子。幅を指定する |
| 拡大率 | `window/text.rs:168` | 下の端の行の `Grid` の、幅が `Auto` の列。最小と最大の幅と、縦の中央寄せを指定する |

イベントの呼び出しは reactor のスレッドで走り、`SetCursor` はそのスレッドのカーソルに効く。一覧の窓も、WinUI が UI スレッドの呼び出しの中で作る。

### 候補（この順に試す）

| 番号 | 工夫 | 効く見込み |
|---|---|---|
| 1 | 選択欄を `Border` で包み、`on_pointer_entered` で `SetCursor(矢印)` を呼ぶ | 残っているのがスレッドの形なら効く。窓の枠を通った後も、選択欄に入るたびに矢印へ戻す |
| 2 | 選択欄を `Border` で包み、`pointer_cursor(InputSystemCursorShape::Arrow)` を指定する | 低い。一覧は別の窓に出る |

窓を開いた時に 1 回だけ `SetCursor` を呼ぶ工夫は試さない。候補 1 は同じ呼び出しを選択欄に入るたびに行うので、候補 1 が効かなければ、これも効かない。

- 候補 1 では、閉包をそのまま渡さず、`false` を返す `RoutedCallback` を渡す。閉包は待ち行列に入って後から呼ばれる。`RoutedCallback` はイベントの中で呼ばれ、`false` ならイベントを止めない。
- 押した時のイベントは使わない。`ComboBox` が処理済みにするので、包みへ届くとは限らない。

### 包みが選択欄を変えない理由（要件 2.3）

- `Border` には余白・線・塗り・寄せ方・寸法を指定しない。包みの大きさは、中の選択欄が求める大きさで決まる。
- 幅と縦の寄せ方は `ComboBox` に残す。鍵つきの `Grid` では、`ComboBox` でなく包みを子にする。鍵が変われば、今と同じく選択欄ごと作り直される。
- 塗りの無い `Border` は、中身の無い所ではマウスに当たらない。拡大率の欄で包みが行の高さまで伸びても、イベントは選択欄の上でだけ起きる。
- 同じ形は、表示倍率のスライダーで使っている（`settings.rs` の `Border` と `on_pointer_released`）。

寸法と位置が同じことは、実機で矩形を読んで確かめる。

### 選択欄の外のカーソル（要件 2.4）

どちらの候補も、働くのはカーソルが選択欄の上に在る時だけである。選択欄の形は今も矢印なので、見え方は変わらない。

## File Structure Plan

### Modified Files

採った候補によって、次のファイルだけが変わる。パスは `crates/areka-reactor/src/reactor_thread/` から書く。

| ファイル | 候補 1 | 候補 2 |
|---|---|---|
| `window/mod.rs` | 包む関数と矢印にする関数 | 包む関数 |
| `window/settings.rs` | 2 つの選択欄を包む | 同じ |
| `window/text.rs` | 1 つの選択欄を包む | 同じ |
| `window/window_tests.rs` | 包みの試験 | 同じ |
| `crates/tool-bindings/src/areka-reactor.txt` | 3 つの名前 | なし |
| `crates/areka-reactor/src/bindings.rs`（生成物） | 作り直す | なし |

### New Files
- `.kiro/specs/completed/reactor-list-wait-cursor/real-machine-check.md`: 測った結果と採否。採っても採らなくても作る。

### 一時の物（コミットしない）
- `target/cursor-check/`: 測りの道具と生の記録。
- 試しのコード。上の表のファイルの中に書く。

## Components and Interfaces

### 選択欄の包みと矢印（`window/mod.rs`）

候補 1 を採ったときの形を示す。候補 2 は包みに `pointer_cursor` を指定するだけで、`show_arrow` は要らない。

```rust
/// 選択欄の包み。マウスが入ったときにカーソルを矢印にする。
fn arrow_list(list: ComboBox) -> Border {
    Border::new()
        .on_pointer_entered(RoutedCallback::new(|_: PointerEventInfo| {
            show_arrow();
            false
        }))
        .content(list)
}

/// このスレッドのカーソルを矢印にする。
fn show_arrow();
```

`show_arrow` は `LoadCursorW(null, IDC_ARROW)` を読み、`SetCursor` に渡す。生成される `IDC_ARROW` は `PCSTR` なので、`PCWSTR` に変えて渡す。`SetCursor` に空の値を渡すとカーソルが消えるので、読めなければ `SetCursor` を呼ばず、`warn!` を残して戻る。

採ったコードには、WinUI の不具合の番号（microsoft-ui-xaml #8829）を書いたコメントを 1 つ付ける。これが無いと、包みが要らない物に見える。

### 試しのコード

- 候補 1・2 を 1 つの実行ファイルに入れ、環境変数 `AREKA_TRIAL_CURSOR` の `1`・`2` で選ぶ。無ければどれも働かず、包みも作らない。ビルドは 1 回で済む。
- 採否が決まるまでコミットしない。採ったら、環境変数の読みとほかの候補を消してからコミットする。

### 測りの道具（`target/cursor-check/`）

リポジトリに在る次の物を写して使う。

| 物 | 元 | 使い道 |
|---|---|---|
| `lib.ps1` | `.kiro/specs/completed/real-run-parts/samples/reactor-compact-text-lib.ps1` | 窓の一覧、押す前の窓の確かめつきのクリック、Esc |
| `with-banner.ps1`・`desk-banner.ps1` | 同じフォルダ | 帯の予告と表示、手が離れたことの確かめ、`run.ps1` の呼び出し |

`lib.ps1` の初めには、前の作業木の絶対パス（`$Root`）と、一時の物の置き場（`$T14`・`target\t14`）が書いてある。写したら、この作業木のパスと `target\cursor-check` に書き換えてから使う。

`real-run-parts` が先に着地していれば、帯はその部品を使う。

新しく書くのは `run.ps1` だけである。`crates/areka/tests/reactor_real_run/` には足さない。カーソルを続けて読む処理も、選択欄を探す処理もそこには無く、足すと 1 回きりの測りのために試験と束縛が増える。

`run.ps1` は `with-banner.ps1` から `-Step` と `-Window` を受け取る。`-Step` で名指した段について areka を 1 回立て、次をする。

1. `AREKA_REACTOR_TRIAL=settings:0,0` か `readme:0,0` で窓を開く。areka の根・記憶・一時フォルダは `target/cursor-check/` の下に置く。立て方は `completed/reactor-compact-text/real-machine-check.md` の「走らせ方」に従う。
2. UI オートメーションで、名前が `の候補` で終わる欄か `拡大率` の欄を探し、矩形を読む。
3. 別のスレッドで `GetCursorInfo` を約 2 ミリ秒ごとに読む。押す 0.2 秒前に始め、押した後 1.6 秒で終える。時刻・形・カーソルの下の窓のクラスを控える。
4. 奇数回目は、マウスを窓の外から枠を越えて少しずつ動かし、選択欄に入れて押す。偶数回目は選択欄の上に置いたまま押す。
5. UI オートメーションで一覧を閉じ、次の回へ移る。

1 回ごとに、矢印でない形・それが続いた時間・読んだ間隔の最大を 1 行で出す。次のどれかなら、その回を数えず、理由を残してやり直す。

- 読んだ間隔の最大が 5 ミリ秒を超え、矢印でない形が 1 回も読めなかった。矢印でない形が読めた回は、間隔によらず「出た」と数える。
- 押した後、一覧の窓（`Microsoft.UI.Content.PopupWindowSiteBridge`）がカーソルの下に来なかった。
- 対象の窓が前面でなくなった。
- カーソルが隠れていた（`CURSOR_SHOWING` でない）。

数えない回に矢印でない形が出ていたら、その事実も記録に書く。

## 試す順と、やめる条件

どの段でも、プロセスを新しく立てる。窓を開き直した後の回は、前の測りで症状が 1 回も出なかったので使わない。

```mermaid
flowchart TD
    B[元のコードで測る] --> R{矢印でない形が出たか}
    R -- 出ない --> B2[立て直して測る 合わせて3回まで]
    B2 --> R
    R -- 出た --> T[候補を1から順に測る]
    T --> S{表示倍率 10回とも矢印}
    S -- いいえ --> N{次の候補が在るか}
    S -- はい --> Z{拡大率 10回とも矢印}
    Z -- いいえ --> N
    Z -- はい --> C{採る前の確かめが通るか}
    C -- いいえ --> N
    C -- はい --> K[採る]
    N -- 在る --> T
    N -- 無い --> X[コードを戻して記録し完了]
```

1. **元のコード**: 試しのコードを書く前にビルドし、「表示倍率」の候補を 5 回開く。採る前の確かめと比べるため、2 つの選択欄の矩形と操作の結果、数の欄の上のカーソルの形も読む。
   - 0 回なら、その走りは使わず、立て直して測る。3 回立てても 0 回なら、候補を試さずに開発者へ伝える。
2. **候補**: 「表示倍率」の候補を 10 回開く。1 回でも矢印でない形が出たら、その場で打ち切って次の候補へ移る。10 回とも矢印なら「拡大率」を 10 回開く。こちらも 1 回でも出たら次へ移る。候補の測りは、元のコードで症状が出た走りに続けて行う。
3. **採る前の確かめ**: 両方が 10 回とも矢印だった候補で、次を 1 回ずつ確かめる。どれかを満たさなければ採らず、次の候補へ移る。

| 確かめ | 通る条件 |
|---|---|
| 「表示倍率」の候補と「拡大率」の矩形 | 元のコードと同じ |
| 同じ 2 つの選択欄を、マウスとキーで開く・選ぶ・Esc で閉じる | 結果が元のコードと同じ |
| マウスを選択欄から設定の窓の数の欄へ動かす | 元のコードと同じ形になる |

ゴーストを選ぶ欄は、同じ関数で包むが測らない。測っていないことを `real-machine-check.md` に書く。

4. **どれも効かなかったとき**: `crates/` の差を、この spec の実装を始めたコミットとの間で 0 行にする。候補ごとの回数と、矢印でない形が出た回数を `real-machine-check.md` に書き、spec を完了にする。別の工夫は探さない。

### 走らせ方
- 走りごとに排他テストの机を取り、終わったら返す（`doc/impl-watch.md`）。机のコマンドは主の会話だけが呼ぶ。ビルドは机を取る前に済ませる。
- マウスかキーを送る走りは、必ず `with-banner.ps1` を通す。帯は最長 400 秒なので、1 本をそれより短くする。10 回開く段は、起動を含めて約 1 分の見込みである。
- 止めてよいプロセスは、道具が立てた areka と帯だけである。
- 走りの記録には、コードのコミット、試した候補、読み込まれた Windows App Runtime の版、各回の行を残す。

## Requirements Traceability

| 要件 | 満たす所 |
|---|---|
| 1.1 | 「試す順」の 1 |
| 1.2 | 「試す順」の 2 |
| 1.3 | `run.ps1` の 3 と、間隔が 5 ミリ秒を超えた回を数えない決まり |
| 1.4 | 「試す順」の 1 の、立て直し |
| 1.5 | 「試す順」の 4 と `real-machine-check.md` |
| 1.6 | 「走らせ方」 |
| 2.1 | 採った候補の `window/mod.rs` の関数。「試す順」の 2 |
| 2.2 | 3 つの選択欄の包み |
| 2.3 | 「包みが選択欄を変えない理由」と、矩形・操作の確かめ |
| 2.4 | 「選択欄の外のカーソル」と、数の欄の確かめ |

## Error Handling

- 矢印を読めないときは `warn!` を 1 件残し、カーソルを変えない。窓の動きは続ける。
- `pointer_cursor` の失敗は上流が扱う。areka には届かない。

## Testing Strategy

カーソルの見え方は自動の試験では確かめられないので、上の実機の確かめで決める。採ったときだけ、次を足して確かめる。

- `window_tests.rs`: `arrow_list` の中身に、`ComboBox` と、`PointerEntered`（候補 1）か `PointerCursor`（候補 2）が在る。
- 候補 1: `cargo run -p tool-bindings -- areka-reactor` で束縛を作り直し、`cargo run -p tool-bindings -- --check` を通す。
- `cargo test -p areka-reactor` を通す。

どれも採らなかったときは、`crates/` の差が 0 行であることの確かめで足りる。

## 作業の分け方の目安

1. 測りの道具を作り、元のコードで測る。
2. 試しのコードを書き、候補を順に測って採否を決める。
3. 採った形に整えて試験を足す。採らなければコードを戻す。どちらでも記録を書く。

順に進める。並べられる作業は無い。
