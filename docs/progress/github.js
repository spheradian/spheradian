// Reads the public progress data from GitHub. No token, no cookies.

const API = "https://api.github.com";
const WEB = "https://github.com/spheradian/spheradian/issues";

// Listed one by one, so that a private repository can never appear here.
export const REPOSITORIES = [
  "spheradian/spheradian",
  "spheradian/spheradianos",
  "mendsec/spheradian-workstation",
  "spheradian/.github",
  "spheradian/files",
];
export const DESKTOP_ISSUE = 95;
export const RENDERER_ISSUE = 114;

/** The checkboxes of an Issue, as steps with a link to their evidence. */
export function parseSteps(body, issue) {
  return [...body.matchAll(/^- \[([ xX])\] (.+?)\r?$/gm)].map(([, mark, text]) => {
    const reference = text.match(/\s*\(#(\d+)\)$/);
    return {
      text: (reference ? text.slice(0, reference.index) : text).replaceAll("`", ""),
      done: mark !== " ",
      url: `${WEB}/${reference ? reference[1] : issue}`,
    };
  });
}

/** Turns a page of search results into merged changes, newest first. */
export function parseMerged(items) {
  return items
    .filter((item) => item.pull_request?.merged_at)
    .map((item) => ({
      repository: item.repository_url.split("/").pop(),
      number: item.number,
      title: item.title,
      url: item.html_url,
      mergedAt: item.pull_request.merged_at,
      bot: item.user?.type === "Bot",
    }))
    .sort((a, b) => b.mergedAt.localeCompare(a.mergedAt));
}

/** Adds the changes merged after the saved copy was taken. */
export function addMerged(saved, fresh) {
  const added = fresh.filter((change) => change.mergedAt > saved.takenAt);
  const mergedPerDay = { ...saved.mergedPerDay };
  for (const { mergedAt } of added) {
    const day = mergedAt.slice(0, 10);
    mergedPerDay[day] = (mergedPerDay[day] ?? 0) + 1;
  }
  const latest = [...added.filter((change) => !change.bot), ...saved.latest];
  return { mergedPerDay, latest: latest.slice(0, saved.latest.length) };
}

async function get(path) {
  const response = await fetch(API + path, {
    headers: { Accept: "application/vnd.github+json" },
    credentials: "omit",
    signal: AbortSignal.timeout(8000),
  });
  if (!response.ok) throw new Error(`GitHub answered ${response.status}`);
  return response.json();
}

export async function fetchSteps(issue) {
  const steps = parseSteps((await get(`/repos/${REPOSITORIES[0]}/issues/${issue}`)).body ?? "", issue);
  if (steps.length === 0) throw new Error(`Issue ${issue} has no steps`);
  return steps;
}

/** The newest 100 changes merged since a date, which is all one request gives. */
export async function fetchMerged(since, page = 1) {
  const query = ["is:pr", "is:merged", `merged:>=${since}`, ...REPOSITORIES.map((name) => `repo:${name}`)].join(" ");
  const parameters = new URLSearchParams({ q: query, sort: "updated", order: "desc", per_page: 100, page });
  return parseMerged((await get(`/search/issues?${parameters}`)).items);
}
