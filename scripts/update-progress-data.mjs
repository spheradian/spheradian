#!/usr/bin/env node
// Renews the saved copy of the GitHub data in docs/progress/data.json. The page
// shows it when the GitHub API does not answer. `today` and `releases` in that
// file are edited by hand, and this script leaves them as they are.
import { readFileSync, writeFileSync } from "node:fs";
import { addMerged, DESKTOP_ISSUE, fetchMerged, fetchSteps, RENDERER_ISSUE } from "../docs/progress/github.js";

const file = new URL("../docs/progress/data.json", import.meta.url);
const data = JSON.parse(readFileSync(file));
const takenAt = new Date().toISOString();

const merged = [];
for (let page = 1, results; page === 1 || results.length === 100; page++) {
  results = await fetchMerged("2026-01-01", page);
  merged.push(...results);
}
merged.sort((a, b) => b.mergedAt.localeCompare(a.mergedAt));

const { mergedPerDay } = addMerged({ takenAt: "", mergedPerDay: {}, latest: [] }, merged);
data.github = {
  takenAt,
  desktopSteps: await fetchSteps(DESKTOP_ISSUE),
  rendererSteps: await fetchSteps(RENDERER_ISSUE),
  mergedPerDay: Object.fromEntries(Object.entries(mergedPerDay).sort()),
  latest: merged.filter((change) => !change.bot).slice(0, 7),
};
writeFileSync(file, `${JSON.stringify(data, null, 2)}\n`);
console.log(`Saved ${merged.length} merged changes.`);
