# 記録: idle-talk-growth-followup

## 1. 走りの一覧

| 名前 | 実行体（sha256・commit） | 窓 | 窓の中のトーク | 失った buffer／event | 結果の行 |
|---|---|---|---|---|---|
| `heap-base` | `exe-base`（`d7cc8c60…`・`1387c3da`） | 記録の始め 01:53:40.665Z（tracestats）〜止めの頼み 01:58:52.409Z（起こし 01:53:45.289Z・起動 01:48:21.097Z から止めの頼みまで 10.5 分） | 31 回（01:53:47〜01:58:47 の `steady_talk`。間隔 10 秒の検体の写し） | 0／0 | `TALK-RIG RESULT code=1 name=heap-base mode=stack reason=heap_map_failed heap_map_code=1`（読みの入口の関数名の定数が未着地で止まった。ETL は残した。`HEAP-MAP RESULT` は 7.1 で足す） |

- `heap-base` の補い: 1 本目の起こしは検体（`target\nar-samples\manual\emo2`）が無く `code=3` で走らずに止まった（`cargo run -p sample-ghost-kit --bin nar-sample-path -- emo2` で作って起こし直した）。`trace_stop_utc` 02:05:28.642Z は仲介役の止めと ETL の合わせ（merge）の終わりの時刻で、記録の出来事は止めの頼みの直後で終わる。走りの終わりの読みは `SCANNED lines=134481721 sec=1729.4 cpu_sec=973.5` まで進んだ。

