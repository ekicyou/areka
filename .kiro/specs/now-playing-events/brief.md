# Brief: now-playing-events

> 2026-12-22 `/kiro-discovery` で起票。SSP で動いている「悪役令嬢クローディア」（検体 `claudia`）が使うイベントとタグを areka と突き合わせ、担当の無いものから選んだ 6 本の 6 本目。開発者が 6 本の起票を承認した。

## Problem

- **利用者**: 音楽をかけても、areka のゴーストは曲に触れない。SSP では、クローディアが曲名と歌手名を挙げて感想を言う。
- **ゴーストの作者**: 辞書に `OnMusicPlay` の返事を書いても、一度も呼ばれない。

## Current State

起票のときの実測（main `bd05caa76`）:

- `OnMusicPlay`・`OnMusicPlayEx`・`OnVideoPlayEx` は `crates/` に 0 件。網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の 3 行は `absent`・担当なし・優先度 E1。
- 手元の SSP の 31 体のうち、`claudia` のほか `Kunigunde2`・`R_POST_and_KOMAINU`・`alto_test`・`dot_sakura`・`emily4`・`ketsurakusyoujo` の辞書に `OnMusicPlay` の名前がある。
- OS の「再生中のメディア」を読む仕組み（WinRT の `GlobalSystemMediaTransportControlsSessionManager`）は、`crates/` に 0 件。

正典（ukadoc を 2026-12-22 に引いた・要旨。頁は https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html ）:

- `OnMusicPlayEx`（SSP 2.7.55）: 対応した再生アプリで再生中の曲を知らせる。Reference0＝曲名・1＝歌手名・2 以降＝「拡張情報の名前・バイト値 1・内容」。反応が無ければ `OnMusicPlay` を送る。
- `OnMusicPlay`（SSP 2.7.55）: Reference0＝曲名・1＝歌手名。
- `OnVideoPlayEx`（SSP 2.7.59）: 再生中の動画を知らせる。Reference は `OnMusicPlayEx` と同じ。ブラウザの動画と音楽の再生は、すべてこちらになる。
- 拡張情報の名前のうち SSP が対応するもの: `album`・`albumartist`・`subtitle`・`source`・`duration`・`genre`・`artwork`。

## Desired Outcome

- 対応した再生アプリで曲が変わると、`OnMusicPlayEx` が GET で届く。返事が無ければ `OnMusicPlay` が届く。
- 動画とブラウザの再生では `OnVideoPlayEx` が届く。
- 同じ曲の一時停止・再開・再生位置の移動では、重ねて届かない。
- OS の仕組みが使えない環境では、記録を 1 回残して、ほかの動きに影響しない。

## Approach

提案（未決）:

- OS の「再生中のメディア」の変化の知らせを受け取る。変わった時点を OS が知らせるので、周期で見に行かない。
- 知らせは OS の別のスレッドから届く。値だけを取り出して、起きているゴースト全部へ配る 1 か所へ渡す（`os-state-events` が作る道と同じ形）。
- 曲が変わったかの判定と、曲か動画かの判定は、値を受け取る純粋な関数にする。

採らなかった分け方: `desktop-change-events` と 1 本にまとめる。あちらは窓の手続きへ届く Win32 の知らせ、こちらは WinRT の非同期の知らせで、作る部品も失敗の仕方も違う。

## Scope

- **In**: 上の 3 つのイベントと拡張情報・フォールバック・許可の表の行・網羅台帳の 3 行と `doc/COMPAT_ARCHITECTURE.md` §8 の行・決定論のテスト・実機の確かめ。
- **Out**: 外部のアプリやプラグインが送る同名のイベント（SSTP で届く分は `sstp-receive`）。再生の操作（一時停止・次の曲）。iSing4U だけが対応する拡張情報（`rating`・`playcount`・`composer`・`uniqueid`・`playlist`）。

## Boundary Candidates

- OS の知らせを受けて値に直す所（WinRT）。
- 変化と種類の判定（純粋な関数）。
- イベントの組み立てとフォールバック（kanade）。

## Out of Boundary

- areka が自分で鳴らす音（`sound-canon-tags`・`flele`）は、このイベントの対象にしない。

## Upstream / Downstream

- **Upstream**: `os-state-events`（起きているゴースト全部へ配る道を作る）。そのさらに前に `minute-hour-events`（`events.rs` の行数を減らす）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `desktop-change-events`・`surface-restore-event`・`key-press-event` など `ALLOWED_EVENT_IDS` に行を足す spec とは同じウェーブに置かない。`msix-app-identity`・`msix-package-build`（議題 1）。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。6 本の中では最後に取る（網羅台帳の優先度が最も低い）。
- 規模の見立て: M（8〜12 タスク）。要件定義は Opus。
- WinRT の定義は `crates/tool-bindings` の一覧から作る。
- Rust のファイルは 1,000 行まで。

## 要件の段で決めること（議題の候補）

1. MSIX 版で OS の仕組みを使うのに、マニフェストの宣言が要るか。要るなら `msix-package-build` へ申し送る。Microsoft の文書で確かめる。
2. 利用者がこの知らせを止められる設定を置くか。曲名と動画の題名は利用者の行動の記録なので、置くか・既定をどちらにするかを開発者が決める。
3. 曲か動画かの見分け方。OS が返す種類の値と、アプリの名前（ブラウザ）のどちらを使うか。SSP で測って確かめる。
4. `artwork`（絵のファイルのパス）を入れるか。入れるなら、書き出す場所と消す時機を決める。推奨は後回しにする。
5. areka の起動の時点ですでに再生中だった曲を知らせるか。
