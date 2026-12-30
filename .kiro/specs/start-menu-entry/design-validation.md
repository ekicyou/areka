# 設計の検証: start-menu-entry

- 見た日: 2026-12-30（`2d64264`。コードは設計が数を測った `bab5b2f` から変わっていない）
- 見たもの: `requirements.md`・`design.md`・`research.md`・`brief.md`、steering、`crates/`、`dist/`、`book/src/`、`doc/settings-map.md`、`crate-tangle-interface` の設計
- 進め方: 質問なしの見直し。直しは書き込まず、ここに挙げるだけにした。
- 確かめていないこと: Linux で見たので、Windows でのビルド・テスト・実機の確かめはしていない。設計が「写しの中で通した」と書く束縛の作り直しと型検査も、やり直していない。

## 判定

**GO（下の指摘 2 件を `design.md` に反映してからタスクへ進む）**

要件 40 件のすべてに、受け持つ部品がある。コードについての記述は、下の「小さな直し」に挙げたものを除いて実物と合っていた。指摘は、テストの足し忘れと、実機で測る項目の抜けである。どちらも、部品の分け方・状態の種類・動作の表を変えずに直せる。

## まとめ

ショートカットを扱う部品とメニューの枠を分け、選ばれたときの動作を 1 つの表にまとめた設計で、今ある枠の作り方に合っている。直す既存のテストの一覧に、漏れは見つからなかった。弱いのは、`fn main` が資源を据えることを守るテストが無い点と、つながらない共有を指すショートカットでメニューが止まる時間を測らない点である。

## 重要な指摘（2 件）

### 1. `start_menu::install` の呼び出しを守るテストが無い

- **中身**: 設計では、資源 `StartMenuLink` を据えるのは `fn main` だけで、据えなければ項目は選べない。足すテストが固定するのは、登記の引数 `is_msix()` だけである。次の 2 つはテストで守られない。
  - `fn main` が、最初のゴーストより前に `start_menu::install` を 1 回呼ぶこと。
  - `fn main` のほかに呼び手がいないこと。
- **影響**: 呼び出しが落ちると、「スタートメニューに登録」はいつも薄い色のままになり、`start_menu_unavailable` も残らない。決定論テストは資源を自分で据えるので、全部通る。逆に、テストの土台が `install` を呼ぶようになると、本物のスタートメニューを読み書きできてしまい、要件 7.1 に反する。`crate-tangle-interface` が先に着地して起動の結線が動くので、写し漏れも起きやすい。
- **根拠**: `main_package_order_tests.rs` は、同じ形の `package::install(` と `os_notification::install(` について、回数と順番を固定している。`readonly_body_tests.rs` は、`readonly::engage` の呼び手を `src` 全体で数えている。
- **直し方の案**: `main_package_order_tests.rs` に、`start_menu::install(` が 1 回だけ在り、`= boot_first_ghost(` より前に在ることを確かめるテストを足す。呼び手が `main.rs` だけであることは、`readonly_body_tests.rs` の走査と同じ形で確かめる。
- **要件**: 1.1・2.1・5.2・7.1
- **設計の場所**: 「既存のテスト」、「着手前に測り直す所」の「資源を据える場所」

### 2. つながらない共有を指すショートカットで、メニューが止まる時間を測らない

- **中身**: 設計は `on_sta` の待ちに上限を付けず、「Windows がその待ちを打ち切る」を【未確認】とする。ところが「確かめていない Windows の動き」の 4 が測るのは、登録の有無による差だけで、つながらない共有の場合が無い。
- **影響**: 前に NAS などの共有から areka を使って登録し、今は別の場所の areka を使っている利用者で起きうる。共有につながらないと、右クリックのたびに UI スレッドが待ち、出ているゴーストが全部止まる。何秒かは【未確認】。チェックを付けるだけの読みが、メニュー全体を使えなくする。
- **根拠**: `trigger.rs` の `ask` は、メニューを出す前に供給関数を UI スレッドで呼ぶ。`areka_user_data` の `within.rs` は、指す先に `canonicalize` を呼び、失敗すると親のフォルダを順に試す。1 回の比べで、つながらない場所へ何度も問い合わせることがある。
- **直し方の案**: 表に行を 1 つ足す。
  - 確かめること: 届かない共有（例: `\\192.0.2.1\x\areka.exe`）を指す `areka.lnk` で、`state` が戻るまでの時間。1〜4 と同じく、束縛の次のタスクで測る。
  - 違ったら直す所: 許せる長さを超えたら、`classify` の比べを `is_same_or_below` から、大文字と小文字を区別しない綴りの比べへ替える。`GetPath` の後はファイルに触れなくなる。代わりに、短い名前や別の綴りで指すショートカットは「別の場所の `areka.exe`」になり、選ぶと書き替わる。`save` の読み直しも同じ比べを使うので、短い名前で起動したときに登録が失敗しないかも見る。
  - 許せる長さは、未解決の論点 1 と一緒に設計の議論で決める。
