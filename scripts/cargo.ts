// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// The version of gasho-installer in the source: the version of the [package] table of Cargo.toml, and of the package
// gasho-installer in Cargo.lock. release.ts writes the version of a release there only to build it (main keeps an old
// one: the tag wins), so that `gasho-installer --version` and the Info.plist of Gasho Installer.app say it.
import fs from "node:fs";
import path from "node:path";

export const ROOT = path.resolve(import.meta.dirname, "..");
export const CARGO_TOML = "Cargo.toml";
export const CARGO_LOCK = "Cargo.lock";
export const PACKAGE = "gasho-installer";

/** Where the [package] table of Cargo.toml starts and ends. */
function packageTable(text: string): [number, number] {
  const head = /^\[package\][ \t]*(?=\r?$)/m.exec(text);
  if (!head) throw new Error(`${CARGO_TOML} has no [package]`);
  const start = head.index + head[0].length;
  const next = /^\[/m.exec(text.slice(start));
  return [start, next ? start + next.index : text.length];
}

// LF or CRLF (a checkout on Windows): the line ends are matched, and kept as they are.
const TOML_VERSION_RE = /^version = "([^"]*)"(?=\r?$)/m;
const LOCK_VERSION_RE = new RegExp(`^(\\[\\[package\\]\\]\\r?\\nname = "${PACKAGE}"\\r?\\nversion = ")([^"]*)(?="\\r?$)`, "m");

/** The version in the [package] table of the text of Cargo.toml. */
export function readCargoVersion(text: string): string {
  const [start, end] = packageTable(text);
  const version = TOML_VERSION_RE.exec(text.slice(start, end))?.[1];
  if (!version) throw new Error(`${CARGO_TOML} has no version in [package]`);
  return version;
}

/** Cargo.toml with `version` in its [package] table, and nothing else changed. */
export function writeCargoVersion(text: string, version: string): string {
  const [start, end] = packageTable(text);
  const table = text.slice(start, end);
  if (!TOML_VERSION_RE.test(table)) throw new Error(`${CARGO_TOML} has no version in [package]`);
  return text.slice(0, start) + table.replace(TOML_VERSION_RE, `version = "${version}"`) + text.slice(end);
}

/** Cargo.lock with `version` for the package gasho-installer, and no other package changed. */
export function writeLockVersion(text: string, version: string): string {
  if (!LOCK_VERSION_RE.test(text)) throw new Error(`${CARGO_LOCK} has no package ${PACKAGE}`);
  return text.replace(LOCK_VERSION_RE, (_, head: string) => head + version);
}

export function installerVersion(root = ROOT): string {
  return readCargoVersion(fs.readFileSync(path.join(root, CARGO_TOML), "utf8"));
}

/** Writes `version` into Cargo.toml and Cargo.lock, so that `cargo build --locked` builds it. */
export function writeVersion(version: string, root = ROOT): void {
  const toml = path.join(root, CARGO_TOML);
  const lock = path.join(root, CARGO_LOCK);
  const tomlText = writeCargoVersion(fs.readFileSync(toml, "utf8"), version);
  const lockText = writeLockVersion(fs.readFileSync(lock, "utf8"), version);
  fs.writeFileSync(toml, tomlText);
  fs.writeFileSync(lock, lockText);
}
