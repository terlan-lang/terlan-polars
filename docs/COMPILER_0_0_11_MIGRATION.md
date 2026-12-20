# Terlan 0.0.11 callable bounds migration

The receiver in `(value: T) data_type_value(): T` identifies the owner of
`DataTypeValue[T]`. Write `impl DataTypeValue for Int64` and give the
compiler the owner once in each bound. For example, `list_type[T: DataTypeValue]`
accepts one data type and `cast_leaf[T: DataTypeValue, U: DataTypeValue]`
accepts two independent types. Native symbols, argument order and return
types are unchanged.

## Validation on 2026-12-13

The 0.0.11 compiler with syntax fingerprint `fnv1a64:e80178e41165e95f`
accepted the package sources and the formatted DataFrame module. All 84
Terlan tests across 34 groups passed with the existing real Polars helper.
The native Rust suite and release interop matrix remain separate gates.

Compiler SHA-256 `d5f6bfb7164701e684072d0c55106f857249c515e151fc87979db0e2b9971809`.

## Earlier validation on 2026-12-12

- Source checking passes on compiler candidate `117c85ee`.
- Source checking and canonical formatting pass on the development compiler
  with the pending trailing-constraint removal and formatter changes.
- The complete Terlan test directory passes against the candidate compiler and
  existing real Polars helper: 84 tests across 34 groups.
- The Rust native suite was started but stopped when its dependency rebuild
  reduced shared disk headroom to 3.8 GiB. It is not claimed complete; the full
  package release gate, interop matrix and final release-candidate validation
  remain required before publication.

The candidate formatter still predates the pending grammar/formatter migration
and rewrites head bounds incorrectly; its output was not applied. The newer
formatter preserves the head syntax and removes an existing duplicate import.

Development compiler SHA-256: `88362aea52171c2ff070314eba600660cb15ed88e705f15a791c040ba79cf586`.
Candidate compiler SHA-256: `5ab7ab174e20e4f68af4dd7de3537eac2a2a8ae8c9be72e23d14eeceae92f269`.
Native helper SHA-256: `2786abc6299065008f850e30603670b495527cdac19270a75c62f296ad930050`.

Local logs and full identities are retained in the compiler checkout under
`target/compiler-push-2026-12-12/polars-head-bounds-*` and
`polars-native-suite-deferred.json`.

## Hosted follow-up

[CI run 48997322347](https://github.com/terlan-lang/terlan-polars/actions/runs/48997322347)
validated package commit `5fcf0a0` against remote compiler
`245944b1285c776230efac39b56554247f03a8e4`. Script checking, lint and formatting
passed after the import cleanup. The `real-polars,plotly-html,plot-png` native
suite passed all 224 tests (182 library and 42 worker tests). All 84 Terlan tests,
the 10,000-row budget example, sealed cursor-error example and API-parity gate
also passed.

The run then failed at `fmt --check src`: that remote compiler still has the
formatter predating declaration-head bounds. The pending compiler formatter
migration must reach remote main before rerunning this gate. This hosted result
supplies the native-suite evidence missing from the disk-limited local run; it
does not establish a successful release gate, interop matrix, or validation
against the final 0.0.11 compiler.
