import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    // A temporary folder per test file, removed when the file is done: see the file.
    setupFiles: ["test/support/temp.ts"],
    // Many tests copy the sample and run the whole flow on it: seconds each when the files run side by side.
    testTimeout: 60000,
  },
});
