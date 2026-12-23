//! Where pairing and the light's state are saved in flash.

use embassy_embedded_hal::adapter::BlockingAsync;
use esp_bootloader_esp_idf::partitions::{
    DataPartitionSubType, PARTITION_TABLE_MAX_LEN, PartitionType, read_partition_table,
};
use esp_hal::Blocking;
use esp_hal::flash::Flash;
use rs_matter::persist::KvBlobStore;
use rs_matter_embassy::persist::SeqMapKvBlobStore;

/// Opens the `matter_kv` partition of partitions.csv.
pub fn open<'a>(flash: &'a mut Flash<'static, Blocking>) -> impl KvBlobStore + 'a {
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let table = read_partition_table(flash, &mut buffer).expect("no partition table");
    let partition = table
        .find_partition(PartitionType::Data(DataPartitionSubType::Nvs))
        .expect("unreadable partition table")
        .expect("no partition for Matter data");
    let size = partition.len();
    let region = partition.as_flash_region(flash).expect("not in flash");
    SeqMapKvBlobStore::new(BlockingAsync::new(region), 0..size)
}
