// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// Whether a pull request changes only files that neither the program nor its tests are made of (the READMEs, docs/, the
// license notices, the workflows that are not its CI), so that CI (.github/workflows/ci.yml) can leave out clippy and
// the tests, and the runners of macOS and Windows (4rtofl/Gasho.Epic#2221). As Gasho.Epic's scripts/ci/light.ts.
//
// ci.yml runs it on a pull request, at the merge commit actions/checkout leaves, with the merge commit's parents there
// (fetch-depth: 2). It compares the merge commit with its first parent, main's side, which is what the merge changes.
// It writes `light=true` to GITHUB_OUTPUT only when it is sure; anything else, a failure too, leaves the output empty,
// and everything runs.
//
// ci.yml runs main's copy of this file (`git show HEAD^1:scripts/ci-light.ts`), so that a pull request that rewrites it
// is judged by the one before. So it stays in one file, and imports nothing but Node's own modules.
//
// Environment: HEAD_SHA (the pull request's head, the merge commit's second parent), GITHUB_OUTPUT, GITHUB_STEP_SUMMARY.
import { execFileSync } from "node:child_process";
import fs from "node:fs";

/**
 * The files that may change with nothing built or tested. Put one here only after looking for what reads it (include_str!
 * and the like in src/ and tests/, the scripts, macos/scripts/, the workflows); when in doubt, leave it out.
 */
const LIGHT_FILES = [
  "LICENSE",
  "REUSE.toml",
  ".github/chusai.json",
  ".github/workflows/chusai.yml",
  ".github/workflows/sub-pr-auto-merge.yml",
];
const LIGHT_FOLDERS = ["docs/", "assets/readme/", "LICENSES/", ".github/ISSUE_TEMPLATE/"];
/** README.md, CONTRIBUTING.md and the others beside them, not those of a folder. */
const ROOT_MARKDOWN = /^[^/]+\.md$/;

export function isLight(file: string): boolean {
  return LIGHT_FILES.includes(file) || LIGHT_FOLDERS.some((folder) => file.startsWith(folder)) || ROOT_MARKDOWN.test(file);
}

export interface Judgement {
  light: boolean;
  /** Why, in a line for the log. */
  reason: string;
  /** What changed, when light. */
  files: string[];
}

const full = (reason: string): Judgement => ({ light: false, reason, files: [] });

/**
 * `raw`: what `git diff-tree -r -z --raw --no-renames` says of the two commits: a file that moved is one deleted and one
 * added, so both its names are looked at.
 */
export function judge(raw: string): Judgement {
  if (!raw.endsWith("\0")) return full("cannot read what changed");
  const fields = raw.slice(0, -1).split("\0");
  if (fields.length % 2) return full("cannot read what changed");
  const files: string[] = [];
  for (let i = 0; i < fields.length; i += 2) {
    const file = fields[i + 1];
    const modes = /^:(\d{6}) (\d{6}) [0-9a-f]{40,64} [0-9a-f]{40,64} [AMD]$/.exec(fields[i]);
    if (!modes || !file) return full("cannot read what changed");
    // 000000: no file before, or after. Not a link, a program or a submodule.
    if (!modes.slice(1).every((mode) => mode === "100644" || mode === "000000")) return full(`${JSON.stringify(file)} is not a plain file`);
    if (!isLight(file)) return full(`${JSON.stringify(file)} is not on the list`);
    files.push(file);
  }
  return { light: true, reason: "every file that changed is on the list", files };
}

function main(): void {
  const git = (...args: string[]) => execFileSync("git", args, { encoding: "utf8", maxBuffer: 64 << 20 });
  const [, ...parents] = git("rev-list", "--parents", "-n", "1", "HEAD").trim().split(" ");
  const judgement =
    parents.length === 2 && parents[1] === process.env.HEAD_SHA
      ? judge(git("diff-tree", "-r", "-z", "--raw", "--no-renames", "--no-abbrev", "--ignore-submodules=none", parents[0], "HEAD"))
      : full("HEAD is not the merge of main and the pull request's head");
  if (!judgement.light) return console.log(`everything runs: ${judgement.reason}`);
  const text = `clippy and the tests are left out: ${judgement.reason} (scripts/ci-light.ts)`;
  console.log(text);
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${text}\n\n${judgement.files.map((f) => `- \`${f}\``).join("\n")}\n`);
  if (process.env.GITHUB_OUTPUT) fs.appendFileSync(process.env.GITHUB_OUTPUT, "light=true\n");
}

if (import.meta.main) main();
