# 03 Expressions: the IR type language and the CEL profile

## Purpose

Every value the IR talks about has a type written in one small type language, and every condition, computed value and expectation in the IR is an expression in one closed profile of standard CEL (cel-spec). This file defines both: which types exist and how their values are written, which part of CEL the engine accepts, what each place of an expression may read, how expressions are type-checked against IR types, and what happens when evaluation goes wrong. The interpreter of `04-semantics.md` evaluates expressions only as this file says.

## Concepts

- **Type expression**: a string naming a type, written in an IR file wherever a field, parameter, input, output or binding has a type (as defined in `02-ir.md`). It is parsed once, when the file is loaded, into a structured type; nothing reads the string again.
- **Primitive types**: `string`, `int`, `double`, `bool`, `bytes`, `timestamp`, `duration`.
- **Named type**: an entity, value or enum type declared in a domain or port file (as defined in `02-ir.md`). Entities and values are **record types** (named, with typed fields); an enum is a closed set of value IDs.
- **Alias**: the name under which a file refers to a file it requires (`alias.Name`, as defined in `02-ir.md`).
- **Wire form**: the one spelling of a value of a type in JSON: in records, stored oracles, protocol payloads and generated test data.
- **Expression**: a CEL source text in an IR file. Each one sits at a **place** (an invariant, a guard, a step's value, …) that fixes its **scope** (the variables it may read, each with an IR type) and its **expected type**.
- **Profile**: the closed list of CEL syntax, functions and macros the engine accepts. Anything not listed is refused.
- **Check error**: a diagnostic found before any evaluation, with a rule ID `expr/<kind>` and a span. **Evaluation error**: an error value produced while evaluating, with a kind (`expr/eval-<kind>`) and the span of the sub-expression that produced it.
- **Span**: a location in an IR file, as defined in `01-records.md` (byte offset, line, column in Unicode scalar values).
- **Project**: the immutable, linked set of IR files (as defined in `02-ir.md`).

Words used as in `README.md`: person, engine, act.

## Rules

### The type language

#### FS-EXPR-01 The grammar of type expressions

A type expression is exactly one of:

| Form | Meaning |
|---|---|
| `string`, `int`, `double`, `bool`, `bytes`, `timestamp`, `duration` | a primitive type |
| `unit` | no value (only as an output, FS-EXPR-06) |
| `list<T>` | a list of values of type `T` |
| `map<K, V>` | a map from keys of type `K` to values of type `V` |
| `optional<T>` | a value of type `T`, or none (FS-EXPR-05) |
| `Name` | a named type declared in the same file |
| `alias.Name` | a named type provided by the file required under `alias` |

`Name` matches `^[A-Za-z][A-Za-z0-9]*$`; `alias` matches `^[a-z][A-Za-z0-9]*$`. Spaces are accepted after `<`, around `,` and before `>`; the canonical spelling, which the engine writes, has none except exactly one space after the comma of a map (`map<string, int>`). Any other text is `expr/type-syntax` at the type expression (reported by the IR checks as `ir/type/syntax`, `02-ir.md` FS-IR-16), and the element that holds it takes no part in type checking.

- **Source:** old docs `docs/sherpa.md` §3.1 ("Tipi"); decision 0006 (CEL's own spelling of `list<T>`, `map<K, V>`); plan §3.2 ("Type references are parsed once"); observed behaviour: `src/core/ir/types.ts` at `ts-oracle-2` accepted the same forms without `optional`. `optional<T>` is new (plan §7.2, D1 multiplicity `0..1`; Q-EXPR-3).
- **Acceptance:**
  - `fs_expr_01_every_form_parses`: *Given* a field of each form in the table, *when* the file is loaded, *then* each parses to its structured type and no diagnostic is reported.
  - `fs_expr_01_canonical_spelling`: *Given* `map< string ,int >`, *when* it is parsed and written back, *then* the written text is `map<string, int>`.
  - `fs_expr_01_bad_syntax_is_located`: *Given* a field of type `list<int`, *when* the file is loaded, *then* `expr/type-syntax` is reported at that type expression.

#### FS-EXPR-02 A type expression is parsed once

The engine parses each type expression when its file is loaded and keeps only the structured type. Every later use (checking, evaluation, generation, diagrams, the Markdown view) reads the structured type; two type expressions that differ only in spaces are the same type.

- **Source:** new (plan §3.2, "Type references are parsed once into `TypeExpr`").
- **Acceptance:**
  - `fs_expr_02_spacing_does_not_change_type`: *Given* two fields typed `map<string,int>` and `map<string, int>`, *when* both are compared, *then* they have the same type.

#### FS-EXPR-03 Named types resolve by file, not by spelling

`Name` resolves to the entity, value or enum type of that ID declared in the same file; `alias.Name` resolves to the type of that ID in the file required under `alias`, which must provide it (the linking rules are those of `02-ir.md`). A name that resolves to nothing is `expr/type-unknown` at the type expression (`ir/type/unknown` in the IR checks). Two references denote the same type exactly when they resolve to the same declaring file and ID, whatever alias each file uses.

- **Source:** old docs `docs/sherpa.md` §3.1; observed behaviour: `qualify` in `src/core/interpreter/run.ts` at `ts-oracle-2` rewrote a provider's type into the consumer's alias.
- **Acceptance:**
  - `fs_expr_03_alias_resolves_to_provider`: *Given* a feature requiring `lend.domain` as `domain` and a field typed `domain.Loan`, *when* the project is linked, *then* the field has the record type `Loan` of `lend.domain`.
  - `fs_expr_03_same_type_through_two_aliases`: *Given* two files requiring `lend.domain` as `d` and `domain`, *when* a value of `d.Loan` is passed where `domain.Loan` is expected, *then* it type-checks.
  - `fs_expr_03_unknown_name`: *Given* a field typed `domain.Lone`, *when* the file is checked, *then* `expr/type-unknown` is reported at the type expression.

#### FS-EXPR-04 Map keys are strings or enum values

The key type `K` of `map<K, V>` must be `string` or an enum type. Any other key type is `expr/type-map-key` at the type expression.

- **Source:** decision 0005 (maps with non-string keys were among the old library's failures, "areas the IR can avoid"); new as a rule (plan §3.7).
- **Acceptance:**
  - `fs_expr_04_int_keys_are_refused`: *Given* a field typed `map<int, string>`, *when* the file is checked, *then* `expr/type-map-key` is reported.
  - `fs_expr_04_enum_keys_are_accepted`: *Given* an enum `LoanStatus` and a field typed `map<LoanStatus, int>`, *when* the file is checked, *then* no diagnostic is reported.

#### FS-EXPR-05 `optional<T>` is a top-level wrapper only

`optional<T>` may be the whole type of a record field, a parameter, an input, a view-state field, an event parameter or an output. It may not appear inside `list<…>`, `map<…>` or another `optional<…>`; there it is `expr/type-optional-nested`. `T` may not be `unit`.

- **Source:** new (plan §7.2, D1 `0..1`); Q-EXPR-3.
- **Acceptance:**
  - `fs_expr_05_nested_optional_is_refused`: *Given* a field typed `list<optional<string>>`, *when* the file is checked, *then* `expr/type-optional-nested` is reported.
  - `fs_expr_05_optional_field_is_accepted`: *Given* a record field `returnedAt` typed `optional<timestamp>`, *when* the file is checked, *then* no diagnostic is reported.

#### FS-EXPR-06 `unit` is only an output

`unit` may be only the whole output type of a use case or a port operation. Anywhere else it is `expr/type-unit-place`. It has no value to write: a `return` of a `unit` use case has no value (`02-ir.md`), and where a wire form needs one it is `null` (FS-EXPR-09).

- **Source:** old docs `docs/ir-reference.md` (useCase `output`: "`unit` when there is none"); new as a restriction.
- **Acceptance:**
  - `fs_expr_06_unit_field_is_refused`: *Given* a record field typed `unit`, *when* the file is checked, *then* `expr/type-unit-place` is reported.

#### FS-EXPR-07 How IR types are seen in CEL

Each IR type has exactly one CEL type:

| IR type | CEL type |
|---|---|
| `string`, `int`, `double`, `bool`, `bytes` | the CEL type of that name |
| `timestamp`, `duration` | CEL `google.protobuf.Timestamp`, `google.protobuf.Duration` (written `timestamp`, `duration` in every message) |
| `list<T>`, `map<K, V>` | CEL `list(T)`, `map(K, V)` |
| `optional<T>` | CEL `optional_type(T)` |
| entity or value `R` | a record type known to the checker under its qualified name, with one typed field per declared field |
| enum `E` | an **enum string type**: a value is the value's ID as a string; it is accepted wherever a `string` is read, and a `string` is accepted where `E` is expected only as a literal naming one of `E`'s values (FS-EXPR-34) |
| `unit` | CEL `null_type` |

The checker never infers `dyn` for an IR-typed value: every variable, field and item has its declared type, inside lists and records too.

- **Source:** decision 0006 (an enum value is a string; entities as typed values); decision 0207 (record types are declared to the checker; construction works); observed behaviour: `src/core/cel/cel.ts` at `ts-oracle-2` declared entities as maps with a schema, and items inside lists as `dyn`.
- **Acceptance:**
  - `fs_expr_07_field_of_list_item_is_typed`: *Given* `loans` of type `list<domain.Loan>`, *when* `loans.all(l, l.titel != "")` is checked, *then* `expr/unknown-field` is reported at `l.titel`.
  - `fs_expr_07_enum_reads_as_string`: *Given* `loan.status` of enum type `LoanStatus`, *when* `loan.status + "!"` is checked, *then* its type is `string`.

#### FS-EXPR-08 Equality compares values, field by field

`==` and `!=` compare two values of the same type structurally: records field by field (an absent optional field equals only an absent one), lists element by element in order, maps by their key sets and the value at each key, optionals by presence and then value. An entity's identity field does not change `==`. `int` and `double` compare by numeric value (`1 == 1.0` is true). Comparing two values of different types other than `int` and `double` is the check error `expr/no-overload`. `NaN` is not equal to itself.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("`==` compares two values field by field. `identity` … does not change `==`"); decision 0207 (observed: heterogeneous equality, `1 == 1.0` is true); cel-spec, equality.
- **Acceptance:**
  - `fs_expr_08_records_compare_by_fields`: *Given* two `Loan` values with equal fields and equal IDs, and two that differ only in `title`, *when* each pair is compared with `==`, *then* the first is true and the second false.
  - `fs_expr_08_mixed_numbers_compare_by_value`: *Given* the expression `1 == 1.0`, *when* it is evaluated, *then* it is true.
  - `fs_expr_08_string_and_int_do_not_compare`: *Given* `"1" == 1`, *when* it is checked, *then* `expr/no-overload` is reported.

### Values and their wire form

#### FS-EXPR-09 One wire form per type

Every value has exactly one wire form in JSON:

| Type | Wire form |
|---|---|
| `string` | a JSON string of Unicode scalar values |
| `int` | a JSON integer (FS-EXPR-12) |
| `double` | a JSON number (FS-EXPR-12) |
| `bool` | `true` or `false` |
| `bytes` | a JSON string, standard base64 with padding |
| `timestamp` | a JSON string (FS-EXPR-10) |
| `duration` | a JSON string (FS-EXPR-11) |
| `list<T>` | a JSON array of `T`'s wire forms, in list order |
| `map<K, V>` | a JSON object; each key is the key's string (an enum key is its value ID); entries are written in ascending order of key by Unicode scalar value |
| entity or value | a JSON object with one member per present field, members written in the order the type declares its fields; an absent optional field has no member |
| enum | a JSON string: the value's ID |
| `optional<T>` | as a record member: the member is absent for none, `T`'s wire form for a value; anywhere else: `null` for none, `T`'s wire form for a value |
| `unit` | `null` |

Where a record of `01-records.md` imposes canonical JSON for hashing, that file's member order applies to the bytes hashed; the value is the same.

- **Source:** decision 0042 (one wire form for timestamps, durations and bytes, "the same in an IR, a vector and on every target"); plan §3.7 ("map values are canonicalised with sorted keys at every boundary"); plan §3.6 (sort by scalar value); optional and member order new.
- **Acceptance:**
  - `fs_expr_09_wire_forms_round_trip`: *Given* one value of every type of the table, *when* each is written to its wire form and read back as its type, *then* the value read equals the value written.
  - `fs_expr_09_map_entries_are_sorted`: *Given* the map `{"b": 1, "a": 2, "é": 3}`, *when* it is written, *then* the members are in the order `a`, `b`, `é`.
  - `fs_expr_09_absent_optional_member`: *Given* a `Loan` whose `returnedAt` is none, *when* it is written, *then* the object has no `returnedAt` member.

#### FS-EXPR-10 Timestamps: RFC 3339 in UTC, to the millisecond

A timestamp is written `YYYY-MM-DDThh:mm:ssZ` when its milliseconds are zero and `YYYY-MM-DDThh:mm:ss.fffZ` (exactly three digits) otherwise, always in UTC with `Z`. Years run from 0001 to 9999. Reading accepts only these two forms. A timestamp with a non-zero part below the millisecond cannot be written: the engine reports `expr/eval-precision` where it would be written (FS-EXPR-39) and never rounds it.

- **Source:** decision 0042 (RFC 3339 UTC, at most milliseconds; "Sub-millisecond instants are refused, not rounded"; "Time zones do not exist"); plan §3.7 (Time); Q-EXPR-5.
- **Acceptance:**
  - `fs_expr_10_whole_second_has_no_fraction`: *Given* the instant 2026-01-02 03:04:05.000 UTC, *when* it is written, *then* it is `"2026-01-02T03:04:05Z"`.
  - `fs_expr_10_fraction_has_three_digits`: *Given* the instant 2026-01-02 03:04:05.250 UTC, *when* it is written, *then* it is `"2026-01-02T03:04:05.250Z"`.
  - `fs_expr_10_offsets_are_refused_on_read`: *Given* the wire value `"2026-01-02T04:04:05+01:00"` for a `timestamp`, *when* it is read, *then* `expr/wire-form` is reported.
  - `fs_expr_10_sub_millisecond_is_not_rounded`: *Given* `timestamp("2026-01-02T03:04:05Z") + duration("1us")` as a `let` value, *when* a scenario records it, *then* the run fails with `expr/eval-precision`.

#### FS-EXPR-11 Durations: seconds with `s`, to the millisecond

A duration is written as a decimal number of seconds followed by `s`: an optional `-`, the whole seconds without leading zeros, and, only when the milliseconds are not zero, a `.` with one to three digits and no trailing zero (`90s`, `0s`, `-1s`, `0.25s`, `-3.5s`, `0.001s`). Its range is that of cel-spec (±315,576,000,000 s). Reading accepts only this form. A duration with a non-zero part below the millisecond cannot be written (`expr/eval-precision`).

- **Source:** decision 0042 (seconds with an `s`); plan §3.7; precision new (Q-EXPR-5). Observed behaviour: `src/core/cel/cel.ts` at `ts-oracle-2` allowed up to nine fraction digits.
- **Acceptance:**
  - `fs_expr_11_duration_spelling`: *Given* the durations 90 s, 0 s, −1 s, 250 ms and −3500 ms, *when* each is written, *then* they are `90s`, `0s`, `-1s`, `0.25s` and `-3.5s`.
  - `fs_expr_11_cel_units_are_not_wire_form`: *Given* the wire value `"1h30m"` for a `duration`, *when* it is read, *then* `expr/wire-form` is reported.

#### FS-EXPR-12 Numbers that can be written

An `int` value is written only when its magnitude is at most 2⁵³ − 1; a `double` only when it is finite, with the shortest decimal that reads back as the same double and the number layout of RFC 8785 (`-0` is written `0`). A value outside these limits cannot be written: `expr/eval-unrepresentable` where it would be written (FS-EXPR-39). Evaluation itself uses the full 64-bit `int` range and IEEE doubles.

- **Source:** plan §3.8 (RFC 8785; "an integer outside ±2⁵³ is refused in hashed data"); decision 0207 (`serde_jcs` refuses such integers); observed behaviour: `fromCel` in `src/core/cel/cel.ts` at `ts-oracle-2` refused integers beyond the safe range. Q-EXPR-1.
- **Acceptance:**
  - `fs_expr_12_large_int_evaluates_but_is_not_written`: *Given* a `let` of type `int` with value `9007199254740992 + 1`, *when* a scenario records it, *then* the run fails with `expr/eval-unrepresentable` at that value.
  - `fs_expr_12_infinite_double_is_not_written`: *Given* a derived `double` value `1.0 / 0.0`, *when* the screen's record is made, *then* the run fails with `expr/eval-unrepresentable`.

#### FS-EXPR-13 A value read from the wire is checked against its type

Whenever the engine reads a value in wire form for a known type (a stored oracle, a protocol parameter, a recorded answer), it checks it completely: the JSON kind, the form of `bytes`, `timestamp` and `duration`, an enum value among the enum's IDs, a record with every non-optional field and no unknown member, map keys valid for `K`. The first problem in document order is `expr/wire-form` at the JSON Pointer of the offending part; the value is not used.

- **Source:** decision 0042 ("a value that is not in the form is a diagnostic"); observed behaviour: `Cel.conforms` in `src/core/cel/cel.ts` at `ts-oracle-2` checked kinds, wire forms, enum values, missing and unknown fields.
- **Acceptance:**
  - `fs_expr_13_unknown_member_is_located`: *Given* the wire value `{"id": "l1", "title": "Drill", "status": "lent", "colour": "red"}` for `Loan`, *when* it is read, *then* `expr/wire-form` is reported at `/colour`.
  - `fs_expr_13_bad_enum_value`: *Given* `"lnt"` for `LoanStatus`, *when* it is read, *then* `expr/wire-form` is reported at the value.

#### FS-EXPR-14 In an IR file, a value is always an expression

An IR file never holds a value as YAML data: wherever the IR gives a value (an initial value, a parameter, a port answer, a default), it writes a CEL expression in a string. A constant of each type is spelt:

| Type | Constant |
|---|---|
| `string` | `"text"` or `'text'` (cel-spec escapes) |
| `int`, `double` | `42`, `-7`, `1.5`, `0.0` |
| `bool` | `true`, `false` |
| `bytes` | `b"\x01\x02"` |
| `timestamp`, `duration` | `timestamp("2026-01-02T03:04:05Z")`, `duration("90s")` |
| `list<T>`, `map<K, V>` | `[a, b]`, `{"k": v}` |
| entity or value | `domain.Loan{id: "l1", title: "Drill", status: "lent"}` |
| enum | `"lent"` |
| `optional<T>` | `optional.of(v)`, `optional.none()` |
| `unit` | `null` |

- **Source:** decision 0006 (values built in CEL); observed behaviour: scenario answers (`returns`) and starts (`with`) were CEL strings at `ts-oracle-2` (`run.ts`); record construction new (decision 0207).
- **Acceptance:**
  - `fs_expr_14_constants_of_every_type`: *Given* a scenario answer of each type written as in the table, *when* the file is checked and the scenario run, *then* each answer type-checks and evaluates to the expected value.

### The CEL profile

#### FS-EXPR-15 The profile is closed

The engine accepts exactly the syntax, functions and macros this file lists (FS-EXPR-16 to FS-EXPR-27). Any other function, macro, method, identifier of a type (`dyn`, `type`, `uint`, `google.protobuf.*`), extension or syntax form (`?.`, `[?…]`, `{?key: …}` optional entries) is the check error `expr/not-in-profile`, located at the call or the syntax, and names what was refused. The engine registers no function the profile does not list, so evaluation never reaches one.

- **Source:** plan §3.7 ("no extension the profile does not list"); decision 0005 (the IR restricts CEL to a subset; G2 refuses expressions outside it).
- **Acceptance:**
  - `fs_expr_15_unlisted_function_is_refused`: *Given* `"%s".format([title])`, *when* it is checked, *then* `expr/not-in-profile` is reported at the call of `format`.
  - `fs_expr_15_optional_selection_is_refused`: *Given* `loan.?returnedAt`, *when* it is checked, *then* `expr/not-in-profile` is reported.
  - `fs_expr_15_listed_functions_are_accepted`: *Given* one well-typed call of every function and macro of the profile, *when* each is checked, *then* none is refused.

#### FS-EXPR-16 Literals

The literals of the profile are cel-spec's `int`, `double`, `string` (single, double or triple quotes; raw strings), `bytes` and `bool` literals, list and map literals, and record construction (FS-EXPR-17). An unsigned literal (`1u`) is `expr/not-in-profile`. `null` is accepted only as a whole expression whose expected type is `unit`; anywhere else it is `expr/not-in-profile`. An `int` literal outside the 64-bit range is `expr/syntax`. A map literal with two equal constant keys is `expr/duplicate-key`.

- **Source:** cel-spec, literals; Q-EXPR-4 (no `uint`); null restriction new.
- **Acceptance:**
  - `fs_expr_16_unsigned_literal_is_refused`: *Given* `size(tags) > 0u`, *when* it is checked, *then* `expr/not-in-profile` is reported at `0u`.
  - `fs_expr_16_null_only_for_unit`: *Given* `loan.title == null`, *when* it is checked, *then* `expr/not-in-profile` is reported at `null`.

#### FS-EXPR-17 Records are constructed with every field

A record value is constructed as `Type{field: value, …}` where `Type` is a record type as the file names it (`Loan` or `alias.Loan`). Every field the type declares must be given, except optional fields, which may be left out (they are then absent). A missing field is `expr/missing-field`; a field the type does not have is `expr/unknown-field`; a field given twice is `expr/duplicate-key`; each value must have the field's type (FS-EXPR-34). A map literal is never a record.

- **Source:** decision 0207 (construction `Type{field: v}` works in the chosen library); `docs/rewrite/inputs/prompts/ir-semantics.md` (building a value checks no invariant); observed behaviour: entities were built with map literals checked against the named type at `ts-oracle-2` (decision 0006).
- **Acceptance:**
  - `fs_expr_17_missing_field_is_refused`: *Given* `domain.Loan{id: "", title: title}` where `Loan` also has `status`, *when* it is checked, *then* `expr/missing-field` is reported naming `status`.
  - `fs_expr_17_optional_field_may_be_left_out`: *Given* `Loan` with optional `returnedAt` and a construction that omits it, *when* it is evaluated, *then* the value's `returnedAt` is absent.
  - `fs_expr_17_map_literal_is_not_a_record`: *Given* a `let` of type `domain.Loan` with value `{"id": "", "title": "x", "status": "draft"}`, *when* it is checked, *then* `expr/type-mismatch` is reported.
  - `fs_expr_17_construction_checks_no_invariant`: *Given* `Loan` with the invariant `size(loan.title) > 0` and the construction `Loan{id: "", title: "", status: "draft"}`, *when* it is evaluated, *then* it yields the value without error.

#### FS-EXPR-18 Operators

The profile's operators are cel-spec's: `!`, unary `-`, `*`, `/`, `%`, `+`, `-`, `<`, `<=`, `>`, `>=`, `==`, `!=`, `in` (list membership by `==`; map membership by key), `&&`, `||`, `? :`, indexing `[]` (lists by `int`, maps by key), field selection `.` on records. Their overloads:

- `int` with `int`: `+ - * / %`. Every overflow, including `-(-9223372036854775808)` and `-9223372036854775808 / -1`, is `expr/eval-overflow`. `/` truncates toward zero; `%` takes the sign of the dividend; `/` or `%` by zero is `expr/eval-division-by-zero`.
- `double` with `double`: `+ - * /`, IEEE 754 (no error on division by zero; see FS-EXPR-12 for writing).
- `string + string`, `bytes + bytes`, `list<T> + list<T>`.
- `timestamp` and `duration`: FS-EXPR-25.
- No implicit conversion: an arithmetic operator with an `int` and a `double` is `expr/no-overload`.

- **Source:** plan §3.7 (Numbers: 64-bit, overflow is an error, no implicit conversion); decision 0207 (observed: overflow is an error); cel-spec, operators.
- **Acceptance:**
  - `fs_expr_18_int_overflow_is_an_error`: *Given* `9223372036854775807 + 1`, *when* it is evaluated, *then* the result is `expr/eval-overflow` at the `+`.
  - `fs_expr_18_division_truncates`: *Given* `-7 / 2` and `-7 % 2`, *when* they are evaluated, *then* they give `-3` and `-1`.
  - `fs_expr_18_mixed_arithmetic_is_refused`: *Given* `count * 1.5` with `count` an `int`, *when* it is checked, *then* `expr/no-overload` is reported.

#### FS-EXPR-19 Ordering exists only within one type

`< <= > >=` apply to two operands of the same type among `int`, `double`, `string`, `bytes`, `bool`, `timestamp`, `duration`. Strings order by Unicode scalar value (the order of their UTF-8 bytes), bytes lexicographically, `false < true`. Ordering across types, including `int` with `double` (`1 < 1.5`), is `expr/no-overload`. Enum values, records, lists, maps and optionals are not ordered (`expr/no-overload`).

- **Source:** decision 0207 (observed: `1 < 1.5` is a check error); plan §3.6 (every sort by scalar value); enum restriction new.
- **Acceptance:**
  - `fs_expr_19_cross_type_ordering_is_refused`: *Given* `1 < 1.5`, *when* it is checked, *then* `expr/no-overload` is reported.
  - `fs_expr_19_strings_order_by_scalar_value`: *Given* `"Z" < "a"` and `"é" > "z"`, *when* they are evaluated, *then* both are true.
  - `fs_expr_19_enums_are_not_ordered`: *Given* `loan.status < "lent"`, *when* it is checked, *then* `expr/no-overload` is reported.

#### FS-EXPR-20 Functions

The profile's functions are exactly these (receiver style `x.f(…)` or global `f(x, …)` as cel-spec defines each):

| Group | Functions |
|---|---|
| Size | `size` of `string` (Unicode scalar values), `bytes`, `list`, `map` |
| Strings (cel-spec) | `contains`, `startsWith`, `endsWith`, `matches` (FS-EXPR-24) |
| Strings (cel-spec strings extension) | `charAt`, `indexOf`, `lastIndexOf`, `substring`, `replace`, `split`, `trim`, `lowerAscii`, `upperAscii`, and `join` on `list<string>` |
| Conversions | FS-EXPR-21 |
| Time | FS-EXPR-25 |
| Math (cel-spec math extension) | `math.abs`, `math.ceil`, `math.floor`, `math.round`, `math.trunc`, `math.sign` |
| Optionals (cel-spec optional library) | `optional.of`, `optional.none`, `hasValue`, `value`, `orValue`, `or` (FS-EXPR-23) |

Each function behaves as cel-spec (and its extension) defines it, with the string positions of FS-EXPR-24.

- **Source:** plan §3.7 (Strings: `size`, `substring`, indexes count code points); cel-spec standard definitions and the strings, math and optionals extensions as implemented by the chosen library (decision 0207); the list is new. Q-EXPR-6.
- **Acceptance:**
  - `fs_expr_20_size_counts_scalar_values`: *Given* `size("😀abc")`, *when* it is evaluated, *then* it is `4`.
  - `fs_expr_20_trim_and_split`: *Given* `" a,b ".trim().split(",")`, *when* it is evaluated, *then* it is `["a", "b"]`.

#### FS-EXPR-21 Conversions

The conversion functions are `int(int|double|string|timestamp)`, `double(int|double|string)`, `string(string|int|double|bool|bytes|timestamp|duration)`, `bytes(string|bytes)`, `bool(bool|string)`, `timestamp(string|timestamp)`, `duration(string|duration)`. A conversion that fails (`int("x")`, `int(1e300)`, `bytes` of invalid text, `timestamp("yesterday")`) is `expr/eval-conversion`. `int(double)` truncates toward zero. `timestamp(string)` accepts RFC 3339 with any offset and gives the instant; `duration(string)` accepts cel-spec's units (`1h30m`, `90s`, `250ms`). `string(timestamp)` and `string(duration)` give the wire forms of FS-EXPR-10 and FS-EXPR-11 (or `expr/eval-precision`); `string(double)` gives the spelling of FS-EXPR-12.

- **Source:** cel-spec, type conversions; plan §3.7; wire spellings decision 0042; spelling of `string(double)` new (plan §3.8, RFC 8785 number form).
- **Acceptance:**
  - `fs_expr_21_failed_conversion_is_an_error`: *Given* `int("twelve")`, *when* it is evaluated, *then* the result is `expr/eval-conversion`.
  - `fs_expr_21_double_spelling`: *Given* `string(0.1 + 0.2)` and `string(1e21)`, *when* they are evaluated, *then* they are `"0.30000000000000004"` and `"1e+21"`.
  - `fs_expr_21_timestamp_reads_offsets`: *Given* `timestamp("2026-01-02T04:04:05+01:00") == timestamp("2026-01-02T03:04:05Z")`, *when* it is evaluated, *then* it is true.

#### FS-EXPR-22 Macros

The profile's macros are cel-spec's `has(x.f)`, `l.all(x, p)`, `l.exists(x, p)`, `l.exists_one(x, p)`, `l.map(x, f)`, `l.map(x, p, f)` and `l.filter(x, p)`, over lists and over maps (iterating keys). `has(r.f)` on a record is allowed only when `f` is an optional field and is true when the field is present; on a non-optional field it is `expr/has-always-true`. `has(m.k)` on a map tests the key. The macro's variable may not reuse a name already in scope (`expr/shadowed-name`). `cel.bind` and every other macro are `expr/not-in-profile`. Error values inside `all`, `exists` and `exists_one` follow cel-spec (an error is absorbed when another element decides the result).

- **Source:** plan §3.7 (Macros); cel-spec, macros; `has` restriction new.
- **Acceptance:**
  - `fs_expr_22_has_on_optional_field`: *Given* a `Loan` with `returnedAt` absent, *when* `has(loan.returnedAt)` is evaluated, *then* it is false.
  - `fs_expr_22_has_on_required_field_is_refused`: *Given* `has(loan.title)`, *when* it is checked, *then* `expr/has-always-true` is reported.
  - `fs_expr_22_exists_absorbs_errors`: *Given* `[0, 1].exists(x, 10 / x == 10)`, *when* it is evaluated, *then* it is true.

#### FS-EXPR-23 Optional values are unwrapped explicitly

A value of type `optional<T>` is read only through `hasValue()`, `value()`, `orValue(d)` (with `d` of type `T`) and `or(o)`; `optional.of(v)` and `optional.none()` make one. `value()` on none is `expr/eval-no-value`. Field selection, indexing or an operator on an optional value directly is `expr/no-overload`. `optional.none()` is accepted wherever any `optional<T>` is expected. Selecting an optional record field (`loan.returnedAt`) gives a value of type `optional<T>`.

- **Source:** cel-spec optional library as implemented by the chosen library (decision 0207, extension `optionals`); new (Q-EXPR-3).
- **Acceptance:**
  - `fs_expr_23_or_value`: *Given* `loan.returnedAt` absent, *when* `loan.returnedAt.orValue(timestamp("1970-01-01T00:00:00Z"))` is evaluated, *then* it is the 1970 instant.
  - `fs_expr_23_value_of_none_is_an_error`: *Given* `loan.returnedAt` absent, *when* `loan.returnedAt.value() < loan.dueAt` is evaluated, *then* the result is `expr/eval-no-value`.
  - `fs_expr_23_direct_use_is_refused`: *Given* `loan.returnedAt < loan.dueAt` with `returnedAt` optional, *when* it is checked, *then* `expr/no-overload` is reported.

#### FS-EXPR-24 Strings are sequences of Unicode scalar values; patterns are RE2

Every length, index and position in a string function (`size`, `charAt`, `indexOf`, `lastIndexOf`, `substring`) counts Unicode scalar values; an index outside the string is `expr/eval-index`. `s.matches(p)` is true when the pattern matches anywhere in `s` (unanchored). The pattern:

- must be a string literal; a computed pattern is `expr/regex`;
- is in RE2 syntax, compiled when the expression is checked; a pattern that does not compile, or uses look-around or backreferences, is `expr/regex` at the pattern;
- is read one scalar value at a time with Unicode classes: `.` is any scalar value except line feed, `\s` is the Unicode White_Space property (tab, line feed, U+000B, U+000C, carriage return, space, U+0085, U+00A0, U+2028, U+3000 and the others of the property; not U+200B, not U+FEFF), `\d` is the Unicode decimal digits (Nd), `\w` is Unicode word characters; `(?i)` uses simple case folding.

Matching runs in time linear in the length of the text.

- **Source:** plan §3.7 (`matches`: RE2 syntax, no lookaround, no backreferences, linear time); decision 0207 (observed: no look-around, linear time); `docs/rewrite/inputs/prompts/ir-semantics.md` (`\s` is White_Space; a pattern is read one code point at a time); decision 0059 via `ir-semantics.md`; literal-only pattern new.
- **Acceptance:**
  - `fs_expr_24_substring_by_scalar_values`: *Given* `"😀ab".substring(1, 2)`, *when* it is evaluated, *then* it is `"a"`.
  - `fs_expr_24_lookahead_is_refused`: *Given* `title.matches("a(?=b)")`, *when* it is checked, *then* `expr/regex` is reported at the pattern.
  - `fs_expr_24_computed_pattern_is_refused`: *Given* `title.matches(pattern)` with `pattern` a variable, *when* it is checked, *then* `expr/regex` is reported.
  - `fs_expr_24_white_space_is_unicode`: *Given* `" ".matches("\\S")` and `"​".matches("\\S")`, *when* they are evaluated, *then* the first is false and the second true.

#### FS-EXPR-25 Time: instants, spans and explicit zones

The time operations are cel-spec's: `timestamp + duration`, `duration + timestamp`, `timestamp - duration`, `timestamp - timestamp` (a duration), `duration ± duration`, comparisons within each type, and a result outside cel-spec's range is `expr/eval-range`. The calendar getters of a timestamp (`getFullYear`, `getMonth`, `getDate`, `getDayOfMonth`, `getDayOfWeek`, `getDayOfYear`, `getHours`, `getMinutes`, `getSeconds`, `getMilliseconds`) must be called with a zone argument that is a string literal, either `"UTC"` or a fixed offset `"+HH:MM"`/`"-HH:MM"`; without a zone, with a computed zone, or with any other zone (an IANA name included) they are `expr/zone`. The getters of a duration (`getHours`, `getMinutes`, `getSeconds`, `getMilliseconds`) take no zone; as in cel-spec, the first three give the whole span in their unit, truncated, and `getMilliseconds` the milliseconds of its last second (`duration("123.321s").getMilliseconds()` is `321`).

- **Source:** plan §3.7 (Time: "no local-time getter without an explicit zone"); decision 0042 ("Time zones do not exist: an instant is UTC"); decision 0201 (the old engine's `Date` local-time getters, observed); Q-EXPR-2.
- **Acceptance:**
  - `fs_expr_25_getter_needs_a_zone`: *Given* `loan.lentAt.getHours()`, *when* it is checked, *then* `expr/zone` is reported.
  - `fs_expr_25_fixed_offset_getter`: *Given* `timestamp("2026-01-01T23:30:00Z").getDate("+01:00")`, *when* it is evaluated, *then* it is `2`.
  - `fs_expr_25_arithmetic`: *Given* `timestamp("2026-01-01T00:00:00Z") + duration("1h") == timestamp("2026-01-01T01:00:00Z")`, *when* it is evaluated, *then* it is true.

#### FS-EXPR-26 Comprehensions over maps never expose an order

A map's keys are iterated in ascending order by Unicode scalar value. Even so, a `map` or `filter` macro over a map (which produces a list) is accepted only when its result is directly the argument of `size`, the right operand of `in`, or the target of `all`, `exists` or `exists_one`; anywhere else it is `expr/map-order` at the macro. `all`, `exists` and `exists_one` over a map are always accepted.

- **Source:** plan §3.7 (Maps: "a comprehension over a map that produces a list … is refused by the checker unless the result is immediately order-insensitive"); owner rule for this file (no list may depend on map iteration order); decision 0207 (maps iterate deterministically in the chosen library).
- **Acceptance:**
  - `fs_expr_26_map_to_list_is_refused`: *Given* `counts.map(k, k)` as a derived `list<string>`, *when* it is checked, *then* `expr/map-order` is reported.
  - `fs_expr_26_order_insensitive_use_is_accepted`: *Given* `counts.filter(k, counts[k] > 0).size() > 1`, *when* it is checked, *then* no diagnostic is reported.

#### FS-EXPR-27 Expressions see nothing outside their scope

An expression reads only the variables of its scope (FS-EXPR-28 to FS-EXPR-32) and constants. The profile has no function that reads the clock, a random source, the environment, a file or the network; two evaluations of one expression with equal variable values give equal results, error kinds and spans included.

- **Source:** principle of determinism (`CLAUDE.md`, "Determinism"; plan §4.2); new as a rule.
- **Acceptance:**
  - `fs_expr_27_evaluation_is_repeatable`: *Given* 1,000 generated well-typed expressions with generated values, *when* each is evaluated twice in separate processes, *then* every pair of results is equal.

### Where expressions appear and what they see

Places are named as defined in `02-ir.md`. In every scope, a field, parameter or input is a variable of its declared type; `result` and `error` are variables only where the table says so.

#### FS-EXPR-28 Domain and port places

| Place | Scope | Expected type |
|---|---|---|
| invariant of an entity or value type `R` | one variable named after `R` with its first letter in lower case (`Loan` → `loan`), of type `R` | `bool` |
| guard of a domain state machine's transition | one variable named after the machine's subject type the same way | `bool` |
| precondition of a port operation | the operation's inputs | `bool` |
| postcondition of a port operation | the inputs, and `result` of the output type unless the output is `unit` | `bool` |
| default answer of an optional port's operation | nothing | the output type |

A port's protocol state machine has no expression places. A profile constraint is a place of `02-ir.md` (FS-IR-15) whose names are typed by the profile's own schema.

- **Source:** observed behaviour: `subjectName` and the checks of domain machines and ports in `src/core/ir/scopes.ts` and `src/core/ir/checks.ts` at `ts-oracle-2`; decision 0102 (a default "reads no input").
- **Acceptance:**
  - `fs_expr_28_invariant_sees_its_subject`: *Given* `Loan` with the invariant `size(loan.title) <= 120`, *when* it is checked, *then* no diagnostic is reported; *and given* the invariant `size(title) <= 120`, *then* `expr/undeclared` is reported at `title`.
  - `fs_expr_28_default_reads_no_input`: *Given* an optional port operation with input `id` and the default `id`, *when* it is checked, *then* `expr/undeclared` is reported.

#### FS-EXPR-29 Use-case places

| Place | Scope | Expected type |
|---|---|---|
| precondition | the inputs | `bool` |
| postcondition | the inputs, and `result` of the output type unless `unit` | `bool` |
| `check` with a condition | the inputs and every name bound by earlier steps | `bool` |
| `check` with a value and a type | same | the given type |
| `let` value | same | the `let`'s type |
| each argument of `call` | same | the operation input's type, as this file names it |
| `apply` value | same | the machine's subject type |
| `return` | same | the use case's output type |

Names bound by a step (`let`'s name, `call`'s and `apply`'s result names) are visible to the steps after it, with the `let`'s type, the operation's output type and the machine's subject type.

- **Source:** old docs `docs/ir-reference.md` (step: "names bound by earlier steps are visible to later ones"); observed behaviour: `src/core/ir/checks.ts` lines on use cases at `ts-oracle-2`.
- **Acceptance:**
  - `fs_expr_29_later_steps_see_bindings`: *Given* a `let draft` then a `check` on `draft`, *when* the use case is checked, *then* no diagnostic is reported; *and given* the `check` placed before the `let`, *then* `expr/undeclared` is reported at `draft`.

#### FS-EXPR-30 Screen and view places

| Place | Scope | Expected type |
|---|---|---|
| initial value of a view-state field | the screen's parameters | the field's type |
| derived value | `state`, the parameters, the view-state fields | the derived value's type |
| transition guard, assignment value | `state`, parameters, fields, derived values, the event's parameters | `bool`; the assigned field's type |
| argument of an effect (`run` input, route parameter, `onArrive` argument, `exit` argument), on a transition | same as the guard | the parameter's type |
| argument of an entry effect of a state | `state`, parameters, fields, derived values | the parameter's type |
| node `visibleWhen`, `enabledWhen`, an input's error condition | `state`, parameters, fields, derived values, and the item variable of every enclosing list node | `bool` |
| node `value` | same | `string` for an input; any type but a record, list, map or optional for a text |
| text arguments, accessibility label arguments | same | `string` |
| list node `items.in` | same (outer lists only) | a `list<T>`; the item variable then has type `T` |
| list node `items.key` | same, and the item variable | `string`, `int` or an enum type |
| `send` argument of a node | same | the event parameter's type |

`state` is a variable of the screen's **state enum**: the IDs of the states of the screen's view-state machine, read as an enum (FS-EXPR-07).

- **Source:** old docs `docs/ir-reference.md` (node: "Its expressions read `state`, the parameters, the fields, the derived fields and the item variables of the lists around it"); `docs/rewrite/inputs/prompts/ir-semantics.md` (assignments and effect arguments computed from the values before the transition, event parameters included); observed behaviour: `screenScope` in `src/core/ir/scopes.ts` at `ts-oracle-2` (derived values do not see derived values); `state` as an enum new.
- **Acceptance:**
  - `fs_expr_30_derived_does_not_see_derived`: *Given* a derived `isEmpty` and a derived `showHint` reading `isEmpty`, *when* the screen is checked, *then* `expr/undeclared` is reported at `isEmpty` in `showHint`.
  - `fs_expr_30_item_variable_is_typed`: *Given* a list node with `items.in: loans`, `as: loan`, and a child with `visibleWhen: loan.status == "lent"`, *when* the screen is checked, *then* no diagnostic is reported.
  - `fs_expr_30_state_is_an_enum`: *Given* `visibleWhen: state == "loadng"` on a screen whose states are `loading` and `loaded`, *when* it is checked, *then* `expr/enum-value` is reported.

#### FS-EXPR-31 Navigation and composition places

| Place | Scope | Expected type |
|---|---|---|
| parameter of a feature entry | nothing | the screen parameter's type |
| `with` of a composition's entry | nothing | the target entry's parameter type |
| `with` of a composition navigation link | the parameters of the exit it starts from | the target entry's parameter type |
| journey places (FS-IR-86) | as a feature scenario's places (FS-EXPR-32), with an `expect` condition read on the expected feature's screen | as FS-EXPR-32 |

Route parameters and `onArrive` arguments are effect arguments (FS-EXPR-30).

- **Source:** observed behaviour: `src/core/ir/checks.ts` at `ts-oracle-2` (navigation links read the exit's parameters).
- **Acceptance:**
  - `fs_expr_31_link_reads_exit_params`: *Given* an exit with parameter `loanId` and a link `with: {id: loanId}`, *when* the composition is checked, *then* no diagnostic is reported.

#### FS-EXPR-32 Scenario places

| Place | Scope | Expected type |
|---|---|---|
| parameters of the start | nothing | the start screen's parameter types |
| arguments of a `send` step | nothing | the event parameter's type |
| conditions of an `expect` step | `state`, the view-state fields and the derived values of the expected screen | `bool` |
| a port answer's returned value | nothing | the operation's output type, as the port file names it |
| a port answer's conditions on the call | the operation's inputs | `bool` |

- **Source:** `02-ir.md` FS-IR-15 (the same places); observed behaviour: scenario checks in `src/core/ir/checks.ts` and `run` in `src/core/interpreter/run.ts` at `ts-oracle-2`; decision 0004 (scripted ports). `send` arguments as constants follow `02-ir.md` (the old interpreter evaluated them in the top screen's scope).
- **Acceptance:**
  - `fs_expr_32_answer_is_a_constant`: *Given* a port answer `returns: title`, *when* the scenario is checked, *then* `expr/undeclared` is reported at `title`.
  - `fs_expr_32_expect_sees_derived`: *Given* an `expect` on `LoanList` with condition `isEmpty`, *when* it is checked, *then* no diagnostic is reported.

### Type checking

#### Places outside the IR

One place lives outside IR files: the **recipe place** of a pack's declarative steps ([10-packs.md](10-packs.md) FS-PACK-32, Q-PACK-1). It uses this profile with two differences that hold only there: a `json` type for values parsed from JSON, property lists and XML (an object read as `map<string, json>`, an array as `list<json>`, scalars as themselves; a use that does not fit the value's actual kind is `expr/eval-type`), and maps iterate in ascending key order without the refusal `expr/map-order`. Every place of an IR file keeps the closed profile unchanged.

#### FS-EXPR-33 Every expression is checked once, against its place

When a file is loaded and linked, every expression of the file is parsed and type-checked against its place's scope and expected type, and compiled once per project snapshot. A file whose expressions are all well typed has no `expr/…` diagnostic; the interpreter runs only expressions that passed. The result of checking one expression does not depend on the order in which files or expressions are checked.

- **Source:** decision 0005 (the core type-checks every expression before evaluation); plan §3.4 (compiled expressions cached per `Project`); old docs `docs/sherpa.md` §3.8 (`cel/type`).
- **Acceptance:**
  - `fs_expr_33_check_order_does_not_matter`: *Given* a project, *when* it is checked with its files in two different orders, *then* the two lists of `expr/…` diagnostics are equal as sets.

#### FS-EXPR-34 The expected type must be met exactly

An expression's type must be its place's expected type, with only these allowances: a string literal (or a conditional whose branches are such literals) naming one of an enum's values is accepted where that enum is expected; `[]` is accepted for any `list<T>` and `{}` for any `map<K, V>`; `optional.none()` for any `optional<T>`; a value of an enum type is accepted where `string` is expected. No numeric widening: `1` where a `double` is expected is `expr/type-mismatch`. Otherwise a different type is `expr/type-mismatch` at the expression, naming the expected and the found type.

- **Source:** old docs `docs/sherpa.md` §3.8 (`cel/type`: "ogni espressione è tipata e del tipo giusto"); decision 0006 (enum literal check); plan §3.7 (no implicit conversion).
- **Acceptance:**
  - `fs_expr_34_int_for_double_is_refused`: *Given* a derived `ratio` of type `double` with expression `1`, *when* it is checked, *then* `expr/type-mismatch` is reported.
  - `fs_expr_34_empty_list_fits_any_list`: *Given* an initial value `[]` for a field of type `list<domain.Loan>`, *when* it is checked, *then* no diagnostic is reported.
  - `fs_expr_34_guard_must_be_bool`: *Given* a guard `size(title)`, *when* it is checked, *then* `expr/type-mismatch` is reported naming `bool` and `int`.

#### FS-EXPR-35 Enum values are checked where they are written

Where an operand of an enum type (or the `state` variable) is compared with `==`, `!=` or `in` against a string literal, or a string literal is given where an enum is expected, the literal must be one of the enum's value IDs; otherwise `expr/enum-value` at the literal.

- **Source:** decision 0006 ("refuses a comparison with a string that is not one").
- **Acceptance:**
  - `fs_expr_35_misspelt_enum_value`: *Given* `loan.status == "lnt"`, *when* it is checked, *then* `expr/enum-value` is reported at `"lnt"`.

#### FS-EXPR-36 Names are bound once

The names of a place's scope never collide with each other (`02-ir.md` FS-IR-17, `ir/ids/shadow`). Inside an expression, a macro variable that repeats a name already in scope (including `state`, `result`, `error` and an enclosing macro's variable) is `expr/shadowed-name` at the macro. An alias of a required file is never a variable name in that file's scopes; a variable that equals an alias is `expr/shadowed-name`.

- **Source:** old docs `docs/sherpa.md` §3.8 (`ids/shadow`); `02-ir.md` FS-IR-17; macro variables and aliases new.
- **Acceptance:**
  - `fs_expr_36_macro_may_not_hide_field`: *Given* a screen field `loan` and `loans.exists(loan, loan.overdue)`, *when* it is checked, *then* `expr/shadowed-name` is reported at the macro.
  - `fs_expr_36_binding_may_not_hide_alias`: *Given* a file requiring a domain as `domain` and an input named `domain`, *when* it is checked, *then* `expr/shadowed-name` is reported.

#### FS-EXPR-37 Diagnostics point into the expression

Every check error of an expression has its rule ID and the span of the smallest offending sub-expression inside the IR file: the expression's position inside its YAML scalar is mapped to file positions. When the scalar's source text cannot be mapped character by character (escapes in a quoted scalar, folding), the span is the whole scalar. Parse errors are `expr/syntax` at the first offending token. When the IR checks of `02-ir.md` report these errors, they use that file's IDs (`ir/expr/invalid` with this file's kind as its parameter, `ir/expr/type` for FS-EXPR-34, `ir/type/syntax` and `ir/type/unknown` for FS-EXPR-01 and FS-EXPR-03) and keep this file's span (Q-EXPR-7). Messages come from the engine's catalogue; tests assert rule IDs and spans, never message texts.

- **Source:** README (diagnostics named by rule IDs); decision 0207 (observed: check errors carry spans); plan §3.6 (positions).
- **Acceptance:**
  - `fs_expr_37_span_of_unknown_field`: *Given* `size(loan.titel) > 0` as a plain scalar at line 12, column 15, *when* it is checked, *then* `expr/unknown-field` is reported with the span of `loan.titel` (line 12, columns 20–29).
  - `fs_expr_37_escaped_scalar_spans_whole_scalar`: *Given* the same expression in a double-quoted scalar with a ` ` escape before it, *when* it is checked, *then* the span is the whole scalar.

#### FS-EXPR-38 Expressions have a size limit

An expression longer than 4,096 bytes, or nested more than 32 levels deep (calls, operators, literals and macros counted as cel-spec parsers count recursion), is `expr/too-complex`; it is not evaluated.

- **Source:** new (cel-spec recommends parser limits; the old engine had the library's limits, decision 0201).
- **Acceptance:**
  - `fs_expr_38_deep_nesting_is_refused`: *Given* an expression of 40 nested parentheses, *when* it is checked, *then* `expr/too-complex` is reported.

### Evaluation

#### FS-EXPR-39 Evaluation errors are values with a kind and a span

Evaluating a checked expression gives either a value of its type or an evaluation error with one of these kinds, located at the sub-expression that produced it:

| Kind | When |
|---|---|
| `expr/eval-overflow` | `int` arithmetic or conversion outside 64 bits |
| `expr/eval-division-by-zero` | `int` `/` or `%` by zero |
| `expr/eval-index` | a list or string index outside its range |
| `expr/eval-no-such-key` | a map indexed by an absent key |
| `expr/eval-conversion` | a conversion that fails (FS-EXPR-21) |
| `expr/eval-range` | a timestamp or duration outside its range |
| `expr/eval-no-value` | `value()` of none |
| `expr/eval-duplicate-key` | a map literal whose computed keys repeat |
| `expr/eval-precision` | a timestamp or duration finer than a millisecond is written (FS-EXPR-10, FS-EXPR-11) |
| `expr/eval-unrepresentable` | an `int` or `double` that cannot be written (FS-EXPR-12) |

`&&`, `||` and the comprehension macros absorb errors as cel-spec defines (`false && e` and `e && false` are `false`); when several errors meet and none is absorbed, the error of the leftmost operand is the result. `? :` evaluates only the branch it takes. The last two kinds are raised where a value leaves evaluation to be written or recorded (a binding, an assignment, a record of `04-semantics.md`, an answer), not inside the expression. Evaluation never panics and never reads anything outside its scope.

- **Source:** plan §3.7 (Errors: typed, with kind and span); cel-spec, evaluation errors and commutative logical operators; leftmost choice new (determinism).
- **Acceptance:**
  - `fs_expr_39_error_kind_and_span`: *Given* `tags[3]` with `tags` of length 2, *when* it is evaluated, *then* the result is `expr/eval-index` with the span of `tags[3]`.
  - `fs_expr_39_absorbed_error`: *Given* `size(tags) > 5 && tags[5] == "x"` with 2 tags, *when* it is evaluated, *then* it is false.
  - `fs_expr_39_leftmost_error_wins`: *Given* `(1 / zero == 1) || (tags[9] == "x")` with `zero = 0` and 2 tags, *when* it is evaluated, *then* the result is `expr/eval-division-by-zero`.

### Conformance

#### FS-EXPR-40 The cel-spec conformance tests of the profile pass in CI

CI runs the CEL conformance test data (the simple suites of `cel-expr/cel-conformance`, where cel-spec moved them; pinned at v0.1.0 in `crates/sherpa-expr/tests/cel-conformance/README.md`) over every test that uses only the profile's syntax, functions and types; every such test must pass (parse, check and evaluation result). The tests left out are listed in the repository with the profile rule that excludes each; a test that the profile covers cannot be listed. A change of the pinned version or of the library is accepted only with this run green.

- **Source:** plan §3.7 ("A conformance run of the cel-spec test data for the profile's subset is part of CI (`cargo xtask cel-conformance`)"); plan §4.1 (Conformance layer); decision 0005 (the conformance harness runs on every upgrade).
- **Acceptance:**
  - `fs_expr_40_conformance_subset_passes`: *Given* the pinned cel-spec test data and the exclusion list, *when* the conformance run is made, *then* every included test passes and every excluded test names a rule of this file.
  - `fs_expr_40_exclusion_list_is_minimal`: *Given* an exclusion whose test uses only profile features, *when* the conformance run is made, *then* it fails naming that exclusion.

## Deliberate differences

| # | Old engine | New engine | Reason |
|---|---|---|---|
| 1 | Some string functions counted UTF-16 units (the library's JavaScript `String` methods, 0201); only `size` counted code points | Every length, index and position counts Unicode scalar values (FS-EXPR-20, FS-EXPR-24) | cel-spec; plan §3.6 |
| 2 | `int` arithmetic followed JavaScript BigInt and Number semantics where the library left it to JavaScript (0201) | 64-bit `int`, every overflow an error, truncating division (FS-EXPR-18) | cel-spec; plan §3.7 |
| 3 | JavaScript regular expressions in Unicode mode, with look-around and backreferences; patterns could be computed | RE2 syntax, no look-around or backreferences, linear time, literal patterns only, checked at load (FS-EXPR-24) | Safe on model-written patterns; checked before running |
| 4 | Mixed `int`/`double` handling as the library allowed | No mixed arithmetic or ordering; `int` where `double` is expected is refused (FS-EXPR-18, FS-EXPR-19, FS-EXPR-34) | cel-spec, as the chosen library checks it (0207) |
| 5 | Timestamp getters used JavaScript `Date` local-time rules (0201) | Getters need an explicit `"UTC"` or fixed-offset zone (FS-EXPR-25) | Determinism on every machine |
| 6 | Durations written with up to nine fraction digits | Durations, like timestamps, are exact to the millisecond on the wire (FS-EXPR-11) | One precision for both time types; platforms agree |
| 7 | Entities and values were CEL maps built with map literals | Typed records built with `Type{…}`; every non-optional field required (FS-EXPR-17) | Checked construction; standard CEL message syntax |
| 8 | No optional type | `optional<T>` with cel-spec's optional functions (FS-EXPR-05, FS-EXPR-23) | IR 1.0 needs absent values (D1 `0..1`) |
| 9 | `map<K, V>` accepted any `K`; non-string keys failed at run time | Keys are `string` or an enum (FS-EXPR-04) | Keys have one JSON spelling |
| 10 | Map comprehensions produced lists in the library's order | Refused unless order-insensitive; keys iterate in scalar-value order (FS-EXPR-26) | No observable order may depend on iteration |
| 11 | Whatever the library offered was usable (`cel.bind`, `dyn`, `type`, `uint`, `null`, …) | A closed profile; everything else `expr/not-in-profile` (FS-EXPR-15, FS-EXPR-16) | One documented language for writers and packs |
| 12 | Items inside lists were `dyn` to the checker | Every item and field is typed (FS-EXPR-07) | Errors found at load, not at run |
| 13 | `state` was a plain string | `state` is checked against the screen's state IDs (FS-EXPR-30, FS-EXPR-35) | Typos found at load |
| 14 | `has` on any field | `has` only on optional record fields and map keys (FS-EXPR-22) | It is always true elsewhere |
| 15 | Rule ID `cel/type` for every expression problem | Specific `expr/…` IDs with spans inside the expression (FS-EXPR-37) | Located, actionable diagnostics |

## Decided questions

The owner accepted every recommendation below on 2026-12-16 (SP-A review); each is now part of the rules above. Questions that two files asked are answered once: Q-PRIN-2 = Q-IR-6 (a version opens only inside a flow), Q-REC-3 = Q-EXPR-1 (an `int` beyond ±(2⁵³−1) is refused), Q-IR-3 = Q-APP-3 (`modal` is a route kind), Q-IR-2 = Q-SEM-3 (pushed events stay declared and unconsumed in 1.0).

- **Q-EXPR-1 How is an `int` beyond 2⁵³ written?** Options: refuse it at the boundary (FS-EXPR-12), or write every `int` as a JSON string. **Recommendation:** refuse at the boundary; IR values are counts and sizes, and the hashing rules of `01-records.md` refuse such integers anyway. Cited by FS-EXPR-12.
- **Q-EXPR-2 Which zones may calendar getters name?** Options: `"UTC"` and fixed offsets only, or IANA names with a pinned time-zone database. **Recommendation:** `"UTC"` and fixed offsets only; IANA rules change between database releases and between platforms. Cited by FS-EXPR-25.
- **Q-EXPR-3 How does IR 1.0 say "may be absent"?** This file assumes an `optional<T>` type, top-level only, read with cel-spec's optional functions; `02-ir.md` must use the same spelling. **Recommendation:** `optional<T>` as written here. Cited by FS-EXPR-01, FS-EXPR-05, FS-EXPR-23.
- **Q-EXPR-4 Is `uint` part of the profile?** The IR type language has no unsigned type. **Recommendation:** no; refuse `uint` literals and conversions. Cited by FS-EXPR-16.
- **Q-EXPR-5 Millisecond or nanosecond precision for time values?** **Recommendation:** milliseconds for both timestamps and durations, refused (never rounded) below. Cited by FS-EXPR-10, FS-EXPR-11.
- **Q-EXPR-6 Which extension functions are in?** This file includes the listed subset of the cel-spec strings and math extensions (not `format`, `quote`, `reverse`, bit operations or encoders). **Recommendation:** the listed subset; add a function only through a change of this file. Cited by FS-EXPR-20.
- **Q-EXPR-7 One set of IDs and one table of places.** `02-ir.md` reports expression problems as `ir/expr/invalid` with a kind parameter and keeps its own table of places (FS-IR-15); this file names the kinds `expr/…` and has the same table (FS-EXPR-28 to FS-EXPR-32). **Recommendation:** the kinds of `ir/expr/invalid` are exactly this file's `expr/…` IDs, and FS-IR-15 becomes a reference to this file's tables so the two cannot drift. Cited by FS-EXPR-37.
