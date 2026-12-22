// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// Opens the program of a release as a person would, on the machine it is for: unpacks its archive (pack.ts) into a
// folder of its own (with ditto on macOS, as Archive Utility does; with tar elsewhere, which Windows 10 and later have
// too and which reads a zip there), starts the program in it with GASHO_INSTALLER_QUIT_WHEN_OPEN=1, and passes when the
// program says its window opened (OPENED, as src/main.rs prints it once the platform has drawn the window) and ends with
// 0 in time. release.yml's open job runs it on a runner of each machine after pack, so that no release is published
// whose program does not open its window.
//
//   node scripts/open.ts <platform> [dir]     dir: dist/release by default
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { APP, RELEASE_TARGETS } from "./native.ts";
import { archiveName, OUT, programName } from "./pack.ts";

/** What the program prints once its window opened (src/main.rs's OPENED). */
export const OPENED = "gasho-installer: the window opened";
/** How long the program has to open its window: a runner's first frame may take a while (a software renderer on Linux). */
export const TIMEOUT_MS = 120_000;

/** The program in the folder the archive of `platform` was unpacked into. */
export function programIn(platform: string, dir: string): string {
  if (platform.startsWith("darwin-")) return path.join(dir, APP, "Contents/MacOS/gasho-installer");
  return path.join(dir, programName(platform));
}

export interface Opened {
  ok: boolean;
  program: string;
  /** Why it did not pass. */
  why?: string;
  /** What the program printed, on its standard output and error together. */
  output: string;
}

/** Unpacks `archive` into the folder `into`, as above. */
export function unpack(platform: string, archive: string, into: string): void {
  if (platform.startsWith("darwin-")) {
    execFileSync("ditto", ["-x", "-k", archive, into], { stdio: "inherit" });
    return;
  }
  // Windows's own tar (bsdtar) reads a zip; Git's GNU tar, which a runner's PATH may find first, does not.
  const tar = process.platform === "win32" ? path.join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe") : "tar";
  execFileSync(tar, ["-xf", archive, "-C", into], { stdio: "inherit" });
}

/** Unpacks the archive of `platform` in `dir` and starts its program, as above. */
export async function open(platform: string, dir = OUT, { timeoutMs = TIMEOUT_MS } = {}): Promise<Opened> {
  const into = fs.mkdtempSync(path.join(os.tmpdir(), "gasho-installer-open-"));
  unpack(platform, path.join(dir, archiveName(platform)), into);
  const program = programIn(platform, into);
  return new Promise((resolve) => {
    let output = "";
    const child = spawn(program, [], {
      env: { ...process.env, GASHO_INSTALLER_QUIT_WHEN_OPEN: "1" },
      stdio: ["ignore", "pipe", "pipe"],
    });
    child.stdout.on("data", (chunk: Buffer) => (output += chunk));
    child.stderr.on("data", (chunk: Buffer) => (output += chunk));
    let timedOut = false;
    const timer = setTimeout(() => {
      timedOut = true;
      child.kill("SIGKILL");
    }, timeoutMs);
    const done = (why?: string) => {
      clearTimeout(timer);
      fs.rmSync(into, { recursive: true, force: true });
      resolve({ ok: why === undefined, program, why, output });
    };
    child.on("error", (e) => done(`it did not start: ${e.message}`));
    child.on("close", (code, signal) => {
      if (timedOut) done(`it did not open its window within ${timeoutMs / 1000} s`);
      else if (code !== 0) done(`it ended with exit code ${code ?? signal}`);
      else if (!output.includes(OPENED)) done(`it ended, and did not say "${OPENED}"`);
      else done();
    });
  });
}

if (import.meta.main) {
  const platform = process.argv[2];
  if (platform === undefined || !RELEASE_TARGETS[platform]) {
    console.error(`usage: node scripts/open.ts ${Object.keys(RELEASE_TARGETS).join(" | ")} [dir]`);
    process.exit(2);
  }
  const opened = await open(platform, path.resolve(process.argv[3] ?? OUT));
  process.stdout.write(opened.output);
  if (!opened.ok) {
    console.error(`✗ ${archiveName(platform)}: ${opened.program}: ${opened.why}`);
    process.exit(1);
  }
  console.log(`✓ ${archiveName(platform)}: the window opened`);
}
