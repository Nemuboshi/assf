//! Executable checks for project rules.
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

type TestResult = Result<(), Box<dyn Error>>;

fn files_under(root: &Path, extension: &str) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().and_then(|value| value.to_str()) == Some(extension) {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn source_files(roots: &[&str]) -> Result<Vec<(PathBuf, String)>, Box<dyn Error>> {
    let mut sources = Vec::new();
    for root in roots {
        for path in files_under(Path::new(root), "rs")? {
            sources.push((path.clone(), fs::read_to_string(path)?));
        }
    }
    Ok(sources)
}

#[test]
fn nsh_and_rust_versions_are_pinned() -> TestResult {
    let manifest = fs::read_to_string("Cargo.toml")?;
    assert!(manifest.contains("edition = \"2024\""));
    assert!(manifest.contains("rust-version = \"1.100\""));
    let toolchain = fs::read_to_string("rust-toolchain.toml")?;
    assert!(toolchain.contains("channel = \"stable\""));

    let lock = fs::read_to_string("Cargo.lock")?;
    let mut nsh_name: Option<&str> = None;
    for line in lock.lines() {
        if line.starts_with("name = \"nsh") {
            if let Some(name) = line.strip_prefix("name = \"") {
                nsh_name = Some(name.trim_end_matches('"'));
            }
        } else if line.starts_with("version = ")
            && let Some(name) = nsh_name.take()
            && name != "nsh-app-assf"
        {
            assert_eq!(line, "version = \"0.8.1\"", "{name} is not pinned to 0.8.1");
        } else if line == "[[package]]" {
            nsh_name = None;
        }
    }
    Ok(())
}

#[test]
fn core_has_no_ui_or_anyhow_dependency() -> TestResult {
    for (path, source) in source_files(&["src/core"])? {
        for forbidden in ["nsh_core", "nsh_base", "nsh_platform", "anyhow"] {
            assert!(
                !source.contains(forbidden),
                "{} contains {forbidden}",
                path.display()
            );
        }
    }
    Ok(())
}

#[test]
fn production_code_never_shells_out() -> TestResult {
    for (path, source) in source_files(&["src", "gdi-font/src"])? {
        for forbidden in ["process::Command", "Command::new"] {
            assert!(
                !source.contains(forbidden),
                "{} contains {forbidden}",
                path.display()
            );
        }
    }
    Ok(())
}

#[test]
fn ui_text_floor_is_fourteen() -> TestResult {
    for (path, source) in source_files(&["src/ui"])? {
        for tail in source.split(".text_size(px(").skip(1) {
            let Some(raw) = tail.split(')').next() else {
                continue;
            };
            let Ok(size) = raw.parse::<f32>() else {
                continue;
            };
            assert!(
                size >= 14.0,
                "{} sets text below 14: {size}",
                path.display()
            );
        }
    }
    Ok(())
}

#[test]
fn product_exclusions_are_not_in_the_native_ui() -> TestResult {
    for (path, source) in source_files(&["src"])? {
        let lowered = source.to_lowercase();
        for forbidden in [
            "bell",
            "reminder",
            "通知",
            "提醒",
            "铃铛",
            "分发前",
            "许可确认",
            "确认分发",
        ] {
            assert!(
                !lowered.contains(forbidden),
                "{} contains {forbidden}",
                path.display()
            );
        }
    }
    let app = fs::read_to_string("src/ui/app.rs")?;
    let sidebar = app
        .split("fn sidebar")
        .nth(1)
        .and_then(|tail| tail.split("fn main").next())
        .ok_or("sidebar source not found")?;
    assert!(!sidebar.contains("toggle_theme"));
    let preview = fs::read_to_string("src/ui/preview.rs")?;
    assert!(!preview.contains("请求字体"));
    assert!(!preview.contains("实际字体"));
    Ok(())
}
