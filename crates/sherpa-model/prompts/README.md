# Prompt files

Every instruction text the engine sends to a model lives here, one file per instruction, built into the
binary (FS-MODEL-16). A file's version is the value hash of its bytes (`prompt-file/1`). Each role
lists the files it uses in `src/prompts.rs`; every file belongs to at least one role. Milestones M6–M8
add the roles' files; until then the table is empty and the shared data rule (FS-MODEL-18) is the only
engine text that reaches a system part.
