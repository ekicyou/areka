//! 中継の場所が「areka.exe の隣」と「分からない」のときの、ページの全文の控え。

use std::path::Path;

use super::help_html;
use crate::bridge_command::BridgeView;

const BESIDE: &str = r##"<!DOCTYPE html>
<html lang="ja">
<head>
<meta charset="utf-8">
<title>areka MCP サーバの登録</title>
</head>
<body>
<h1>areka MCP サーバの登録</h1>

<h2>接続先の URL</h2>
<p>areka はいま次の URL で MCP を待ち受けています。</p>
<pre><code>http://127.0.0.1:12345/api/mcp/v1</code></pre>

<h2>Claude Code</h2>
<p>次のコマンドで登録します。</p>
<pre><code>claude mcp add --transport http areka http://127.0.0.1:12345/api/mcp/v1</code></pre>

<h2>Cursor</h2>
<p>設定ファイル（<code>mcp.json</code>）の <code>mcpServers</code> に次を加えます。</p>
<pre><code>{
  "mcpServers": {
    "areka": {
      "url": "http://127.0.0.1:12345/api/mcp/v1"
    }
  }
}</code></pre>

<h2>ポートの決まり方と変え方</h2>
<p>既定では <code>9801</code> → <code>9821</code> の順に試し、先に空いていた 1 つで待ち受けます（同じ番号を使う SSP などとは早い者勝ちです）。
どちらも使用中なら隣の番号（<code>9802</code>・<code>9822</code> … <code>9810</code>・<code>9830</code>）へ順に移ります。
実際に待ち受けている番号は上の URL のとおりです。</p>
<p>環境変数 <code>AREKA_MCP_PORT</code> にポート番号（1〜65535）を入れて areka を起動すると、その番号だけで待ち受けます（使用中なら待ち受けません）。
<code>AREKA_MCP_PORT=0</code> で待ち受けない設定になります。</p>

<h2>Claude Desktop</h2>
<p>Claude Desktop は HTTP の MCP サーバを設定に直接書けないため、stdio との中継（<code>areka-mcp-bridge.exe</code>）を通してつなぎます。
設定ファイル <code>claude_desktop_config.json</code>（Claude Desktop の設定の画面から開けます）の <code>mcpServers</code> に次を加えます。</p>
<pre><code>{
  "mcpServers": {
    "areka": {
      "command": "C:\\Program Files\\R&amp;D tools\\areka-mcp-bridge.exe",
      "env": {
        "AREKA_MCP_PORT": "12345"
      }
    }
  }
}</code></pre>
<p>書いた後に Claude Desktop を起動し直すと、areka のツールが並びます。
窓を閉じるだけでは Claude Desktop は終了しません。タスクバーの通知領域（時計の近く）にある Claude のアイコンから終了してから、起動し直してください。
Claude Desktop を areka より先に起動していても、areka のツールが並びます（中継が、前に areka から受け取った答えの控えか、控えがまだ無ければ自分で持っている一覧で答えます）。ツールを使うには areka を起動してください。起動すれば、Claude Desktop を起動し直さなくても使えます。</p>

<h2>areka 独自のツール</h2>
<p>SSP と同じツールに加えて、SSP に無い次のツールを出しています。</p>
<ul>
<li><code>check_script</code> — 台本を再生せずに確かめ、areka で効かないタグ・コマンド、今のシェルとバルーンに無い ID を位置つきで返し、演技を超えるタグ 1 つにつき段（impact の high か medium）の 1 行を足す（ゴーストには何もさせない）</li>
<li><code>set_property</code> — 名前を指定して値を書く（書いてよい名前は areka が決める・書いた値は get_property で読み返せる）</li>
<li><code>wait_user_response</code> — 利用者の選択・アンカーの答えとゴーストへのマウスの操作を since_id の続きから返し、最大 8 秒待てる（時刻は協定世界時）</li>
<li><code>query_shiori</code> — ゴーストへデータを添えてイベントを送り、応答のヘッダに入ったデータを受け取る（X-MCP-PassThru- に対応したゴーストだけが答える。台本が返ると再生する）</li>
</ul>
</body>
</html>
"##;

