# 実機の確かめ

自作のフリーシェルの書庫を使い、投げ込みから更新までを本物の `areka.exe`（release）で確かめた記録。
時刻はすべて UTC。ログの抜き出しでは、`target\fs` までの絶対パスを `<fs>` と書く。

## 結果

| 確かめ | 結果 |
|---|---|
| 投げ込み・切り替え・終了・再起動・更新（12.6） | 2026-12-22 17:57〜18:00 の走りで、34 項目すべて合格 |
| 種別と入れ先の記録（10.1）・見つかった段と根の記録（10.2） | 出ている |
| シェルのフォルダに配った物以外が無い | 入れた後・終了の後・更新の後のどの時点でも、余分も不足も無い |
| 最上位のシェル 300 個での所要 | **未実施**（「所要の比べ」の節） |

## 手順

道具は同じフォルダの `real-machine.py`。根・記憶・一時フォルダは、すべて `target\fs\` の下に置く。

1. `areka.exe` と 32bit の `areka-shiori-host.exe` を release で作る。
2. `python real-machine.py prepare` で材料を作る。`python real-machine.py check` で点検する。どちらも窓は出ない。
3. 管理者として動く窓（タスクマネージャーなど）を閉じるか最小化する。開いていると、道具は走りを始めない。
4. 排他テストの机を取り、`python real-machine.py functional` を走らせる。マウスとキーボードには触らない。
5. 排他テストの机と単独の席を取り、`python real-machine.py timing` を走らせる。

材料は次のとおり。書庫は道具が作り、実物のフリーシェルは使わない（12.5）。

| 書庫 | `install.txt` | 用途 |
|---|---|---|
| `fs-gown.nar`（青いガウン） | `type,freeshell` | 主な相手。`homeurl` は手元の HTTP サーバー |
| `fs-apron.nar`（緑のエプロン） | `type,shell`・`accept` なし | もう 1 つの受け入れ方。`homeurl` は手元の HTTP サーバー |
| `fs-hidden.nar` | `type,freeshell` | ゴーストの中の同じ名前のシェルに隠れる |
| `fs-renamed.nar` | `type,freeshell` | `fs-gown` へ上書きする。名前が変わり、`id` は `fs-apron` とかぶる |

ゴーストは konnoyayame と、その写しに別の名前を付けた 2 体目。版ごとにシェルの色を変え、`dump_surface` の絵の色で、どのシェルのどの版が出ているかを見分けた。

## 走りの内容

| 操作 | 見たこと |
|---|---|
| 4 本の書庫を、本物のドラッグ（OLE）でゴーストへ落とす | `file_drop_received` が出て、`shell/<directory>/` に書庫と同じ中身が入る |
| メニューで緑のエプロン、青いガウンの順に選ぶ | それぞれの色の姿に変わり、メニューの印も移る |
| 2 体目を呼び、`\![change,shell,青いガウン]` を送る | 2 体目も同じシェルの姿になる |
| メニューの「すべて終了」で終え、もう一度起こす | 2 体とも青いガウンで起き、メニューの印も青いガウンにある |
| メニューの「ネットワーク更新」を選ぶ | 青いガウンが新しい版の色になる。読み直すのは頼んだゴーストだけで、2 体目は古い絵のまま |
| `\![updateother,--shell=緑のエプロン]` を送る | `fs-apron` の中身が新しい版になる |
| 2 体目へ `\![reload,shell]` を送る | 2 体目も新しい版の色になる |

更新の後の 1 体目の姿は、台本 `\0\s[0]\1\s[10]\e` で出した。更新の読み直しは `OnBoot` ではなく `OnUpdateResult` を送り、試験用のゴーストはこれに答えないので、そのままでは姿が出ない。`main` に前からある動きで、`tasks.md` の Implementation Notes に書いた。

## 設計の記録の表との突き合わせ

| 記録 | 実機のログ |
|---|---|
| `install_done` | 4 件。`kind=FreeShell { declared: true }` が 3 件、`declared: false`（`fs-apron`）が 1 件。`places` に入れ先 |
| `install_placed` | 4 件。こちらの `kind` は置き場の種類の `Shell` で、`declared` は載らない。書庫の種別は `install_done` で分かる |
| `installed_shell_hidden` | 1 件（`fs-hidden`）。`by` はゴーストの中のフォルダ |
| `shared_shell_name_changed` | 1 件（`青いガウン` → `名前の変わったガウン`） |
| `skin_switch_requested` | 3 件。`dir` と `shared=true` が載る |
| `shared_shell_in_use` | 8 件（切り替え 3・起動 2・更新の後 2・`reload` 1）。欄は設計のとおり |
| `shared_shell_id_clash` | 1 件（`occasion="install"`） |
| `shared_shell_changed` | 3 件。更新では頼んでいない 2 体目だけ、上書きでは 2 体とも |
| `shared_companion_overlap`・`install_alias_target_refused`・`running_shell_missing`・`root_hidden_item` | 0 件。起こす条件を実機では作っていない。自動の試験が見ている |

抜き出し:

```text
17:58:19.152163Z INFO event="install_done" archive=<fs>\nar\fs-gown.nar kind=FreeShell { declared: true } places=["<fs>\\root\\shell\\fs-gown"]
17:58:36.044074Z INFO event="install_done" archive=<fs>\nar\fs-apron.nar kind=FreeShell { declared: false } places=["<fs>\\root\\shell\\fs-apron"]
17:58:42.115419Z INFO event="installed_shell_hidden" folder="fs-hidden" installed=<fs>\root\shell\fs-hidden by=<fs>\root\ghost\konnoyayame\shell\fs-hidden
17:58:51.957870Z INFO event="skin_switch_requested" seat=1 ghost="はろーYAYAわーるど" kind=Shell to=fs-gown dir=<fs>\root\shell\fs-gown shared=true origin=Menu
17:59:32.304158Z INFO event="shared_shell_in_use" ghost_dir=<fs>\root\ghost\konnoyayame dir=<fs>\root\shell\fs-gown root=<fs>\root tier=Shared id=fs-gown-id id_source=Descript memory=<fs>\root\ghost\konnoyayame\ghost\master\profile\areka\shell\id-FS-GOWN-ID
17:59:40.494583Z INFO event="update_target_done" name=青いガウン end=Changed(10)
17:59:40.499224Z INFO event="shared_shell_changed" cause="update" dir=<fs>\root\shell\fs-gown seat=2 ghost="ややめ二号"
17:59:57.459564Z WARN event="shared_shell_name_changed" dir=<fs>\root\shell\fs-gown before="青いガウン" after="名前の変わったガウン"
17:59:57.464060Z WARN event="shared_shell_id_clash" id="fs-apron-id" a=<fs>\root\shell\fs-apron b=<fs>\root\shell\fs-gown occasion="install"
```

## 記憶の置き場

`shared_shell_in_use` の `memory` は、どのゴーストでも自分の `ghost\master\profile\areka\shell\` の下を指す。ただし、この走りでは保存する記憶が無く、記憶のファイルは 1 つも書かれなかった。実機で言えるのは、置き場の決まり方と、シェルのフォルダに何も書かれないことまで。記憶の書き込みと読み戻しは、自動の試験が見ている（12.3）。

## 所要の比べ

未実施。12-22 19:18 に机を取ったが、タスクマネージャーが開いていたので道具が始めずに終わった。

## 合格までの走り

| 走り | 結果 | 原因 |
|---|---|---|
| 1・2 回目 | 途中で停止 | 2 回目は、前面にあった管理者の窓に右クリックを捨てられたと見る（推定。閉じた後の走りではメニューが出た）。終了の頼みを 1 回しか送らない、2 体が重なる、という道具の誤りもあった |
| 3 回目 | 合格 30・失敗 3・停止 2 | 更新の後に姿が出ず、続く操作も失敗した。上に書いた `OnUpdateResult` の動き |
| 4 回目 | 合格 4・失敗 1・停止 1 | 項目を選ぶ前にメニューが閉じた。原因は特定できていない。道具がメニューを開き直すようにした |
| 5 回目 | 合格 34・失敗 0・停止 0 | — |

どの直しも道具だけで、`areka` のコードは変えていない。

## 確かめていないこと

- WinUI3 のメニュー。走りは `AREKA_REACTOR_RUNTIME=absent` で、Win32 のメニューを使った。
- 他の作者が配っている実物のフリーシェル。