- **要件**: 1.6・5.3・5.5
- **設計の場所**: 「スレッドと COM の失敗」、「確かめていない Windows の動き」の 4、「未解決の論点」の 1

## 良い所

1. **利用者のショートカットを守る作りになっている。** 選ばれた時点で状態を読み直し、見せたチェックと合わせて 1 つの表で動作を決める。開いてから選ぶまでに外で変わった場合も、要件 3.2・3.3・4.3 のとおりになる。書き替えは別の名前に保存して読み直してから付け替えるので、途中で失敗しても元が残る。
2. **テストが本物のスタートメニューに触れない差し込み口を選んでいる。** `shell_balloon_switch_session_tests.rs` が本物の結線で写しを取ることを見つけ、場所を登記の引数でなく World の資源に置いた。資源が無ければ何も読まない。

## 確かめた点

| 設計の記述 | 結果 |
|---|---|
| `Frame::ALL` 17・`FRAME_CAPTIONS` 17 行・`FULL_OUTLINE` 31 行・行と区切り線 `(14, 4)`・項目 18・案内 19 | 合っている。直した後の 18・18・32・`(15, 4)`・19・20 も合う |
| `icons_tests.rs` の 21（`FIXED` と 2 か所）と 14、`menu_look.rs` の 14 | 合っている |
| 登記の一覧（`ghost_session_restart_tests.rs` 2 か所・`ghost_session_switch_tests.rs` 1 か所） | 合っている。`registered_frames` のほかの使い手は、枠の追加で壊れない |
| 一覧に無くて壊れるテスト | 見つからなかった。`win32_tests.rs`・`tray_open_tests.rs` は `full_snapshot` を使い回す |
| 決定論テストが本物のスタートメニューに触れるか | 設計のとおりなら触れない。`programs_dir` のテストは場所を尋ねるだけ。守り方は指摘 1 |
| 実機のテストが項目を誤って押すか | 押さない。`reactor_menu_real_run.rs` は並びを読んで矢印の回数を決め、`menu_look.rs` は名前を確かめてから押す |
| `exe_location`・`is_msix`・`readonly::of`・`is_same_or_below`・`TempPath::under_target`・`From<Error> for std::io::Error` | 在り、設計の使い方と型が合う |
| panic を `join` で受ける | 配布のビルドも `panic = 'unwind'` なので成り立つ |
| 選べない項目のチェック（5.1） | WinUI3 も Win32 も、選べるかどうかと別にチェックを描く |
| 図形の文字列 | `M`・`L`・`C`・`z` だけで、座標は 0.5〜15.67。`icons_tests.rs` の決まりに合う |

## 小さな直し

1. **`mod start_menu_frame;` は `pub(crate) mod` にする。** 非公開のままだと、`main.rs` から `menu::start_menu_frame::register` を呼べず、ビルドが通らない。
2. **スタートメニューに出ないときの直し方を表に足す。** `research.md` 10.3 は、出るのが遅いときに `SHChangeNotify` を考えると書くが、`design.md` の「確かめていない Windows の動き」に無い。名前の付け替えだけで出るかは【未確認】で、要件 2.2 に関わる。
3. **登記の字面を見るテストの対象を、着地の後に合わせる。** `crate-tangle-interface` の着地で枠の登記が `menu/` の受け手へ移ると、`main.rs` を読むテストは赤になる。「着手前に測り直す所」に、読むファイルも替えると足す。
4. **Goals の「実機のテスト（`menu_look.rs`）」を直す。** 本物の areka でメニューを開く実機のテストは、ほかに `reactor_menu_real_run.rs`・`ghost_call_real_run.rs`・`reactor_real_run/` の `tooltip.rs`・`tooltip_hover.rs`・`tray_actions.rs` がある。どれも読むだけ。
5. **`menu_look.rs` を回す条件を書く。** このテストは「交代モード」のほかの行にチェックが無いことを見る。テストと同じ `areka.exe` を登録したままだと落ちるので、要件 7.4 の確かめの後は登録を外してから回す。
6. **名前と説明に残る「17」も直す。** `all_is_the_seventeen_frames_and_matches_slot_indices`・`frame_captions_table_is_the_seventeen_rows` と、`layout_tests.rs` の説明 2 か所。リソース名を持たない枠を挙げる `captions.rs` と `captions_tests.rs` の説明にも、新しい枠を足す。
7. **`structure.md` の直す所を足す。** 本体の Dependencies で `areka-user-data` を `[dev-dependencies]` の側から移し、`areka-user-data` の節の使い手に `start_menu.rs` を足す。
8. **`doc/settings-map.md` の ⑴ は、数だけでなく項目の名前の列にも足す。** 今の 21 項目の名前が並んでいる。
