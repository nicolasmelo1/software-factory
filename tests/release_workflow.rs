use std::fs;
use std::path::Path;

use serde_yaml::Value;

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn release_workflow_builds_and_verifies_windows_binary() {
    let raw = fs::read_to_string(repo_root().join(".github/workflows/release.yml"))
        .expect("read release.yml");
    let doc: Value = serde_yaml::from_str(&raw).expect("parse release.yml");

    let includes = doc["jobs"]["build"]["strategy"]["matrix"]["include"]
        .as_sequence()
        .expect("build matrix include sequence");

    let windows = includes
        .iter()
        .find(|entry| entry["target"].as_str() == Some("x86_64-pc-windows-msvc"))
        .expect("x86_64-pc-windows-msvc entry in release.yml build matrix");

    assert_eq!(windows["runner"].as_str(), Some("windows-latest"));
    assert_eq!(windows["ext"].as_str(), Some(".exe"));
    assert_eq!(windows["smoke_test"].as_str(), Some("true"));

    let steps = doc["jobs"]["build"]["steps"]
        .as_sequence()
        .expect("build steps");
    let package = steps
        .iter()
        .find(|step| step["name"].as_str() == Some("Package"))
        .expect("Package step in release.yml");

    assert_eq!(package["shell"].as_str(), Some("bash"));
    let run = package["run"].as_str().expect("Package run script");
    assert!(run.contains("sf-$TARGET$EXT"));
    assert!(run.contains("sf-$TARGET$EXT.sha256"));
    assert!(run.contains("sha256sum -c"));
    assert!(run.contains("--version"));
}

#[test]
fn ci_workflow_gates_windows_build_and_smoke_test() {
    let raw = fs::read_to_string(repo_root().join(".github/workflows/software-factory.yml"))
        .expect("read software-factory.yml");
    let doc: Value = serde_yaml::from_str(&raw).expect("parse software-factory.yml");

    let job = &doc["jobs"]["windows-build"];
    assert_eq!(job["runs-on"].as_str(), Some("windows-latest"));

    let steps = job["steps"].as_sequence().expect("windows-build steps");
    let has_build = steps.iter().any(|step| {
        step["run"]
            .as_str()
            .is_some_and(|r| r.contains("x86_64-pc-windows-msvc"))
    });
    let has_smoke = steps.iter().any(|step| {
        step["run"].as_str().is_some_and(|r| {
            r.contains("sf-$target.exe.sha256")
                && r.contains("sha256sum -c")
                && r.contains("--version")
        })
    });

    assert!(has_build, "windows-build must compile x86_64-pc-windows-msvc");
    assert!(
        has_smoke,
        "windows-build must verify sha256 and smoke-test --version"
    );
}

#[test]
fn quickstart_documents_windows_prebuilt_binary() {
    let quickstart = fs::read_to_string(repo_root().join("docs/start/quickstart.md"))
        .expect("read quickstart.md");
    assert!(quickstart.contains("sf-x86_64-pc-windows-msvc.exe"));
    assert!(quickstart.contains("sf-x86_64-pc-windows-msvc.exe.sha256"));
}
