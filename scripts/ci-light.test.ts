// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// What CI leaves out for a pull request that does not touch the product (4rtofl/Gasho.Epic#2221): the judgement
// (ci-light.ts), the step of ci.yml that runs it, on git repositories made here, and what ci.yml does with its answer:
// node --test scripts/*.test.ts
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { after, describe, test } from "node:test";
import { ROOT } from "./cargo.ts";
import { isLight, judge } from "./ci-light.ts";
import { SOURCES } from "./native.ts";

const A = "a".repeat(40);
const B = "b".repeat(40);
const Z = "0".repeat(40);
/** One entry of `git diff-tree -r -z --raw`. */
const changed = (file: string) => `:100644 100644 ${A} ${B} M\0${file}\0`;
const added = (file: string, mode = "100644") => `:000000 ${mode} ${Z} ${B} A\0${file}\0`;
const deleted = (file: string) => `:100644 000000 ${A} ${Z} D\0${file}\0`;

const LIGHT = [
  "README.md",
  "README.en.md",
  "CONTRIBUTING.md",
  "AGENTS.md",
  "CLAUDE.md",
  "docs/release.md",
  "docs/development.md",
  "assets/readme/hero.webp",
  "LICENSE",
  "LICENSES/MPL-2.0.txt",
  "REUSE.toml",
  ".github/chusai.json",
  ".github/ISSUE_TEMPLATE/config.yml",
  ".github/workflows/chusai.yml",
  ".github/workflows/sub-pr-auto-merge.yml",
];
const HEAVY = [
  "src/main.rs",
  "src/README.md",
  "src/assets/gpui-home.png",
  "tests/flow.rs",
  "Cargo.toml",
  "Cargo.lock",
  "rust-toolchain.toml",
  "rustfmt.toml",
  ".gitignore",
  "build.rs",
  ".cargo/config.toml",
  "macos/scripts/sign.sh",
  "scripts/ci-light.ts",
  "scripts/README.md",
  ".github/workflows/ci.yml",
  ".github/workflows/release.yml",
  ".github/workflows/new.yml",
  "assets/other.png",
  "xdocs/a.md",
  "LICENSE.rs",
  "REUSE.toml.bak",
];

describe("judge", () => {
  test("1: is light when every file changed, added or deleted is on the list", () => {
    for (const file of LIGHT) for (const raw of [changed(file), added(file), deleted(file)]) assert.equal(judge(raw).light, true, file);
    assert.equal(judge(LIGHT.map(changed).join("")).light, true);
  });
  test("2: is full when any file changed, added or deleted is not on the list", () => {
    for (const file of HEAVY) {
      for (const raw of [changed(file), added(file), deleted(file)]) {
        assert.equal(judge(raw).light, false, file);
        assert.equal(judge(changed("README.md") + raw).light, false, file);
        assert.equal(judge(raw + changed("README.md")).light, false, file);
      }
    }
  });
  test("2: is full when a file is moved onto the list, or off it", () => {
    assert.equal(judge(deleted("src/main.rs") + added("docs/main.rs")).light, false);
    assert.equal(judge(deleted("docs/main.rs") + added("src/main.rs")).light, false);
  });
  test("2: is full for a link, a program or a submodule in place of a file", () => {
    for (const mode of ["120000", "100755", "160000"]) assert.equal(judge(added("docs/a", mode)).light, false, mode);
  });
  test("3: is full when it cannot read what changed", () => {
    for (const raw of ["", "x", "\0", changed("README.md").slice(0, -1), `${changed("README.md")}x`, changed(""), "fatal: bad object HEAD^1\n", `:100644 100644 ${A} ${B} R100\0README.md\0`]) {
      assert.equal(judge(raw).light, false, JSON.stringify(raw));
    }
  });
});

