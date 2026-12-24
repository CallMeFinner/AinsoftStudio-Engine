//! Runs an export off the UI thread: find the template, load the
//! signing key, build, verify, and put the APK where it can be found.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

use ainsoft_core::Scene;

use crate::export::{self, Options};

pub(crate) mod backup;
mod verify;

pub(crate) enum Update {
    Step(usize, &'static str),
    Done { location: String, bytes: usize },
    Failed(String),
}

pub(crate) fn spawn(scene: Scene, options: Options, data_dir: PathBuf) -> Receiver<Update> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        let update = match run(&scene, &options, &data_dir, &send) {
            Ok((location, bytes)) => Update::Done { location, bytes },
            Err(error) => Update::Failed(error),
        };
        // The dialog may be gone; nothing to tell then.
        let _ = send.send(update);
    });
    receive
}

fn run(
    scene: &Scene,
    options: &Options,
    data_dir: &Path,
    send: &Sender<Update>,
) -> Result<(String, usize), String> {
    // The number is how many pipeline dots in the dialog are done.
    let step = |done, text| {
        let _ = send.send(Update::Step(done, text));
    };
    step(0, "Checking scripts");
    options.validate()?;
    export::compile(scene)?;
    step(1, "Reading the game template");
    let template = template()?;
    step(2, "Loading your signing key");
    let (key, cert) = identity(&data_dir.join("export"))?;
    step(2, "Packaging and signing");
    let apk = export::build_apk(scene, &template, options, &key, &cert)?;
    step(4, "Verifying");
    verify::check_signature(&apk)?;
    export::verify_apk(&apk)?;
    step(4, "Saving");
    let mime = "application/vnd.android.package-archive";
    let location = save(data_dir, &options.file_name(), mime, &apk)?;
    Ok((location, apk.len()))
}

/// The signing key is made once and reused: Android only installs an
/// update when it is signed by the same key as the installed game.
fn identity(dir: &Path) -> Result<(Vec<u8>, Vec<u8>), String> {
    let (key_path, cert_path) = (dir.join("key.der"), dir.join("cert.der"));
    let fail = |e: std::io::Error| format!("Signing key: {e}");
    if key_path.exists() || cert_path.exists() {
        // Never silently replace a damaged key.
        return Ok((
            std::fs::read(key_path).map_err(fail)?,
            std::fs::read(cert_path).map_err(fail)?,
        ));
    }
    let (key, cert) = export::new_identity("Ainsoft Creator")?;
    std::fs::create_dir_all(dir).map_err(fail)?;
    std::fs::write(key_path, &key).map_err(fail)?;
    std::fs::write(cert_path, &cert).map_err(fail)?;
    Ok((key, cert))
}

/// Android maps our library from the install folder; `base.apk` sits
/// there too (`<folder>/lib/<abi>/libainsoft_studio.so`).
#[cfg(any(target_os = "android", test))]
fn base_apk_from_maps(maps: &str) -> Option<PathBuf> {
    maps.lines().find_map(|line| {
        let path = Path::new(&line[line.find('/')?..]);
        if path.file_name()? != "libainsoft_studio.so" {
            return None;
        }
        Some(path.parent()?.parent()?.parent()?.join("base.apk"))
    })
}

fn read_apk(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))
}

/// The player APK bundled inside the installed editor.
#[cfg(target_os = "android")]
fn template() -> Result<Vec<u8>, String> {
    let editor = std::fs::read_to_string("/proc/self/maps")
        .ok()
        .and_then(|maps| base_apk_from_maps(&maps))
        .ok_or_else(|| "Cannot find the installed editor APK".to_string())?;
    export::bundled_player(&read_apk(&editor)?)
}

#[cfg(not(target_os = "android"))]
fn template() -> Result<Vec<u8>, String> {
    let player = std::env::var_os("AINSOFT_TEMPLATE_APK")
        .ok_or_else(|| "On desktop, set AINSOFT_TEMPLATE_APK to a player APK".to_string())?;
    read_apk(Path::new(&player))
}

#[cfg(target_os = "android")]
pub(crate) fn save(
    _data_dir: &Path,
    name: &str,
    mime: &str,
    data: &[u8],
) -> Result<String, String> {
    crate::android_save::save_file(name, mime, data)
}

#[cfg(not(target_os = "android"))]
pub(crate) fn save(
    data_dir: &Path,
    name: &str,
    _mime: &str,
    data: &[u8],
) -> Result<String, String> {
    let dir = data_dir.join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(name);
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_installed_apk() {
        let maps = "7f00-7f10 r-xp 0 fd:01 9 /data/app/~~a==/com.ainsoft.studio-b==/lib/arm64/libainsoft_studio.so\n";
        assert_eq!(
            base_apk_from_maps(maps),
            Some(PathBuf::from(
                "/data/app/~~a==/com.ainsoft.studio-b==/base.apk"
            ))
        );
        assert_eq!(base_apk_from_maps("7f00 [heap]\n"), None);
    }

    #[test]
    fn signing_key_is_reused() {
        let dir = std::env::temp_dir().join(format!("ainsoft-key-{}", std::process::id()));
        let first = identity(&dir).unwrap();
        assert_eq!(identity(&dir).unwrap(), first);
        std::fs::remove_file(dir.join("cert.der")).unwrap();
        assert!(identity(&dir).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
