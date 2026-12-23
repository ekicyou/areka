import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { checkDocument, checkPages, checkSearch, readBook } from "./build.mjs";

const { tokenize } = createRequire(import.meta.url)("../theme/search.js");

test("語の切り方", async (t) => {
  const cases = [
    ["（%LOCALAPPDATA%）", ["localappdata"]],
    ["「SSP」", ["ssp"]],
    ["--sstp-listen", ["sstp", "listen"]],
    ["areka.exe", ["areka", "exe"]],
    ["AREKA_ROOT", ["areka", "root"]],
    ["交代モード", ["交代", "代モ", "モー", "ード"]],
    ["色々、ゴースト", ["色々", "ゴー", "ース", "スト"]],
    ["ＳＳＰ", ["ssp"]],
    ["ｺﾞｰｽﾄ", ["ゴー", "ース", "スト"]],
    ["0.4.5 から", ["0", "4", "5", "から"]],
    ["SSPの絵", ["ssp", "の絵"]],
    ["絵", ["絵"]],
    ["", []],
    [null, []],
    [undefined, []],
  ];
  for (const [text, expected] of cases) {
    await t.test(String(text) || "空文字", () => {
      assert.deepEqual(tokenize(text), expected);
    });
  }
});

const TARGET = fileURLToPath(new URL("../../target/", import.meta.url));
const SCRIPTS = '<script src="elasticlunr-1.min.js"></script><script src="theme/search-1.js"></script>';

function sampleBook(t, main, scripts = SCRIPTS) {
  mkdirSync(TARGET, { recursive: true });
  const dir = mkdtempSync(join(TARGET, "manual-test-"));
  t.after(() => rmSync(dir, { recursive: true }));
  writeFileSync(join(dir, "index.html"), `<main>${main}</main>${scripts}`);
  writeFileSync(join(dir, "usage.html"), `<main><h2 id="終了する">終了する</h2></main>${SCRIPTS}`);
  writeFileSync(join(dir, "404.html"), '<main><a href="none.html">x</a></main>');
  writeFileSync(join(dir, "face.png"), "");
  return readBook(dir);
}

test("頁の検査", async (t) => {
  const cases = [
    ["頁へのリンク", '<a href="usage.html">x</a>', []],
    ["見出しへのリンク", '<a class="x" href="usage.html#終了する">x</a>', []],
    ["符号化した見出しへのリンク", `<a href="usage.html#${encodeURIComponent("終了する")}">x</a>`, []],
    ["同じ頁の見出しへのリンク", '<h2 id="起動"><a href="#起動">x</a></h2>', []],
    ["リポジトリのファイルへのリンク", '<a href="https://github.com/ekicyou/areka/blob/main/README.md">x</a>', []],
    ["ほかの外部の URL", '<a href="https://ekicyou.github.io/ghost_dev/emo2/">x</a>', []],
    ["コードとして書いたタグ", '<code>&lt;a href="none.html"&gt;</code>', []],
    ["絵", '<img src="face.png" alt="顔 > 絵">', []],
    ["無い頁", '<a href="none.html">x</a>', ["index.html: 行き先の頁かファイルが無い: none.html"]],
    ["本の外への相対リンク", '<a href="../doc/a.html">x</a>', ["index.html: 行き先の頁かファイルが無い: ../doc/a.html"]],
    ["無い見出し", '<a href="usage.html#無い">x</a>', ["index.html: 行き先の見出しが無い: usage.html#無い"]],
    ["同じ頁の無い見出し", '<a href="#無い">x</a>', ["index.html: 行き先の見出しが無い: #無い"]],
    [
      "リポジトリに無いファイル",
      '<a href="https://github.com/ekicyou/areka/blob/main/none.md">x</a>',
      ["index.html: リポジトリにファイルが無い: https://github.com/ekicyou/areka/blob/main/none.md"],
    ],
    ["2 回書かれた無い絵", '<img src="none.png" alt="顔"><img src="none.png" alt="顔">', ["index.html: 行き先の頁かファイルが無い: none.png"]],
    ["空の代替テキスト", '<img src="face.png" alt="">', ["index.html: 代替テキストが無い: face.png"]],
    ["代替テキストの書き忘れ", '<img src="face.png">', ["index.html: 代替テキストが無い: face.png"]],
    ["絵の指定の書き忘れ", '<img src="" alt="顔">', ["index.html: 絵のファイルの指定が無い: "]],
    ["内部用の起動オプション", "<code>--extra-ghost</code>", ["index.html: 内部用の起動オプションが在る: extra-ghost"]],
  ];
  for (const [name, main, expected] of cases) {
    await t.test(name, (t) => assert.deepEqual(checkPages(sampleBook(t, main)), expected));
  }
  await t.test("切り方を elasticlunr より先に読む頁", (t) => {
    const scripts = SCRIPTS.replace(/(<script.*?<\/script>)(.*)/, "$2$1");
    assert.deepEqual(checkPages(sampleBook(t, "", scripts)), ["index.html: elasticlunr より後に読んでいない: theme/search.js"]);
  });
});

test("文書の検査", async (t) => {
  const book = sampleBook(t, "");
  const url = "https://ekicyou.github.io/areka/";
  const cases = [
    [`マニュアル（${url}）と「${url}usage.html」、${url}usage.html。`, []],
    [`See ${url}usage.html. (${url}usage.html#終了する)`, []],
    ["https://ekicyou.github.io/areka を開く", []],
    ["https://ekicyou.github.io/ghost_dev/emo2/ と https://ekicyou.github.io/areka-x/", []],
    [`詳しくは ${url}none.html。`, [`README.md: 行き先の頁かファイルが無い: ${url}none.html`]],
    [`${url}none.htmlを見る`, [`README.md: 行き先の頁かファイルが無い: ${url}none.html`]],
    [`[x](${url}usage.html#無い)、`, [`README.md: 行き先の見出しが無い: ${url}usage.html#無い`]],
  ];
  for (const [text, expected] of cases) {
    await t.test(text, () => assert.deepEqual(checkDocument("README.md", text, book), expected));
  }
});

test("検索の検査", () => {
  const sections = [{ url: "usage.html#終了する", title: "終了する", body: "（ＳＳＰ）を a で" }];
  const asked = [];
  const search = (word) => {
    asked.push(word);
    return sections;
  };
  assert.deepEqual(checkSearch(sections, search), []);
  assert.deepEqual(asked, ["終了する", "ＳＳＰ", "a"]);
  assert.deepEqual(checkSearch(sections, () => []), [
    "usage.html#終了する: 検索の結果に自分の節が出ない: 終了する",
    "usage.html#終了する: 検索の結果に自分の節が出ない: ＳＳＰ",
    "usage.html#終了する: 検索の結果に自分の節が出ない: a",
  ]);
});
