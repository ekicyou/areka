// 検索の語の切り方。頁では elasticlunr の切り方を置き換え、索引を作る道具からは require で読む。
function tokenize(text) {
  const runs = (text ?? "")
    .normalize("NFKC")
    .toLowerCase()
    .match(/[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}ー]+|[a-z0-9]+/gu);
  return (runs ?? []).flatMap((run) => {
    const chars = [...run];
    if (/^[a-z0-9]/.test(run) || chars.length === 1) return [run];
    return chars.slice(1).map((char, i) => chars[i] + char);
  });
}

if (typeof module === "undefined") {
  window.elasticlunr.tokenizer = tokenize;
} else {
  module.exports = { tokenize };
}