実行体の組:
- `exe-base`（`target\perf\talk-rig\exe-base\`）: 組んだ commit `1387c3dabb2254f66b159f62724a5e427ac9d5ed`（今の main `c742bb6ff` を含む枝の先頭。製品のコードは main と同じ）。作業木の根で `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` を環境変数だけで与え、`cargo build -p areka --release` と `cargo build -p areka-shiori-host --release --target i686-pc-windows-msvc`。`Cargo.toml`・`Cargo.lock` は変えていない。
  - `areka.exe` `d7cc8c60662eb687d7a0781d850f3341e387a50934ad154e588d6f644558f508`
  - `areka.pdb` `a3ad21c775485fd15b59c44940af9b693ba98fbb0f997a924da8fa739f8f28a6`
  - `areka-shiori-host.x86.exe` `447168d547283a37733c0209d433689cef785be85c0193d842831051edaf640d`

## 2. 読みの速さ

基準の記録 `heap-base`（`on\heap.etl`、dumper の行 134,481,721 行）で測った。目標は `read_sec` ≤ 300 秒。

| 測り | 中身 | 秒 |
|---|---|---|
| ⑴ | 記号の控えを空の `target\perf\symcache-cold` にして `xperf -i heap.etl -symbols -quiet -a dumper` を捨て先へ | 1928 |
| ⑵ | 同じく `-symbols` なしの dumper を捨て先へ | 1467 |
| ⑶ | 今の読み（入口＋核、記号つき）。`HEAP-MAP SCANNED lines=134481721 sec=1729.4 cpu_sec=973.5` | 1729 |

- ⑶ の測り直し（直した読み・`--run-dir` つき・出力先 `on\heap-map-sym1`）: `HEAP-MAP SCANNED lines=134481721 sec=1760.0 lines_per_sec=76411 cpu_sec=1034.8`、`read_sec=1865.0`。裁定により分かれ道 S・P は当てない（5.2・5.3 は実施せず、5.4 は閉じる）。後の記録（窓 2 分・間隔 6 秒）の読みの秒は `heap-final` で測って書く。
- ⑵ が 300 秒以上なので、分かれ道 S も P も当てずに開発者の裁定を仰いだ（2026-12-11）。記号を外しても dumper の流しだけで 1467 秒あり、入口の解きを軽くする P も記号を後から解く S も、この床より速くはならない。
- 記号なしの dumper の `Stack` の行の形（分かれ道 S の読み方の前提）:
  `Stack, TimeStamp, ThreadID, No., Address, Image!Function` の `Image!Function` が `ntoskrnl.exe!0xfffff8079d54d834` のように「像の名!番地」になる。像の名はそのまま出るので種別（`classify`）は記号なしでも決まり、関数の名は像の読み込みの番地から相対の番地を出して DbgHelp で解くことになる。

## 3. 時刻の対応

- 対応の源: `on\tracestats.txt` の `Start time (UTC)` 2026/12/11:01:53:40.6647829 を ETL の 0 とし、`run.log` の `steady_talk` の UTC を（UTC − 記録の始め）× 1000 で ETL の ms に写した（`heap_talks.py` の `read_etl_start`・`read_talk_marks`・`TimeBase`）。
- 0 の確かめの目印: `SCRIPT_RECEIVE_FUNCTION = "on_shiori_reply"`（`areka_kanade::schedule::on_shiori_reply`。SHIORI の返りを受けて台本から `start_talk` を起こす関数）。
- 読み方: `heap-base` の `on\heap.etl` を、トークの始まりの前後 400 ms に絞って `xperf -i heap.etl -symbols -quiet -a dumper -range <始め µs> <終わり µs>`（`_NT_SYMBOL_PATH` は `bin-on`、`_NT_SYMCACHE_PATH` は `target\perf\symcache-cold`）で読んだ。1 区間 約 1.5 分。
- 選ばなかった名: `start_talk` はトークごとに 1 回だが、確保が `steady_talk` の記録より約 20 µs 前（4 回とも）で、読みの目印の区切り（トークの始まり〜次の始まり）では前の周期に入り、その周期の最初の当たりが次のトークの確保になって差が約 +10 秒にずれる。`TalkDriver::on_start` はトークごとに記録の後（+11〜+27 ms）に現れるが、フレームの名が `on_start<enum2$<…> >` と型の引数で終わり、名の照合（同じか `::名` で終わる）に合わない。`parse_response_with` は台本の無い返りでも現れる。
- 確かめた行（`on_shiori_reply` を経路に持つ確保。トークごとに、記録の前の確保 1 つと記録の後の最初の確保 1 つ。後のものが目印になる）:

| talk_id | `steady_talk`（UTC） | `steady_talk`（ETL ms） | 記録の前の確保（ETL ms） | 目印（ETL ms） | 差（ms） | 目印の行 |
|---|---|---|---|---|---|---|
| 33 | 01:54:07.059907 | 26395.124 | 26395.101 | 26395.985 | +0.861 | `HeapAlloc, 26395985, areka.exe (8124), 7948, …, 0x000000c0` ← `steady::step` ← `dispatch_phase` ← `on_shiori_reply` |
| 34 | 01:54:17.062258 | 36397.475 | 36397.456 | 36398.108 | +0.633 | `HeapAlloc, 36398108, areka.exe (8124), 7948, …, 0x000000c0` ← 同じ経路 |
| 35 | 01:54:27.061946 | 46397.163 | 46397.141 | 46397.808 | +0.645 | `HeapAlloc, 46397808, areka.exe (8124), 7948, …, 0x000000c0` ← 同じ経路 |
| 38 | 01:54:57.077181 | 76412.398 | 76412.380 | 76417.519 | +5.121 | `HeapAlloc, 76417519, areka.exe (8124), 7948, …, 0x000000c0` ← 同じ経路 |

- 4 回とも目印は記録の後 1 秒以内で、tracestats の 0 のまま（ずらさない）で合う見込み。全トークでの中央値は読みの `zero_` の欄で確かめる。
- 区間の書き出しは `target\perf\task17\t33.txt`・`t34.txt`・`t35.txt`・`t38.txt`。

- 全体の読み（`heap-map-sym1`）での 0 の確かめ: `zero_checked=1 markers=35 marker_median_ms=2.700 marker_spread_ms=274.235 offset_ms=0.000`。35 トークのすべてで目印が見つかり、差の中央値 2.7 ms で 1 秒の幅に収まるので、記録の始めの時刻（tracestats）のままずらさない。境の近くの生き残り `near_boundary_survivors=626`。
- 読みの結果の行: `HEAP-MAP RESULT code=0 steps=12 areka_steps=9 external_steps=1 unpinned_steps=8 no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none no_stack_mode=0 talks=35 survivors=2416 growing_groups=25 growing_live_groups=5 growing_areka_groups=21 high_water_groups=159 prewindow_frees=26928 prewindow_frees_unknown=1589 read_sec=1865.0`

## 4. 項目 1〜3 の帰属

### 項目 1

### 項目 2

### 項目 3

## 5. 判定表

| 持ち主 | 確保の場所 | 寿命 | 解放の仕組み | 使い回しの仕組み | 定期的な回収 | 待機の中で起きるか | 判定 | 根拠 | 引き継ぎ |
|---|---|---|---|---|---|---|---|---|---|

## 6. 直しと申し送り

## 7. 完了の判定

## 8. 重点改修項目

## 9. 決めの記録

- 2026-12-11 `TALK-RIG STACK` の行の廃止の前の確かめ: tools/・.claude/skills・crates の追跡されたファイル 4447 本を、PowerShell の `` `u{XXXX} `` の逃がしを解いた（逃がしを含むファイルは 8 本）うえで grep し、その文を字面で読む道具は 0 本（当たりは書き手の `talk-rig.ps1` の自分の見出しと出力の行だけ）。読み手が無いので廃して `TALK-RIG RESULT … mode=stack` へ寄せた。
- 2026-12-11 トークの読みのまとめと書き出しの読み方の決め: ⑴ `growing_live_of` は、増えを最後の 2 控えを除いた並びで数え（2 回以上）、「一度も減らない」は並び全体で確かめる（最後の 2 控えで減る並びも `growing-live` にしない）。⑵ `heap-map-talks.txt` の `pathlive` の行は、量が一度でも 1 KB を超えたまとめに加え、`growing-live` のまとめを 1 KB の下でも必ず書く（RESULT の `growing_live_groups`・`growing_areka_groups` の数とファイルの行を合わせるため。設計の Data Models の「1 KB を超えたまとめだけ」からの外れ）。`rule` の行に `pathlive_shown=over_min_bytes_or_growing_live` を書いて規則をファイルに示す。⑶ 書き出しの関数の形は設計から変えた: `render_survivors(hm, base, cycles, meta: TraceMeta, zero: ZeroCheck)`（頭の範囲の確かめと 0 の確かめの欄のため `alignment` の代わりに `meta` と `zero` を受ける）、`render_talks(groups, path_live, cycles, frees)`（`path_live` を足した）。RESULT の末尾の欄は `counts(groups, path_live, survivors, frees, cycles)` が欄の並びで返す（`read_sec` を除く）。
- 2026-12-11 `HEAP-MAP SCANNED` の行に `cpu_sec` を足す前の確かめ: tools/・.claude/skills・crates の追跡されたファイル 4449 本を、PowerShell の `` `u{XXXX} `` の逃がしを解いた（逃がしを含むファイルは 8 本）うえで `SCANNED|lines_per_sec` で grep し、その文を字面で読む道具は 0 本（当たりは書き手の `heap-map.py` の行と、無関係な Rust の定数 `SCANNED_VOCAB_TABLES` だけ。`HEAP-MAP` を読む道具も `RESULT` の行のほかに無い）。読み手が無いので行の末尾に `cpu_sec=` を足した。
- 2026-12-11 読みの出力先の決まり: 手で読み直すたびに、走りの `on\` の下へ新しいフォルダ `heap-map-<印>`（`<印>` は読みの道と回を表す短い名。例 `heap-map-sym1`・`heap-map-s1`・`heap-map-p1`）を作って `--out` に渡す。既に在るフォルダへは書かない（`heap-map.py` は `--out` が在れば終了コード 3 で断る）。走りの起こし役が走りの終わりに読む出力先は `heap-map` のまま。

- 2026-12-11 0 の確かめの目印の関数を `on_shiori_reply` に決めた（`heap_talks.py` の `SCRIPT_RECEIVE_FUNCTION`）。`heap-base` の 4 トーク（33・34・35・38）で、記録の後の最初の確保が +0.6〜+5.1 ms に現れる。`start_talk` は記録の前に確保して前の周期へ入るので外した。根拠の行は §3。設計の「最初の `heap-map-stacks.txt` で名前を決める」は、その書き出しがまだ無いので同じ記録の絞った書き出しで代えた。
- 2026-12-11 読みの速さの裁定（開発者）: ⑵ 1467 秒で読み 300 秒に届かないため、経路つきの記録を窓 2 分（`-DelayMinutes 4 -TraceMinutes 2`）・トークの間隔 6 秒に縮め、読みの目標を約 10 分に読み替えた。分かれ道 S・P は当てない。間隔は、1 回のトークが約 4.3 秒で、pasta はトークの最中に次のトークを起こさないので、トークの後に約 2 秒の待機が残る 6 秒にした（10 秒でもバルーンの時間切れの前に次のトークが始まっていたので、記録に映る道は変わらない）。`heap-base`（窓 5 分・間隔 10 秒）はそのまま読んで帰属に使い、`heap-final` から新しい形で取る。

## 10. 開発者へのコマンド

- 2026-12-11 仲介役の入れ直し（管理者の権限・メインの作業コピーの install）:
  `Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\home\maz\git\areka\tools\perf\heap-trace-broker-install.ps1'`
  - 渡した時点の `install.txt` の最後の行は `code=0 uninstall=True detail=removed`（外れている）。
  - 2026-12-11 開発者が実施。AI の確かめ: `install.txt` の最後の行 `HEAP-TRACE-BROKER INSTALL RESULT code=0 uninstall=False detail=installed task=areka-heap-trace dir=C:\ProgramData\areka-heap-trace user=NAGI\maz-o`、`schtasks /query /tn areka-heap-trace` にタスク `areka-heap-trace` が在る。