describe("the list", () => {
  const files = execFileSync("git", ["ls-files", "-z"], { cwd: ROOT, encoding: "utf8" }).split("\0").filter(Boolean);
  test("2: has nothing the program, its tests and the scripts are made of", () => {
    const made = files.filter((f) => /^(src|tests|scripts|macos)\//.test(f) || SOURCES.some((s) => f === s || f.startsWith(`${s}/`)));
    assert.ok(made.length > 40);
    assert.deepEqual(made.filter(isLight), []);
  });
  test("2: has nothing the sources take in as they are compiled", () => {
    const reads = /(?:include(?:_str|_bytes)?!\s*\(\s*|#\s*\[\s*path\s*=\s*)([^)\]]*)/g;
    // No source takes a file in now: that the pattern finds one that does.
    assert.equal([...'include_bytes!("a.png") include_str!( "b.txt" ) #[path = "c.rs"]'.matchAll(reads)].length, 3);
    for (const file of files.filter((f) => f.endsWith(".rs"))) {
      const text = fs.readFileSync(path.join(ROOT, file), "utf8");
      for (const [all, name] of text.matchAll(reads)) {
        const literal = /^"([^"]+)"/.exec(name)?.[1];
        assert.ok(literal, `${file}: ${all}: this test cannot tell which file it reads`);
        assert.equal(isLight(path.posix.join(path.posix.dirname(file), literal)), false, `${file} reads ${literal}`);
      }
    }
  });
  test("2: has nothing that starts a trial of release.yml", () => {
    const yaml = fs.readFileSync(path.join(ROOT, ".github/workflows/release.yml"), "utf8");
    const paths = /^    paths:\n((?:      - .*\n)+)/m.exec(yaml)?.[1].match(/(?<=- ).*/g) ?? [];
    assert.ok(paths.length > 0);
    for (const p of paths) assert.equal(isLight(p.replace("**", "a.md")), false, p);
  });
});

// ---- ci.yml ----

const yaml = fs
  .readFileSync(path.join(ROOT, ".github/workflows/ci.yml"), "utf8")
  .split("\n")
  .filter((l) => !/^\s*#/.test(l))
  .join("\n");

interface Step {
  text: string;
  if?: string;
  run?: string;
  uses?: string;
}
interface Job {
  /** The job without its steps. */
  head: string;
  steps: Step[];
}

/** The jobs of ci.yml, as far as this test reads them. */
const jobs: Record<string, Job> = {};
for (const part of yaml.slice(yaml.indexOf("\njobs:\n") + "\njobs:\n".length).split(/^(?=  [\w-]+:$)/m)) {
  const id = /^  ([\w-]+):/.exec(part)?.[1];
  if (!id) continue;
  const [head, steps] = part.split("\n    steps:\n");
  jobs[id] = {
    head,
    steps: steps
      .split(/^      - /m)
      .slice(1)
      .map((s) => {
        const text = `        ${s}`;
        const key = (k: string) => new RegExp(`^        ${k}: (.*)$`, "m").exec(text)?.[1];
        const block = /^        run: [|]\n((?:          .*\n?|\n)+)/m.exec(text)?.[1].replace(/^          /gm, "");
        return { text, if: key("if"), run: block ?? key("run"), uses: key("uses") };
      }),
  };
}
/** A key of the job itself. */
const jobKey = (id: string, key: string) => new RegExp(`^    ${key}: (.*)$`, "m").exec(jobs[id].head)?.[1];

interface Judged {
  result: "success" | "failure" | "cancelled" | "skipped";
  light: string;
}
const YES: Judged = { result: "success", light: "true" };
/** Every answer of the job light that is not a sure "light". */
const NO: Judged[] = [
  { result: "success", light: "" },
  { result: "success", light: "false" },
  { result: "failure", light: "" },
  { result: "failure", light: "true" },
  { result: "cancelled", light: "" },
  { result: "cancelled", light: "true" },
  { result: "skipped", light: "" },
];

/** What an expression of ci.yml gives: of the operators it uses, GitHub's do as JavaScript's on these strings. */
function evaluate(expression: string, context: Record<string, unknown>): unknown {
  const names = Object.keys(context);
  const body = expression.replace(/^\$\{\{(.*)\}\}$/, "$1").replace(/([!=])=/g, "$1==");
  return new Function(...names, `return (${body});`)(...names.map((n) => context[n]));
}

/** Of the job `id`, after the job light gave `judged`: whether it runs, where, and its steps that run. */
function run(id: string, judged: Judged, matrix: Record<string, string> = {}) {
  const needs = { light: { result: judged.result, outputs: { light: judged.light } } };
  const condition = jobKey(id, "if");
  // Without a status function in `if`, GitHub puts success() before it, which skips the job when light did not succeed.
  const runs = condition && /cancelled\(\)|always\(\)/.test(condition) ? Boolean(evaluate(condition, { needs, cancelled: () => false, always: () => true })) : judged.result === "success";
  const on = jobKey(id, "runs-on") ?? "";
  const env = { LIGHT: String(evaluate(/^      LIGHT: (.*)$/m.exec(jobs[id].head)?.[1] ?? "false", { needs })) };
  return {
    runs,
    on: on.startsWith("${{") ? evaluate(on, { needs, matrix }) : on,
    steps: jobs[id].steps.filter((s) => !s.if || evaluate(s.if, { needs, env, matrix })),
  };
}

const HEAVY_JOBS = ["linux", "other"];
const OTHERS = [
  { platform: "darwin-arm64", os: "macos-15" },
  { platform: "windows-x64", os: "windows-latest" },
];

describe("ci.yml", () => {
  test("4: leaves nothing out, and skips no job, when the judgement failed or gave nothing", () => {
    for (const judged of NO) {
      for (const id of HEAVY_JOBS) {
        const r = run(id, judged);
        const why = `${id}: ${JSON.stringify(judged)}`;
        assert.equal(r.runs, true, why);
        assert.deepEqual(r.steps, jobs[id].steps.filter((s) => s.if !== "env.LIGHT == 'true'"), why);
      }
      for (const m of OTHERS) assert.equal(run("other", judged, m).on, m.os);
    }
    const commands = (id: string) => run(id, NO[0]).steps.map((s) => s.run ?? s.uses);
    assert.deepEqual(commands("other"), ["actions/checkout@v4", "Swatinem/rust-cache@v2", "cargo clippy --all-targets --locked -- -D warnings", "cargo test --locked"]);
    assert.equal(commands("linux").at(-1), "${{ matrix.run }}");
  });
  test("4: takes no answer of a step that failed", () => {
    const output = /^      light: (.*)$/m.exec(jobs.light.head)?.[1];
    assert.ok(output);
    const steps = (outcome: string, light: string) => ({ steps: { light: { outcome, outputs: { light } } } });
    assert.equal(evaluate(output, steps("success", "true")), "true");
    for (const [outcome, light] of [["failure", "true"], ["failure", ""], ["success", ""], ["skipped", ""]]) assert.notEqual(evaluate(output, steps(outcome, light)), "true");
  });
  test("5: judges on a pull request only, so that a push to main and a run by hand run everything", () => {
    const condition = jobKey("light", "if");
    assert.ok(condition);
    for (const event_name of ["push", "workflow_dispatch", "schedule"]) assert.equal(evaluate(condition, { github: { event_name, base_ref: "" } }), false);
    assert.equal(evaluate(condition, { github: { event_name: "pull_request", base_ref: "main" } }), true);
    assert.match(yaml, /^  push:\n    branches: \[main\]$/m);
    // The job light is skipped then.
    for (const id of HEAVY_JOBS) assert.equal(run(id, { result: "skipped", light: "" }).runs, true);
  });
  test("5: runs everything on a pull request stacked on another, whose checks stay when its base becomes main", () => {
    const condition = jobKey("light", "if");
    assert.ok(condition);
    for (const base_ref of ["feat/1-below", "main-2", "epic/main", ""]) assert.equal(evaluate(condition, { github: { event_name: "pull_request", base_ref } }), false, base_ref);
  });
  test("6: keeps the names of the required checks, and runs their jobs, when light", () => {
    assert.doesNotMatch(yaml, /^\s+paths(-ignore)?:/m);
    assert.equal(jobKey("linux", "name"), "${{ matrix.command }} (linux-x64)");
    assert.match(jobs.linux.head, /^        command: \[clippy, test\]$/m);
    assert.equal(jobKey("other", "name"), "${{ matrix.platform }}");
    assert.deepEqual([...jobs.other.head.matchAll(/^          - platform: (.*)\n            os: (.*)$/gm)].map(([, platform, os]) => ({ platform, os })), OTHERS);
    for (const id of HEAVY_JOBS) {
      // By the matrix or the judgement, a skipped job would be a check with its name not filled in.
      assert.equal(jobKey(id, "if"), "${{ !cancelled() }}");
      assert.equal(jobKey(id, "needs"), "light");
      const r = run(id, YES);
      assert.equal(r.runs, true);
      assert.deepEqual(r.steps.map((s) => s.run?.split(" ")[0]), ["echo"], id);
    }
  });
  test("7: takes no runner of macOS or Windows when light", () => {
    for (const m of OTHERS) assert.equal(run("other", YES, m).on, "ubuntu-latest");
    for (const id of Object.keys(jobs).filter((id) => id !== "other")) assert.equal(jobKey(id, "runs-on"), "ubuntu-latest", id);
  });
  test("8: runs the format, reuse lint and the scripts' tests whatever the judgement is", () => {
    for (const id of ["fmt", "scripts"]) {
      assert.doesNotMatch(jobs[id].head, /^    (if|needs):/m);
      for (const s of jobs[id].steps) assert.equal(s.if, undefined, s.text);
    }
    const commands = (id: string) => jobs[id].steps.map((s) => s.run).filter(Boolean);
    assert.deepEqual(commands("fmt"), ["cargo fmt --all --check", "pipx run reuse==6.3.0 lint"]);
    assert.equal(commands("scripts")[0], "node --test scripts/*.test.ts");
  });
});

// ---- the step that judges, on a repository ----

describe("the step that judges", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "installer-light-"));
  after(() => fs.rmSync(root, { recursive: true, force: true }));
  const judging = jobs.light?.steps.find((s) => /^        id: light$/m.test(s.text));
  const script = path.join(ROOT, "scripts/ci-light.ts");
  const env = {
    PATH: process.env.PATH,
    HOME: root,
    GIT_CONFIG_GLOBAL: os.devNull,
    GIT_CONFIG_NOSYSTEM: "1",
    GIT_AUTHOR_NAME: "test",
    GIT_AUTHOR_EMAIL: "test@example.com",
    GIT_COMMITTER_NAME: "test",
    GIT_COMMITTER_EMAIL: "test@example.com",
  };
  type Git = (...args: string[]) => string;
  type Change = (dir: string, git: Git) => void;
  let n = 0;

  const put =
    (file: string, text: string): Change =>
    (dir, git) => {
      fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
      fs.writeFileSync(path.join(dir, file), text);
      git("add", file);
    };

  interface Options {
    /** What main has as scripts/ci-light.ts; null for none. */
    judgement?: string | null;
    mainMoves?: Change;
    /** false: the head itself is checked out, not its merge with main. */
    merge?: boolean;
    head?: string;
  }

  /** What the step gives in a repository as actions/checkout leaves it on a pull request that makes `changes`. */
  function step(changes: Change[], o: Options = {}) {
    const dir = path.join(root, String(++n));
    fs.mkdirSync(dir);
    const git: Git = (...args) => execFileSync("git", args, { cwd: dir, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
    git("init", "-q", "-b", "main");
    put("README.md", "# Gasho.Installer\n")(dir, git);
    put("src/main.rs", "fn main() {\n    println!(\"a file long enough for git to see it moved\");\n}\n")(dir, git);
    if (o.judgement !== null) put("scripts/ci-light.ts", o.judgement ?? fs.readFileSync(script, "utf8"))(dir, git);
    git("commit", "-q", "-m", "first");
    git("checkout", "-q", "-b", "change");
    for (const change of changes) change(dir, git);
    git("commit", "-q", "--allow-empty", "-m", "change");
    const head = git("rev-parse", "HEAD");
    if (o.merge !== false) {
      git("checkout", "-q", "main");
      o.mainMoves?.(dir, git);
      git("commit", "-q", "--allow-empty", "-m", "main moves");
      git("merge", "-q", "--no-ff", "-m", "merge", "change");
    }
    const [output, summary, temp] = ["out", "md", "tmp"].map((x) => path.join(root, `${n}.${x}`));
    fs.writeFileSync(output, "");
    fs.writeFileSync(summary, "");
    fs.mkdirSync(temp);
    assert.ok(judging?.run);
    const r = spawnSync("bash", ["-e", "-c", judging.run], {
      cwd: dir,
      env: { ...env, GITHUB_OUTPUT: output, GITHUB_STEP_SUMMARY: summary, RUNNER_TEMP: temp, HEAD_SHA: o.head ?? head },
      encoding: "utf8",
    });
    return { light: fs.readFileSync(output, "utf8") === "light=true\n", summary: fs.readFileSync(summary, "utf8"), log: r.stdout + r.stderr };
  }
  const readme = put("README.md", "changed\n");

  test("has the merge commit's parents, and does not fail the job", () => {
    assert.ok(judging);
    assert.match(judging.text, /^        continue-on-error: true$/m);
    assert.match(judging.text, /^          HEAD_SHA: \$\{\{ github\.event\.pull_request\.head\.sha \}\}$/m);
    assert.match(jobs.light.steps[0].text, /^          fetch-depth: 2$/m);
  });
  test("1: is light with files of the list only, and says so in the summary", () => {
    const r = step([readme, put("docs/new.md", "new\n")]);
    assert.equal(r.light, true, r.log);
    assert.match(r.summary, /README\.md[\s\S]*docs\/new\.md|docs\/new\.md[\s\S]*README\.md/);
  });
  test("1: goes by what the merge changes, not by what main got since the branch began", () => {
    const r = step([readme], { mainMoves: put("src/new.rs", "\n") });
    assert.equal(r.light, true, r.log);
  });
  test("2: is full with any other file changed, deleted or moved onto the list", () => {
    const cases: Change[] = [put("src/main.rs", "fn main() {}\n"), (_, git) => git("rm", "-q", "src/main.rs"), (dir, git) => (fs.mkdirSync(path.join(dir, "docs")), git("mv", "src/main.rs", "docs/main.rs"))];
    for (const change of cases) {
      const r = step([readme, change]);
      assert.equal(r.light, false, r.log);
      assert.match(r.log, /src\/main\.rs/);
      assert.equal(r.summary, "");
    }
  });
  test("2: is full when the pull request rewrites the judgement itself: main's judges", () => {
    const yes = 'import fs from "node:fs";\nfs.appendFileSync(process.env.GITHUB_OUTPUT!, "light=true\\n");\n';
    assert.equal(step([readme, put("scripts/ci-light.ts", yes)]).light, false);
    assert.equal(step([readme], { judgement: yes }).light, true, "main's copy is the one that runs");
  });
  test("3: is full when it cannot tell what changed", () => {
    assert.equal(step([readme], { merge: false }).light, false, "not a merge commit");
    assert.equal(step([readme], { head: B }).light, false, "the merge of another head");
    assert.equal(step([readme], { head: "" }).light, false, "no head");
    assert.equal(step([]).light, false, "nothing changed");
  });
  test("4: is full when main has no judgement yet, or it fails", () => {
    assert.equal(step([readme], { judgement: null }).light, false);
    assert.equal(step([readme], { judgement: "throw new Error();\n" }).light, false);
  });
});
