# The style ktlint checks the Kotlin of the generated build against. Do not edit: the engine
# writes this file.
root = true

[*.{kt,kts}]
indent_size = 4
max_line_length = 160
ktlint_code_style = android_studio
# Each file imports the packages of the IR files it requires.
ktlint_standard_no-wildcard-imports = disabled
# Composable functions are named like classes.
ktlint_function_naming_ignore_when_annotated_with = Composable
