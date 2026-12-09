# Requirements Document

## Project Description (Input)

- **困っている人**: ゴーストの利用者。自動の色の管理（ACM）が入った SDR の画面では、OS の Advanced Color の情報が「入っている」を返しうる。wintf はそれを「HDR」と読み、描画面の白の倍率を「SDR の白の明るさ ÷ 80」にしてしまう疑いがある。SDR の白の明るさが 80 nit でない値を返す機械では、ゴーストの絵の明るさが変わって見える。
- **今の状態**: `crates/wintf/src/com/display_config.rs` の `read` が、表示の構成の API の Advanced Color の情報（第 1 版・`DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO`）のビット欄のビット 1（advancedColorEnabled）をそのまま `MonitorOutput.hdr` にしている。advancedColorEnabled は ACM（WCG）でも立つことがあり、HDR かどうかの印としては曖昧。Windows 11 24H2 からは、Advanced Color の情報の第 2 版（`DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2`）の色の出し方（`activeColorMode`＝SDR・WCG・HDR）で、画面がいま HDR で出しているかを分けて読める。`windows-rs-migration` の着地で、表示の構成の API は wintf の非公開の束縛 `crates/wintf/src/bindings_display_config.rs`（指示書 `crates/tool-bindings/src/wintf.display_config.txt`）から呼ぶ形になり、束縛の元の型の情報には第 2 版の構造体・型の番号・色の出し方の値が在る。開発の機械（Windows 11 build 26300）には ACM の入った SDR の画面が無い（内蔵の OLED は HDR を入り切りでき、外の 17MT70 は HDR も ACM も無い）。
- **変えたいこと**: 画面がいま HDR で出しているときだけ白の倍率を SDR の白の明るさに合わせ、ACM の SDR（WCG）とふつうの SDR では 1.0 にする。第 2 版の口の無い OS では今の読み（advancedColorEnabled）に倒す。第 2 版の定義は束縛の指示書に名を足して作り直した物を使い、手書きの定義は置かない。決め方は決定論のテストで分かれ道を固定する。ACM の SDR の画面の実機の確かめは、その画面を持つ人のための手順として残す。

（出どころ: `.kiro/specs/hdr-active-color-mode/brief.md`。最新の測りは同 brief の「2026-12-09 棚卸54の再測定」の節と「申し送り（windows-rs-migration より）」の節で、それより前の節の「自分の側に定義する」「`windows` 0.62.2 に定義が無い」「`windows-rs-migration` と同じウェーブに並べない」はこの 2 節が置き換える。）

## Introduction

本仕様は、wintf が画面の出口の明るさを読むときの「この画面は HDR か」の判定を、OS が返す「いまの色の出し方」で決める形に直す。白の倍率の式そのもの（HDR なら SDR の白の明るさ ÷ 80、HDR でなければ 1.0）は変えず、式に渡す「HDR か」の読みだけを正す。

受益者はゴーストの利用者であり、この仕様での「目に見える成果」は次のとおり。

- ACM の入った SDR の画面で、ゴーストの白が ACM を切ったときと同じ明るさで出る（白の倍率が 1.0 になる）。
- HDR を入れた画面では、今までどおりゴーストの白が Windows の SDR の白の明るさで出る。
- 第 2 版の口の無い古い Windows では、今と同じ見え方のまま動く。

白の倍率は合成の色空間（`u8`・`f16`）に関係なく描画面へ写す 1 回で掛かる（`color_effects.rs` の `present_image` が両方の枝の後で白の明るさの合わせを掛ける＝research.md §3.4）ので、この直しは両方の合成の色空間のゴーストに同じように効く（brief の Problem は `f16` のゴーストだけを挙げているが、読みは画面ごとで、合成の色空間で分かれない）。

本文の語:

- 「Advanced Color の情報（第 1 版）」: 表示の構成の API が返す、今 wintf が読んでいる Advanced Color の情報。ビット欄の「入っている」（ビット 1）を持つ。
- 「Advanced Color の情報（第 2 版）」: Windows 11 24H2 から表示の構成の API が返す、色の出し方を含む Advanced Color の情報。
- 「色の出し方」: 第 2 版が返す、画面がいま出している形。SDR（ふつうの SDR）・WCG（ACM の入った SDR などの広い色域の SDR）・HDR の 3 つの値を持つ。
- 「白の倍率」: 描画面へ写す 1 回で掛ける倍率。HDR の画面では SDR の白の明るさ ÷ 80、HDR でない画面では 1.0。
- 「SDR の白の明るさ」: Windows が SDR の内容の白に使う明るさ（nit）。
- 「倒す」: 第 2 版を OS が断ったときに、第 1 版の読みで代わりに決めること。

## Boundary Context

- **In scope**:
  - 画面の出口の明るさの読みの中で、「HDR か」を第 2 版の色の出し方で決めること（Requirement 1）。
  - 第 2 版を OS が断ったときに第 1 版の「入っている」へ倒すことと、その記録（Requirement 2）。
  - 第 2 版の定義を束縛の指示書に名を足して作り直すこと（Requirement 4）。
  - 判定の分かれ道を固定する決定論のテスト（Requirement 5）。
  - ACM の入った SDR の画面の実機の確かめの手順を残すこと（Requirement 6）。
