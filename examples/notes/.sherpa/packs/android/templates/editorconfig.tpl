# {{headerText}}
root = true

[*.{kt,kts}]
ktlint_code_style = android_studio
max_line_length = 160
indent_size = 4
insert_final_newline = true
ktlint_standard_no-wildcard-imports = disabled
ktlint_standard_filename = disabled
ktlint_standard_function-naming = disabled
ktlint_standard_property-naming = disabled
ktlint_standard_max-line-length = disabled
ktlint_standard_trailing-comma-on-call-site = disabled
ktlint_standard_trailing-comma-on-declaration-site = disabled
ktlint_standard_spacing-between-declarations-with-comments = disabled
ktlint_standard_spacing-between-declarations-with-annotations = disabled
ktlint_standard_no-blank-line-before-rbrace = disabled
# Imports follow the order of the IR files a module is built on, which a program writes.
ktlint_standard_import-ordering = disabled
