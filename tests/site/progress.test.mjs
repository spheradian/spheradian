// Run with: node --test tests/site/progress.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { addMerged, parseMerged, parseSteps, REPOSITORIES } from "../../docs/progress/github.js";

const data = JSON.parse(readFileSync(new URL("../../docs/progress/data.json", import.meta.url)));

test("steps come from the checkboxes, with their own Issue as evidence", () => {
  const body = "Intro\r\n- [x] Move windows (#82)\r\n- [ ] `--mode=2d` uses it\r\n- not a step\r\n";
  assert.deepEqual(parseSteps(body, 95), [
    { text: "Move windows", done: true, url: "https://github.com/spheradian/spheradian/issues/82" },
    { text: "--mode=2d uses it", done: false, url: "https://github.com/spheradian/spheradian/issues/95" },
  ]);
});

const result = (number, mergedAt, type = "User") => ({
  number,
  title: `Change ${number}`,
  html_url: `https://github.com/spheradian/files/pull/${number}`,
  repository_url: "https://api.github.com/repos/spheradian/files",
  user: { type },
  pull_request: { merged_at: mergedAt },
});

test("only merged changes count, newest first", () => {
  const items = [result(1, "2026-01-01T00:00:00Z"), result(2, null), result(3, "2026-01-02T00:00:00Z")];
  assert.deepEqual(parseMerged(items).map((change) => change.number), [3, 1]);
});

test("changes in the saved copy are not counted twice, and bots are not listed", () => {
  const saved = { takenAt: "2026-01-02T12:00:00Z", mergedPerDay: { "2026-01-02": 4 }, latest: [{ number: 9 }, { number: 8 }] };
  const fresh = parseMerged([
    result(9, "2026-01-02T11:00:00Z"),
    result(10, "2026-01-02T13:00:00Z"),
    result(11, "2026-01-03T00:00:00Z", "Bot"),
  ]);
  const { mergedPerDay, latest } = addMerged(saved, fresh);
  assert.deepEqual(mergedPerDay, { "2026-01-02": 5, "2026-01-03": 1 });
  assert.deepEqual(latest.map((change) => change.number), [10, 9]);
});

test("the saved data is complete and links only to public repositories", () => {
  const states = new Set(["done", "partial", "missing"]);
  const items = [...data.today, ...data.releases.flatMap((release) => [...release.deliverables, ...release.gate])];
  for (const item of items) assert.ok(item.text && states.has(item.state), JSON.stringify(item));
  for (const [, url] of JSON.stringify(data).matchAll(/"url":"([^"]+)"/g)) {
    assert.ok(REPOSITORIES.some((name) => url.startsWith(`https://github.com/${name}/`)), url);
  }
});

test("the releases carry no dates, which are not public", () => {
  for (const release of data.releases) {
    assert.deepEqual(Object.keys(release).sort(), ["deliverables", "gate", "name", "version"]);
    assert.doesNotMatch(JSON.stringify(release), /\b20\d\d\b/);
  }
});
