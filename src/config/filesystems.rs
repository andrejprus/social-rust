use laravel::config;
use laravel::config::filesystems::{Filesystems, LocalDisk};

use crate::models::{AVATAR_DISK, AVATAR_PATH};

#[config::section]
fn filesystems() -> Filesystems {
    let mut filesystems = Filesystems::default();

    filesystems.add_disk(
        AVATAR_DISK,
        LocalDisk::new("storage/app/avatars").mount(AVATAR_PATH).public(),
    );

    filesystems
}
