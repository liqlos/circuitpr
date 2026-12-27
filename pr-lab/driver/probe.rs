use embedded_sdmmc::{Block, BlockDevice, BlockIdx, Mode, VolumeIdx, VolumeManager};

mod utils;

fn free_count(disk: &utils::RamDisk<Vec<u8>>) -> u32 {
    let mut block = [Block::new()];
    disk.read(&mut block, BlockIdx(264192 + 1)).unwrap();
    u32::from_le_bytes(block[0].contents[488..492].try_into().unwrap())
}

fn fat_free_clusters(disk: &utils::RamDisk<Vec<u8>>) -> u32 {
    let mut boot = [Block::new()];
    disk.read(&mut boot, BlockIdx(264192)).unwrap();
    let b = &boot[0].contents;
    let total = u32::from_le_bytes(b[32..36].try_into().unwrap());
    let reserved = u32::from(u16::from_le_bytes(b[14..16].try_into().unwrap()));
    let fat_size = u32::from_le_bytes(b[36..40].try_into().unwrap());
    let clusters = (total - reserved - u32::from(b[16]) * fat_size) / u32::from(b[13]);
    let count = ((clusters + 2) * 4).div_ceil(Block::LEN as u32);
    let mut fat = vec![Block::new(); count as usize];
    disk.read(&mut fat, BlockIdx(264192 + reserved)).unwrap();
    (2..clusters + 2)
        .filter(|cluster| {
            let offset = *cluster as usize * 4;
            let block = &fat[offset / Block::LEN];
            let entry = u32::from_le_bytes(
                block.contents[offset % Block::LEN..offset % Block::LEN + 4]
                    .try_into()
                    .unwrap(),
            );
            entry & 0x0fff_ffff == 0
        })
        .count() as u32
}

#[test]
fn allocation_delete_and_truncate() {
    let disk = utils::make_block_device(utils::DISK_SOURCE).unwrap();
    let manager: VolumeManager<utils::RamDisk<Vec<u8>>, utils::TestTimeSource, 4, 2, 2> =
        VolumeManager::new_with_limits(disk, utils::make_time_source(), 0xAA00_0000);
    let count = || manager.device(|disk| (free_count(disk), fat_free_clusters(disk)));
    let initial = count();
    let volume = manager.open_raw_volume(VolumeIdx(1)).unwrap();
    let root = manager.open_root_dir(volume).unwrap();
    let file = manager
        .open_file_in_dir(root, "PROBE.DAT", Mode::ReadWriteCreateOrTruncate)
        .unwrap();
    manager.write(file, &[0x5a; 8192]).unwrap();
    manager.close_file(file).unwrap();
    manager.close_dir(root).unwrap();
    manager.close_volume(volume).unwrap();
    let allocated = count();
    let volume = manager.open_raw_volume(VolumeIdx(1)).unwrap();
    let root = manager.open_root_dir(volume).unwrap();
    manager.delete_entry_in_dir(root, "PROBE.DAT").unwrap();
    manager.close_dir(root).unwrap();
    manager.close_volume(volume).unwrap();
    let deleted = count();
    let volume = manager.open_raw_volume(VolumeIdx(1)).unwrap();
    let root = manager.open_root_dir(volume).unwrap();
    let file = manager
        .open_file_in_dir(root, "PROBE.DAT", Mode::ReadWriteCreateOrTruncate)
        .unwrap();
    manager.write(file, &[0x5a; 8192]).unwrap();
    manager.close_file(file).unwrap();
    manager.close_dir(root).unwrap();
    manager.close_volume(volume).unwrap();
    let before_truncate = count();
    let volume = manager.open_raw_volume(VolumeIdx(1)).unwrap();
    let root = manager.open_root_dir(volume).unwrap();
    let file = manager
        .open_file_in_dir(root, "PROBE.DAT", Mode::ReadWriteTruncate)
        .unwrap();
    manager.close_file(file).unwrap();
    manager.close_dir(root).unwrap();
    manager.close_volume(volume).unwrap();
    let truncated = count();
    println!(
        "fs={} {} {} {} {} fat={} {} {} {} {}",
        initial.0,
        allocated.0,
        deleted.0,
        before_truncate.0,
        truncated.0,
        initial.1,
        allocated.1,
        deleted.1,
        before_truncate.1,
        truncated.1
    );
    assert_eq!((deleted.0, truncated.0), (initial.0, before_truncate.0 + 1));
    assert_eq!((deleted.1, truncated.1), (initial.1, before_truncate.1 + 1));
    assert_eq!(initial.0, initial.1);
    assert_eq!(allocated.0, allocated.1);
    assert_eq!(deleted.0, deleted.1);
    assert_eq!(before_truncate.0, before_truncate.1);
    assert_eq!(truncated.0, truncated.1);
}