const UNKNOWN: &str = r##"<!DOCTYPE html>
<html lang="ja">
<head>
<meta charset="utf-8">
<title>areka MCP サーバの登録</title>
</head>
<body>
<h1>areka MCP サーバの登録</h1>

<h2>接続先の URL</h2>
<p>areka はいま次の URL で MCP を待ち受けています。</p>
<pre><code>http://127.0.0.1:9801/api/mcp/v1</code></pre>

<h2>Claude Code</h2>
<p>次のコマンドで登録します。</p>
<pre><code>claude mcp add --transport http areka http://127.0.0.1:9801/api/mcp/v1</code></pre>

<h2>Cursor</h2>
<p>設定ファイル（<code>mcp.json</code>）の <code>mcpServers</code> に次を加えます。</p>
<pre><code>{
  "mcpServers": {
    "areka": {
      "url": "http://127.0.0.1:9801/api/mcp/v1"
    }
  }
}</code></pre>

<h2>ポートの決まり方と変え方</h2>
<p>既定では <code>9801</code> → <code>9821</code> の順に試し、先に空いていた 1 つで待ち受けます（同じ番号を使う SSP などとは早い者勝ちです）。
どちらも使用中なら隣の番号（<code>9802</code>・<code>9822</code> … <code>9810</code>・<code>9830</code>）へ順に移ります。
実際に待ち受けている番号は上の URL のとおりです。</p>
<p>環境変数 <code>AREKA_MCP_PORT</code> にポート番号（1〜65535）を入れて areka を起動すると、その番号だけで待ち受けます（使用中なら待ち受けません）。
<code>AREKA_MCP_PORT=0</code> で待ち受けない設定になります。</p>

<h2>Claude Desktop</h2>
<p>Claude Desktop は HTTP の MCP サーバを設定に直接書けないため、stdio との中継（<code>areka-mcp-bridge.exe</code>）を通してつなぎます。
設定ファイル <code>claude_desktop_config.json</code>（Claude Desktop の設定の画面から開けます）の <code>mcpServers</code> に次を加えます。</p>
<pre><code>{
  "mcpServers": {
    "areka": {
      "command": "areka-mcp-bridge.exe"
    }
  }
}</code></pre>
<p><code>command</code> の値は、areka.exe と同じフォルダにある中継の絶対パスに置き換えてください。</p>
<p>書いた後に Claude Desktop を起動し直すと、areka のツールが並びます。
窓を閉じるだけでは Claude Desktop は終了しません。タスクバーの通知領域（時計の近く）にある Claude のアイコンから終了してから、起動し直してください。
Claude Desktop を areka より先に起動していても、areka のツールが並びます（中継が、前に areka から受け取った答えの控えか、控えがまだ無ければ自分で持っている一覧で答えます）。ツールを使うには areka を起動してください。起動すれば、Claude Desktop を起動し直さなくても使えます。</p>

<h2>areka 独自のツール</h2>
<p>SSP と同じツールに加えて、SSP に無い次のツールを出しています。</p>
<ul>
<li><code>check_script</code> — 台本を再生せずに確かめ、areka で効かないタグ・コマンド、今のシェルとバルーンに無い ID を位置つきで返し、演技を超えるタグ 1 つにつき段（impact の high か medium）の 1 行を足す（ゴーストには何もさせない）</li>
<li><code>set_property</code> — 名前を指定して値を書く（書いてよい名前は areka が決める・書いた値は get_property で読み返せる）</li>
<li><code>wait_user_response</code> — 利用者の選択・アンカーの答えとゴーストへのマウスの操作を since_id の続きから返し、最大 8 秒待てる（時刻は協定世界時）</li>
<li><code>query_shiori</code> — ゴーストへデータを添えてイベントを送り、応答のヘッダに入ったデータを受け取る（X-MCP-PassThru- に対応したゴーストだけが答える。台本が返ると再生する）</li>
</ul>
</body>
</html>
"##;

#[test]
fn the_page_with_the_bridge_beside_areka_is_the_recorded_text() {
    let bridge = Path::new(r"C:\Program Files\R&D tools\areka-mcp-bridge.exe");
    assert_eq!(help_html(12345, Some(BridgeView::Path(bridge))), BESIDE);
}

#[test]
fn the_page_without_the_bridge_path_is_the_recorded_text() {
    assert_eq!(help_html(9801, None), UNKNOWN);
}
