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
    // The name matters: the default table has a partition of the same type in
    // the same place, but a much smaller one.
    let partition = table
        .iter()
        .find(|partition| {
            partition.partition_type() == PartitionType::Data(DataPartitionSubType::Nvs)
                && partition.label_as_str() == "matter_kv"
        })
        .expect("no matter_kv partition, flash the board with partitions.csv");
    let size = partition.len();
    let region = partition.as_flash_region(flash).expect("not in flash");
    let store = SeqMapKvBlobStore::new(BlockingAsync::new(region), 0..size);
    #[cfg(feature = "diagnostics")]
    let store = crate::health::CountWrites(store);
    store
}