- **Out of scope**:
  - 白の倍率の式（HDR なら SDR の白の明るさ ÷ 80・HDR でなければ 1.0）と、その呼び手（白の倍率を窓に置く所）。
  - 画面を読み直すきっかけ（Advanced Color の変わりの知らせ・画面の構成の変わりの知らせ）。
  - 合成の色空間と素材の色空間の決まり（完了 `compose-f16-precision` の決め）・`u8` の道の描き方。
  - HDR の内容（1.0 を超える明るさの絵）を描くこと・トーンマップ・広い色域の色の扱い。
  - WCG（ACM の SDR）の画面で、ACM の色の管理に合わせて色を直すこと（この仕様は白の倍率を 1.0 にするだけ）。
  - 第 2 版の無い Windows（22H2／23H2）で ACM を入れた SDR の画面の読みを直すこと（Requirement 2.5 の既知の限界）。
- **同じウェーブとの約束（ファイルの境界）**: この仕様が触るのは `crates/tool-bindings/src/wintf.display_config.txt`・`crates/wintf/src/bindings_display_config.rs`（作り直す生成物）・`crates/wintf/src/com/display_config.rs`・`crates/wintf/src/com/display_config_tests.rs` だけ。新しいファイルと依存のクレートの増減は無く、どの `Cargo.toml`・`Cargo.lock` にも触らない。
- **Adjacent expectations**:
  - 白の倍率を窓に置く所（`systems/surface_tone.rs`）は、読みが返す「HDR か」と SDR の白の明るさをそのまま白の倍率の式に渡し、読みが失敗したら白の倍率 1.0 で描いて警告を残す（今のまま）。この仕様はその振る舞いに頼り、そこを変えない。
  - 画面の読み直しは、今の知らせのきっかけで起きる（今のまま）。この仕様は、読み直したときの判定だけを正す。

## Requirements

### Requirement 1: 画面がいま HDR で出しているかの判定

**Objective:** As a ゴーストの利用者, I want 画面がいま本当に HDR で出しているときだけゴーストの白が SDR の白の明るさに合わせられること, so that ACM の入った SDR の画面でゴーストの絵の明るさが変わって見えない

#### Acceptance Criteria

1. When wintf が画面の出口の明るさを読み、OS が Advanced Color の情報（第 2 版）を返したとき、色の出し方が HDR なら, the wintf shall その画面を「HDR である」と読む。
2. When wintf が画面の出口の明るさを読み、OS が Advanced Color の情報（第 2 版）を返したとき、色の出し方が WCG なら, the wintf shall その画面を「HDR でない」と読む（その画面の窓の白の倍率は 1.0 になる）。
3. When wintf が画面の出口の明るさを読み、OS が Advanced Color の情報（第 2 版）を返したとき、色の出し方が SDR なら, the wintf shall その画面を「HDR でない」と読む。
4. If 第 2 版が返した色の出し方が SDR・WCG・HDR のどれでもない値なら, the wintf shall その画面を「HDR でない」と読み、第 1 版へは倒さない（白の倍率は 1.0 になる）。
5. While OS が Advanced Color の情報（第 2 版）を返している, the wintf shall 第 1 版の「入っている」（ビット 1）を「HDR か」の判定に使わない（第 1 版の「入っている」が立っていても、色の出し方が WCG なら「HDR でない」と読む）。

### Requirement 2: 第 2 版の口の無い OS への倒し方

**Objective:** As a 古い Windows を使うゴーストの利用者, I want 第 2 版の口が無くても今と同じ見え方のまま動くこと, so that この直しで古い OS の表示が壊れない

#### Acceptance Criteria

1. If OS が Advanced Color の情報（第 2 版）の問い合わせを断ったなら（返り値の種類を問わず、成功以外のすべて）, the wintf shall 今と同じく Advanced Color の情報（第 1 版）の「入っている」（ビット 1）が立っているかで「HDR か」を読む。OS の build 番号で先に分けることはしない。
2. If 第 2 版を断られて倒した先の第 1 版の問い合わせも失敗したなら, the wintf shall 今と同じく読みの失敗を返す（白の倍率を窓に置く所は今のまま白の倍率 1.0 で描き、警告を残す）。
3. When wintf がプロセスの中で初めて第 1 版へ倒したとき, the wintf shall 倒したことと、第 2 版の問い合わせが返した値（返り値の番号）を info の段の記録に 1 回だけ残し、2 回目からは記録を出さない（古い OS では読み直しのたびに倒すのがふつうの道なので warn にしない。`com/display_info.rs` の古い OS への倒しの記録と同じ形）。
4. The wintf shall 第 2 版で読んだか第 1 版へ倒したかで、SDR の白の明るさの読み方を変えない。
5. Where 倒した先の第 1 版で読む, the wintf shall 第 1 版のビット 1 だけで「HDR か」を決め、ほかのビット（`wideColorEnforced` ほか）を判定に足さない。このため、第 2 版の無い Windows 11 22H2／23H2 で ACM を入れた SDR の画面は今と同じく「HDR である」と読まれる（直らない）ことを既知の限界とする（22H2／23H2 は Microsoft のサービス期間が終わっている。ビット 2 の意味は公式の文書で確かめられない）。

