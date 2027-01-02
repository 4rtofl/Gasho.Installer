// SPDX-FileCopyrightText: 2027 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// What ATDD (.github/workflows/atdd.yml) says of a pull request's tests (4rtofl/Gasho.Epic#2309): scripts/atdd.ts is
// run as the workflow runs it, on git repositories made here, and its report is read. The number at the head of a name
// is the condition of 4rtofl/Gasho.Installer#66 it checks.
//
// The Rust cases run the real cargo on a crate without dependencies in CI, and a stand-in that answers in its form
// elsewhere: nothing is built by hand (CONTRIBUTING.md).
// node --test scripts/atdd.test.ts
import assert from "node:assert/strict";
import { execFile, execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { after, describe, test } from "node:test";
import { ROOT } from "./cargo.ts";

const temp = fs.mkdtempSync(path.join(os.tmpdir(), "atdd-test-"));
after(() => fs.rmSync(temp, { recursive: true, force: true }));

// ---- a pull request ----

type Files = Record<string, string | null>;

class Repo {
  readonly dir = fs.mkdtempSync(path.join(temp, "repo-"));
  readonly base: string;
  constructor(files: Files) {
    this.git("init", "-q", "-b", "main");
    this.base = this.commit(files);
  }
  git(...args: string[]): string {
    const identity = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"];
    return execFileSync("git", [...identity, ...args], { cwd: this.dir, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  }
  /** Writes the files (null: deletes one), and commits them. */
  commit(files: Files): string {
    for (const [name, text] of Object.entries(files)) {
      const file = path.join(this.dir, name);
      if (text === null) fs.rmSync(file);
      else {
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, text);
      }
    }
    this.git("add", "-A");
    this.git("commit", "-q", "-m", "c");
    return this.git("rev-parse", "HEAD");
  }
}

interface Report {
  text: string;
  /** What it wrote to GITHUB_OUTPUT. */
  output: string;
  /** What a section says: the line of its result, and the rows of its table. */
  red: Section;
  mutation: Section;
  /** How many times the tests of the fixture were started (runs() in them). */
  runs: number;
}
interface Section {
  result: string;
  rows: string[][];
  text: string;
}

function section(text: string, title: string): Section {
  const body = text.split(/^## /m).find((s) => s.startsWith(`${title}\n`)) ?? "";
  const rows = body
    .split("\n")
    .filter((l) => l.startsWith("| "))
    .slice(1)
    .map((l) => l.slice(2, -2).split(" | "));
  return { result: /^結果：(.*)$/m.exec(body)?.[1] ?? "", rows, text: body };
}

interface Options {
  body?: string;
  base?: string;
  dir?: string;
  env?: Record<string, string>;
}

/** Runs scripts/atdd.ts at the head of `repo`, as atdd.yml does. */
async function atdd(repo: Repo, args: string[], options: Options = {}): Promise<Report> {
  const out = fs.mkdtempSync(path.join(temp, "out-"));
  const file = (name: string, text = "") => {
    fs.writeFileSync(path.join(out, name), text);
    return path.join(out, name);
  };
  const env = {
    ...process.env,
    PATH: `${cargo()}${path.delimiter}${process.env.PATH}`,
    BASE_SHA: options.base ?? repo.base,
    HEAD_SHA: repo.git("rev-parse", "HEAD"),
    GITHUB_EVENT_PATH: file("event.json", JSON.stringify({ pull_request: { body: options.body ?? "" } })),
    GITHUB_STEP_SUMMARY: file("summary.md"),
    GITHUB_OUTPUT: file("output"),
    GITHUB_TOKEN: "not-for-tests",
    GH_TOKEN: "not-for-tests",
    RUNS: file("runs"),
    ...options.env,
  };
  const said = await new Promise<string>((resolve) => {
    execFile(process.execPath, [path.join(ROOT, "scripts/atdd.ts"), ...args], { cwd: options.dir ?? repo.dir, env, maxBuffer: 64 << 20 }, (_, stdout, stderr) =>
      resolve(stdout + stderr),
    );
  });
  const read = (name: string) => fs.readFileSync(path.join(out, name), "utf8");
  const text = read("summary.md");
  assert.ok(text.startsWith("# ATDD"), `no report:\n${said}`);
  return { text, output: read("output"), red: section(text, "Red–Green"), mutation: section(text, "ミューテーションテスト"), runs: read("runs").length };
}

// ---- the fixture of Node.js ----

const TEST = "scripts/limit.test.ts";
const nodeTests = (...tests: string[]) => `import assert from "node:assert/strict";
import fs from "node:fs";
import { describe, test } from "node:test";
import { fits, positive } from "./limit.ts";

fs.appendFileSync(process.env.RUNS!, "r");
${tests.join("")}`;
const POSITIVE = `
test("positive", () => {
  assert.equal(positive(1), true);
  assert.equal(positive(0), false);
});
`;
/** Fails before the limit is there, and says nothing of 10 itself. */
const LARGE = `
describe("fits", () => {
  test("not what is large", () => {
    assert.equal(fits(5), true);
    assert.equal(fits(11), false);
  });
});
`;
const BOUNDARY = `
test("fits the limit itself", () => {
  assert.equal(fits(10), true);
});
`;
const nodeSource = (fits: string) => `export function positive(n: number): boolean {
  return n > 0;
}

export function fits(n: number): boolean {
  return ${fits};
}
`;
const BEFORE = nodeSource("positive(n)");
const AFTER = nodeSource("positive(n) && n <= 10");
const node = (): Repo => new Repo({ "scripts/limit.ts": BEFORE, [TEST]: nodeTests(POSITIVE), "README.md": "a\n" });
const scripts = ["run", "scripts", "linux-x64"];

/** The tests first, and then the source. */
function pull(tests: string, source = AFTER): { repo: Repo; red: string; head: string } {
  const repo = node();
  const red = repo.commit({ [TEST]: tests });
  const head = repo.commit({ "scripts/limit.ts": source });
  return { repo, red, head };
}

/** The mutants of `operator`, as [place, change, result, reason, …]. */
const mutants = (report: Report, operator: string) => report.mutation.rows.filter((r) => r[1].startsWith(`<code>${operator}</code> `));
const LE = "&lt;=";

/** That Red–Green is not a success, nor any test in it, and says why. */
function notRed(report: Report, why: string): void {
  assert.notEqual(report.red.result, "", report.text);
  assert.doesNotMatch(report.red.result, /^\*\*成功\*\*/, report.text);
  for (const row of report.red.rows) assert.notEqual(row[3], "成功", report.text);
  assert.ok(report.red.text.includes(why), `${why} is not in:\n${report.text}`);
}

describe("Red–Green", { concurrency: 4 }, () => {
  test("2: a test that failed before the source and passes after it is a success, with both commits and why it failed", async () => {
    const { repo, red, head } = pull(nodeTests(POSITIVE, LARGE));
    const report = await atdd(repo, scripts);
    assert.match(report.red.result, /^\*\*成功\*\*/, report.text);
    assert.equal(report.red.rows.length, 1, report.text);
    const [name, before, now, verdict, why] = report.red.rows[0];
    assert.equal(name, `<code>${TEST} › fits › not what is large</code>`);
    assert.ok(before.includes(red) && before.includes("失敗"), before);
    assert.ok(now.includes(head) && now.includes("成功"), now);
    assert.equal(verdict, "成功");
    assert.match(why, /true !== false/);
  });
  test("2: each round of tests and source is checked at its own commit", async () => {
    const repo = node();
    const first = repo.commit({ [TEST]: nodeTests(POSITIVE, LARGE) });
    repo.commit({ "scripts/limit.ts": AFTER });
    const ZERO = `\ntest("fits zero", () => {\n  assert.equal(fits(0), true);\n});\n`;
    const second = repo.commit({ [TEST]: nodeTests(POSITIVE, LARGE, ZERO) });
    repo.commit({ "scripts/limit.ts": nodeSource("n >= 0 && n <= 10") });
    const { red, text } = await atdd(repo, scripts);
    assert.match(red.result, /^\*\*成功\*\*/, text);
    assert.deepEqual(red.rows.map((r) => [r[0].includes("fits zero"), r[1].includes(first), r[1].includes(second)]), [[false, true, false], [true, false, true]], text);
  });
  test("2: only the test that was rewritten is looked at, not the others of its file", async () => {
    const repo = new Repo({ "scripts/limit.ts": BEFORE, [TEST]: nodeTests(POSITIVE, BOUNDARY, LARGE.replace("fits(11), false", "fits(11), true")) });
    repo.commit({ [TEST]: nodeTests(POSITIVE, BOUNDARY, LARGE) });
    repo.commit({ "scripts/limit.ts": AFTER });
    const { red, text } = await atdd(repo, scripts);
    assert.match(red.result, /^\*\*成功\*\*/, text);
    assert.deepEqual(red.rows.map((r) => r[0]), [`<code>${TEST} › fits › not what is large</code>`], text);
  });
  test("3: a test that passed before the source is not a success", async () => {
    notRed(await atdd(pull(nodeTests(POSITIVE, BOUNDARY)).repo, scripts), "実装前から成功");
  });
  test("3: one test that passed before the source is enough for the whole not to be a success", async () => {
    const report = await atdd(pull(nodeTests(POSITIVE, LARGE, BOUNDARY)).repo, scripts);
    assert.doesNotMatch(report.red.result, /^\*\*成功\*\*/, report.text);
    assert.deepEqual(report.red.rows.map((r) => r[3]), ["成功", "成功ではない"], report.text);
  });
  test("3: no test changed in the file of tests is not a success", async () => {
    notRed(await atdd(pull(`${nodeTests(POSITIVE)}// a word more\n`).repo, scripts), "対象の試験が 0 件");
  });
  test("3: a test changed after the source is not a success", async () => {
    const { repo } = pull(nodeTests(POSITIVE, LARGE));
    repo.commit({ [TEST]: nodeTests(POSITIVE, LARGE.replace("fits(5)", "fits(6)")) });
    notRed(await atdd(repo, scripts), "試験の変更");
  });
  test("3: a helper of the tests changed after the source is not a success", async () => {
    const helped = (large: number) => nodeTests(POSITIVE, `\nconst large = ${large};\n`, LARGE.replace("fits(11)", "fits(large)"));
    const { repo } = pull(helped(11));
    repo.commit({ [TEST]: helped(12) });
    notRed(await atdd(repo, scripts), "試験の変更");
  });
  test("3: tests that could not be loaded before the source are not a success", async () => {
    const repo = node();
    const more = (text: string) => text.replace("{ fits, positive }", "{ fits, more, positive }");
    repo.commit({ [TEST]: more(nodeTests(POSITIVE, `\ntest("more", () => {\n  assert.equal(more(1), 2);\n});\n`)) });
    repo.commit({ "scripts/limit.ts": `${BEFORE}\nexport const more = (n: number) => n + 1;\n` });
    notRed(await atdd(repo, scripts), "ビルド失敗");
  });
  test("3: a clone without the base is not a success", async () => {
    const { repo } = pull(nodeTests(POSITIVE, LARGE));
    const dir = fs.mkdtempSync(path.join(temp, "shallow-"));
    execFileSync("git", ["clone", "-q", "--depth", "1", `file://${repo.dir}`, dir]);
    const report = await atdd(repo, scripts, { dir });
    notRed(report, "履歴不足");
    assert.equal(report.runs, 0);
  });
  test("3: tests in the commit of the source, or after it, are not a success", async () => {
    const together = node();
    together.commit({ [TEST]: nodeTests(POSITIVE, LARGE), "scripts/limit.ts": AFTER });
    notRed(await atdd(together, scripts), "判別不能");
    const late = node();
    late.commit({ "scripts/limit.ts": AFTER });
    late.commit({ [TEST]: nodeTests(POSITIVE, LARGE) });
    notRed(await atdd(late, scripts), "判別不能");
  });
  test("3: a test that failed by something else than an assertion is not a success", async () => {
    const thrown = LARGE.replace("assert.equal(fits(11), false)", `if (fits(11)) throw new Error("too large")`);
    notRed(await atdd(pull(nodeTests(POSITIVE, thrown)).repo, scripts), "想定外の失敗");
  });
  test("3: a test that was skipped is not a success", async () => {
    notRed(await atdd(pull(nodeTests(POSITIVE, LARGE.replace(`large", () =>`, `large", { skip: true }, () =>`))).repo, scripts), "実行されない");
  });
  test("3: a test that still fails after the source is not a success", async () => {
    notRed(await atdd(pull(nodeTests(POSITIVE, LARGE), nodeSource("positive(n) && n <= 20")).repo, scripts), "実装後も失敗");
  });
  test("3: a describe is not counted as a test, and without a test in it there is none", async () => {
    const two = await atdd(pull(nodeTests(POSITIVE, LARGE)).repo, scripts);
    assert.match(two.red.text, /通常の試験.*（2 件が成功/, two.text);
    const none = await atdd(pull(nodeTests(`\ndescribe("fits", () => {});\n`)).repo, scripts);
    notRed(none, "試験が 0 件");
    assert.match(none.mutation.result, /^\*\*対象外\*\*.*通常の試験/, none.text);
  });
  test("3: the tests see nothing of the run of GitHub Actions", async () => {
    const SEES = `
test("sees", () => {
  assert.deepEqual(Object.keys(process.env).filter((k) => /^(GITHUB|ACTIONS|RUNNER)_|^GH_TOKEN$/.test(k)), []);
  assert.equal(fits(11), false);
});
`;
    const report = await atdd(pull(nodeTests(POSITIVE, SEES)).repo, scripts, { env: { ACTIONS_RUNTIME_TOKEN: "x" } });
    assert.match(report.red.result, /^\*\*成功\*\*/, report.text);
  });
});

describe("mutation", { concurrency: 4 }, () => {
  test("4: nothing is mutated when a test fails, even one the pull request did not touch", async () => {
    const BROKEN = `\ntest("broken from before", () => {\n  assert.equal(1, 2);\n});\n`;
    const repo = new Repo({ "scripts/limit.ts": BEFORE, [TEST]: nodeTests(POSITIVE), "scripts/other.test.ts": nodeTests(BROKEN) });
    repo.commit({ [TEST]: nodeTests(POSITIVE, LARGE, BOUNDARY) });
    repo.commit({ "scripts/limit.ts": AFTER });
    const report = await atdd(repo, scripts);
    assert.match(report.mutation.result, /^\*\*対象外\*\*.*通常の試験/, report.text);
    assert.deepEqual(report.mutation.rows, []);
    // Both files at the head, and the one of the tests before the source.
    assert.equal(report.runs, 3, report.text);
  });
  test("5: a test of the limit itself detects <= made <", async () => {
    const report = await atdd(pull(nodeTests(POSITIVE, LARGE, BOUNDARY)).repo, scripts);
    const [mutant, ...others] = mutants(report, LE);
    assert.ok(mutant && !others.length, report.text);
    assert.equal(mutant[0], "<code>scripts/limit.ts:6</code>");
    assert.equal(mutant[2], "検出");
    assert.match(mutant[3], /fits the limit itself/);
    assert.ok(report.runs > 2, "nothing was run on the mutants");
  });
  test("5: without the test of the limit itself, <= made < survives", async () => {
    const report = await atdd(pull(nodeTests(POSITIVE, LARGE)).repo, scripts);
    assert.deepEqual(mutants(report, LE).map((m) => m[2]), ["生存"], report.text);
    assert.deepEqual(mutants(report, "&amp;&amp;").map((m) => m[2]), ["検出"], report.text);
  });
  test("5: a line that did not change, and a test, are not mutated", async () => {
    const compares = LARGE.replace("assert.equal(fits(11), false)", "assert.ok(fits(11) === false || 1 > 2)");
    const report = await atdd(pull(nodeTests(POSITIVE, compares)).repo, scripts);
    assert.equal(report.mutation.rows.length, 2, report.text);
    for (const row of report.mutation.rows) assert.equal(row[0], "<code>scripts/limit.ts:6</code>", report.text);
  });
  test("5: the lines right above and below the one that changed are not mutated", async () => {
    const lines = (limit: number) => `${BEFORE}\n${[1, limit, 3].map((n, i) => `export const over${i} = (n: number) => n > ${n};\n`).join("")}`;
    const repo = new Repo({ "scripts/limit.ts": lines(0), [TEST]: nodeTests(POSITIVE) });
    repo.commit({ "scripts/limit.ts": lines(2) });
    const report = await atdd(repo, scripts);
    assert.deepEqual(report.mutation.rows.map((r) => r[0]), ["<code>scripts/limit.ts:10</code>"], report.text);
  });
  test("5: of six mutants five are tried, and the report says so", async () => {
    const six = nodeSource("positive(n) && n <= 10").replace("  return n > 0;\n}\n", "  return n > 0;\n}\n\nexport const inside = (n: number) => n >= 1 && n <= 9 && n !== 5;\n");
    const report = await atdd(pull(nodeTests(POSITIVE, LARGE), six).repo, scripts);
    assert.equal(report.mutation.rows.length, 5, report.text);
    assert.match(report.mutation.text, /候補 7 件.*試した 5 件.*上限 5 件/, report.text);
  });
  test("5: the mutants tried are spread over what changed, not the first of it", async () => {
    const many = `${AFTER}\n${Array.from({ length: 11 }, (_, i) => `export const over${i} = (n: number) => n > ${i};\n`).join("")}`;
    const report = await atdd(pull(nodeTests(POSITIVE, LARGE), many).repo, scripts);
    // 12 comparisons: the one of fits, on line 6, and those of lines 9 to 19.
    assert.deepEqual(report.mutation.rows.map((r) => Number(/:(\d+)</.exec(r[0])?.[1])), [6, 11, 14, 16, 19], report.text);
  });
  test("5: an operator beside a comment or a string is found, and one in them is not", async () => {
    const beside = nodeSource("positive(n) && /* 1 < 2 */n <= 10 && `${n}` !== \" > \"");
    const report = await atdd(pull(nodeTests(POSITIVE, LARGE), beside).repo, scripts);
    assert.deepEqual(report.mutation.rows.map((r) => r[1].slice(0, r[1].indexOf(" "))), [LE, "!==", "&amp;&amp;", "&amp;&amp;"].map((o) => `<code>${o}</code>`), report.text);
  });
  test("5: a mutant that cannot be loaded is not detected", async () => {
    const guarded = `${AFTER}\nif (!fits(10)) throw new Error("bad limit");\n`;
    const report = await atdd(pull(nodeTests(POSITIVE, LARGE), guarded).repo, scripts);
    assert.deepEqual(mutants(report, LE).map((m) => m[2]), ["実行不能"], report.text);
  });
});

describe("what is not tried", { concurrency: 4 }, () => {
  test("6: documents only need no job", async () => {
    const repo = node();
    repo.commit({ "README.md": "b\n" });
    const report = await atdd(repo, ["plan"]);
    assert.match(report.output, /^rust=false$/m);
    assert.match(report.output, /^scripts=false$/m);
    for (const s of [report.red, report.mutation]) assert.match(s.result, /^\*\*対象外\*\*.*文書だけの変更/, report.text);
  });
  test("6: a change of the scripts, or of Rust, needs its own job only", async () => {
    const script = await atdd(pull(nodeTests(POSITIVE, LARGE)).repo, ["plan"]);
    assert.match(script.output, /^rust=false\nscripts=true$/m);
    const rust = node();
    rust.commit({ "src/lib.rs": "" });
    assert.match((await atdd(rust, ["plan"])).output, /^rust=true\nscripts=false$/m);
  });
  test("6: what the pull request says needs no test is told with its reason, made harmless", async () => {
    const body = "## 完了の条件と試験\n\n1. 見た目を変える\n   試験にしない：見た目 | <img src=x> $(touch /tmp/x) `y` のため\n\n画面の変更：なし\n";
    const repo = node();
    repo.commit({ "scripts/limit.ts": AFTER });
    const { red, text } = await atdd(repo, scripts, { body });
    assert.match(red.result, /^\*\*対象外\*\*.*試験にしない/, text);
    assert.ok(red.text.includes("見た目 &#124; &lt;img src=x&gt; $(touch /tmp/x) &#96;y&#96; のため"), text);
    // Said of one condition of two, it is no reason for the other.
    notRed(await atdd(repo, scripts, { body: `${body}\n2. 速くなる\n   試験：\`a\` の \`b\`\n` }), "判別不能");
  });
  test("6: a shell script is not mutated, as something not supported", async () => {
    const repo = node();
    repo.commit({ "scripts/a.sh": "[ 1 -le 2 ] && true\n" });
    const report = await atdd(repo, scripts);
    assert.match(report.mutation.result, /^\*\*未対応環境\*\*/, report.text);
    assert.ok(report.mutation.text.includes("scripts/a.sh"), report.text);
  });
  test("6: tests that do not end are stopped, and the report is still written", async () => {
    const HANGS = `\ntest("hangs", async () => {\n  await new Promise((r) => setTimeout(r, 120_000));\n});\n`;
    const started = Date.now();
    const report = await atdd(pull(nodeTests(POSITIVE, LARGE, HANGS)).repo, scripts, { env: { ATDD_BUDGET_SECONDS: "4" } });
    assert.ok(Date.now() - started < 60_000, "it waited for the test");
    notRed(report, "時間切れ");
    assert.match(report.mutation.result, /^\*\*時間切れ\*\*/, report.text);
  });
  test("6: the report has how long each part took", async () => {
    const { text, red, mutation } = await atdd(pull(nodeTests(POSITIVE, LARGE)).repo, scripts);
    assert.match(text, /所要時間：[\d.]+ 秒/, text);
    assert.match(red.text, /通常の試験.*[\d.]+ 秒/, text);
    assert.ok(mutation.rows.length > 0, text);
    for (const row of mutation.rows) assert.match(row[4], /^[\d.]+ 秒$/, text);
  });
});

// ---- Rust ----

const rustTests = (...tests: string[]) => `use sample::{fits, positive};\n${tests.join("")}`;
const RUST_POSITIVE = `
#[test]
fn positive_is_more_than_zero() {
    assert_eq!(positive(1), true);
    assert_eq!(positive(0), false);
}
`;
const RUST_LARGE = `
#[test]
fn not_what_is_large() {
    assert_eq!(fits(5), true);
    assert_eq!(fits(11), false);
}
`;
const RUST_BOUNDARY = `
#[test]
fn fits_the_limit_itself() {
    assert_eq!(fits(10), true);
}
`;
const rustSource = (fits: string, more = "") => `pub fn positive(n: i32) -> bool {
    n > 0
}

pub fn fits(n: i32) -> bool {
    ${fits}
}
${more}`;
const RUST_AFTER = "positive(n) && n <= 10";
const unit = (...tests: string[]) => `
#[cfg(test)]
mod tests {
    use super::*;
${tests.join("").replace(/^(?=.)/gm, "    ")}}
`;
const RUST_TEST = "tests/limit.rs";
const rust = (more = ""): Repo =>
  new Repo({
    "Cargo.toml": `[package]\nname = "sample"\nversion = "0.1.0"\nedition = "2021"\n`,
    "Cargo.lock": `version = 3\n\n[[package]]\nname = "sample"\nversion = "0.1.0"\n`,
    ".gitignore": "/target\n",
    "src/lib.rs": rustSource("positive(n)", more),
    [RUST_TEST]: rustTests(RUST_POSITIVE),
  });
const linux = ["run", "rust", "linux-x64"];

describe("Rust", { concurrency: 2 }, () => {
  test("2, 5: a test of cargo is red, then green, and detects <= made < by the limit itself", async () => {
    const repo = rust();
    const red = repo.commit({ [RUST_TEST]: rustTests(RUST_POSITIVE, RUST_LARGE) });
    const head = repo.commit({ "src/lib.rs": rustSource(RUST_AFTER) });
    const without = await atdd(repo, linux);
    assert.match(without.red.result, /^\*\*成功\*\*/, without.text);
    assert.deepEqual(without.red.rows.map((r) => r[0]), [`<code>${RUST_TEST} › not_what_is_large</code>`]);
    assert.ok(without.red.rows[0][1].includes(red) && without.red.rows[0][2].includes(head), without.text);
    assert.match(without.red.rows[0][4], /left == right/);
    assert.deepEqual(mutants(without, LE).map((m) => [m[0], m[2]]), [["<code>src/lib.rs:6</code>", "生存"]], without.text);

    repo.commit({ [RUST_TEST]: rustTests(RUST_POSITIVE, RUST_LARGE, RUST_BOUNDARY) });
    const mutant = mutants(await atdd(repo, linux), LE)[0];
    assert.equal(mutant?.[2], "検出");
    assert.match(mutant[3], /fits_the_limit_itself/);
  });
  test("2: a test beside the source is told from the source, and is not mutated", async () => {
    const repo = rust(unit(RUST_POSITIVE));
    const red = repo.commit({ "src/lib.rs": rustSource("positive(n)", unit(RUST_POSITIVE, RUST_LARGE, "\nfn unused() -> bool {\n    1 <= 2\n}\n")) });
    repo.commit({ "src/lib.rs": rustSource(RUST_AFTER, unit(RUST_POSITIVE, RUST_LARGE, "\nfn unused() -> bool {\n    1 <= 2\n}\n")) });
    const report = await atdd(repo, linux);
    assert.match(report.red.result, /^\*\*成功\*\*/, report.text);
    assert.equal(report.red.rows[0][0], "<code>src/lib.rs › tests::not_what_is_large</code>");
    assert.ok(report.red.rows[0][1].includes(red), report.text);
    assert.deepEqual(new Set(report.mutation.rows.map((r) => r[0])), new Set(["<code>src/lib.rs:6</code>"]), report.text);
  });
  test("3: a test that did not compile before the source, or panicked outside an assertion, is not a success", async () => {
    const missing = rust();
    missing.commit({ [RUST_TEST]: rustTests(RUST_POSITIVE, "\n#[test]\nfn more_is_there() {\n    assert_eq!(sample::more(1), true);\n}\n") });
    missing.commit({ "src/lib.rs": rustSource("positive(n)", "\npub fn more(n: i32) -> bool {\n    n > 0\n}\n") });
    notRed(await atdd(missing, linux), "ビルド失敗");
    const panics = rust();
    panics.commit({ [RUST_TEST]: rustTests(RUST_POSITIVE, `\n#[test]\nfn panics() {\n    if fits(11) { panic!("too large") }\n}\n`) });
    panics.commit({ "src/lib.rs": rustSource(RUST_AFTER) });
    notRed(await atdd(panics, linux), "想定外の失敗");
  });
  test("6: a test another OS compiles is told from one that did not run", async () => {
    const WINDOWS = `#![cfg(windows)]\n${rustTests(RUST_LARGE)}`;
    const repo = rust();
    repo.commit({ [RUST_TEST]: rustTests(RUST_POSITIVE, RUST_LARGE), "tests/windows.rs": WINDOWS });
    repo.commit({ "src/lib.rs": rustSource(RUST_AFTER) });
    const both = await atdd(repo, linux);
    assert.match(both.red.result, /^\*\*成功\*\*/, both.text);
    assert.deepEqual(both.red.rows.map((r) => [r[0].includes("windows.rs"), r[3]]), [[false, "成功"], [true, "対象外"]], both.text);
    assert.match(both.red.rows[1][4], /未対応環境.*windows-x64/);

    const only = rust();
    only.commit({ "tests/windows.rs": WINDOWS });
    only.commit({ "src/lib.rs": rustSource(RUST_AFTER) });
    const none = await atdd(only, linux);
    assert.match(none.red.result, /^\*\*未対応環境\*\*/, none.text);
  });
  test("6: a line another OS compiles is left to it, not said to survive", async () => {
    const repo = rust();
    repo.commit({ "src/lib.rs": rustSource("positive(n)", "\n#[cfg(windows)]\npub fn on_windows(n: i32) -> bool {\n    n <= 3\n}\n") });
    const here = await atdd(repo, linux);
    assert.deepEqual(here.mutation.rows.map((r) => [r[0], r[2]]), [["<code>src/lib.rs:11</code>", "未対応環境"]], here.text);
    assert.match(here.mutation.rows[0][3], /windows-x64/);
    assert.match(here.mutation.result, /^\*\*未対応環境\*\*/, here.text);
  });
});

// ---- cargo ----

let standIn: string | undefined;

/** The folder of the cargo to run: in CI the real one's, elsewhere that of the stand-in below. */
function cargo(): string {
  if (process.env.CI) return path.dirname(process.execPath);
  if (!standIn) {
    standIn = fs.mkdtempSync(path.join(temp, "cargo-"));
    fs.writeFileSync(path.join(standIn, "cargo"), `#!${process.execPath}\n(${fake.toString()})();\n`, { mode: 0o755 });
  }
  return standIn;
}

/** cargo test [--no-run] [--lib] [--test <name>]… on the crate above: functions of one comparison, and assert_eq! of them. */
function fake(): void {
  const fs = process.getBuiltinModule("node:fs");
  const args = process.argv.slice(2);
  const lib = fs.readFileSync("src/lib.rs", "utf8");
  const functions: Record<string, string> = {};
  for (const [, windows, name, body] of lib.matchAll(/(#\[cfg\(windows\)\]\n)?pub fn (\w+)\(n: i32\) -> bool \{\n\s*(.*)\n\}/g)) if (!windows) functions[name] = body;
  const names = Object.keys(functions);
  const call = (text: string): unknown =>
    new Function(`${names.map((n) => `function ${n}(n) { return ${functions[n]}; }`).join("\n")}\nreturn ${text.replaceAll("sample::", "")};`)();
  const targets = args.flatMap((a, i) => (args[i - 1] === "--test" ? [`tests/${a}.rs`] : a === "--lib" ? ["src/lib.rs"] : []));
  let failed = false;
  for (const file of targets.length ? targets : ["src/lib.rs", "tests/limit.rs"]) {
    const text = fs.readFileSync(file, "utf8");
    for (const [, name] of text.matchAll(/sample::(\w+)\(/g)) {
      if (names.includes(name)) continue;
      process.stderr.write(`error[E0425]: cannot find function \`${name}\` in crate \`sample\`\nerror: could not compile \`sample\`\n`);
      process.exit(101);
    }
    if (args.includes("--no-run")) continue;
    process.stdout.write(`     Running ${file === "src/lib.rs" ? "unittests " : ""}${file} (target/debug/deps/x-0123456789abcdef)\n\nrunning some tests\n`);
    let details = "";
    for (const unit of text.matchAll(/^( *)#\[test\]\n\s*fn (\w+)\(\) \{\n([^]*?)\n\1\}/gm)) {
      const name = (unit[1] ? "tests::" : "") + unit[2];
      const line = (at: string) => text.slice(0, unit.index + unit[0].indexOf(at)).split("\n").length;
      const wrong = [...unit[3].matchAll(/assert_eq!\((.*), (\w+)\);/g)].find((m) => String(call(m[1])) !== m[2]);
      const panic = /if (.*) \{ (panic!)\("(.*)"\) \}/.exec(unit[3]);
      if (wrong) details += `---- ${name} stdout ----\n\nthread '${name}' (1) panicked at ${file}:${line(wrong[0])}:${unit[1].length + 5}:\nassertion \`left == right\` failed\n  left: x\n right: ${wrong[2]}\n\n`;
      else if (panic && call(panic[1])) details += `---- ${name} stdout ----\n\nthread '${name}' (1) panicked at ${file}:${line(panic[0])}:${panic[0].indexOf("panic!") + 5}:\n${panic[3]}\n\n`;
      process.stdout.write(`test ${name} ... ${details.includes(`---- ${name} `) ? "FAILED" : "ok"}\n`);
    }
    if (details) process.stdout.write(`\nfailures:\n\n${details}\nfailures:\n`);
    process.stdout.write(`\ntest result: ${details ? "FAILED" : "ok"}.\n\n`);
    failed ||= details !== "";
    if (details && !args.includes("--no-fail-fast")) break;
  }
  if (failed) process.exit(101);
}

// ---- atdd.yml ----

describe("atdd.yml", () => {
  const file = path.join(ROOT, ".github/workflows/atdd.yml");
  const read = () => {
    assert.ok(fs.existsSync(file), "there is no atdd.yml");
    return fs.readFileSync(file, "utf8").replace(/^\s*#.*\n/gm, "");
  };
  test("2: runs on a pull request, and a newer push stops the run of the older", () => {
    const yaml = read();
    assert.match(yaml, /^name: ATDD$/m);
    assert.match(yaml, /^on:\n  pull_request:\n(?!  \w)/m);
    assert.doesNotMatch(yaml, /pull_request_target|workflow_run/);
    assert.match(yaml, /^concurrency:\n  group: .*pull_request\.number.*\n  cancel-in-progress: true$/m);
  });
  test("6: reads only, without a secret, and ends in 30 minutes", () => {
    const yaml = read();
    assert.deepEqual(yaml.match(/^ *permissions:.*(\n +[\w-]+: \w+)*/gm), ["permissions:\n  contents: read"]);
    assert.doesNotMatch(yaml, /secrets\.|github\.token/);
    const checkouts = yaml.match(/uses: actions\/checkout@.*(\n {8,}.*)*/g) ?? [];
    assert.ok(checkouts.length > 0);
    for (const c of checkouts) assert.match(c, /persist-credentials: false/);
    const jobs = yaml.slice(yaml.indexOf("\njobs:\n")).split(/^  (?=\w[\w-]*:$)/m).slice(1);
    assert.ok(jobs.length >= 3);
    for (const job of jobs) assert.ok(Number(/^    timeout-minutes: (\d+)$/m.exec(job)?.[1]) <= 30, job);
  });
  test("6: nothing the pull request's author writes is put into a shell", () => {
    const runs = read().match(/^ *(- )?run: .*(\n {10,}.*)*/gm) ?? [];
    assert.ok(runs.some((r) => r.includes("scripts/atdd.ts")));
    for (const run of runs) assert.doesNotMatch(run, /\$\{\{(?!\s*matrix\.)/, run);
  });
});
