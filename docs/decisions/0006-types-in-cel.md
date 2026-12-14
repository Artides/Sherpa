# 0006 IR types in CEL

2026-12-10 · proposed at M0

- An enum value is a string in CEL (`note.status == "saved"`). The core declares the variable with the enum's values and refuses a comparison with a string that is not one.
- An entity or value is a CEL map with a declared schema; it is built with a map literal (`{"id": "", "title": title}`) and the core checks the literal against the type named beside it (`let.type`, a parameter's type).
- `int` is 64-bit and arrives in JavaScript as BigInt; the core converts at its boundary. A number in a vector is written with its type.
- Type references use CEL's own spelling: `list<T>`, `map<K, V>`.

Rejected: protobuf messages for IR types (the chosen library has none, and the IR would need a second schema language).
