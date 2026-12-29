use laravel::config;
use laravel::config::filesystems::{Filesystems, LocalDisk};

use crate::models::{AVATAR_DISK, MEDIA_DISK};

#[config::section]
fn filesystems() -> Filesystems {
    let mut filesystems = Filesystems::default();

    // Not public: every photo is served by a handler that checks who may see it.
    filesystems.add_disk(AVATAR_DISK, LocalDisk::new("storage/app/avatars"));
    filesystems.add_disk(MEDIA_DISK, LocalDisk::new("storage/app/media"));

    filesystems
}
