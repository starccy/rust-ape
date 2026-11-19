//! Keeping the build-std cache and the linked outputs in step with the
//! SDK, the host-libs metadata and the rewrite's version.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::toolchain::config::{self, TARGETS};

/// Identity of what std is built from. A project last built with another
/// toolchain starts over.
pub(super) fn std_stamp() -> Result<String> {
    Ok(format!("{}\nlibc from crates.io", config::rust_channel()?))
}

// Cargo doesn't know the link reads the shim and the SDK's libraries, so
// every linked program is dropped when any of those files changed since
// the last build, by name, size and mtime recorded in a stamp rather
// than by comparing mtimes with the outputs: a repackaged SDK can carry
// mtimes older than a program linked against the previous one
pub(super) fn purge_stale_shim_links(root: &Path, target_dir: &Path, profile: &str) -> Result<()> {
    let mut stamp = String::new();
    fn walk(dir: &Path, stamp: &mut String) -> Result<()> {
        let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                walk(&path, stamp)?;
            } else {
                let m = entry.metadata()?;
                let t = m
                    .modified()?
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                use std::fmt::Write;
                let _ = writeln!(stamp, "{} {} {t}", path.display(), m.len());
            }
        }
        Ok(())
    }
    walk(&root.join("shim"), &mut stamp)?;
    for &(_, arch) in TARGETS {
        let lib = root.join(format!("vendor/cosmocc/{arch}-linux-cosmo/lib"));
        if lib.is_dir() {
            walk(&lib, &mut stamp)?;
        }
    }
    let marker = target_dir
        .join("ape")
        .join(format!(".link-stamp-{profile}"));
    if fs::read_to_string(&marker).ok().as_deref() == Some(stamp.as_str()) {
        return Ok(());
    }
    for &(triple, _) in TARGETS {
        purge_older_linked(
            &target_dir.join(triple).join(profile),
            std::time::SystemTime::now(),
        )?;
    }
    fs::create_dir_all(marker.parent().unwrap())?;
    fs::write(&marker, stamp)?;
    Ok(())
}

pub(super) fn purge_older_linked(dir: &Path, newer_than: std::time::SystemTime) -> Result<()> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in rd {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            purge_older_linked(&path, newer_than)?;
        } else if path.to_string_lossy().ends_with(".com.dbg")
            && entry.metadata()?.modified()? <= newer_than
        {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

// Proc macros are host units, which RUSTFLAGS and its rewrite hash don't
// reach, so when the rewrite changes their fingerprints are dropped by
// hand (see host/rustcwrap/windows_macro.rs). A proc macro is the deps
// entry that is a dynamic library; its fingerprint directory ends in the
// same metadata hash.
pub(super) fn purge_proc_macros(target_dir: &Path, profile: &str) -> Result<()> {
    let stamp = target_dir.join("ape").join(format!(".rustcwrap-{profile}"));
    let hash = crate::host::rustcwrap::REWRITE_HASH;
    if fs::read_to_string(&stamp).ok().as_deref() == Some(hash) {
        return Ok(());
    }
    let host = target_dir.join(profile);
    let mut metas = Vec::new();
    if let Ok(rd) = fs::read_dir(host.join("deps")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(stem) = [".so", ".dylib", ".dll"]
                .iter()
                .find_map(|ext| name.strip_suffix(ext))
            else {
                continue;
            };
            if let Some((_, meta)) = stem.rsplit_once('-') {
                metas.push(format!("-{meta}"));
            }
        }
    }
    if let Ok(rd) = fs::read_dir(host.join(".fingerprint")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if metas.iter().any(|m| name.ends_with(m.as_str())) {
                fs::remove_dir_all(e.path())?;
            }
        }
    }
    // cargo 1.100 and later keep each unit in build/<package>/<hash>, with
    // its outputs in out/ and its fingerprint next to them
    for unit in unit_dirs(&host) {
        let dylib = fs::read_dir(unit.join("out")).is_ok_and(|rd| {
            rd.flatten().any(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                [".so", ".dylib", ".dll"].iter().any(|x| name.ends_with(x))
            })
        });
        if dylib {
            let _ = fs::remove_dir_all(unit.join("fingerprint"));
        }
    }
    fs::create_dir_all(stamp.parent().unwrap())?;
    fs::write(&stamp, hash)?;
    Ok(())
}

pub(super) fn clean_std(target_dir: &Path, profile: &str) -> Result<()> {
    for &(triple, _) in TARGETS {
        let base = target_dir.join(triple).join(profile);

        remove_prefixed(
            &base.join(".fingerprint"),
            &["std-", "panic_abort-", "libc-"],
        )?;
        remove_prefixed(&base.join("deps"), &["liblibc-", "libc-"])?;
        for krate in ["std", "panic_abort", "libc"] {
            let dir = base.join("build").join(krate);
            if dir.is_dir() {
                fs::remove_dir_all(&dir)?;
            }
        }
    }
    Ok(())
}

/// The build/<package>/<hash> directories of a profile directory, which
/// is where cargo 1.100 and later keep what used to be in deps/ and
/// .fingerprint/.
fn unit_dirs(profile_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(packages) = fs::read_dir(profile_dir.join("build")) else {
        return out;
    };
    for package in packages.flatten() {
        if let Ok(units) = fs::read_dir(package.path()) {
            out.extend(units.flatten().map(|u| u.path()).filter(|p| p.is_dir()));
        }
    }
    out
}

fn remove_prefixed(dir: &Path, prefixes: &[&str]) -> Result<()> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in rd {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if prefixes.iter().any(|p| name.starts_with(p)) {
            let path = entry.path();
            if path.is_dir() {
                fs::remove_dir_all(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
        }
    }
    Ok(())
}
