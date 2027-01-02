// SPDX-FileCopyrightText: 2027 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// The READMEs tell of the installer's end, and have no way to put Gasho in with it (4rtofl/Gasho.Installer#64):
// node --test scripts/*.test.ts
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { describe, test } from "node:test";
import { ROOT } from "./cargo.ts";
import { RELEASE_TARGETS } from "./native.ts";
import { archiveName } from "./pack.ts";

const READMES = {
  "README.md": { ended: "新しい版は出ません", steps: [/はじめての導入/, /事前準備/, /4 つのステップ/] },
  "README.en.md": { ended: "no new versions", steps: [/First-time setup/i, /Before you start/i, /four steps/i] },
};

for (const [file, { ended, steps }] of Object.entries(READMES)) {
  describe(file, () => {
    const text = fs.readFileSync(path.join(ROOT, file), "utf8");

    test("says that the installer ended, and where Gasho Canary is", () => {
      assert.ok(text.includes(ended), `it does not say 「${ended}」`);
      assert.ok(text.includes("Gasho Canary"));
      assert.ok(text.includes("https://gasho.app/download/"));
    });

    test("has no file of the installer to download, and no steps to put Gasho in with it", () => {
      assert.doesNotMatch(text, /releases\/latest\/download/);
      for (const platform of Object.keys(RELEASE_TARGETS)) assert.ok(!text.includes(archiveName(platform)), archiveName(platform));
      for (const step of steps) assert.doesNotMatch(text, step);
    });
  });
}
