//! Préparation des données du service sans réutiliser de chemin après ouverture.
use super::Result;
use rustix::{
    fd::{AsFd, OwnedFd},
    fs::{self, Gid, Mode, OFlags, Uid},
    io::Errno,
};
use std::path::Path;

fn directory(parent: impl AsFd, name: &str, mode: Mode) -> Result<OwnedFd> {
    match fs::mkdirat(&parent, name, mode) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(error) => return Err(error.into()),
    }
    // O_DIRECTORY refuse aussi fichiers et FIFO ; chaque composant est ouvert
    // séparément, donc O_NOFOLLOW couvre les ancêtres comme le dernier enfant.
    Ok(fs::openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?)
}

fn permissions(directory: impl AsFd, uid: Uid, gid: Gid, mode: Mode) -> Result<()> {
    fs::fchown(&directory, Some(uid), Some(gid))?;
    fs::fchmod(directory, mode)?;
    Ok(())
}

pub(super) fn prepare(root: &Path, uid: Uid, gid: Gid) -> Result<()> {
    let root_fd = fs::open(
        root,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let public = Mode::from_raw_mode(0o755);
    let private = Mode::from_raw_mode(0o700);
    let var = directory(&root_fd, "var", public)?;
    let lib = directory(&var, "lib", public)?;
    let run = directory(&root_fd, "run", public)?;
    // Les parents des répertoires possédés par le service doivent rester sous
    // contrôle root. Le dossier temporaire des fixtures n'est pas le système.
    if root == Path::new("/") {
        for parent in [&root_fd, &var, &lib, &run] {
            let metadata = fs::fstat(parent)?;
            if metadata.st_uid != 0 || metadata.st_mode & 0o022 != 0 {
                return Err("Parent des données du service non contrôlé par root".into());
            }
        }
    }
    let data = directory(&lib, "light-dns", private)?;
    permissions(&data, uid, gid, Mode::from_raw_mode(0o750))?;
    let filters = directory(&data, "filters", private)?;
    permissions(&filters, uid, gid, private)?;
    let runtime = directory(&run, "light-dns", private)?;
    permissions(&runtime, uid, gid, private)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs as stdfs,
        os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    };

    #[test]
    fn security_service_directories_reject_links_at_every_component_and_non_directories()
    -> Result<()> {
        for component in [
            "/var",
            "/var/lib",
            "/var/lib/light-dns",
            "/var/lib/light-dns/filters",
            "/run",
            "/run/light-dns",
        ] {
            for symbolic in [true, false] {
                let fixture = super::super::tests::Fixture::new()?;
                let path = fixture.0.path(component);
                if path.exists() {
                    stdfs::remove_dir(&path)?;
                }
                stdfs::create_dir_all(path.parent().ok_or("parent absent")?)?;
                let foreign = fixture.0.path("/foreign");
                stdfs::create_dir(&foreign)?;
                stdfs::set_permissions(&foreign, stdfs::Permissions::from_mode(0o755))?;
                let before = stdfs::metadata(&foreign)?;
                if symbolic {
                    symlink(&foreign, &path)?;
                } else {
                    stdfs::write(&path, "keep")?;
                }
                let metadata = stdfs::metadata(&fixture.0.root)?;
                assert!(
                    prepare(
                        &fixture.0.root,
                        Uid::from_raw(metadata.uid()),
                        Gid::from_raw(metadata.gid())
                    )
                    .is_err(),
                    "{component}"
                );
                let after = stdfs::metadata(&foreign)?;
                assert_eq!(
                    (after.uid(), after.gid(), after.mode()),
                    (before.uid(), before.gid(), before.mode())
                );
                if !symbolic {
                    assert_eq!(stdfs::read_to_string(path)?, "keep");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn security_open_directory_remains_bound_to_its_inode_after_replacement() -> Result<()> {
        let root = super::super::tests::Fixture::new()?;
        let path = root.0.path("/opened");
        stdfs::create_dir(&path)?;
        let metadata = stdfs::metadata(&path)?;
        let parent = fs::open(
            &root.0.root,
            OFlags::RDONLY | OFlags::DIRECTORY,
            Mode::empty(),
        )?;
        let opened = directory(&parent, "opened", Mode::from_raw_mode(0o700))?;
        let foreign = root.0.path("/foreign");
        stdfs::create_dir(&foreign)?;
        stdfs::set_permissions(&foreign, stdfs::Permissions::from_mode(0o755))?;
        let before = stdfs::metadata(&foreign)?;
        let moved = root.0.path("/moved");
        stdfs::rename(&path, &moved)?;
        symlink(&foreign, &path)?;
        permissions(
            &opened,
            Uid::from_raw(metadata.uid()),
            Gid::from_raw(metadata.gid()),
            Mode::from_raw_mode(0o700),
        )?;
        let after = stdfs::metadata(&foreign)?;
        assert_eq!(
            (after.uid(), after.gid(), after.mode()),
            (before.uid(), before.gid(), before.mode())
        );
        assert_eq!(stdfs::metadata(moved)?.mode() & 0o777, 0o700);
        assert!(directory(&parent, "opened", Mode::from_raw_mode(0o700)).is_err());
        Ok(())
    }
}
