# Brief: desktop-change-events

> 2026-12-22 `/kiro-discovery` で起票。SSP で動いている「悪役令嬢クローディア」（検体 `claudia`）が使うイベントとタグを areka と突き合わせ、担当の無いものから選んだ 6 本の 5 本目。開発者が 6 本の起票を承認した。

## Problem

- **利用者**: USB の機器を挿しても、壁紙を替えても、モニタの構成を変えても、areka のゴーストは何も言わない。
- **ゴーストの作者**: クローディアの辞書は、この 3 つの場面にそれぞれ台詞を用意している。areka では一度も呼ばれない。

## Current State

起票のときの実測（main `bd05caa76`）:

- 下の 5 つのイベントは `crates/` に 0 件。
- 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` では、`OnDisplayChange`・`OnDisplayChangeEx`・`OnDeviceArrival`・`OnDeviceRemove` が `absent`・担当なし・優先度 C2。`OnDesktopWallpaperChange` は SSP 2.8.86 で増えた項目で、2026-08-24 の正典の写しに無く、台帳に行が無い。
- `os-state-events` は、機器の抜き差し・壁紙・`OnDisplayChange` を範囲外と明記している。
- roadmap の「覚え書き」は、`OnDisplayChange`・`OnDisplayChangeEx` を「使う者が現れたら起票する」としていた（この brief ができたので消した）。台本「席替え」は、モニタの範囲とタスクバーの位置を知るために任意で使う。クローディアのほか、手元の SSP の 31 体のうち `Karen`・`Yada-Yada-Yada`・`dot_sakura`・`emily4`・`ponyaduma` の辞書も `OnDisplayChange` に触れている。`OnDeviceArrival` は `ponyaduma` の辞書にもある。
- 土台になるもの:
  - 窓の手続き `crates/wintf/src/ecs/window_proc/{mod,lifecycle}.rs` に、`WM_DISPLAYCHANGE` と `WM_SETTINGCHANGE` の腕がある。`WM_DEVICECHANGE` は 0 件。
  - モニタの一覧・作業領域・タスクバーを避けた範囲は、配置の計算のためにすでに読んでいる。

正典（ukadoc を 2026-12-22 に引いた・要旨。頁は https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html ）:

| イベント | 送り方と Reference |
|---|---|
| `OnDisplayChange` | 主モニタの解像度か色深度が変わった。起動のときは NOTIFY、ほかは GET。Reference0＝色深度・1＝幅・2＝高さ |
| `OnDisplayChangeEx` | 複数のモニタに対応。起動のときは NOTIFY、ほかは GET。Reference0＝`init`／`update`・1 以降＝モニタごとに「左,上,右,下,ビット深度,主モニタか,タスクバーの位置,区切りの座標」 |
| `OnDeviceArrival`・`OnDeviceRemove` | 機器の検出と取り外し。Reference ごとに「タイプ・名前・製造者名・デバイスファイル名」をバイト値 1 で区切る |
| `OnDesktopWallpaperChange` | 壁紙が変わった。起動のときは NOTIFY、ほかは GET。スライドショーとスポットライトが理由なら、起動の後も NOTIFY。Reference0＝`init`／`update`・1＝理由（`user`・`slideshow`・`spotlight`・`theme`・`self`・`unknown`）・2＝今の画像のパス・3＝直前のパス・4＝表示の仕方・5＝背景色・6 以降＝モニタごとの情報 |

## Desired Outcome

- 上の 5 つのイベントが、起きたときに、起きているゴーストの SHIORI へ正典の Reference で 1 回ずつ届く。1 回の操作で OS の知らせが重なっても、同じ内容は 1 回にまとまる。
- 返った台本が、ふつうの返事と同じに再生される。
- 値を取れない項目は、正典の決まり（空・`unknown`）で埋まり、記録が残る。

## Approach

提案（未決）:

- `os-state-events` が作る「OS の知らせを値に直して 1 か所へ渡し、起きているゴースト全部へ配る」道に、知らせの種類を足す。
- 前の値を覚えておき、変わったときだけ送る。比べ方は純粋な関数にして、偽の値でテストする。
- 壁紙の値は OS の壁紙の COM（`IDesktopWallpaper`）で読む。

採らなかった分け方: `os-state-events` に足す。あちらは 14 のイベントで 14〜20 タスクの見込みがあり、足すと上限の 30 タスクに近づく。

## Scope

- **In**: 上の 5 つのイベント・機器の知らせの登録と解除・起動のときの NOTIFY・許可の表の行・台帳の 4 行と `doc/compat-architecture.md` §8 の行・決定論のテスト・実機の確かめ。
- **Out**: `OnDisplayHandover`・`OnDarkTheme`・`OnWindowModeChange`。`OnWallpaperChange` と `\![set,wallpaper]`（areka が壁紙を替える機能）。モニタの照会のプロパティ（`system-property-values`）。

## Boundary Candidates

- OS の知らせを受けて値に直す所（wintf と結線）。
- 値を読む所（モニタ・機器・壁紙）。
- 変化の判定とイベントの組み立て。

## Out of Boundary

- モニタの構成が変わったときのキャラクターの置き直しは変えない。

## Upstream / Downstream

- **Upstream**: `os-state-events`（配る道を作る）。そのさらに前に `minute-hour-events`（`events.rs` の行数を減らす）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `ukadoc-catalog-refresh`（`OnDesktopWallpaperChange` の台帳の行は、写しの更新の後に足せる）。`surface-restore-event`・`now-playing-events`・`key-press-event` など `ALLOWED_EVENT_IDS` に行を足す spec とは同じウェーブに置かない。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M（10〜14 タスク）。要件定義は Opus。
- Win32 と COM の定義は `crates/tool-bindings` の一覧から作る。
- Rust のファイルは 1,000 行まで。

## 要件の段で決めること（議題の候補）

1. 知らせる機器の範囲。1 つの機器を挿すと OS の知らせが何回も来る。SSP がどの種類の機器を、何回に分けて送るかを測って決める。
2. 壁紙が変わった理由の見分け方。OS は理由を知らせない。見分けられない分は `unknown` にするか、手がかりから推し量るか。クローディアは `user` と `theme` のときだけ話す。
3. 壁紙の画像のパスは利用者のフォルダ名を含む。正典どおりに渡すか。推奨は渡す（SHIORI の DLL は同じ値をすでに読める）。
4. モニタの拡大率だけが変わったときに、`OnDisplayChangeEx` を送るか。
5. `OnDisplayChange` と `OnDisplayChangeEx` を送る順と、両方が台本を返したときの扱い。

## 申し送り（`raise-on-talk` より）

- **変わった事実**: `App` の `mark_display_change` の印は、`WM_DISPLAYCHANGE` のほかに、タスクバーの変化で届く `WM_SETTINGCHANGE`（`wParam` が `SPI_SETWORKAREA`）でも立つ。記録の `[App] Display configuration changed` も、その両方で出る。World の借用中に届いた分は控えて、次の刻みで立てる。
- **見直しが要る論点**: この印を `OnDisplayChange` のきっかけに使うと、タスクバーを自動で隠しただけでも送ることになる。モニタの構成の変化と作業領域の変化を、何で見分けるか。
- **参照先**: `.kiro/specs/completed/raise-on-talk/design.md` の「覆っている」の説明、`crates/wintf/src/ecs/window_proc/lifecycle.rs` の `WM_SETTINGCHANGE`。