### Requirement 3: 変えない振る舞い

**Objective:** As a wintf を使う側（白の倍率を窓に置く所）, I want 画面の読みの返す形と失敗の仕方が今のままであること, so that 呼び手を直さずに判定の直しだけが効く

#### Acceptance Criteria

1. The wintf shall 画面の出口の明るさの読みが返す値の形（「HDR か」と SDR の白の明るさ〔nit〕の 2 つ）を変えない。
2. The wintf shall SDR の白の明るさを今と同じ換算（OS の値 1000 を 80 nit とする）で返す。
3. If 読む画面に合う有効な表示の経路が無いなら, the wintf shall 今と同じく「見つからない」の失敗を返す。
4. When 利用者が画面の HDR や ACM を入り切りし、今の知らせのきっかけで画面が読み直されたとき, the wintf shall 読み直したその時点の色の出し方で「HDR か」を決め直す。
5. The wintf shall 「HDR か」の判定を、窓のゴーストの合成の色空間（`u8`・`f16`）で分けない。

### Requirement 4: 第 2 版の定義の取り込み

**Objective:** As a areka の開発者, I want 第 2 版の構造体と型の番号と色の出し方の値を束縛の作り直しで得ること, so that 手書きの定義を持たずに OS の定義とずれない

#### Acceptance Criteria

1. The wintf shall Advanced Color の情報（第 2 版）の構造体・問い合わせの型の番号・色の出し方の値を、表示の構成の束縛の指示書に名を足して作り直した生成物から使い、手書きの定義や外部の関数の宣言を置かない。
2. When 束縛の生成の道具を表示の構成の指示書で走らせ直したとき, the 束縛の生成物 shall 作業木に置いた生成物とバイトで同じになる。
3. The 本仕様の変更 shall どの `Cargo.toml`・`Cargo.lock` にも触らず、依存のクレートを増やしも減らしもしない。

### Requirement 5: 判定の決定論のテスト

**Objective:** As a areka の開発者, I want 「HDR か」の判定の分かれ道がすべて OS や画面に頼らない試験で固定されていること, so that ACM の画面の無い機械でも判定の正しさを確かめ続けられる

#### Acceptance Criteria

1. The wintf の試験 shall 「HDR か」の判定を、OS を呼ばずに、次の分かれ道ごとに固定する: 第 2 版の色の出し方が HDR／WCG／SDR／未知の値、第 2 版を断られて第 1 版のビット 1 が立つ／立たない。
2. The wintf の試験 shall 第 2 版の色の出し方が WCG で第 1 版の「入っている」が立っている組（ACM の SDR の画面で起きうる組）を「HDR でない」と読むことを固定する。
3. The wintf の試験 shall 今ある実機の試験（主画面の SDR の白の明るさが正の有限の値で読める・無効な画面は失敗になる）を、第 2 版の読みを足した後も通す。
4. When 本仕様の変更を入れた後に wintf の試験をすべて回したとき, the wintf の試験 shall 変更の前と同じく全部通る。

### Requirement 6: ACM の SDR の画面の実機の確かめの手順

**Objective:** As a ACM の入った SDR の画面を持つ人, I want 実機で直しを確かめる手順が残っていること, so that 開発の機械に無い画面でも後から直しが効いていることを確かめられる

#### Acceptance Criteria

1. The 本仕様 shall ACM の入った SDR の画面での実機の確かめを、準備（ACM を入れる・`f16` のゴーストと `u8` のゴーストを用意する・wintf の debug の記録を開ける）・操作（ゴーストをその画面に出す・ACM を入り切りする）・見る所（白の倍率を読み直したときの記録の行の「HDR か」と白の倍率）・期待（ACM を入れても「HDR でない」・白の倍率 1.0・ゴーストの白の明るさが ACM を切ったときと同じに見える）の形の手順として spec の文書（`.kiro/specs/hdr-active-color-mode/research.md`）に残す。`doc/` には置かない。
2. Where 手順を回す機械に HDR を入り切りできる画面がある, the 手順 shall HDR を入れたときに「HDR である」・白の倍率が SDR の白の明るさ ÷ 80、切ったときに「HDR でない」・白の倍率 1.0 になることを確かめる任意の段を含み、SDR の白の明るさが 80 nit の画面では HDR を入れても白の倍率が 1.0 のままで「HDR か」の欄しか違いが見えないことを書き添える。実装の中で開発者に HDR の入り切りを頼むことはしない（HDR を入れたときの第 2 版の値は research.md §3.3 で測り済み）。
3. The 本仕様 shall ACM の入った SDR の画面での実機の確かめが済んでいないことを、本仕様の完了の妨げにしない（開発の機械にその画面が無いので、確かめは束縛の作り直しと決定論のテストで行い、実機は手順を回した人が結果を残す）。
