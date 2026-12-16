// Whether the library's registry answers (G5's local layer for a library, M17). Prints SHERPA-CHECK lines; the token, when
// there is one, comes in the environment only and is never printed.
// Usage: node check-registry.mjs <registry URL>
const [registry] = process.argv.slice(2);
const say = (fact) => console.log(`SHERPA-CHECK ${JSON.stringify(fact)}`);
if (!registry) {
  say({ ok: false, message: "the release record names no registry: set it with sherpa target link <target> --set registry=<URL>" });
  process.exit(0);
}
const headers = process.env.SHERPA_REGISTRY_TOKEN ? { authorization: `Bearer ${process.env.SHERPA_REGISTRY_TOKEN}` } : {};
try {
  const response = await fetch(registry, { method: "HEAD", headers });
  if (response.status >= 500) say({ ok: false, message: `the registry ${registry} answered ${response.status}` });
  else if (response.status === 401 || response.status === 403) say({ ok: false, message: `the registry ${registry} refused the token (${response.status}): set it with sherpa target secret <target> registryToken --prompt` });
  else say({ ok: true, value: registry });
} catch (error) {
  say({ ok: false, message: `the registry ${registry} could not be reached: ${error.message}` });
}
