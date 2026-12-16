# 0191: Every message a person or a prompt reads is the engine's own

**Status:** accepted, 2026-12-16 (S7-R0-05; migration risks K1, K8). Before `ts-oracle`, so that the Rust engine, whose libraries say other things, can say the same.

## Decision

The texts live in `src/core/messages.ts`. A library's or Node's error is mapped **by its code**, never by its wording, to the engine's text; only the facts of the case (a name, a type, a value, a path) are taken from it.

- **CEL** (`CEL_TEXTS`): every cel-js error code has an engine text, for the check and for the evaluation. Syntax errors do not repeat the parser's position wording. An unknown code says "the expression is not valid CEL" or "the expression could not be evaluated".
- **JSON Schema** (`schemaText`): every keyword the engine's schemas use (`type`, `minLength`, `pattern`, `minimum`, `minItems`, `uniqueItems`, `propertyNames`, `oneOf`, …) has its own wording, in the IR's diagnostics, in a pack's marks and annotations, and in a model answer that does not follow its schema. An unknown keyword says "is not valid (<keyword>)".
- **YAML** (`yamlProblem`): the parser's codes become four engine rules: `yaml/duplicate-key`, `yaml/multiple-documents`, `yaml/indentation` and `yaml/syntax`, each with one text.
- **Node** (`engineMessage`): a system error by its code and path (`ENOENT` → "<path> does not exist"), a JSON text that does not parse, a YAML path that leads nowhere. The CLI's and the server's last handlers and the reviser's refusals (which go back into its prompt) use it.
- **A program that cannot start** says "<program> could not start (not found)" or the system's code, after a fixed prefix (N7).

## Why

These texts reach committed findings and the reviser's prompt. A port with other libraries would change them, and with them the prompts the models see: a behaviour change the differential harness would rightly flag. Making them the engine's before the tag makes them part of the specification the port follows.

## Proof

`test/messages.test.ts`: a test per source asserts the engine's wording, and the message tables hold none of the libraries' texts.
