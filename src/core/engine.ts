/**
 * The running engine's own command line (S7-R0-11, 0190): `{sherpa}`. In TypeScript it is the Node program, its options
 * (a loader such as tsx) and the script; the Rust engine gives `current_exe()`. A pack command or a hook that runs sherpa
 * again names `{sherpa}`, spliced into its arguments, and so runs the very engine that wrote it.
 */
export function engineCommand(): string[] {
  return [process.execPath, ...process.execArgv, process.argv[1]!].filter((a) => a !== undefined && a !== "");
}

/** The same command for a shell, each word in double quotes. */
export function engineShell(): string {
  return engineCommand()
    .map((a) => `"${a.replace(/(["\\$`])/g, "\\$1")}"`)
    .join(" ");
}
