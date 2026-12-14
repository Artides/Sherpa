//! `cargo xtask package` (plan I9, named and given its icon in I10): the macOS app `sherpa IDE.app` and a zip of it, in `target/package/`. macOS only in
//! v1 (plan 0.4). Signed with `SHERPA_IDE_SIGN_IDENTITY` when the owner gives one (hardened runtime, for notarization);
//! otherwise signed ad hoc, which Apple silicon needs to run it at all, and opened the first time as `ide/README.md` says.

use std::path::{Path, PathBuf};
use std::process::Command;

pub const APP: &str = "sherpa IDE.app";
/// The app icon, derived from the logo by `ide/xtask/logo.py` (design alignment brief 1.7).
pub const ICON: &str = "assets/logo/sherpa.icns";
pub const IDENTITY_VARIABLE: &str = "SHERPA_IDE_SIGN_IDENTITY";
/// The bundle's identifier. Not a domain anyone owns: the owner may change it before signing with a real identity.
pub const BUNDLE_ID: &str = "local.sherpa.ide";
/// The oldest macOS the binary is built for (the toolchain's default deployment target on Apple silicon).
pub const MIN_MACOS: &str = "11.0";

pub fn out_dir(ide: &Path) -> PathBuf {
    ide.join("target").join("package")
}

pub fn package(ide: &Path) -> Result<PathBuf, String> {
    if !cfg!(target_os = "macos") {
        return Err("packages are built on macOS only in v1 (plan 0.4)".into());
    }
    let version = env!("CARGO_PKG_VERSION");
    run(Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["build", "--release", "-p", "ide-app"])
        .current_dir(ide))?;
    let out = out_dir(ide);
    let app = out.join(APP);
    if app.exists() {
        std::fs::remove_dir_all(&app).map_err(|e| format!("cannot remove the old {}: {e}", app.display()))?;
    }
    let contents = app.join("Contents");
    std::fs::create_dir_all(contents.join("MacOS")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(contents.join("Resources")).map_err(|e| e.to_string())?;
    std::fs::copy(ide.join("target/release/sherpa-ide"), contents.join("MacOS/sherpa-ide"))
        .map_err(|e| format!("the release binary: {e}"))?;
    std::fs::copy(ide.join(ICON), contents.join("Resources/sherpa.icns")).map_err(|e| format!("the app icon {ICON}: {e}"))?;
    std::fs::write(contents.join("Info.plist"), info_plist(version)).map_err(|e| e.to_string())?;

    let identity = std::env::var(IDENTITY_VARIABLE).ok().filter(|i| !i.trim().is_empty());
    let mut sign = Command::new("codesign");
    sign.args(["--force", "--sign"]);
    match &identity {
        Some(id) => sign.arg(id).args(["--options", "runtime", "--timestamp"]),
        None => sign.arg("-"),
    };
    run(sign.arg(&app))?;
    run(Command::new("codesign").args(["--verify", "--strict", "--verbose=2"]).arg(&app))?;

    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { std::env::consts::ARCH };
    let zip = out.join(format!("sherpa-IDE-{version}-macos-{arch}.zip"));
    let _ = std::fs::remove_file(&zip);
    run(Command::new("ditto").args(["-c", "-k", "--sequesterRsrc", "--keepParent"]).arg(&app).arg(&zip))?;
    let size = |p: &Path| p.metadata().map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
    println!(
        "{}\n  binary {:.1} MB, signed {}\n{} ({:.1} MB)",
        app.display(),
        size(&contents.join("MacOS/sherpa-ide")),
        identity.map(|i| format!("by {i}")).unwrap_or_else(|| "ad hoc (no identity given)".into()),
        zip.display(),
        size(&zip)
    );
    Ok(app)
}

/// The bundle's `Info.plist`.
pub fn info_plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>sherpa IDE</string>
  <key>CFBundleDisplayName</key><string>sherpa IDE</string>
  <key>CFBundleIconFile</key><string>sherpa</string>
  <key>CFBundleIdentifier</key><string>{BUNDLE_ID}</string>
  <key>CFBundleExecutable</key><string>sherpa-ide</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>{MIN_MACOS}</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT licence</string>
</dict>
</plist>
"#
    )
}

fn run(command: &mut Command) -> Result<(), String> {
    let shown = format!("{command:?}");
    let status = command.status().map_err(|e| format!("{shown}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{shown} failed ({status})")) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_plist_is_well_formed() {
        let text = super::info_plist("1.2.3");
        let dir = std::env::temp_dir().join(format!("xtask-plist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Info.plist");
        std::fs::write(&file, &text).unwrap();
        if cfg!(target_os = "macos") {
            let out = std::process::Command::new("plutil").arg("-lint").arg(&file).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        }
        assert!(text.contains("<string>1.2.3</string>"));
        assert!(text.contains("<string>sherpa IDE</string>") && text.contains("<key>CFBundleIconFile</key><string>sherpa</string>"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
