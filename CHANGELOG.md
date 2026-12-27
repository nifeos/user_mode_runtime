# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## Unreleased

- First version.
- The `x86_64` build recipe selects the static relocation model, so an example program links as an
  `EXEC` file with no relocations.
- `moho_abi` moves from commit `a48dd44` to its release tag `v0.1.0-pre.4`, which adds
  `process::CAPABILITY_INSERT` and new `WrongState` refusals; its changelog lists them. No wrapper
  here changes.
- This crate pins `memory_address_kinds` by its release tag `v0.1.0-pre.1`, at the same commit as
  before. Cargo reads a `tag` and a `rev` as two sources, so a caller that adds either crate must
  name the same tag this crate pins.
- `link.ld` places the writable coverage sections of LLVM (Low Level Virtual Machine) before `.bss`.
  It keeps the read-only `__llvm_prf_names` and `__llvm_prf_vns` in the `rodata` segment. A program
  built with `-C instrument-coverage` keeps its data segment's zero-fill tail.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
