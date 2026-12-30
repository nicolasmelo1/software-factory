# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.6](https://github.com/nicolasmelo1/software-factory/compare/v0.4.5...v0.4.6) - 2026-12-30

### Added

- *(L6)* CI jobs stay within their time budget ([#85](https://github.com/nicolasmelo1/software-factory/pull/85))

### Other

- CI time-budget guardrail and opt-in dynamic sharding ([#83](https://github.com/nicolasmelo1/software-factory/pull/83))

## [0.4.5](https://github.com/nicolasmelo1/software-factory/compare/v0.4.4...v0.4.5) - 2026-12-26

### Added

- *(release)* publish prebuilt Windows binary (x86_64-pc-windows-msvc) ([#81](https://github.com/nicolasmelo1/software-factory/pull/81))

### Other

- *(deps)* serde_json 1.0.157 and serde 1.0.230, clearing the cargo audit advisories ([#82](https://github.com/nicolasmelo1/software-factory/pull/82))
- *(plans)* duplicate code is detected by jscpd ([#79](https://github.com/nicolasmelo1/software-factory/pull/79))
- the team's ticket key stays private, and sf check says so ([#78](https://github.com/nicolasmelo1/software-factory/pull/78))
- *(plans)* plans declare the property that proves a statement over every input ([#76](https://github.com/nicolasmelo1/software-factory/pull/76))

## [0.4.4](https://github.com/nicolasmelo1/software-factory/compare/v0.4.3...v0.4.4) - 2026-11-04

### Added

- *(L4)* a crossing is read from the diff ([#75](https://github.com/nicolasmelo1/software-factory/pull/75))
- *(L5)* a property is a proof with a falsifier ([#73](https://github.com/nicolasmelo1/software-factory/pull/73))

### Other

- *(plans)* a seal refuses a stale report ([#71](https://github.com/nicolasmelo1/software-factory/pull/71))

## [0.4.3](https://github.com/nicolasmelo1/software-factory/compare/v0.4.2...v0.4.3) - 2026-11-01

### Added

- a plan is ready before work on it starts ([#69](https://github.com/nicolasmelo1/software-factory/pull/69))

## [0.4.2](https://github.com/nicolasmelo1/software-factory/compare/v0.4.1...v0.4.2) - 2026-11-01

### Added

- *(L4)* a plan is a declaration where every line is tied to another ([#68](https://github.com/nicolasmelo1/software-factory/pull/68))
- *(L2)* the running toolchain matches the pin ([#66](https://github.com/nicolasmelo1/software-factory/pull/66))
- ban hand-decoded file URLs and platform-blind home variables ([#62](https://github.com/nicolasmelo1/software-factory/pull/62))

### Other

- *(plans)* three rows for judging a claim against its evidence, after #63 is split ([#65](https://github.com/nicolasmelo1/software-factory/pull/65))
- a private name does not reach a public repository ([#64](https://github.com/nicolasmelo1/software-factory/pull/64))
- every pull request is read by Copilot before it is read by a person ([#61](https://github.com/nicolasmelo1/software-factory/pull/61))
- *(plans)* two rows — a property is a proof with a falsifier, and a hazard tool is proven to fail ([#60](https://github.com/nicolasmelo1/software-factory/pull/60))
- *(plans)* convert open findings into ordered work ([#58](https://github.com/nicolasmelo1/software-factory/pull/58))

## [0.4.1](https://github.com/nicolasmelo1/software-factory/compare/v0.4.0...v0.4.1) - 2026-09-12

### Added

- *(check)* record how gates were unblocked
- *(L3)* a gate's criteria document stays out of the queue of undone work
- *(docs)* generate documentation from source

### Fixed

- *(overlay)* derive the inapplicable set from the check kind ([#53](https://github.com/nicolasmelo1/software-factory/pull/53))
- *(init)* the python schema query listed its fields out of grammar order ([#43](https://github.com/nicolasmelo1/software-factory/pull/43))
- *(release-plz)* stage every derivative the release PR produces
- *(check)* satisfy local CI guardrails
- *(L2)* compare policy direction on the options a rule actually runs under
- *(init)* enable and prove template rules on a fresh install
- satisfy docs lint

### Other

- *(release-plz)* open the release PR with a GitHub App token
- automate release PRs with release-plz
- *(plans)* retire the two plans whose work shipped
- merge origin/main into feat/escape-log
- reseal adoption evidence after the init change
- a small README and a generated reference
- finish documentation convention
- reseal adoption evidence
- document marker syntax safely
- *(plans)* governing from outside, generated docs, and the archive
- *(plans)* a proof path named a file that does not exist
- *(readme)* the rule counts had drifted
- *(plans)* a gate records how it was unblocked
