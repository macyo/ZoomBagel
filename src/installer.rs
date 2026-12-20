//! Handle installer launches before eframe, device discovery or permission prompts.
use anyhow::{bail, ensure, Context, Result};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use std::{
    ffi::CString,
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
};

const DEST: &str = "/Applications/ZipBagel.app";

fn installer_bundle(exe: &Path) -> Option<&Path> {
    let app = exe.ancestors().nth(3)?;
    if !exe.ends_with("ZipBagel.app/Contents/MacOS/zipbagel") {
        return None;
    }
    // A quarantined download may be running from a randomized read-only mount.
    let translocated = exe.starts_with("/private/var/folders") || exe.starts_with("/var/folders");
    let on_image = app.starts_with("/Volumes")
        && app
            .parent()
            .is_some_and(|volume| volume.join(".zipbagel-installer").is_file());
    (on_image || (translocated && exe.iter().any(|c| c == "AppTranslocation"))).then_some(app)
}

pub fn handle_launch() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(source) = installer_bundle(&exe) else {
        return false;
    };
    if let Err(err) = offer_install(source, Path::new(DEST)) {
        MessageDialog::new().set_title("ZipBagel installation")
            .set_description(format!("{err:#}\n\nYou can also drag ZipBagel to Applications in Finder, then open it from there."))
            .show();
    }
    true
}

fn offer_install(source: &Path, dest: &Path) -> Result<()> {
    let replace = match dest.symlink_metadata() {
        Ok(metadata) => {
            ensure!(
                metadata.is_dir(),
                "Another item already uses the ZipBagel name in Applications."
            );
            true
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
        Err(err) => return Err(err.into()),
    };
    let (title, message, action) = if replace {
        ("Replace ZipBagel in Applications?", "This will replace the installed app with this copy and open it from Applications. Your recordings and settings will stay in place.", "Replace & Open")
    } else {
        ("Move ZipBagel to Applications?", "Install and open ZipBagel from Applications before granting recording permissions. You can then eject the disk image.", "Move to Applications")
    };
    let answer = MessageDialog::new()
        .set_title(title)
        .set_description(message)
        .set_buttons(MessageButtons::OkCancelCustom(action.into(), "Quit".into()))
        .show();
    if answer != MessageDialogResult::Custom(action.into()) {
        return Ok(());
    }

    let lock = crate::settings::instance_lock()?
        .context("ZipBagel is running. Finish any recording and quit the app before installing.")?;
    if replace {
        verify_reinstall(dest)?;
    }
    install(source, dest, replace)?;
    drop(lock);
    // A normal open can just activate this installer because the bundle IDs match.
    if !Command::new("/usr/bin/open")
        .arg("-n")
        .arg(dest)
        .status()?
        .success()
    {
        bail!("ZipBagel was installed. Open it from Applications.");
    }
    Ok(())
}

// The signing identifier alone is shared with the previous product.
fn verify_reinstall(dest: &Path) -> Result<()> {
    for (key, expected) in [
        ("CFBundleIdentifier", "com.macyo.zoombagel"),
        ("CFBundleExecutable", "zipbagel"),
    ] {
        let result = Command::new("/usr/bin/plutil")
            .args(["-extract", key, "raw"])
            .arg(dest.join("Contents/Info.plist"))
            .output()?;
        ensure!(
            result.status.success() && result.stdout.trim_ascii() == expected.as_bytes(),
            "The existing item is not a ZipBagel app."
        );
    }
    Ok(())
}

fn install(source: &Path, dest: &Path, replace: bool) -> Result<()> {
    let staging = Command::new("/usr/bin/mktemp")
        .arg("-d")
        .arg(
            dest.parent()
                .context("Missing installation folder")?
                .join(".ZipBagel.XXXXXXXX"),
        )
        .output()?;
    ensure!(staging.status.success(), "Unable to write to Applications.");
    let folder = PathBuf::from(std::ffi::OsStr::from_bytes(staging.stdout.trim_ascii()));
    let staged = folder.join("ZipBagel.app");
    let result = (|| {
        ensure!(
            Command::new("/usr/bin/ditto")
                .arg(source)
                .arg(&staged)
                .status()?
                .success(),
            "Could not copy ZipBagel to Applications."
        );
        ensure!(
            Command::new("/usr/bin/codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(&staged)
                .status()?
                .success(),
            "The copied app failed signature verification."
        );
        publish(&staged, dest, replace)
    })();
    // After a swap the staging folder contains the prior app. Keep it recoverable.
    if result.is_ok() && replace {
        if !Command::new("/usr/bin/trash")
            .arg(&staged)
            .status()
            .is_ok_and(|s| s.success())
        {
            eprintln!("Previous app retained in {}", folder.display());
        }
    } else if result.is_err() {
        let _ = fs::remove_dir_all(&staged);
    }
    let _ = fs::remove_dir(&folder);
    result
}

fn publish(staged: &Path, dest: &Path, replace: bool) -> Result<()> {
    // Both paths are on the same volume. Never leave a partial app at the destination.
    extern "C" {
        fn renamex_np(
            from: *const std::ffi::c_char,
            to: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }
    const RENAME_SWAP: u32 = 2;
    const RENAME_EXCL: u32 = 4;
    let from = CString::new(staged.as_os_str().as_bytes())?;
    let to = CString::new(dest.as_os_str().as_bytes())?;
    let flags = if replace { RENAME_SWAP } else { RENAME_EXCL };
    if unsafe { renamex_np(from.as_ptr(), to.as_ptr(), flags) } != 0 {
        return Err(std::io::Error::last_os_error()).context("Unable to install ZipBagel");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_and_development_launches_skip_setup() {
        for root in [
            "/Applications",
            "/Users/test/Applications",
            "/Volumes/External/Apps",
        ] {
            assert!(installer_bundle(
                &Path::new(root).join("ZipBagel.app/Contents/MacOS/zipbagel")
            )
            .is_none());
        }
        assert!(installer_bundle(Path::new("/tmp/target/debug/zipbagel")).is_none());
        assert!(installer_bundle(Path::new(
            "/private/var/folders/xx/T/AppTranslocation/id/d/ZipBagel.app/Contents/MacOS/zipbagel"
        ))
        .is_some());
    }

    #[test]
    fn shared_identifier_does_not_allow_replacing_a_different_app() {
        let root = std::env::temp_dir().join(format!("zipbagel-reinstall-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("Contents")).unwrap();
        for name in ["other", "zipbagel"] {
            fs::write(root.join("Contents/Info.plist"), format!(
                r#"<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.macyo.zoombagel</string><key>CFBundleExecutable</key><string>{name}</string></dict></plist>"#
            )).unwrap();
            assert_eq!(verify_reinstall(&root).is_ok(), name == "zipbagel");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn replacement_is_explicit_and_atomic() {
        let root = std::env::temp_dir().join(format!("zipbagel-install-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dest = root.join("installed");
        let stage = root.join("stage");
        fs::create_dir(&stage).unwrap();
        publish(&stage, &dest, false).unwrap();
        fs::create_dir(&stage).unwrap();
        fs::write(stage.join("new"), b"new").unwrap();
        assert!(publish(&stage, &dest, false).is_err());
        assert!(!dest.join("new").exists());
        publish(&stage, &dest, true).unwrap();
        assert!(dest.join("new").exists() && stage.is_dir());
        fs::remove_dir_all(root).unwrap();
    }
}
