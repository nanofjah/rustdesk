//! AbcInfo : mise a jour en un clic d'un client lance SANS installation.
//!
//! Les clients lancent l'app a la demande : ni service, ni droits administrateur. Le
//! fichier recu ici a deja ete controle (metadonnees signees ed25519 + SHA-256). On
//! remplace l'app a l'endroit d'ou elle a ete lancee, puis on la relance. En cas d'echec,
//! l'ancienne version est remise en place.
#![cfg_attr(not(any(target_os = "windows", target_os = "macos")), allow(dead_code))]

use hbb_common::{anyhow::anyhow, ResultType};
#[cfg(any(target_os = "windows", target_os = "macos"))]
use hbb_common::{bail, log};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

/// Chemin complet de l'exe portable, transmis par le lanceur (libs/portable/src/main.rs).
#[cfg(target_os = "windows")]
const PORTABLE_EXE_ENV_KEY: &str = "ABCINFO_PORTABLE_EXE";
/// Demande au nouveau lanceur d'attendre la fermeture de l'ancienne version.
#[cfg(target_os = "windows")]
const PORTABLE_UPDATED_ENV_KEY: &str = "ABCINFO_PORTABLE_UPDATED";

fn sibling(target: &Path, prefix: &str, suffix: &str) -> ResultType<PathBuf> {
    let name = target
        .file_name()
        .ok_or_else(|| anyhow!("invalid application path: {}", target.display()))?;
    let mut file_name = OsString::from(prefix);
    file_name.push(name);
    file_name.push(suffix);
    Ok(target.with_file_name(file_name))
}

