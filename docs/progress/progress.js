// Draws the progress page: first from the saved copy, then from GitHub.
import { addMerged, DESKTOP_ISSUE, fetchMerged, fetchSteps, RENDERER_ISSUE } from "./github.js";

const DAY = 24 * 60 * 60 * 1000;
const STATE_NAMES = { done: "Done", partial: "In progress", missing: "Missing" };

const byId = (id) => document.getElementById(id);
const formatDate = (value, options) =>
  new Intl.DateTimeFormat("en-GB", { timeZone: "UTC", day: "numeric", month: "short", ...options }).format(new Date(value));
const stateOf = (step) => (step.done ? "done" : "missing");

// Text from GitHub only ever becomes a text node, never markup.
function element(tag, className = "", ...children) {
  const node = document.createElement(tag);
  node.className = className;
  node.append(...children);
  return node;
}

function link(text, url) {
  if (!url?.startsWith("https://github.com/")) return text;
  const node = element("a", "", text);
  node.href = url;
  return node;
}

function listItem({ text, state, url, detail }) {
  const mark = element("i", `state ${state}`);
  mark.role = "img";
  mark.ariaLabel = STATE_NAMES[state];
  return element("li", state, mark, element("div", "", link(text, url), ...(detail ? [element("small", "", detail)] : [])));
}

const countDone = (items) => items.filter((item) => item.state === "done").length;
const itemsOf = (release) => [...release.deliverables, ...release.gate];

function progressBar(items) {
  const bar = element("span", "bar");
  for (const state of ["done", "partial"]) {
    const part = element("i", state);
    part.style.width = `${(100 * items.filter((item) => item.state === state).length) / items.length}%`;
    bar.append(part);
  }
  return bar;
}

function drawRelease(release, index) {
  const items = itemsOf(release);
  const button = element("button", "release",
    element("span", "", element("strong", "", release.version), element("small", "", release.name)),
    progressBar(items),
    element("span", "tally", `${countDone(items)} of ${items.length} done`));
  const details = element("div", "items",
    element("div", "", element("h3", "", "Deliverables"), element("ul", "list", ...release.deliverables.map(listItem))),
    element("div", "", element("h3", "", "Exit gate"), element("ul", "list", ...release.gate.map(listItem))));
  details.id = `release-${index}`;
  details.hidden = release.version !== "v0.1";
  button.type = "button";
  button.setAttribute("aria-controls", details.id);
  button.ariaExpanded = String(!details.hidden);
  button.addEventListener("click", () => {
    details.hidden = !details.hidden;
    button.ariaExpanded = String(!details.hidden);
  });
  return element("div", "", button, details);
}

function drawPlan({ today, releases }) {
  const first = itemsOf(releases.find((release) => release.version === "v0.1"));
  byId("first-done").textContent = countDone(first);
  byId("first-total").textContent = first.length;
  byId("release-list").replaceChildren(...releases.map(drawRelease));
  for (const state of Object.keys(STATE_NAMES)) {
    byId(`today-${state}`).replaceChildren(...today.filter((item) => item.state === state).map(listItem));
  }
}

function drawSteps(desktop, renderer) {
  const doneFirst = (steps) => [...steps].sort((a, b) => b.done - a.done);
  const isDone = (step) => step.done;
  const rendererStarted = renderer.some(isDone);
  const desktopState = (step) => (!step.done && rendererStarted && step.url.endsWith(`/${RENDERER_ISSUE}`) ? "partial" : stateOf(step));

  byId("steps-done").textContent = desktop.filter(isDone).length;
  byId("steps-total").textContent = desktop.length;
  byId("cells").replaceChildren(...doneFirst(desktop).map((step) => element("i", stateOf(step))));
  byId("desktop-steps").replaceChildren(...doneFirst(desktop).map((step) => listItem({ ...step, state: desktopState(step) })));
  byId("renderer-done").textContent = renderer.filter(isDone).length;
  byId("renderer-total").textContent = renderer.length;
  byId("renderer-steps").replaceChildren(...doneFirst(renderer).map((step) => listItem({ ...step, state: stateOf(step) })));
}

function drawActivity({ mergedPerDay, latest }) {
  const days = Object.keys(mergedPerDay).sort();
  const [first, last] = [Date.parse(days[0]), Date.parse(days.at(-1))];
  const counts = Object.values(mergedPerDay);
  const most = Math.max(...counts);
  const describe = (time, count) => `${formatDate(time)}: ${count} ${count === 1 ? "change" : "changes"}`;
  const busiest = describe(days.find((day) => mergedPerDay[day] === most), most);
  const bars = [];
  for (let time = first; time <= last; time += DAY) {
    const count = mergedPerDay[new Date(time).toISOString().slice(0, 10)] ?? 0;
    const bar = element("i");
    bar.style.setProperty("--share", `${(100 * count) / most}%`);
    bar.addEventListener("pointerenter", () => { byId("chart-value").textContent = describe(time, count); });
    bars.push(bar);
  }
  byId("chart").replaceChildren(...bars);
  byId("chart").onpointerleave = () => { byId("chart-value").textContent = busiest; };
  byId("chart").ariaLabel = `Merged changes per day. ${days.map((day) => describe(day, mergedPerDay[day])).join("; ")}`;
  byId("chart-start").textContent = formatDate(first);
  byId("chart-value").textContent = busiest;
  byId("chart-end").textContent = formatDate(last);
  byId("merged-total").textContent = counts.reduce((sum, count) => sum + count, 0);
  byId("latest").replaceChildren(...latest.map((change) =>
    element("li", "", link(change.title, change.url), element("span", "", `${change.repository} #${change.number}, ${formatDate(change.mergedAt)}`))));
}

async function refresh(saved) {
  const [desktop, renderer, merged] = await Promise.allSettled([
    fetchSteps(DESKTOP_ISSUE), fetchSteps(RENDERER_ISSUE), fetchMerged(saved.takenAt.slice(0, 10)),
  ]);
  if (desktop.status === "fulfilled" && renderer.status === "fulfilled") drawSteps(desktop.value, renderer.value);
  if (merged.status === "fulfilled") drawActivity(addMerged(saved, merged.value));
  return [desktop, renderer, merged].every((result) => result.status === "fulfilled");
}

async function main() {
  const response = await fetch("data.json");
  if (!response.ok) throw new Error(`data.json: ${response.status}`);
  const data = await response.json();
  const saved = data.github;
  drawPlan(data);
  drawSteps(saved.desktopSteps, saved.rendererSteps);
  drawActivity(saved);
  byId("source").textContent = (await refresh(saved))
    ? "Steps and changes were read from GitHub just now. Releases are updated by hand."
    : `GitHub did not answer, so some numbers are from ${formatDate(saved.takenAt, { year: "numeric" })}.`;
}

main().catch((error) => {
  console.error(error);
  byId("source").textContent = "The progress data could not be loaded. Please try again later.";
});
