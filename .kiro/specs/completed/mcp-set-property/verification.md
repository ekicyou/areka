# 実機の確かめの記録（タスク 6・要件 8.6）

実 emo2 を areka で起こし、MCP の `set_property` で自由な名前 `test.mcp_set_property` を書いて `get_property` で読み返した。続けて、areka だけが書く `areka.boot.count` を名前で書こうとして断られること、断りの前後で `get_property` の値が変わらないことを確かめた。

## 1. 同定

| 項目 | 値 |
|---|---|
| 実施日 | 2026-11-28（記録の時刻は UTC） |
| コミット | `320700078`（ブランチ `claude/kiro-start-mcp-set-property-e28c77`） |
| 実行ファイル | `<w>\target\debug\areka.exe`（debug 版・走行の前に `cargo build -p areka` で作った） |
| 32bit の仲介 | `<w>\target\debug\shiori-host32-helper.exe`（`cargo build -p shiori-host32-helper --target i686-pc-windows-msvc` の後に `tools\sync-i686-helper.ps1` で揃えた・PE の machine は `0x14c`） |
| ゴースト | `cargo run -p sample-ghost-kit --bin nar-sample-path -- emo2` の `folder=`（`<w>\target\nar-samples\manual\emo2\ghost\emo2`）を根へ写したもの |
| OS | Windows 11 Pro 10.0.26300 |
| 走行 | `run1`・2026-11-28T14:09:08Z〜14:10:39Z・areka の pid 10752 |
| 置き場 | 根・記憶・記録はすべて `<w>\target\sp-real\` |

`<w>` はこのワークツリーの絶対パス。以下の引用でも、記録に出たワークツリーのパスは `<w>` に置き換えた。

## 2. 机と走らせ方

- 排他テストの机を持ってから areka を起こし、areka が終わった後すぐに机を返した。
- SSP が 9801 と 9821 で待ち受けていたので、areka の MCP は `AREKA_MCP_PORT=9809` で別の番号にした。台本は起動の前に 9809 が空いていることを確かめた。9276（ぱすたのデバッグの待受）を握るものは無かった。
- 起動は `doc/pasta-real-run.md` 4 節の塊の形で行った。`--ghost` には絶対パスを渡し、`Start-Process -WindowStyle Hidden -PassThru` で起こした（作業フォルダは `<w>\target\sp-real`）。

  ```
  areka.exe --ghost "<w>\target\sp-real\root\ghost\emo2"
  ```

- 環境変数:

  | 名前 | 値 |
  |---|---|
  | `AREKA_ROOT` | `<w>\target\sp-real\root` |
  | `AREKA_PROFILE_DIR` | `<w>\target\sp-real\profile`（空。起動のイベントは `OnFirstBoot`） |
  | `AREKA_MCP_PORT` | `9809` |
  | `RUST_LOG` | `info,areka_mcp=debug,areka::mcp=debug,areka_sylphya=debug`（sylphya の断りの WARN と、MCP の答えの debug が出る水準） |
  | `AREKA_APP_SMOKE_EXIT_MS` | `90000`（時間で区切った自動の終わり） |
  | `NO_COLOR` | `1` |
  | `AREKA_NO_ALERT`・`AREKA_USER_ROOT`・`PASTA_DEBUG` | 消した |

- 呼び出しは curl（`C:\WINDOWS\system32\curl.exe`）で送った。形は `mcp-get-property` の実機確認と同じ無状態版で、ヘッダは `MCP-Protocol-Version: 2026-07-28`・`Mcp-Method: tools/call`・`Mcp-Name: <道具の名前>`、本文の `params._meta` は `protocolVersion`・`clientCapabilities`・`clientInfo`。本文は UTF-8 のままファイルから送った（`--data-binary @…`）。
- 起動の通知（`event="boot_type_script"`・14:09:10.707Z）の 8 秒後に 401〜405 を送った。406〜409 は、areka 自身が起動の回数を書いた行（`prop_set_cue applied key="areka.boot.count"`）が記録に出るのを待ってから送った。断りの前後の比べを、値がある状態で行うため。
- 道具が SSP でなく areka を指していることは、areka にしか無い `check_script` が `OK:0 diagnostics` と答えたことで確かめた（402）。

## 3. 答え（`logs\run1.curl.txt`）

| id | 道具 | 引数 | 答えの本文 | `isError` | 判定 |
|---|---|---|---|---|---|
| 401 | `get_active_ghost_list` | なし | `えも？？` | false | — |
| 402 | `check_script` | `script: "\0\s[0]\e"` | `OK:0 diagnostics` | false | 相手は areka |
| 403 | `get_property` | `property_name: "test.mcp_set_property"`（書く前） | `NG:Cannot find such property name.` | true | 書く前は無い |
| 404 | `set_property` | `property_name: "test.mcp_set_property"`・`value: "hello-set-property"`（`layer` は省略＝ghost） | `OK:written to the ghost layer` | false | **合** |
| 405 | `get_property` | `property_name: "test.mcp_set_property"`（書いた後） | `hello-set-property` | false | **合**（書いた値が返る） |
| 406 | `get_property` | `property_name: "areka.boot.count"`（断りの前） | `1` | false | — |
| 407 | `set_property` | `property_name: "areka.boot.count"`・`value: "999"` | `NG:this property cannot be written by name (only areka itself writes it)` | true | **合** |
| 408 | `get_property` | `property_name: "areka.boot.count"`（断りの後） | `1` | false | **合**（406 と同じ） |
| 409 | `get_log` | `log_type: "error"` | 4 節 | false | 断りの行がある |

答えの全文（`HTTP/1.1 200 OK` の後の本文。9 回とも 200）:

```
{"jsonrpc":"2.0","id":403,"result":{"resultType":"complete","content":[{"type":"text","text":"NG:Cannot find such property name."}],"isError":true}}
{"jsonrpc":"2.0","id":404,"result":{"resultType":"complete","content":[{"type":"text","text":"OK:written to the ghost layer"}],"isError":false}}
{"jsonrpc":"2.0","id":405,"result":{"resultType":"complete","content":[{"type":"text","text":"hello-set-property"}],"isError":false}}
{"jsonrpc":"2.0","id":406,"result":{"resultType":"complete","content":[{"type":"text","text":"1"}],"isError":false}}
{"jsonrpc":"2.0","id":407,"result":{"resultType":"complete","content":[{"type":"text","text":"NG:this property cannot be written by name (only areka itself writes it)"}],"isError":true}}
{"jsonrpc":"2.0","id":408,"result":{"resultType":"complete","content":[{"type":"text","text":"1"}],"isError":false}}
```

本文の例（404。ほかの呼び出しは `id`・`name`・`arguments` だけが違う）:

```
{"jsonrpc":"2.0","id":404,"method":"tools/call","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{},"io.modelcontextprotocol/clientInfo":{"version":"1","name":"signoff-curl"}},"name":"set_property","arguments":{"value":"hello-set-property","property_name":"test.mcp_set_property"}}}
```

## 4. `get_log` の答え（409）

`log_type: "error"` の答えは 3 件だった。407 の断りに当たるのは `#13` の行。

```
#9 2026/11/28 23:09 [Error] [SYSTEM] : 折返し基準が描画範囲の外に解決された——実効の折返し位置は描画範囲の辺になる（バルーン定義側の粗さ） balloon="emo2-kakukaku" axis="x" wrap_threshold=254.0 inline_limit=240.0
#10 2026/11/28 23:09 [Error] [SYSTEM] : [helper] SHIORI 初期化の入口: loadu event="helper_stderr" pid=31460
#13 2026/11/28 23:09 [Error] [SYSTEM] : SET on a name only fixed writers may write: warn and drop (call still Ok, no write) asker="<w>\\target\\sp-real\\root\\ghost\\emo2\\ghost\\master" key="areka.boot.count"
```

（`get_log` の時刻は日本時間。JSON の中の逃がしは 1 段だけ解いて写した（`\"` → `"`・`\\\\` → `\\`）。`#9` と `#10` は既存の記録で、本 spec の処理とは関係しない）

## 5. areka の記録（`logs\run1.stdout.log` から該当の行）

```
2026-11-28T14:09:08.499267Z  INFO areka_mcp::server: MCP: 待受を始めた url=http://127.0.0.1:9809/api/mcp/v1
2026-11-28T14:09:10.707837Z  INFO actor{actor=kanade}: kanade: 起動種別にスクリプト——OnBoot をスキップし basewareversion へ event="boot_type_script"
2026-11-28T14:09:20.183062Z DEBUG actor{actor=mcp}:serve_inner: areka_mcp::tools::bridge: MCP: ツールに答えた tool="get_property" ghost="えも？？" is_error=true text="NG:Cannot find such property name."
2026-11-28T14:09:20.681094Z DEBUG actor{actor=mcp}:serve_inner: areka_mcp::tools::bridge: MCP: ツールに答えた tool="set_property" ghost="えも？？" is_error=false text=""
2026-11-28T14:09:21.158720Z DEBUG actor{actor=mcp}:serve_inner: areka_mcp::tools::bridge: MCP: ツールに答えた tool="get_property" ghost="えも？？" is_error=false text=""
2026-11-28T14:09:27.845080Z  INFO actor{actor=sakura-talk-1}: areka_ghost::prop_sink: prop_set_cue applied key="areka.boot.count" value="1"
2026-11-28T14:09:28.395268Z DEBUG actor{actor=mcp}:serve_inner: areka_mcp::tools::bridge: MCP: ツールに答えた tool="get_property" ghost="えも？？" is_error=false text=""
2026-11-28T14:09:28.957312Z  WARN actor{actor=sylphya}: areka_sylphya::actor: SET on a name only fixed writers may write: warn and drop (call still Ok, no write) asker="<w>\\target\\sp-real\\root\\ghost\\emo2\\ghost\\master" key="areka.boot.count"
2026-11-28T14:09:28.965673Z DEBUG actor{actor=mcp}:serve_inner: areka_mcp::tools::bridge: MCP: ツールに答えた tool="set_property" ghost="えも？？" is_error=true text="NG:this property cannot be written by name (only areka itself writes it)"
2026-11-28T14:09:29.545972Z DEBUG actor{actor=mcp}:serve_inner: areka_mcp::tools::bridge: MCP: ツールに答えた tool="get_property" ghost="えも？？" is_error=false text=""
```

- areka 自身が `areka.boot.count` に `1` を書いたのは 14:09:27.845Z。406〜408 はその後に送った（`run1.curl.txt` の区切りの行の `14:09:28.298Z` は、台本がこの行を見た時刻）。
- 407 の断りは sylphya の WARN（14:09:28.957Z）で、書かずに落としている。直後に MCP が `NG:` で答えた（14:09:28.965Z）。
- 橋の記録の `text` は、`isError: false` の答えでは空になる（橋の既存の振る舞い）。
- `ERROR` の段の行（`^<時刻> +ERROR `）は 0 件（`run1.stdout.log` 241 行）。`run1.stderr.log` は空。
- `WARN` の段は 4 件。407 の sylphya の断り 1 件のほかは既存の記録で、本 spec の処理とは関係しない。中身は、バルーンの折返し基準 1 件、補助 exe の標準エラーの写し 1 件、有界の自動終了の続きで kanade が出す `event="force_quit" reason="user"` 1 件。

## 6. 終わり方

有界の自動終了（90 秒）で終わった。終了コードは 0（`areka exit=0`。起こしたシェルで `WaitForExit` して取った）。プロセスを外から止めてはいない。

```
2026-11-28T14:10:39.533891Z  INFO areka_session::smoke_exit: smoke 自動 close: ゴースト窓を despawn しました count=4
2026-11-28T14:10:39.593185Z  INFO ghost-shutdown: ghost shutdown sequence completed
2026-11-28T14:10:39.601992Z  INFO areka_session::boot_resolve: [boot_resolve] きれいに終わったので起動中の印を消しました event="session_mark_cleared"
2026-11-28T14:10:39.612345Z  INFO areka_mcp::server: MCP: 待受を閉じた addr=127.0.0.1:9809
```

## 7. 気付いた所（前の 2 回の走り）

| 回 | 起きたこと | 扱い |
|---|---|---|
| 1 回目（12:43Z・pid 13624） | `target\debug\shiori-host32-helper.exe` が x64 版（machine `0x8664`）だった。`event="helper_not_i686"` → `event="connect_failed"`（SHIORI の LOAD が成功を返さない）→ kanade の Fault で、areka は exit=1 で終わった。MCP の呼び出しは待受が閉じた後になり、9 回とも答えが無かった | 本 spec のコードの欠陥ではなく、走りの準備の漏れ。i686 版を組み、`tools\sync-i686-helper.ps1` で揃えた（machine `0x14c`）。この回の記録は残していない（根を作り直した） |
| 2 回目（13:30Z・pid 4864・記録は `logs\run1-early.*`） | 書いて読み返す所（404 `OK:written to the ghost layer`・405 `hello-set-property`）と、407 の断りの文は今回と同じだった。ただ 406〜408 は、areka 自身が起動の回数を書く前（書いたのは 13:31:05.82Z）に送ったので、前後とも `NG:Cannot find such property name.` だった | 前後で変わらないことは示せたが、値がある状態での比べではなかった。台本を直し、起動の回数が書かれた行を待ってから 406〜408 を送る形で回し直した（今回の `run1`） |

## 8. 記録の置き場

`<w>\target\sp-real\` の下:

- `logs\run1.stdout.log`・`run1.stderr.log`・`run1.curl.txt`・`run1.pid.txt`（`areka pid=10752`）・`run1.exitcode.txt`（`areka exit=0`）
- `req\run1-401.json`〜`run1-409.json`（送った本文）
- `logs\run1-early.*`・`req\run1-early-*.json`（2 回目の走り）

## 9. まとめ

- 実 emo2 で、`set_property` が自由な名前 `test.mcp_set_property` を ghost の層に書き（`OK:written to the ghost layer`）、`get_property` は書いた値 `hello-set-property` を返した。
- 名前で書けない `areka.boot.count` は `NG:this property cannot be written by name (only areka itself writes it)` で断られた。断りの前後の `get_property` はどちらも `1` で、値は変わらなかった。断りは sylphya の WARN と `get_log` の `#13` の行にも残った。
- 机を持って起こし、areka が exit=0 で終わった後すぐに机を返した。