/// Met `staged` a la place de `target`. L'ancienne version est gardee dans `old`.
fn swap(target: &Path, staged: &Path, old: &Path) -> ResultType<()> {
    let had_previous = target.exists();
    if had_previous {
        std::fs::rename(target, old)?;
    }
    if let Err(err) = std::fs::rename(staged, target) {
        if had_previous {
            std::fs::rename(old, target)
                .map_err(|e| anyhow!("update failed ({err}), and so did the rollback: {e}"))?;
        }
        return Err(err.into());
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn portable_exe() -> Option<PathBuf> {
    let exe = PathBuf::from(std::env::var_os(PORTABLE_EXE_ENV_KEY)?);
    // La variable peut survivre a une installation lancee depuis l'exe portable : on ne la
    // croit que si ce processus tourne bien depuis le dossier d'extraction du lanceur.
    let current = std::env::current_exe().ok()?;
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let from_extraction = current
        .to_string_lossy()
        .to_lowercase()
        .starts_with(&local.to_lowercase());
    let is_exe = exe
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
    (from_extraction && is_exe && exe.is_absolute() && exe.is_file()).then_some(exe)
}

#[cfg(target_os = "windows")]
pub fn is_portable() -> bool {
    portable_exe().is_some()
}

#[cfg(target_os = "windows")]
fn copy_verified(source: &Path, staged: &Path, sha256: &str, size: u64) -> ResultType<()> {
    std::fs::copy(source, staged)?;
    let mut file = std::fs::File::open(staged)?;
    if file.metadata()?.len() != size {
        bail!("update size mismatch");
    }
    let actual = crate::update_hash::sha256_reader_hex(&mut file)?;
    if !actual.eq_ignore_ascii_case(sha256.trim()) {
        bail!("update SHA-256 mismatch");
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn update_portable(file: &str, sha256: &str, size: u64) -> ResultType<()> {
    let target = portable_exe().ok_or_else(|| anyhow!("portable executable not found"))?;
    let staged = sibling(&target, "", ".new")?;
    let old = sibling(&target, "", ".old")?;
    std::fs::remove_file(&staged).ok();
    std::fs::remove_file(&old).ok();
    let replaced = copy_verified(Path::new(file), &staged, sha256, size)
        .and_then(|_| swap(&target, &staged, &old));
    if let Err(err) = replaced {
        std::fs::remove_file(&staged).ok();
        return Err(err);
    }
    let mut cmd = std::process::Command::new(&target);
    if let Some(dir) = target.parent() {
        cmd.current_dir(dir);
    }
    cmd.env(PORTABLE_UPDATED_ENV_KEY, "1");
    if let Err(err) = cmd.spawn() {
        std::fs::remove_file(&target).ok();
        std::fs::rename(&old, &target).ok();
        return Err(err.into());
    }
    std::fs::remove_file(&old).ok();
    std::fs::remove_file(file).ok();
    log::info!("Portable client replaced: {}", target.display());
    crate::platform::quit_gui();
    Ok(())
}

/// Emplacements possibles de la nouvelle app, par ordre de preference. Une app lancee
/// depuis l'image disque, ou deplacee par macOS (AppTranslocation), est en lecture seule :
/// la nouvelle version va alors dans Applications, comme le propose l'image disque.
#[cfg(any(target_os = "macos", test))]
fn mac_targets(current: &Path, home: Option<PathBuf>) -> Vec<PathBuf> {
    let text = current.to_string_lossy();
    if !text.starts_with("/Volumes/") && !text.contains("/AppTranslocation/") {
        return vec![current.to_path_buf()];
    }
    let Some(name) = current.file_name() else {
        return Vec::new();
    };
    let mut targets = vec![Path::new("/Applications").join(name)];
    if let Some(home) = home {
        targets.push(home.join("Applications").join(name));
    }
    targets
}

#[cfg(target_os = "macos")]
fn run(program: &str, args: &[&std::ffi::OsStr]) -> ResultType<()> {
    let output = std::process::Command::new(program).args(args).output()?;
    if !output.status.success() {
        bail!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn install_app(source: &Path, target: &Path) -> ResultType<PathBuf> {
    let suffix = format!(".{}", std::process::id());
    let staged = sibling(target, ".new-", &suffix)?;
    let old = sibling(target, ".old-", &suffix)?;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let result = run("/usr/bin/ditto", &[source.as_os_str(), staged.as_os_str()])
        .and_then(|_| {
            run(
                "/usr/bin/codesign",
                &[
                    "--verify".as_ref(),
                    "--deep".as_ref(),
                    "--strict".as_ref(),
                    staged.as_os_str(),
                ],
            )
        })
        .and_then(|_| swap(target, &staged, &old));
    if let Err(err) = result {
        std::fs::remove_dir_all(&staged).ok();
        return Err(err);
    }
    Ok(old)
}

/// Copie l'app `source` (image disque montee) a la place de l'app en cours. Renvoie le
/// chemin de la nouvelle app et celui de l'ancienne, a effacer une fois l'app fermee.
#[cfg(target_os = "macos")]
pub fn replace_current_app(source: &Path, current: &Path) -> ResultType<(PathBuf, PathBuf)> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut last_error = anyhow!("no location available for the update");
    for target in mac_targets(current, home) {
        match install_app(source, &target) {
            Ok(old) => return Ok((target, old)),
            Err(err) => {
                log::warn!("Failed to update {}: {}", target.display(), err);
                last_error = err;
            }
        }
    }
    Err(last_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("abcinfo-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn swap_replaces_and_keeps_the_previous_version() {
        let dir = dir("swap");
        let target = dir.join("Abcinfo-Remote (1).exe");
        let staged = sibling(&target, "", ".new").unwrap();
        let old = sibling(&target, "", ".old").unwrap();
        std::fs::write(&target, "ancien").unwrap();
        std::fs::write(&staged, "nouveau").unwrap();
        swap(&target, &staged, &old).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "nouveau");
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "ancien");
        assert!(!staged.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_restores_the_previous_version_on_failure() {
        let dir = dir("rollback");
        let target = dir.join("Abcinfo-Remote.exe");
        std::fs::write(&target, "ancien").unwrap();
        assert!(swap(&target, &dir.join("absent"), &dir.join("old")).is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "ancien");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn read_only_locations_go_to_applications() {
        let app = "Abcinfo-Remote.app";
        let home = Some(PathBuf::from("/Users/x"));
        let desktop = PathBuf::from("/Users/x/Desktop").join(app);
        assert_eq!(mac_targets(&desktop, home.clone()), vec![desktop.clone()]);
        for current in [
            "/Volumes/Abcinfo-Remote/Abcinfo-Remote.app",
            "/private/var/folders/a/T/AppTranslocation/B/d/Abcinfo-Remote.app",
        ] {
            assert_eq!(
                mac_targets(Path::new(current), home.clone()),
                vec![
                    PathBuf::from("/Applications").join(app),
                    PathBuf::from("/Users/x/Applications").join(app),
                ]
            );
        }
    }
}
