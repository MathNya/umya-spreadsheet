# Panic Removal

- [ ] Review all `expect`s to make sure they are valid and should never be triggered
- [ ] Check that all regex use the `compile_regex!` macro and they are all based on static strings that are included in at least one test
- [ ] Change any `unwrap` that is "safe" to `expect`
- [ ] Remove any calls to `panic!`

# Error Handling

- [x] Add a context trait to make it easier to wrap errors with a short message
- [ ] Add a way to capture source line from code (Lots of duplicated code and will not be possible to uniquely identify the code based on context only)
- [ ] Improve display of error chain (Should probably not show the error chain in the Display implementation but we need to provide a user friendly way to show the error chaiin suitable for end users). If possible we need to try to make this "look appropriate" with anyhow (and eyre) so when users wrap with those crates the output still looks appropriate.

# Other breaking changes

- [x] Review Error type compared to jiff https://docs.rs/jiff/latest/jiff/struct.Error.html
- [x] Make chrono optional as it's now deprecated and will trigger warnings in CI for users
- [x] Fix Spelling mistakes "typos"
- [ ] Add non-exhaustive for error types https://github.com/MathNya/umya-spreadsheet/pull/403
- [ ] Remove allows https://github.com/MathNya/umya-spreadsheet/issues/457
- [ ] "Fix" crate feature `jiff`. Code is currently unable to compile without this feature enabled. Not sure how we missed this. Need to also add a CI job to run clippy with default features set to false to ensure this never happens again.

# Other non-breaking changes

- [ ] Remove `unwrap` from readme and docs strings
- [ ] Test "ignore children" to see how it interacts with children modules https://github.com/MathNya/umya-spreadsheet/pull/400 (See if there is a better way to work around the macro issue with formatting. Aim to keep the egronomics of the macro but still apply rustfmt without the overhead of needing to call rustfmt directly)
- [x] Remove duplicated code in Formula https://github.com/MathNya/umya-spreadsheet/issues/416
- [ ] Lookup excel error types and compare to https://github.com/MathNya/umya-spreadsheet/pull/403
- [ ] Figure out a way to update the docs to say what may cause an error in a function (AI?). Must wait for end of panic removal as the number of reasons a function can fail will not be known until all panics are removed
