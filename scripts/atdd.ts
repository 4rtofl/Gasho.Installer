// SPDX-FileCopyrightText: 2027 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// Reports what a pull request's tests can tell (4rtofl/Gasho.Epic#2309), for .github/workflows/atdd.yml:
// - Red–Green: the tests committed before the source are run at that commit and at the head. Only a test that is the
//   same at both, failed by an assertion at the first and passes at the second is a success
// - mutation: once every test passes at the head, a few comparisons and logical operators on the lines of the source the
//   pull request changed are turned into another, one at a time, to see whether a test notices
// It only reports: what the tests say never fails it. CONTRIBUTING.md says how to read the report (「ATDD の報告」).
//
// node scripts/atdd.ts plan                        which of the jobs below the pull request needs (GITHUB_OUTPUT)
// node scripts/atdd.ts run scripts linux-x64       the tests of the release's scripts (node --test scripts/*.test.ts)
// node scripts/atdd.ts run rust <platform>         cargo test, on the machine it runs on
//
// It runs the tests in a clone of its own, so it reads the repository of the working directory and changes nothing in it
// but target/, where CI's cache of the dependencies is.
//
// Environment: BASE_SHA and HEAD_SHA (of the pull request), GITHUB_EVENT_PATH (its body), GITHUB_STEP_SUMMARY,
// GITHUB_OUTPUT, ATDD_BUDGET_SECONDS (1500 unless set: what has not run by then is reported as out of time).
import { execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import type { Line } from "./atdd-reporter.ts";
import { isLight } from "./ci-light.ts";

const MAX_MUTANTS = 5;

// ---- reading source ----

type Language = "rust" | "ts";

const languageOf = (file: string): Language | undefined => (file.endsWith(".rs") ? "rust" : file.endsWith(".ts") ? "ts" : undefined);

interface Source {
  /** The text with comments blanked, every other character at its place. */
  plain: string;
  /** With what is inside strings (and regular expressions) blanked too: the brackets left are the code's. */
  code: string;
}

/** Blanks the comments and strings of Rust or TypeScript. */
function read(text: string, language: Language): Source {
  const plain = [...text.split("")];
  const code = [...plain];
  const blank = (of: string[], from: number, to: number) => {
    for (let i = from; i < to; i++) if (of[i] !== "\n") of[i] = " ";
  };
  const comment = (from: number, to: number) => {
    blank(plain, from, to);
    blank(code, from, to);
  };
  const end = (at: number) => (at < 0 ? text.length : at);
  /** The end of a string or a regular expression whose first character is at `from`. */
  const quoted = (from: number, quote: string): number => {
    let set = false;
    for (let i = from + 1; i < text.length; i++) {
      if (text[i] === "\\") i++;
      else if (quote === "/" && text[i] === "[") set = true;
      else if (quote === "/" && text[i] === "]") set = false;
      else if (text[i] === quote && !set) return i + 1;
      else if (quote === "`" && text[i] === "$" && text[i + 1] === "{") i = expression(i + 2) - 1;
    }
    return text.length;
  };
  /** The end of what is between ${ and } in a template. */
  const expression = (from: number): number => {
    let depth = 1;
    for (let i = from; i < text.length; i++) {
      if ("\"'`".includes(text[i])) i = quoted(i, text[i]) - 1;
      else if (text[i] === "{") depth++;
      else if (text[i] === "}" && !--depth) return i + 1;
    }
    return text.length;
  };
  /** Whether a / at `at` starts a regular expression: where a value is expected, not after one. */
  const startsRegex = (at: number): boolean => {
    const before = code.slice(Math.max(0, at - 200), at).join("").trimEnd();
    return before === "" || /[(,=:[!&|?{};<>+\-*%~^]$/.test(before) || /\b(return|typeof|case|in|of|do|else|void|await|yield)$/.test(before);
  };
  for (let i = 0; i < text.length; ) {
    const two = text.slice(i, i + 2);
    let to = i + 1;
    if (two === "//") comment(i, (to = end(text.indexOf("\n", i))));
    else if (two === "/*") {
      let depth = 1;
      for (to = i + 2; to < text.length && depth; to++) {
        if (language === "rust" && text.startsWith("/*", to)) depth++, to++;
        else if (text.startsWith("*/", to)) depth--, to++;
      }
      comment(i, to);
    } else if (language === "rust") {
      const raw = /^r(#*)"/.exec(text.slice(i, i + 20));
      if (raw && !/\w/.test(text[i - 1]?.replace(/[bc]/, "") ?? "")) {
        const close = `"${raw[1]}`;
        const at = text.indexOf(close, i + raw[0].length);
        to = at < 0 ? text.length : at + close.length;
        blank(code, i + raw[0].length, to - close.length);
      } else if (text[i] === '"') blank(code, i + 1, (to = quoted(i, '"')) - 1);
      // 'a' and '\n' are characters, 'a alone is a lifetime.
      else if (text[i] === "'" && (text[i + 1] === "\\" || text[i + 2] === "'" || text[i + 3] === "'")) blank(code, i + 1, (to = quoted(i, "'")) - 1);
    } else if ("\"'`".includes(text[i]) || (text[i] === "/" && startsRegex(i))) blank(code, i + 1, (to = quoted(i, text[i])) - 1);
    i = to;
  }
  return { plain: plain.join(""), code: code.join("") };
}

/** The place of the bracket that closes the one at `open`, or the end of the text. */
function closing(code: string, open: number): number {
  let depth = 0;
  for (let i = open; i < code.length; i++) {
    if ("([{".includes(code[i])) depth++;
    else if (")]}".includes(code[i]) && !--depth) return i;
  }
  return code.length;
}

/** What is left when the layout is taken away: two texts alike in it say the same. */
const normal = (text: string): string =>
  text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .join("\n");

interface Range {
  start: number;
  end: number;
}
const within = (ranges: Range[], at: number): boolean => ranges.some((r) => r.start <= at && at < r.end);

/** `text` without `ranges`. */
function without(text: string, ranges: Range[]): string {
  let out = "";
  let at = 0;
  for (const r of [...ranges].sort((a, b) => a.start - b.start)) {
    if (r.start > at) out += text.slice(at, r.start);
    at = Math.max(at, r.end);
  }
  return out + text.slice(at);
}

// ---- #[cfg] ----

const PLATFORMS: Record<string, Record<string, string | true>> = {
  "linux-x64": { unix: true, target_os: "linux", target_family: "unix", target_arch: "x86_64" },
  "darwin-arm64": { unix: true, target_os: "macos", target_family: "unix", target_arch: "aarch64" },
  "windows-x64": { windows: true, target_os: "windows", target_family: "windows", target_arch: "x86_64" },
};

function holds(condition: string, set: Record<string, string | true>): boolean {
  const text = condition.trim();
  const call = /^(not|any|all)\s*\(([^]*)\)$/.exec(text);
  if (!call) {
    const [key, value] = text.split("=").map((s) => s.trim());
    return value === undefined ? set[key] === true : set[key] === value.replaceAll('"', "");
  }
  const parts: string[] = [];
  let depth = 0;
  let part = "";
  for (const c of call[2]) {
    if (c === "," && !depth) {
      parts.push(part);
      part = "";
      continue;
    }
    if (c === "(") depth++;
    if (c === ")") depth--;
    part += c;
  }
  if (part.trim()) parts.push(part);
  const all = parts.map((p) => holds(p, set));
  return call[1] === "not" ? !all[0] : call[1] === "any" ? all.some(Boolean) : all.every(Boolean);
}

/** The items under each #[cfg(…)], with its condition. */
function conditional({ plain, code }: Source): (Range & { condition: string })[] {
  const found: (Range & { condition: string })[] = [];
  for (const m of code.matchAll(/#(!?)\[\s*cfg\s*\(/g)) {
    const open = m.index + m[0].length - 1;
    const close = closing(code, open);
    const condition = plain.slice(open + 1, close);
    if (m[1]) {
      found.push({ start: 0, end: code.length, condition });
      continue;
    }
    let at = code.indexOf("]", close) + 1;
    for (let next; (next = /^\s*#\[/.exec(code.slice(at))); ) at = closing(code, at + next[0].length - 1) + 1;
    at += /^\s*/.exec(code.slice(at))![0].length;
    const words = code.slice(at, at + 40);
    const item = /^(pub|fn|impl|struct|enum|mod|use|const|static|async|unsafe|type|trait|extern|let|macro_rules)\b/.test(words);
    const binding = /^let\b/.test(words);
    let end = at;
    for (; end < code.length; end++) {
      const c = code[end];
      if (c === ";" || (c === "," && !item) || ")]}".includes(c)) break;
      if ("([{".includes(c)) {
        end = closing(code, end);
        if (c === "{" && !binding) break;
      }
    }
    found.push({ start: m.index, end: end + 1, condition });
  }
  return found;
}

const isTestOnly = (condition: string): boolean => {
  const on = { ...PLATFORMS["linux-x64"] };
  return Object.values(PLATFORMS).some((p) => holds(condition, { ...on, ...p, test: true })) && !Object.values(PLATFORMS).some((p) => holds(condition, p));
};

/** The parts of a file of Rust that only a test build has. */
const testParts = (source: Source): Range[] => conditional(source).filter((c) => isTestOnly(c.condition));

/** The platforms that compile the character at `at` of a file of Rust, in the order of PLATFORMS. */
function compiledOn(source: Source, at: number): string[] {
  const around = conditional(source).filter((c) => within([c], at));
  return Object.keys(PLATFORMS).filter((p) => around.every((c) => holds(c.condition, { ...PLATFORMS[p], test: true, debug_assertions: true })));
}

// ---- tests in source ----

interface Unit extends Range {
  file: string;
  /** What the report calls it. */
  label: string;
  /** The platforms it is compiled on. */
  platforms: string[];
  /** What the runner calls it; none when its name is not written out (a template, a variable). */
  key?: string;
  text: string;
}

const label = (file: string, name: string): string => `${file} › ${name}`;

/** Where the comments and attributes right above `at` start. */
function withAbove(text: string, at: number): number {
  let start = text.lastIndexOf("\n", at - 1) + 1;
  while (start > 0) {
    const above = text.lastIndexOf("\n", start - 2) + 1;
    if (!/^\s*(\/\/|#\[)/.test(text.slice(above, start))) break;
    start = above;
  }
  return start;
}

function rustUnits(file: string, text: string, source: Source): Unit[] {
  const modules = [...source.code.matchAll(/\bmod\s+(\w+)\s*\{/g)].map((m) => ({ name: m[1], start: m.index, end: closing(source.code, m.index + m[0].length - 1) }));
  const binary = file.startsWith("tests/") || file === "src/main.rs" ? file : "src/lib.rs";
  const outside = binary === file ? [] : file.replace(/^src\//, "").replace(/(\/mod)?\.rs$/, "").split("/");
  const units: Unit[] = [];
  for (const m of source.code.matchAll(/#\[\s*(?:\w+\s*::\s*)*test\s*[(\]]/g)) {
    const fn = /\bfn\s+(\w+)/g;
    fn.lastIndex = m.index;
    const named = fn.exec(source.code);
    const open = named ? source.code.indexOf("{", fn.lastIndex) : -1;
    if (!named || open < 0) continue;
    const start = withAbove(text, m.index);
    const end = closing(source.code, open) + 1;
    const name = [...modules.filter((o) => within([o], m.index)).map((o) => o.name), named[1]];
    units.push({ file, platforms: compiledOn(source, named.index), label: label(file, name.join("::")), key: label(binary, [...outside, ...name].join("::")), start, end, text: normal(source.plain.slice(start, end)) });
  }
  return units;
}

interface Call extends Range {
  group: boolean;
  name?: string;
}

/** The calls of describe, test and it, as they are written. */
function calls(text: string, { code }: Source): Call[] {
  return [...code.matchAll(/(?<![\w$.])(?:t\.)?(describe|suite|test|it)(?:\.(?:only|skip|todo))?\s*\(\s*/g)].map((m) => {
    const open = m.index + m[0].indexOf("(");
    const literal = /^(["'`])((?:\\[^]|(?!\1)[^\\])*)\1/.exec(text.slice(m.index + m[0].length));
    const known = literal && !(literal[1] === "`" && literal[2].includes("${")) && !/\\[^"'`\\]/.test(literal[2]);
    return { group: /^(describe|suite)$/.test(m[1]), name: known ? literal[2].replace(/\\(.)/g, "$1") : undefined, start: m.index, end: closing(code, open) + 1 };
  });
}

function scriptUnits(file: string, text: string, source: Source): Unit[] {
  const all = calls(text, source);
  return all
    .filter((c) => !c.group && !all.some((o) => o !== c && within([c], o.start)))
    .map((c) => {
      const names = [...all.filter((o) => o !== c && within([o], c.start)), c].map((o) => o.name);
      const name = names.every((n) => n !== undefined) ? names.join(" › ") : undefined;
      const start = withAbove(text, c.start);
      return {
        file,
        platforms: ["linux-x64"],
        label: label(file, name ?? `（${text.slice(0, c.start).split("\n").length} 行目。名前が式）`),
        key: name && label(file, name),
        start,
        end: c.end,
        text: normal(source.plain.slice(start, c.end)),
      };
    });
}

/** The tests of a file, each with its text. */
function unitsOf(file: string, text: string | undefined): Unit[] {
  const language = languageOf(file);
  if (text === undefined || !language) return [];
  return (language === "rust" ? rustUnits : scriptUnits)(file, text, read(text, language));
}

/** What a file has for its tests besides them, in the pieces that start at the margin: imports, helpers, constants. */
function helpers(file: string, text: string): string[] {
  const language = languageOf(file);
  if (!language) return [text];
  const source = read(text, language);
  const ranges: Range[] = [...unitsOf(file, text)];
  if (language === "ts") {
    // Of a describe only what is written in it beside its tests: a new describe changes nothing for the others.
    for (const c of calls(text, source).filter((o) => o.group)) {
      const last = source.code.slice(c.start, c.end - 1).replace(/[\s,]+$/, "").length + c.start - 1;
      let open = last;
      for (let depth = 0; open > c.start; open--) {
        if (")]}".includes(source.code[open])) depth++;
        else if ("([{".includes(source.code[open]) && !--depth) break;
      }
      ranges.push({ start: c.start, end: open + 1 }, { start: last, end: c.end + (source.code[c.end] === ";" ? 1 : 0) });
    }
  } else if (file.startsWith("src/")) {
    let at = 0;
    for (const part of testParts(source).sort((a, b) => a.start - b.start)) {
      ranges.push({ start: at, end: Math.max(at, part.start) });
      at = Math.max(at, part.end);
    }
    ranges.push({ start: at, end: text.length });
  }
  return without(source.plain, ranges)
    .split(/^(?=[^\s})\];])/m)
    // The ; after what was taken out is left.
    .map((piece) => normal(piece.replace(/^[;,\s]+$/gm, "")))
    .filter(Boolean);
}

const IMPORT = /^(import|use|pub use)\b/;
const DECLARES = /^(import|use|pub|export|const|let|static|async|function|class|interface|type|enum|fn|struct|impl|trait|mod|macro_rules|unsafe)\b|^#\[/;
const words = (text: string): Set<string> => new Set(text.match(/\w+/g));

/** Whether everything `before` is still in `now`, and what came to it can change nothing of a test that was there. */
function sameHelpers(before: string[], now: string[]): boolean {
  const kept = (piece: string) => now.includes(piece) || (IMPORT.test(piece) && now.some((n) => IMPORT.test(n) && words(piece).isSubsetOf(words(n))));
  return before.every(kept) && now.every((piece) => before.includes(piece) || DECLARES.test(piece));
}

// ---- the two kinds of tests ----

interface Result {
  result: "pass" | "fail" | "skip";
  assertion: boolean;
  message: string;
}
interface Suite {
  status: "ok" | "failed" | "build" | "timeout";
  /** By the key of a Unit. */
  results: Map<string, Result>;
  /** The files of tests that could not be loaded. */
  broken: Set<string>;
  seconds: number;
  /** What to say of a failure. */
  why: string;
}

interface Kind {
  title: string;
  /** What the pull request changed in the file: the tests, the source, both or neither. */
  changes(file: string, before: string | undefined, now: string | undefined): { test: boolean; source: boolean };
  /** Whether a file is one tests share, which has to stay as it was too. */
  shared(file: string): boolean;
  /** Runs the tests of `files`, or all. */
  run(dir: string, files: string[] | undefined, limit: number): Promise<Suite>;
}

interface Ran {
  code: number | null;
  output: string;
  timedOut: boolean;
  seconds: number;
}

/** What of the environment the tests get: nothing of the run of GitHub Actions, nor of the runner that runs this. */
function environment(): NodeJS.ProcessEnv {
  const ours = /^(GITHUB|ACTIONS|RUNNER|INPUT)_|^(GH_TOKEN|BASE_SHA|HEAD_SHA|ATDD_BUDGET_SECONDS|NODE_TEST_CONTEXT|RUST_BACKTRACE)$/;
  return { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => !ours.test(k))), CARGO_TERM_COLOR: "never" };
}

/** Runs a program, and stops it and what it started after `limit` milliseconds. Both its outputs go to one file, so that they stay in order. */
async function execute(dir: string, program: string, args: string[], limit: number, env: NodeJS.ProcessEnv = {}): Promise<Ran> {
  const log = path.join(scratch, "log");
  const fd = fs.openSync(log, "w");
  const started = performance.now();
  const windows = process.platform === "win32";
  const child = spawn(program, args, { cwd: dir, env: { ...environment(), ...env }, stdio: ["ignore", fd, fd], detached: !windows });
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    try {
      if (windows) execFileSync("taskkill", ["/pid", String(child.pid), "/T", "/F"], { stdio: "ignore" });
      else process.kill(-child.pid!, "SIGKILL");
    } catch {
      child.kill("SIGKILL");
    }
  }, limit);
  const code = await new Promise<number | null>((resolve, reject) => child.on("error", reject).on("exit", resolve));
  clearTimeout(timer);
  fs.closeSync(fd);
  const output = fs.readFileSync(log, "utf8");
  // What the tests print is no command to the runner.
  const token = randomUUID();
  console.log(`::group::${program} ${args.join(" ")}\n::stop-commands::${token}\n${output.slice(-200_000)}\n::${token}::\n::endgroup::`);
  return { code, output, timedOut, seconds: (performance.now() - started) / 1000 };
}

const SCRIPT_TEST = /^scripts\/[^/]+\.test\.ts$/;
const SCRIPTS: Kind = {
  title: "リリースのスクリプト（Node.js）",
  changes(file) {
    const test = SCRIPT_TEST.test(file);
    return { test, source: !test && !isLight(file) && /^(scripts|macos\/scripts|\.github\/workflows)\//.test(file) };
  },
  shared: () => false,
  async run(dir, files, limit) {
    const all = files ?? fs.readdirSync(path.join(dir, "scripts")).map((f) => `scripts/${f}`).filter((f) => SCRIPT_TEST.test(f)).sort();
    const lines = path.join(scratch, "lines");
    fs.writeFileSync(lines, "");
    const reporter = pathToFileURL(path.join(import.meta.dirname, "atdd-reporter.ts")).href;
    const ran = await execute(dir, process.execPath, ["--test", "--test-reporter=spec", "--test-reporter-destination=stdout", `--test-reporter=${reporter}`, `--test-reporter-destination=${lines}`, ...all], limit);
    const results = new Map<string, Result>();
    const broken = new Set<string>();
    let why = "";
    for (const text of fs.readFileSync(lines, "utf8").split("\n").filter(Boolean)) {
      let line: Line;
      try {
        line = JSON.parse(text);
      } catch {
        continue; // cut when it was stopped
      }
      const file = path.relative(fs.realpathSync(dir), line.file && fs.existsSync(line.file) ? fs.realpathSync(line.file) : line.file).replaceAll("\\", "/");
      // A file that could not be loaded is reported as a test named after it.
      if (line.names.length === 1 && path.resolve(dir, line.names[0]) === path.resolve(dir, file)) {
        if (line.result === "fail") broken.add(file);
      } else worst(results, label(file, line.names.join(" › ")), line);
      if (line.result === "fail") why ||= `${label(file, line.names.join(" › "))}：${line.message}`;
    }
    const status = ran.timedOut ? "timeout" : ran.code === 0 && results.size ? "ok" : "failed";
    return { status, results, broken, seconds: ran.seconds, why: why || (results.size ? "" : "試験が 0 件") };
  },
};

/** Of two tests with one name, keeps the one that says less of a success. */
function worst(results: Map<string, Result>, key: string, { result, assertion, message }: Result): void {
  const had = results.get(key);
  if (!had || had.result === "pass" || (had.result === "skip" && result === "fail")) results.set(key, { result, assertion, message });
}

const RUST: Kind = {
  title: "プログラム（Rust）",
  changes(file, before, now) {
    if (file.startsWith("tests/")) return { test: true, source: false };
    if (/^(Cargo\.(toml|lock)|rust-toolchain\.toml|build\.rs|\.cargo\/.*)$/.test(file)) return { test: false, source: true };
    if (!file.startsWith("src/")) return { test: false, source: false };
    if (!file.endsWith(".rs")) return { test: false, source: true };
    const split = (text = "") => {
      const source = read(text, "rust");
      const parts = testParts(source);
      return [parts.map((p) => normal(source.plain.slice(p.start, p.end))).join("\n"), normal(without(source.plain, parts))];
    };
    const [a, b] = [split(before), split(now)];
    return { test: a[0] !== b[0], source: a[1] !== b[1] || (before === undefined) !== (now === undefined) };
  },
  shared: (file) => file.startsWith("tests/"),
  async run(dir, files, limit) {
    const args = (files ?? []).flatMap((f) => (f.startsWith("tests/") ? ["--test", f.slice("tests/".length, -".rs".length)] : [f === "src/main.rs" ? "--bins" : "--lib"]));
    const env = { CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR ?? path.join(process.cwd(), "target") };
    const suite: Suite = { status: "build", results: new Map(), broken: new Set(), seconds: 0, why: "" };
    const built = await execute(dir, "cargo", ["test", "--locked", "--no-run", ...args], limit, env);
    suite.seconds = built.seconds;
    if (built.timedOut) return { ...suite, status: "timeout" };
    if (built.code !== 0) return { ...suite, why: /^error.*$/m.exec(built.output)?.[0] ?? "cargo が終わりの番号だけを返した" };
    const ran = await execute(dir, "cargo", ["test", "--locked", "--no-fail-fast", ...args], Math.max(1, limit - built.seconds * 1000), env);
    suite.seconds += ran.seconds;
    let binary = "";
    for (const line of ran.output.split("\n")) {
      const running = /^\s*Running (?:unittests )?(\S+\.rs) \(/.exec(line);
      if (running) binary = running[1].replaceAll("\\", "/");
      if (/^\s*Doc-tests /.test(line)) binary = "";
      const test = /^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED|ignored)/.exec(line);
      if (test && binary) worst(suite.results, label(binary, test[1]), { result: test[2] === "ok" ? "pass" : test[2] === "FAILED" ? "fail" : "skip", assertion: false, message: "" });
    }
    for (const part of ran.output.split(/^\s*Running (?:unittests )?(?=\S+\.rs \()/m).slice(1)) {
      const from = /^\S+/.exec(part)![0].replaceAll("\\", "/");
      for (const [, name, said] of part.matchAll(/^---- (\S+) stdout ----\n([^]*?)(?=^---- \S+ stdout ----$|^failures:$)/gm)) {
        const failed = suite.results.get(label(from, name));
        const panic = /panicked at (.+?):(\d+):(\d+):\n([^]*?)(?=\nnote: |\n\n|$)/.exec(said);
        if (!failed || !panic) continue;
        failed.message = panic[4];
        // Said by the source, since assert!(a, "b") and panic!("b") print the same.
        const file = path.resolve(dir, panic[1].replaceAll("\\", path.sep));
        const at = fs.existsSync(file) ? fs.readFileSync(file, "utf8").split("\n")[Number(panic[2]) - 1]?.slice(Number(panic[3]) - 1) : "";
        failed.assertion = /^(\w+::)*(debug_)?assert\w*!/.test(at ?? "");
      }
    }
    const first = [...suite.results].find(([, r]) => r.result === "fail");
    suite.status = ran.timedOut ? "timeout" : ran.code === 0 && suite.results.size ? "ok" : "failed";
    suite.why = first ? `${first[0]}：${first[1].message}` : suite.results.size ? "" : "試験が 0 件";
    return suite;
  },
};

// ---- the pull request ----

const git = (dir: string, ...args: string[]): string => execFileSync("git", args, { cwd: dir, encoding: "utf8", maxBuffer: 256 << 20, stdio: ["ignore", "pipe", "pipe"] });

function fileAt(commit: string, file: string): string | undefined {
  try {
    return git(".", "show", `${commit}:${file}`);
  } catch {
    return undefined;
  }
}

const filesBetween = (a: string, b: string): string[] => git(".", "diff-tree", "-r", "-z", "--name-only", "--no-renames", a, b).split("\0").filter(Boolean);

interface Pull {
  base: string;
  head: string;
  files: string[];
  body: string;
}

/** The pull request, or why its history cannot be read. */
function pull(): Pull | string {
  const { BASE_SHA = "", HEAD_SHA = "", GITHUB_EVENT_PATH } = process.env;
  const sha = /^[0-9a-f]{40,64}$/;
  if (!sha.test(BASE_SHA) || !sha.test(HEAD_SHA)) return "BASE_SHA か HEAD_SHA がコミットでない";
  if (git(".", "rev-parse", "--is-shallow-repository").trim() !== "false") return "浅い clone で、履歴がそろっていない";
  let base: string;
  try {
    base = git(".", "merge-base", BASE_SHA, HEAD_SHA).trim();
  } catch {
    return "base と head の分かれ目が見つからない";
  }
  const event = GITHUB_EVENT_PATH ? JSON.parse(fs.readFileSync(GITHUB_EVENT_PATH, "utf8")) : {};
  return { base, head: HEAD_SHA, files: filesBetween(base, HEAD_SHA), body: String(event.pull_request?.body ?? "") };
}

/** Why no condition of the pull request has a test, as its body says; none when one has, or nothing is said. */
function untested(body: string): string[] {
  const plain = body.replaceAll("\r", "").replace(/<!--[^]*?-->/g, "").replace(/^```[^]*?^```/gm, "");
  const said = plain.split(/^## /m).find((s) => /^完了の条件と試験\s*\n/.test(s)) ?? "";
  if (/^[\s\-*]*試験[：:]/m.test(said)) return [];
  return [...said.matchAll(/^[\s\-*]*試験にしない[：:](.*)$/gm)].map((m) => m[1].trim());
}

interface Round {
  /** The last commit of the tests, before the source. */
  red: string;
  units: Unit[];
}
interface Rounds {
  rounds: Round[];
  /** The tests that were not committed before the source, and why. */
  unordered: { unit: Unit; why: string }[];
  tests: boolean;
  source: boolean;
}

/** Reads from the commits which tests came before which source. */
function roundsOf(kind: Kind, { base, head }: Pull): Rounds {
  const found: Rounds = { rounds: [], unordered: [], tests: false, source: false };
  let waiting: { commit: string; units: Map<string, Unit> } | undefined;
  for (const line of git(".", "rev-list", "--first-parent", "--reverse", "--parents", `${base}..${head}`).split("\n").filter(Boolean)) {
    const [commit, ...parents] = line.split(" ");
    // A merge of main is not the pull request's own work.
    if (parents.length !== 1) continue;
    const units: Unit[] = [];
    let test = false;
    let source = false;
    for (const file of filesBetween(parents[0], commit)) {
      const [before, now] = [fileAt(parents[0], file), fileAt(commit, file)];
      const changed = kind.changes(file, before, now);
      source ||= changed.source;
      if (!changed.test) continue;
      test = true;
      const had = unitsOf(file, before);
      units.push(...unitsOf(file, now).filter((u) => !had.some((h) => h.label === u.label && h.text === u.text)));
    }
    found.tests ||= test;
    found.source ||= source;
    if (source) {
      if (waiting) found.rounds.push({ red: waiting.commit, units: [...waiting.units.values()] });
      waiting = undefined;
      found.unordered.push(...units.map((unit) => ({ unit, why: "実装と同じコミットで加えた" })));
    } else if (test) {
      waiting = { commit, units: waiting?.units ?? new Map() };
      for (const u of units) waiting.units.set(u.label, u);
    }
  }
  if (waiting && found.source) found.unordered.push(...[...waiting.units.values()].map((unit) => ({ unit, why: "実装のあとに加えた" })));
  const known = new Set(found.rounds.flatMap((r) => r.units.map((u) => u.label)));
  found.unordered = found.unordered.filter(({ unit }) => !known.has(unit.label) && known.add(unit.label));
  // The last text of a test its round has, and none of one the round itself took away.
  for (const round of found.rounds) round.units = round.units.flatMap((u) => unitsOf(u.file, fileAt(round.red, u.file)).filter((n) => n.label === u.label));
  return found;
}

/** Whether the test, and what it is made of, is the same at the head as it was at `red`. */
function unchanged(kind: Kind, unit: Unit, red: string, head: string): boolean {
  const now = fileAt(head, unit.file);
  if (now === undefined || !unitsOf(unit.file, now).some((u) => u.label === unit.label && u.text === unit.text)) return false;
  if (!sameHelpers(helpers(unit.file, fileAt(red, unit.file) ?? ""), helpers(unit.file, now))) return false;
  return filesBetween(red, head)
    .filter((f) => kind.shared(f) && f !== unit.file)
    .every((f) => {
      const [before, after] = [fileAt(red, f), fileAt(head, f)];
      return before === undefined || unitsOf(f, before).length > 0 || (after !== undefined && sameHelpers(helpers(f, before), helpers(f, after)));
    });
}

// ---- mutants ----

interface Mutant {
  file: string;
  at: number;
  line: number;
  from: string;
  to: string;
  platforms: string[];
}

/** The operators by how much a change of them says: first the limits of comparisons. */
const OPERATORS: Record<string, string>[] = [
  { "<=": "<", "<": "<=", ">=": ">", ">": ">=" },
  { "===": "!==", "!==": "===", "==": "!=", "!=": "==" },
  { "&&": "||", "||": "&&" },
];

/** The lines of `file` the pull request wrote, from 1. */
function changedLines({ base, head }: Pull, file: string): Set<number> {
  const lines = new Set<number>();
  for (const [, start, count] of git(".", "diff", "--no-color", "--no-ext-diff", "--no-renames", "-U0", base, head, "--", file).matchAll(/^@@ -\S+ \+(\d+)(?:,(\d+))? @@/gm)) {
    for (let i = 0; i < Number(count ?? 1); i++) lines.add(Number(start) + i);
  }
  return lines;
}

function mutantsOf(pull: Pull, file: string): Mutant[] {
  const text = fileAt(pull.head, file);
  const language = languageOf(file);
  if (text === undefined || !language) return [];
  const source = read(text, language);
  const { code } = source;
  const lines = changedLines(pull, file);
  const tests = language === "rust" ? testParts(source) : [];
  const found: Mutant[] = [];
  for (const m of code.matchAll(/(?<=\s)(<=|>=|<|>|===|!==|==|!=|&&|\|\|)(?=\s)/g)) {
    const line = code.slice(0, m.index).split("\n").length;
    if (!lines.has(line) || within(tests, m.index)) continue;
    // An operator has a value before it; || after anything else is a closure without arguments.
    const before = code.slice(0, m.index).trimEnd();
    if (!/[\w$)\]?"'`}/]$/.test(before) || /\b(return|move|async|in|else|match|if|while)$/.test(before)) continue;
    // Conditions that bind (if let … && …) can be joined by && only.
    const condition = `${/[^{};]*$/.exec(before)![0]}${/^[^{;]*/.exec(code.slice(m.index))![0]}`;
    if (language === "rust" && m[1] === "&&" && /\b(if|while)\b[^]*\blet\b/.test(condition)) continue;
    const to = OPERATORS.find((o) => m[1] in o)![m[1]];
    found.push({ file, at: m.index, line, from: m[1], to, platforms: language === "rust" ? compiledOn(source, m.index) : ["linux-x64"] });
  }
  return found;
}

/** The mutants to try: by the order of OPERATORS, and of a kind there are too many of, some from all over the change. */
function chosen(mutants: Mutant[]): Mutant[] {
  const out: Mutant[] = [];
  for (const operators of OPERATORS) {
    const kind = mutants.filter((m) => m.from in operators);
    const room = MAX_MUTANTS - out.length;
    if (kind.length <= room) out.push(...kind);
    else for (let i = 0; i < room; i++) out.push(kind[room === 1 ? 0 : Math.round((i * (kind.length - 1)) / (room - 1))]);
  }
  return out;
}

// ---- the report ----

/** Text others wrote (a pull request's body, names and messages of tests), as text only in a cell of a table. */
function plain(text: string, length = 300): string {
  const line = text.replace(/\s+/g, " ").trim();
  return (line.length > length ? `${line.slice(0, length)}…` : line)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll("|", "&#124;")
    .replaceAll("`", "&#96;")
    .replaceAll("*", "&#42;")
    .replaceAll("[", "&#91;");
}
const code = (text: string): string => `<code>${plain(text)}</code>`;
const seconds = (s: number): string => `${s.toFixed(1)} 秒`;
const table = (head: string[], rows: string[][]): string[] => (rows.length ? ["", ...[head, head.map(() => "---"), ...rows].map((r) => `| ${r.join(" | ")} |`).map((r, i) => (i === 1 ? r.replaceAll(" ", "") : r))] : []);
const list = (items: string[]): string[] => (items.length ? ["", ...items.map((i) => `- ${i}`)] : []);

interface Part {
  result: string;
  lines: string[];
}
const part = (verdict: string, why = "", lines: string[] = []): Part => ({ result: `**${verdict}**${why && `：${why}`}`, lines });

function write(title: string, about: string[], red: Part, mutation: Part): void {
  const text = [
    `# ATDD：${title}`,
    "",
    "報告だけで、マージは止めません。読み方は、CONTRIBUTING.md の「ATDD の報告」にあります。",
    ...list(about),
    "",
    "## Red–Green",
    "",
    `結果：${red.result}`,
    ...red.lines,
    "",
    "## ミューテーションテスト",
    "",
    `結果：${mutation.result}`,
    ...mutation.lines,
    "",
  ].join("\n");
  console.log(text);
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${text}\n`);
}

// ---- Red–Green ----

interface Clock {
  left(): number;
}

async function redGreen(kind: Kind, pull: Pull, platform: string, found: Rounds, green: Suite, work: Work, clock: Clock): Promise<Part> {
  const normalRun = `通常の試験（実装後の全部）：${{ ok: "成功", failed: "失敗", build: "ビルド失敗", timeout: "時間切れ" }[green.status]}（${[...green.results.values()].filter((r) => r.result === "pass").length} 件が成功、${seconds(green.seconds)}）${green.why && `。${plain(green.why)}`}`;
  const notes = [normalRun];
  if (!found.source) return part("対象外", found.tests ? "試験だけの変更で、実装の変更がない" : "この種類の変更がない", list(notes));
  const reasons = untested(pull.body);
  if (!found.tests && reasons.length) return part("対象外", "PR の本文が、どの条件も「試験にしない」としている", list([...notes, ...reasons.map((r) => `試験にしない：${plain(r)}`)]));
  if (!found.tests) return part("判別不能", "実装より先に試験を加えたコミットがない", list(notes));
  const rows: string[][] = [];
  const foreign = (u: Unit) => [code(u.label), "—", "—", "対象外", `未対応環境：${platform} ではコンパイルされない（${u.platforms.join("・") || "どの OS でも"}）`];
  for (const { red, units: all } of found.rounds) {
    const units = all.filter((u) => u.platforms.includes(platform));
    rows.push(...all.filter((u) => !units.includes(u)).map(foreign));
    const same = units.filter((u) => u.key && unchanged(kind, u, red, pull.head));
    let before: Suite | undefined;
    if (same.length && clock.left() > 0) {
      work.checkout(red);
      before = await kind.run(work.dir, [...new Set(same.map((u) => (u.file.startsWith("src/") && u.file !== "src/main.rs" ? "src/lib.rs" : u.file)))], clock.left());
      notes.push(`実装前 ${code(red)} の実行：${seconds(before.seconds)}`);
    }
    for (const unit of units) {
      const [then, now] = [before?.results.get(unit.key ?? ""), green.results.get(unit.key ?? "")];
      const say = (r: Result | undefined) => (r ? { pass: "成功", fail: "失敗", skip: "実行されない" }[r.result] : "—");
      let why: string;
      let good = false;
      if (!unit.key) why = "判別不能：試験の名前が式で、実行した試験と結べない";
      else if (!same.includes(unit)) why = "試験の変更：実装のあとに、試験かその補助が変わった";
      else if (!before || before.status === "timeout") why = "時間切れ：実装前の試験が終わらなかった";
      else if (before.status === "build" || (!then && before.broken.has(unit.file))) why = `ビルド失敗：実装前に試験を組めない・読み込めない。${plain(before.why)}`;
      else if (!then || then.result === "skip") why = "実行されない：実装前に試験が動かなかった";
      else if (then.result === "pass") why = "実装前から成功：この試験は、実装の前後を見分けない";
      else if (!then.assertion) why = `想定外の失敗：アサーションでない失敗。${plain(then.message)}`;
      else if (green.status === "timeout" && !now) why = "時間切れ：実装後の試験が終わらなかった";
      else if (!now || now.result === "skip") why = "実行されない：実装後に試験が動かなかった";
      else if (now.result === "fail") why = `実装後も失敗：${plain(now.message)}`;
      else {
        good = true;
        why = `実装前の失敗：${plain(then.message)}`;
      }
      rows.push([code(unit.label), `${code(red)} ${say(then)}`, `${code(pull.head)} ${say(now)}`, good ? "成功" : "成功ではない", why]);
    }
  }
  for (const { unit, why } of found.unordered) rows.push(!unit.platforms.includes(platform) ? foreign(unit) : [code(unit.label), "—", `${code(pull.head)} —`, "成功ではない", `判別不能：${why}`]);
  const here = rows.filter((r) => r[3] !== "対象外");
  const good = here.filter((r) => r[3] === "成功").length;
  rows.sort((a, b) => Number(a[3] === "対象外") - Number(b[3] === "対象外"));
  const lines = [...list(notes), ...table(["試験", "実装前（Red）", "実装後（Green）", "判定", "理由"], rows)];
  if (!rows.length) return part("成功ではない", "対象の試験が 0 件（試験のファイルは変わったが、変わった試験がない）", lines);
  if (!here.length) return part("未対応環境", `対象の試験は、どれも ${platform} ではコンパイルされない`, lines);
  const count = `${here.length} 件のうち ${good} 件が、実装前に失敗し、実装後に成功`;
  return part(good === here.length ? "成功" : good ? "一部成功" : "成功ではない", count, lines);
}

// ---- mutation ----

async function mutate(kind: Kind, pull: Pull, platform: string, green: Suite, work: Work, clock: Clock): Promise<Part> {
  const sources = pull.files.filter((f) => kind.changes(f, fileAt(pull.base, f), fileAt(pull.head, f)).source && fileAt(pull.head, f) !== undefined);
  if (!sources.length) return part("対象外", "実装の変更がない");
  if (green.status === "timeout") return part("時間切れ", "通常の試験が終わらなかったので、変異を試さない");
  if (green.status !== "ok") return part("対象外", "通常の試験が成功していないので、変異を試さない");
  const foreign = sources.filter((f) => !languageOf(f));
  const notes = foreign.map((f) => `未対応環境：${code(f)}（変異にできるのは ${kind === RUST ? "Rust" : "TypeScript"} だけ）`);
  const candidates = sources.flatMap((f) => mutantsOf(pull, f));
  const mine = candidates.filter((m) => m.platforms[0] === platform);
  const unbuilt = candidates.filter((m) => !m.platforms.includes(platform));
  const elsewhere = candidates.length - mine.length - unbuilt.length;
  if (elsewhere) notes.push(`ほかの OS の job で試す候補：${elsewhere} 件（同じ変異は 1 つの OS だけで試す）`);

  const rows: string[][] = [];
  const counts: Record<string, number> = { 検出: 0, 生存: 0, 実行不能: 0, 時間切れ: 0 };
  const row = (m: Mutant, result: string, why: string, took = "—") => {
    if (result in counts) counts[result]++;
    rows.push([code(`${m.file}:${m.line}`), `${code(m.from)} → ${code(m.to)}`, result, why, took]);
  };
  const tried = chosen(mine);
  if (tried.length) work.checkout(pull.head);
  for (const m of tried) {
    if (clock.left() <= 0) {
      row(m, "時間切れ", "持ち時間を使い切ったので、試していない");
      continue;
    }
    const file = path.join(work.dir, m.file);
    const text = fs.readFileSync(file, "utf8");
    if (text.slice(m.at, m.at + m.from.length) !== m.from) throw new Error(`${m.file} is not as in git`);
    fs.writeFileSync(file, text.slice(0, m.at) + m.to + text.slice(m.at + m.from.length));
    // A mutant that loops for ever is not to use up what is left.
    const suite = await kind.run(work.dir, undefined, Math.min(clock.left(), green.seconds * 3000 + 60_000));
    fs.writeFileSync(file, text);
    const took = seconds(suite.seconds);
    const failed = [...suite.results].filter(([, r]) => r.result === "fail");
    if (failed.length) row(m, "検出", `${code(failed[0][0])}${failed.length > 1 ? ` ほか ${failed.length - 1} 件` : ""} が失敗`, took);
    else if (suite.status === "timeout") row(m, "時間切れ", "試験が終わらなかった", took);
    else if (suite.status === "ok") row(m, "生存", "どの試験も落ちなかった", took);
    else row(m, "実行不能", `試験を組めない・読み込めない。${plain(suite.why)}`, took);
  }
  for (const m of unbuilt) row(m, "未対応環境", `${platform} ではコンパイルされない（${m.platforms[0] ? `${m.platforms[0]} の job で試す` : "どの OS でも"}）`);
  const columns = ["場所", "変異", "結果", "理由", "所要時間"];
  if (tried.length) {
    notes.unshift(`候補 ${mine.length} 件のうち、試した ${tried.length} 件（上限 ${MAX_MUTANTS} 件。境界の比較を先に、変更の全体から選ぶ）`);
    return part(Object.entries(counts).map(([k, n]) => `${k} ${n}`).join("・"), "", [...list(notes), ...table(columns, rows)]);
  }
  const lines = [...list(notes), ...table(columns, rows)];
  if (unbuilt.length || (foreign.length && foreign.length === sources.length)) return part("未対応環境", "この job で変異を試せる変更行がない", lines);
  if (elsewhere) return part("対象外", "ほかの OS の job で試す", lines);
  return part("対象 0 件", "変えた行に、変異にできる比較と論理の演算子がない", lines);
}

// ---- running ----

let scratch = "";

/** A clone of the repository to run the tests in. */
class Work {
  readonly dir = path.join(scratch, "work");
  constructor() {
    git(".", "clone", "-q", "--shared", "--no-checkout", ".", this.dir);
    git(this.dir, "config", "core.autocrlf", "false");
  }
  checkout(commit: string): void {
    git(this.dir, "checkout", "-q", "--force", "--detach", commit);
    git(this.dir, "clean", "-fdq");
  }
}

function plan(): void {
  const found = pull();
  const answer = (rust: boolean, scripts: boolean) => {
    if (process.env.GITHUB_OUTPUT) fs.appendFileSync(process.env.GITHUB_OUTPUT, `rust=${rust}\nscripts=${scripts}\n`);
  };
  if (typeof found === "string") {
    answer(false, false);
    return write("対象を決める", [], part("履歴不足", found), part("履歴不足", found));
  }
  const touched = (kind: Kind) =>
    found.files.some((f) => {
      const changed = kind.changes(f, fileAt(found.base, f), fileAt(found.head, f));
      return changed.test || changed.source;
    });
  const [rust, scripts] = [touched(RUST), touched(SCRIPTS)];
  answer(rust, scripts);
  const jobs = [rust && `${RUST.title}は rust の job`, scripts && `${SCRIPTS.title}は scripts の job`].filter((j) => j !== false);
  const none = found.files.every(isLight) ? "文書だけの変更" : "ATDD が見る試験と実装の変更がない";
  const both = jobs.length ? part("別の job で確かめる", jobs.join("、")) : part("対象外", none);
  write("対象を決める", [`base（分かれ目）：${code(found.base)}`, `head：${code(found.head)}`, `変わったファイル：${found.files.length} 件`, ...untested(found.body).map((r) => `試験にしない：${plain(r)}`)], both, both);
}

async function run(kind: Kind, platform: string): Promise<void> {
  const started = performance.now();
  const budget = Number(process.env.ATDD_BUDGET_SECONDS || 1500) * 1000;
  const clock: Clock = { left: () => Math.max(0, budget - (performance.now() - started)) };
  const title = `${kind.title}・${platform}`;
  const found = pull();
  if (typeof found === "string") return write(title, [], part("履歴不足", found), part("履歴不足", found));
  scratch = fs.mkdtempSync(path.join(process.env.RUNNER_TEMP || os.tmpdir(), "atdd-"));
  try {
    const work = new Work();
    work.checkout(found.head);
    const green = await kind.run(work.dir, undefined, clock.left());
    const red = await redGreen(kind, found, platform, roundsOf(kind, found), green, work, clock);
    const mutation = await mutate(kind, found, platform, green, work, clock);
    write(title, [`base（分かれ目）：${code(found.base)}`, `head：${code(found.head)}`, `所要時間：${seconds((performance.now() - started) / 1000)}`], red, mutation);
  } finally {
    fs.rmSync(scratch, { recursive: true, force: true, maxRetries: 5 });
  }
}

const [command, what, platform = ""] = process.argv.slice(2);
if (command === "plan") plan();
else if (command === "run" && (what === "rust" || what === "scripts") && platform in PLATFORMS) await run(what === "rust" ? RUST : SCRIPTS, platform);
else throw new Error("usage: atdd.ts plan | atdd.ts run rust|scripts <platform>");
