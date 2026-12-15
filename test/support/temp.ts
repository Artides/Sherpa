import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll } from "vitest";

// Every test file gets a temporary folder of its own, and it goes when the file is done. The tests copy the sample many times,
// make keys and run the command line; each of those asks the system for its temporary folder, here and in the processes it
// starts, so all of it lands under this one and nothing is left on the machine. What a test asserts does not change.
const before = process.env["TMPDIR"];
// Who gives an act in a project that does not sign (0179) is the git author: the same one on every machine and in CI, which
// has none of its own. A test that needs another sets these itself.
process.env["GIT_AUTHOR_NAME"] = "Sample Developer";
process.env["GIT_AUTHOR_EMAIL"] = "sample-developer@example.invalid";
const own = mkdtempSync(join(tmpdir(), "sherpa-test-"));
process.env["TMPDIR"] = own;

afterAll(() => {
  if (before === undefined) delete process.env["TMPDIR"];
  else process.env["TMPDIR"] = before;
  rmSync(own, { recursive: true, force: true, maxRetries: 3 });
  // Removing the copies of a file that builds takes longer than a hook's ten seconds when the files run side by side.
}, 300_000);
