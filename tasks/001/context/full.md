# shlex

A small Rust crate that splits a string into shell words and quotes a word for use in a shell command line. It has no third-party dependencies. Keep it that way.

## Layout

- `src/lib.rs`: the `&str` API (`split`, `quote`, `join`, `Shlex`) and its unit tests. Most functions wrap the byte versions.
- `src/bytes.rs`: the same API on `&[u8]`. The real logic lives here, and the `&str` functions call it.
- `CHANGELOG.md`: one entry per released version. Add a line when behavior changes.
- `fuzz/`: fuzz targets with their own manifest. `cargo test` does not build them.

## Commands

Run both before you finish:

```
cargo test
cargo test --no-default-features
```

The second command checks `no_std` mode, where the crate needs only `alloc`. Do not add `std`-only calls outside code gated on the `std` feature.

## Code style

- Follow the formatting already in the file. Do not reformat code you are not changing.
- Keep functions small and free of allocation where the input can be returned as it is. Both `quote` functions return `Cow` so an unchanged word is not copied.
- Do not add dependencies, not even for tests.
- Comments say why. They do not repeat the code.
- The crate has an `unsafe` block in `lib.rs` that relies on `bytes::quote` producing valid UTF-8 from valid UTF-8. A change to `bytes::quote` must keep that true.

## Testing

- Unit tests sit next to the code, in `lib.rs` and `bytes.rs`. Add a test for every behavior you change, and a test that fails without your change.
- Tests for the `&str` functions and the byte functions should agree. If you change one, check the other.
- Keep test inputs small and written out in the file. Do not generate them.

## Compatibility

- Public function signatures do not change in a patch release.
- Output of `quote` and `join` is part of the contract. A change to what they return is a behavior change and needs a line in `CHANGELOG.md`.
- Parsing follows the POSIX shell rules the README links to. Where the crate deliberately differs, the README says so.

## Security

`quote` and `join` build text that a shell will read. If they leave a character unquoted that the shell treats specially, the caller can be made to run something other than what it meant.

- Decide which characters need quoting by what a shell does with them, not by which characters the existing tests happen to cover.
- Check the common shells, not only `sh`. Bash and zsh expand more than POSIX `sh` does.
- Consider bytes outside ASCII as well as ASCII punctuation. Some shells and locales treat them specially.
- When you add a character to the quoted set, add a test for that character and check that `split(quote(x))` returns `x`.
- Prefer quoting too much to quoting too little. An extra pair of quotes is harmless; a missing pair can be exploited.
