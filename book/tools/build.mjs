// マニュアルを組み立て、検索の索引を日本語の切り方で作り直し、リンク・絵・検索を確かめる。
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";

const require = createRequire(import.meta.url);
const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const OUT = join(ROOT, "target/book");
const SITE = "https://ekicyou.github.io/areka/";
const SITE_URL = /https?:\/\/ekicyou\.github\.io\/areka(?![\w-])(?:\/[\w./%~-]*)?(?:#[\p{L}\p{N}_%-]*)?/gu;
const REPO = "https://github.com/ekicyou/areka/blob/main/";
// search.js の切り方の誤りに気付けるように、語の取り出し方はここに別に持つ。
const WORD = /[ぁ-ゖァ-ヺｦ-ﾟ一-鿿㐀-䶿々ー]{2,}|[A-Za-z0-9Ａ-Ｚａ-ｚ０-９]+/g;

export function readBook(dir) {
  const files = new Set(readdirSync(dir, { recursive: true }).map((file) => file.replaceAll("\\", "/")));
  const pages = new Map();
  for (const name of files) {
    if (!name.endsWith(".html") || name === "404.html" || name === "toc.html") continue;
    const html = readFileSync(join(dir, name), "utf8");
    const main = html.match(/<main>([^]*)<\/main>/)?.[1];
    if (main === undefined) throw new Error(`${name}: <main> が無い`);
    // 属性の値には「>」がそのまま入るので、引用符の中を飛ばして読む。
    const tags = [...main.replace(/<!--[^]*?-->/g, "").matchAll(/<([a-z][a-z0-9]*)((?:"[^"]*"|[^">])*)>/g)].map(
      ([, tag, attrs]) => ({ tag, ...Object.fromEntries([...attrs.matchAll(/\s([a-z-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]])) }),
    );
    pages.set(name, { html, main, tags, ids: new Set(tags.map((tag) => tag.id)) });
  }
  return { files, pages };
}

function decode(text) {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

function linkProblem(link, page, { files, pages }) {
  if (link.startsWith(REPO)) {
    const path = decode(link.slice(REPO.length).split(/[?#]/)[0]);
    return existsSync(join(ROOT, path)) ? null : "リポジトリにファイルが無い";
  }
  const site = new URL(SITE);
  const url = new URL(link, SITE + page);
  const inside = url.host === site.host && `${url.pathname}/`.startsWith(site.pathname);
  if (!inside && /^([a-z][a-z0-9+.-]*:|\/\/)/i.test(link)) return null;
  const path = decode(url.pathname.slice(site.pathname.length)) || "index.html";
  if (!inside || !files.has(path)) return "行き先の頁かファイルが無い";
  const id = decode(url.hash.slice(1));
  return !id || pages.get(path)?.ids.has(id) ? null : "行き先の見出しが無い";
}

export function checkPages(book) {
  const problems = new Set();
  for (const [name, { html, main, tags }] of book.pages) {
    const report = (reason, target) => reason && problems.add(`${name}: ${reason}: ${target}`);
    for (const { tag, href, src, alt } of tags) {
      if (tag === "a" && href !== undefined) report(linkProblem(href, name, book), href);
      if (tag === "img") {
        report(src ? linkProblem(src, name, book) : "絵のファイルの指定が無い", src);
        if (!alt?.trim()) report("代替テキストが無い", src);
      }
    }
    if (main.includes("extra-ghost")) report("内部用の起動オプションが在る", "extra-ghost");
    if (!/<script src="[^"]*elasticlunr-[^]*<script src="[^"]*theme\/search-/.test(html)) {
      report("elasticlunr より後に読んでいない", "theme/search.js");
    }
  }
  return [...problems];
}

export function checkDocument(name, text, book) {
  const urls = new Set((text.match(SITE_URL) ?? []).map((url) => url.replace(/\.+$/, "")));
  return [...urls].flatMap((url) => {
    const reason = linkProblem(url, "", book);
    return reason ? [`${name}: ${reason}: ${url}`] : [];
  });
}

export function checkSearch(sections, search) {
  const found = new Map();
  return sections.flatMap((section) =>
    [...new Set(`${section.title}\n${section.body}`.match(WORD))].flatMap((word) => {
      if (!found.has(word)) found.set(word, new Set(search(word).map((result) => result.url)));
      return found.get(word).has(section.url) ? [] : [`${section.url}: 検索の結果に自分の節が出ない: ${word}`];
    }),
  );
}

function onlyFile(files, pattern) {
  const found = [...files].filter((file) => pattern.test(file));
  if (found.length !== 1) throw new Error(`target/book の ${pattern} が 1 つでない: ${found.join(", ")}`);
  return join(OUT, found[0]);
}

function rebuildSearch({ files }) {
  const path = onlyFile(files, /^searchindex-[^/]*\.js$/);
  const elasticlunr = require(onlyFile(files, /^elasticlunr-[^/]*\.js$/));
  elasticlunr.tokenizer = require("../theme/search.js").tokenize;

  const window = { search: {} };
  runInNewContext(readFileSync(path, "utf8"), { window });
  const config = window.search;
  const docs = Object.values(config.index.documentStore.docs);
  if (docs.length === 0) throw new Error("検索の索引に節が 1 つも無い");

  // 既定の処理は英語の語尾と頻出語を落とすので、何も通さない索引にする。
  const index = new elasticlunr.Index();
  index.setRef(config.index.ref);
  config.index.fields.forEach((field) => index.addField(field));
  docs.forEach((doc) => index.addDoc(doc));
  config.index = index;
  const json = JSON.stringify(config);
  writeFileSync(path, `window.search = Object.assign(window.search, ${json});\n`);

  const { index: saved, doc_urls, search_options, results_options } = JSON.parse(json);
  const loaded = elasticlunr.Index.load(saved);
  const sections = docs.map((doc) => ({ url: doc_urls[doc.id], title: doc.title, body: doc.body }));
  return checkSearch(sections, (word) =>
    loaded
      .search(word, search_options)
      .slice(0, results_options.limit_results)
      .map(({ ref }) => ({ url: doc_urls[ref] })),
  );
}

function main() {
  execFileSync("mdbook", ["build", join(ROOT, "book")], { stdio: "inherit" });
  copyFileSync(join(ROOT, "crates/areka/icon/social-preview.png"), join(OUT, "social-preview.png"));
  const book = readBook(OUT);
  const winget = readdirSync(join(ROOT, "dist/winget")).filter((name) => /\.locale\..+\.yaml$/.test(name));
  if (winget.length === 0) throw new Error("dist/winget に案内文が無い");
  const documents = ["dist/README.txt", "README.md", ...winget.map((name) => `dist/winget/${name}`)];
  const problems = [
    ...checkPages(book),
    ...documents.flatMap((name) => checkDocument(name, readFileSync(join(ROOT, name), "utf8"), book)),
    ...rebuildSearch(book),
  ];
  problems.forEach((problem) => console.error(problem));
  if (problems.length > 0) process.exitCode = 1;
}

// import.meta.main は Node 24 より古いと無く、黙って何もせずに終わってしまう。
if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) main();
