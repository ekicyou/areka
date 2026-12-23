import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";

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
