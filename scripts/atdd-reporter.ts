// SPDX-FileCopyrightText: 2027 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// A reporter of Node.js's test runner for scripts/atdd.ts: one line of JSON for each test that ended, with the names of
// the describes around it, and whether an assertion failed it.
import type { TestEvent } from "node:test/reporters";

export interface Line {
  file: string;
  names: string[];
  result: "pass" | "fail" | "skip";
  /** Failed by an assertion, not by another error. */
  assertion: boolean;
  message: string;
}

export default async function* lines(source: AsyncIterable<TestEvent>): AsyncGenerator<string> {
  // The names around the test being reported: test:start comes in the order the tests are written in.
  const names: string[] = [];
  for await (const { type, data } of source) {
    if (type === "test:start") names.splice(data.nesting, Infinity, data.name);
    if (type !== "test:pass" && type !== "test:fail") continue;
    // A describe ends as a test does, and is none.
    if (data.details.type === "suite") continue;
    const error = type === "test:fail" ? (data.details.error as Error & { cause?: unknown }) : undefined;
    const cause = (error?.cause ?? error) as { code?: unknown; message?: unknown } | undefined;
    const line: Line = {
      file: data.file ?? "",
      names: [...names.slice(0, data.nesting), data.name],
      result: data.skip !== undefined || data.todo !== undefined ? "skip" : type === "test:pass" ? "pass" : "fail",
      assertion: cause?.code === "ERR_ASSERTION",
      message: String(cause?.message ?? cause ?? ""),
    };
    yield `${JSON.stringify(line)}\n`;
  }
}
