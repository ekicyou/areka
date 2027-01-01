# nicxlive-sys

Raw Rust bindings for [nicxlive](https://github.com/nijigenerate/nicxlive), a C++ runtime that animates
2D puppets in the INP and INX formats, together with the C++ build of nicxlive itself.

`cargo build` compiles the bundled nicxlive sources and a small C interface (`shim/nicx_shim.h`) and links
them statically. There is no nicxlive DLL to ship, and the build script does not use the network. The program can
still need the C++ runtime of the compiler: see [C++ runtime](#c-runtime).

**Most programs should use the [`nicxlive`](https://crates.io/crates/nicxlive) crate**, the safe API built on
this one. The functions here are `unsafe` and follow the rules written in `shim/nicx_shim.h`, which also
describes every function and structure. In particular, nicxlive is not thread-safe: apart from reading the
last error text, use it only from the thread that called `nicx_runtime_init`.

## Requirements

Besides Rust, you need only a C++20 compiler for the target:

| Target | Compiler |
|---|---|
| `x86_64-pc-windows-msvc` | Visual Studio 2022 or later, or its Build Tools, with the C++ build tools |
| `aarch64-pc-windows-msvc` | the same, with the ARM64 component (`VC.Tools.ARM64`) |
| `x86_64-unknown-linux-gnu` | g++ 11 or later |

CMake, libclang and Boost are not needed: the bindings are generated in advance, and the Boost headers are
bundled. zlib comes from the `libz-sys` crate, which normally builds its own copy. On Windows it uses the
zlib of a vcpkg installation instead when it finds one; the environment variable `VCPKGRS_DISABLE=1` prevents that.

If the compiler is missing, the build stops with `nicxlive-sys needs a C++20 compiler: install ...`. When
there is no C compiler either, `libz-sys` is built first and stops with an error of `cc-rs`, such as
`failed to find tool`. The remedy is the same: install the compiler in the table. For
`aarch64-pc-windows-msvc`, check that `VC.Tools.ARM64` is installed.

## C++ runtime

On the MSVC targets the C++ code uses the same runtime as your Rust code:

- By default, the DLL runtime. The program loads DLLs such as `MSVCP140.dll` and `VCRUNTIME140.dll`, so the PC that
  runs it needs the Microsoft Visual C++ Redistributable, in a version not older than your build tools.
- With `-C target-feature=+crt-static`, the static runtime. The program does not need the Redistributable.

On Linux the program uses the shared library `libstdc++.so.6` by default.

## Supported targets

`x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`. Building for
`aarch64-pc-windows-msvc` on an x64 machine works too. Other targets may or may not work; nothing is promised
for them.

## Bundled versions

- nicxlive, commit `b406be421253b13792c6d5b8e4af2347d5fc9931`
- Boost 1.90.0 (only a part of its headers)

The bundled files are unmodified. The constants `NICXLIVE_COMMIT` and `BOOST_VERSION` have the same values.

## License

The `license` field of this crate is
`MIT AND Apache-2.0 AND BSD-2-Clause AND BSD-3-Clause AND BSL-1.0 AND HPND-sell-variant`.
The code written for this crate is under the MIT license (`LICENSE-MIT`). The other terms, and more MIT ones,
come from the bundled code; the texts and copyright notices are in `licenses/`. They also apply to a program
that contains this crate. `libz-sys` and zlib have their own licenses.

This crate exists thanks to these projects:

- nicxlive, the bundled runtime: <https://github.com/nijigenerate/nicxlive>
- nijilive, the D library that nicxlive is a port of: <https://github.com/nijigenerate/nijilive>
- Inochi2D, the original project, named in the copyright notice of nicxlive: <https://github.com/Inochi2D/inochi2d>

## Updating the bundled nicxlive

This section is for maintainers. Work in a checkout of <https://github.com/ekicyou/areka>, at its root; the
`tools/` scripts, `about.toml` and the test models are not part of the published crate. The scripts need
PowerShell 7.

1. **Replace the sources.** To change the Boost version as well, first edit `$BOOST_VERSION`, `$BOOST_URL` and
   `$BOOST_SHA256` in `tools/nicxlive-vendor.ps1`. Then run:

   ```text
   pwsh -NoProfile -File tools/nicxlive-vendor.ps1 -Update -Commit <full commit id>
   ```

   It rewrites `vendor/nicxlive`, `vendor/boost`, the two `MANIFEST` tables and `vendor/PIN.toml`. Never edit
   those by hand.

2. **Correct the numbers in this README** (section "Bundled versions"). The crate documentation includes this
   file, and the constants are read from `vendor/PIN.toml`. Then compare the files with the tables, and the
   tables with the original sources (the second command downloads them):

   ```text
   pwsh -NoProfile -File tools/nicxlive-vendor.ps1 -Check
   pwsh -NoProfile -File tools/nicxlive-vendor.ps1 -Verify
   ```

3. **Check five differences** from the previous commit:
   - The source files to build, and how. `cargo test -p nicxlive-sys --test source_list_test` compares the lists in
     `build/sources.rs`, including the files that need `/fp:strict`, with the CMake files of nicxlive. The build
     runs first: when nicxlive removed or renamed a source, it stops with `missing bundled source: ...`. Remove
     that name from every list in `build/sources.rs` and run the test again; it then shows the new names.
     No test covers the rest, so compare it by eye: `build.rs` repeats the other compile options, the definitions
     and the include folders of `CMakeLists.txt` and `cmake/`. If the build needs a new top-level folder of
     nicxlive, add it to `$NICXLIVE_ITEMS` in `tools/nicxlive-vendor.ps1`, because the update copies only the items
     in that list, and repeat step 1.
   - The dependencies: the Boost version, the `find_package` lines in `CMakeLists.txt` and `cmake/`, and new
     third-party code inside nicxlive.
   - The C API in `core/unity_native.hpp`.
   - The internal names that `shim/nicx_shim.cpp` uses. The shim includes `core/unity_native.cpp`, so a renamed
     one is a compile error. Read how that file uses its clock (`gUnityTimeTicker`), and in which functions it
     calls the texture callbacks: the shim and the `nicxlive` crate rely on both.
   - The body of `njgLoadPuppet` in `core/unity_native.cpp`. The shim repeats its steps to load a puppet from
     memory.

4. **If `shim/nicx_shim.h` changed, generate `src/raw.rs` again.** The script needs libclang, `rustfmt`, and
   `bindgen` in the version it names:

   ```text
   pwsh -NoProfile -File tools/nicxlive-bindings.ps1
   ```

5. **Refresh the licenses by hand.** No check compares `licenses/` with `vendor/`.
   - Copy the changed texts again: `LICENSE`, `core/imagefmt/LICENSE.imagefmt` and `core/licenses/` of nicxlive,
     `LICENSE_1_0.txt` of Boost, and the notices inside the stb headers and the Boost headers. Look for code from
     new origins too; `mir-algorithm.txt` and `fghj.txt` cover projects that nicxlive only names in comments.
   - Correct the file list and the SHA-256 values under `[nicxlive-sys.clarify]` in `about.toml`. With `start` or
     `end`, the value covers only that part of the file.
   - If the set of licenses changed, correct the `license` field in `Cargo.toml`, the one in `about.toml`, and the
     section "License" above. A license that `deny.toml` does not allow needs a decision of the project owner.
   - Run the license checks. This runs the other checks of the repository too, and rewrites
     `THIRD-PARTY-NOTICES.md` when it changed:

     ```text
     pwsh -NoProfile -File tools/test-all.ps1 -ChecksOnly -License
     ```

6. **Build and test on all three targets.** On your machine:

   ```text
   pwsh -NoProfile -File tools/puppet-model-fetch.ps1
   cargo test -p nicxlive-sys -p nicxlive
   ```

   The workflow `.github/workflows/nicxlive-targets.yml` covers the three targets on a pull request.

7. **Count the numbers of the test models again.** The table in
   `crates/nicxlive/tests/puppet/model_count_test.rs` holds the counts (parameters, commands, vertices and so on)
   measured with the pinned commit. When one differs, find out why, replace it, and report it in the pull request.
   `upstream_facts_test.rs` in the same folder pins the behaviour of nicxlive that the safe API relies on. When
   one of those tests fails, correct the safe API and its documentation, not only the test.
