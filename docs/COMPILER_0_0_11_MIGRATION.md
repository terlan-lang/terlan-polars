# Terlan 0.0.11 callable bounds migration

The 63 `DataTypeValue` constraints in `DataFrame.terl` now use declaration-head
bounds. For example, `list_type[T](value: T)[DataTypeValue[T]]` becomes
`list_type[T]<T: DataTypeValue[T]>(value: T)`. Trait arguments, native symbols,
parameter order and return types are unchanged. The package now requires 0.0.11.

Validation on 2026-12-12:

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
