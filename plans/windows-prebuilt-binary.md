---
sources:
  - { id: S1, kind: reference, ref: "https://github.com/nicolasmelo1/software-factory/issues/80", said: "Release v0.4.4 publishes macOS and Linux binaries, but no Windows binary; add x86_64-pc-windows-msvc so sf-x86_64-pc-windows-msvc.exe and its .sha256 are published on each release" }
  - { id: S2, kind: code, ref: ".github/workflows/release.yml", said: "build matrix currently includes ubuntu-latest (x86_64-unknown-linux-gnu) and macos-latest (aarch64-apple-darwin, x86_64-apple-darwin); packaging copies target/$TARGET/release/sf without a .exe suffix" }
  - { id: S3, kind: code, ref: ".github/workflows/software-factory.yml", said: "CI currently runs only on ubuntu-latest, so a Windows-only compile or packaging break would not be caught until a release tag runs release.yml" }
  - { id: S4, kind: code, ref: "src/init.rs", said: "the only std::os::unix import in src/ is already guarded by #[cfg(unix)]" }
touches:
  - .github/workflows/release.yml
  - .github/workflows/software-factory.yml
  - tests/release_workflow.rs
  - docs/start/quickstart.md
  - .software-factory/locks/**
  - plans/next-steps.md
criteria:
  - { id: A1, statement: "release.yml build matrix includes x86_64-pc-windows-msvc on windows-latest with .exe extension and packages sf-x86_64-pc-windows-msvc.exe alongside sf-x86_64-pc-windows-msvc.exe.sha256", proof: "test:tests/release_workflow.rs", sources: [S1, S2] }
  - { id: A2, statement: "release.yml verifies the generated .sha256 checksum and smoke-tests the packaged native binary with --version before uploading the artifact", proof: "test:tests/release_workflow.rs", sources: [S1, S2] }
  - { id: A3, statement: "software-factory.yml runs a windows-latest job on every pull request and push to main that compiles x86_64-pc-windows-msvc, packages the .exe and .sha256, verifies the checksum, and runs sf --version", proof: "test:tests/release_workflow.rs", sources: [S3, S4] }
  - { id: A4, statement: "docs/start/quickstart.md documents installing the prebuilt Windows binary and verifying its checksum", proof: "test:tests/release_workflow.rs", sources: [S1] }
crosses: []
guarantee:
  - { holds: "every pull request proves x86_64-pc-windows-msvc compiles, packages with a valid sha256, and executes --version on windows-latest", not_against: "command-kind rules that invoke sh on a Windows host without Git Bash on PATH" }
failures:
  - { step: "packaging on windows-latest", when: "default PowerShell shell is used for POSIX shell syntax", goes_to: "explicit shell: bash on the Package step so Git Bash runs the same script across Linux, macOS, and Windows" }
  - { step: "workflow security scan", when: "matrix fields are interpolated directly into run blocks", goes_to: "pass TARGET and EXT through env: so zizmor stays green" }
cut:
  - "Windows ARM64 (aarch64-pc-windows-msvc): not requested in issue #80; x86_64-pc-windows-msvc runs natively on x64 and via emulation on ARM64"
  - "Windows installer (MSI/winget/scoop): a single static .exe and .sha256 matches the Linux and macOS release contract"
  - "Rewriting sh -c in command.rs to cmd.exe: out of scope for publishing the prebuilt binary"
exit: "release.yml builds, checksum-verifies, smoke-tests, and publishes sf-x86_64-pc-windows-msvc.exe and its .sha256, software-factory.yml enforces the Windows build and smoke test on every pull request, and `sf verify` and `sf check` are green"
---
# Publish prebuilt Windows binary

Issue #80: Windows users without Rust/Cargo and Visual Studio Build Tools cannot install `sf` because releases only publish Linux and macOS binaries. This adds `x86_64-pc-windows-msvc` to the release workflow and adds a `windows-latest` build and smoke-test gate to PR CI so Windows support cannot silently break between releases.
