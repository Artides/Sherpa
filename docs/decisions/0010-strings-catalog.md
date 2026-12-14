# 0010 Texts are keys in the IR and a catalog beside it

2026-12-10 · accepted (repository owner, in session)

A feature IR declares text keys (ID, description, placeholders with their types) and never a text. The texts live in a CSV catalog, `key` column plus one column per language, bound to the IR as an L2 asset by content hash. The core checks that every key has a row, every row a key, every language a text and the same placeholders as the key. How a platform loads translations is the implementer's choice inside the pack's conventions.

Rejected: source-language texts in the IR (the M0 proposal); the owner chose keys only. Consequence: changing a text changes the asset hash and needs a patch version of the IR that binds it.
