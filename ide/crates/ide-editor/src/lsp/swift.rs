//! `sourcekit-lsp` on the machine, set up for the iOS simulator (decision 0010, S2): the package of a file, the SDK, the
//! `initialize` options that keep the server's build out of the project.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Environment variable naming the server's program instead of looking for it, read by the window: for odd installs and
/// for checking the fallback. `none` means "not on this machine".
pub const PROGRAM_VARIABLE: &str = "SHERPA_IDE_SOURCEKIT_LSP";

/// The server and the SDK found on this machine.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub program: PathBuf,
    pub sdk: PathBuf,
}

/// `sourcekit-lsp` (the program given, else Xcode's toolchain, else the `PATH`) and the iOS simulator SDK. A program of
/// `none` means "not on this machine". The error is the line the code view shows.
pub fn find(program: Option<&str>) -> Result<Found, String> {
    let program = match program {
        Some("none") => None,
        Some(p) => Some(PathBuf::from(p)),
        None => xcrun(&["--find", "sourcekit-lsp"]).or_else(|| on_path("sourcekit-lsp")),
    };
    let Some(program) = program.filter(|p| p.exists()) else {
        return Err("Highlighting only: sourcekit-lsp is not on this machine (it comes with Xcode).".into());
    };
    let Some(sdk) = xcrun(&["--sdk", "iphonesimulator", "--show-sdk-path"]).filter(|p| p.exists()) else {
        return Err("Highlighting only: the iOS simulator SDK is not installed (Xcode is missing or not selected).".into());
    };
    Ok(Found { program, sdk })
}

fn xcrun(args: &[&str]) -> Option<PathBuf> {
    let out = Command::new("xcrun").args(args).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !s.trim().is_empty()).then(|| PathBuf::from(s.trim()))
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}

/// The Swift package a file belongs to: the nearest folder holding `Package.swift`, going up from the file and staying
/// inside the project's root.
pub fn package_of(project: &Path, file: &Path) -> Option<PathBuf> {
    let mut dir = file.parent()?;
    loop {
        if !dir.starts_with(project) {
            return None;
        }
        if dir.join("Package.swift").is_file() {
            return Some(dir.to_path_buf());
        }
        dir = dir.parent()?;
    }
}

/// The file is in one of the package's targets as SwiftPM lays them out by default (`Sources/<target>`,
/// `Tests/<target>`). Any other file (the Xcode app's own, under `App/`) gets answers about itself alone from the server.
pub fn in_target(package: &Path, file: &Path) -> bool {
    file.strip_prefix(package).is_ok_and(|rel| rel.starts_with("Sources") || rel.starts_with("Tests"))
}

/// The iOS version a package is built for: its `.iOS(.vN)`, 17 when it says none.
pub fn ios_version(package: &Path) -> u32 {
    let text = std::fs::read_to_string(package.join("Package.swift")).unwrap_or_default();
    text.find(".iOS(.v")
        .and_then(|i| {
            let digits: String = text[i + 7..].chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .unwrap_or(17)
}

/// The simulator's architecture: the Mac's.
pub fn arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    }
}

/// Where the server keeps the build and index of a workspace: in the IDE's data folder, never in the project.
pub fn scratch(data: &Path, workspace: &Path) -> PathBuf {
    let hash = format!("{:x}", Sha256::digest(workspace.to_string_lossy().as_bytes()));
    data.join("lsp").join(&hash[..16])
}

/// The `initializationOptions` of S2's working setup: the simulator triple, the SDK given to the Swift compiler, the C
/// compiler and the linker, and the scratch folder.
pub fn init_options(found: &Found, workspace: &Path, data: &Path) -> Value {
    let sdk = found.sdk.to_string_lossy();
    json!({
        "swiftPM": {
            "triple": format!("{}-apple-ios{}.0-simulator", arch(), ios_version(workspace)),
            "scratchPath": scratch(data, workspace),
            "swiftCompilerFlags": ["-sdk", sdk],
            "cCompilerFlags": ["-isysroot", sdk],
            "linkerFlags": ["-syslibroot", sdk],
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_versions_and_options() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("p");
        let pkg = project.join("generated/ios");
        std::fs::create_dir_all(pkg.join("Sources/A")).unwrap();
        std::fs::create_dir_all(project.join("generated/ios/App/Notes")).unwrap();
        std::fs::write(pkg.join("Package.swift"), "platforms: [.iOS(.v18)],").unwrap();
        assert_eq!(package_of(&project, &pkg.join("Sources/A/X.swift")).as_deref(), Some(pkg.as_path()));
        // The Xcode app's files sit under the package folder: they belong to it for the server too.
        assert_eq!(package_of(&project, &pkg.join("App/Notes/N.swift")).as_deref(), Some(pkg.as_path()));
        assert!(in_target(&pkg, &pkg.join("Sources/A/X.swift")));
        assert!(!in_target(&pkg, &pkg.join("App/Notes/N.swift")));
        assert_eq!(package_of(&project, &project.join("native/x/Y.swift")), None);
        // A Package.swift above the project is not the project's.
        std::fs::write(dir.path().join("Package.swift"), "").unwrap();
        assert_eq!(package_of(&project, &project.join("Z.swift")), None);
        assert_eq!(ios_version(&pkg), 18);
        assert_eq!(ios_version(&project), 17);

        let found = Found { program: "/x/sourcekit-lsp".into(), sdk: "/S/iPhoneSimulator.sdk".into() };
        let data = dir.path().join("data");
        let o = init_options(&found, &pkg, &data);
        assert_eq!(o["swiftPM"]["triple"], format!("{}-apple-ios18.0-simulator", arch()));
        assert_eq!(o["swiftPM"]["linkerFlags"][1], "/S/iPhoneSimulator.sdk");
        assert!(o["swiftPM"]["scratchPath"].as_str().unwrap().starts_with(data.join("lsp").to_str().unwrap()));
        assert_ne!(scratch(&data, &pkg), scratch(&data, &project));
    }
}
