//! Who the device says it is.
//!
//! These are the public test identities of the Matter project, for devices that
//! are not certified products. A controller compares the product ID with the
//! device's certificate, so each product ID needs its own.

use log::{info, warn};
use rs_matter::attest::DeviceAttestation;
use rs_matter::crypto::{CanonPkcPublicKeyRef, CanonPkcSecretKeyRef};
use rs_matter::dm::clusters::basic_info::BasicInfoConfig;
use rs_matter::dm::devices::test::{DAC_PRIVKEY, TEST_BASIC_COMM, TEST_DEV_ATT, TEST_DEV_DET};
use rs_matter::error::Error;
use rs_matter::persist::{KvBlobStoreAccess, Persist, VENDOR_KEYS_START};
use rs_matter::{BasicCommData, Matter};

/// Where the version of the firmware that ran last is saved.
pub(crate) const VERSION_KEY: u16 = VENDOR_KEYS_START + 0x13;

pub struct Identity {
    pub info: BasicInfoConfig<'static>,
    /// Tells devices apart while pairing, so it differs between the firmwares.
    /// Only the QR code has all of it. The 11-digit code has just the top four
    /// bits, which are the same here so that both firmwares share one code.
    pub discriminator: u16,
    pub attestation: &'static dyn DeviceAttestation,
    pub private_key: CanonPkcSecretKeyRef<'static>,
}

impl Identity {
    /// What Home Assistant shows about the device. Without a unique ID here,
    /// `rs-matter` makes a random one, as Matter's privacy rules ask for.
    pub fn info(self, serial_no: &'static str) -> BasicInfoConfig<'static> {
        BasicInfoConfig {
            serial_no,
            ..self.info
        }
    }

    /// What the pairing code contains. The passcode is the usual test one.
    pub fn pairing(&self) -> BasicCommData {
        BasicCommData {
            password: TEST_BASIC_COMM.password,
            discriminator: self.discriminator,
        }
    }
}

/// Tells controllers when this is not the firmware that ran last, so that they
/// don't rely on what they remember. It can have other sensors, for example.
/// Call this once Matter has loaded its settings.
pub fn note_version(matter: &Matter<'_>, kv: impl KvBlobStoreAccess) {
    match raise_if_new(matter, kv) {
        Ok(Some(number)) => info!("Other firmware than before: configuration version {number}"),
        Ok(None) => {}
        Err(error) => warn!("Can't save the version: {error:?}"),
    }
}

/// Returns the new configuration version if the firmware changed.
fn raise_if_new(matter: &Matter<'_>, kv: impl KvBlobStoreAccess) -> Result<Option<u32>, Error> {
    let version = matter.dev_det().sw_ver_str.as_bytes();
    let mut persist = Persist::new(&kv);
    if persist.load(VERSION_KEY, |last| Ok::<_, Error>(last == version))? == Some(true) {
        return Ok(None);
    }

    // First, so that a power cut in between can't lose the change. No controller
    // is connected yet, so there is nobody to notify.
    let number = matter.bump_configuration_version(&kv, &())?;
    persist.store(VERSION_KEY, |buf| {
        buf[..version.len()].copy_from_slice(version);
        Ok::<_, Error>(Some(version.len()))
    })?;
    persist.run()?;
    Ok(Some(number))
}

/// The MAC address in hex.
pub fn serial_number(mac: [u8; 6]) -> [u8; 12] {
    core::array::from_fn(|i| {
        let digit = mac[i / 2] >> (4 * (1 - i % 2)) & 0xf;
        b"0123456789ABCDEF"[usize::from(digit)]
    })
}

/// The name for the router's list of devices, such as `esp32-A1B2C3`. It ends
/// like the serial number.
pub fn hostname(mac: [u8; 6]) -> [u8; 12] {
    let mut name = *b"esp32-??????";
    name[6..].copy_from_slice(&serial_number(mac)[6..]);
    name
}

const BASE: BasicInfoConfig = BasicInfoConfig {
    vendor_name: "ha-blueprints",
    device_name: "PA001 LED",
    hw_ver_str: "ESP32-C6-DevKitC-1",
    sw_ver: version_number(),
    sw_ver_str: concat!(env!("CARGO_PKG_VERSION"), env!("VERSION_SUFFIX")),
    ..TEST_DEV_DET
};

/// The version without the commit, as a number that grows: 1.2.3 is 10203.
const fn version_number() -> u32 {
    const fn number(text: &str) -> u32 {
        match u32::from_str_radix(text, 10) {
            Ok(number) => number,
            Err(_) => panic!("not a number"),
        }
    }
    number(env!("CARGO_PKG_VERSION_MAJOR")) * 10_000
        + number(env!("CARGO_PKG_VERSION_MINOR")) * 100
        + number(env!("CARGO_PKG_VERSION_PATCH"))
}

pub const WIFI: Identity = Identity {
    info: BasicInfoConfig {
        pid: 0x8001,
        product_name: "PA001 LED over Wi-Fi",
        ..BASE
    },
    discriminator: 0xf01,
    attestation: &TEST_DEV_ATT,
    private_key: DAC_PRIVKEY,
};

pub const THREAD: Identity = Identity {
    info: BasicInfoConfig {
        pid: 0x8002,
        product_name: "PA001 LED over Thread",
        // Milliseconds between messages. Thread is slower than Wi-Fi.
        sai: Some(500),
        ..BASE
    },
    discriminator: 0xf02,
    attestation: &Product8002,
    private_key: PRIVATE_KEY_8002,
};

/// The test identity of product `0x8002`. Everything but the device's own
/// certificate and key is the same as for `0x8001`.
struct Product8002;

impl DeviceAttestation for Product8002 {
    fn cert_declaration(&self) -> &[u8] {
        TEST_DEV_ATT.cert_declaration()
    }

    fn pai(&self) -> &[u8] {
        TEST_DEV_ATT.pai()
    }

    fn dac(&self) -> &[u8] {
        CERTIFICATE_8002
    }

    fn dac_pub_key(&self) -> CanonPkcPublicKeyRef<'_> {
        PUBLIC_KEY_8002
    }

    fn dac_priv_key(&self) -> CanonPkcSecretKeyRef<'_> {
        PRIVATE_KEY_8002
    }
}

// From src/credentials/examples/ExampleDACs.cpp in project-chip/connectedhomeip.
// The key is published there for testing, so it is not a secret.

#[rustfmt::skip]
const CERTIFICATE_8002: &[u8] = &[
    0x30, 0x82, 0x01, 0xe8, 0x30, 0x82, 0x01, 0x8e, 0xa0, 0x03, 0x02, 0x01,
    0x02, 0x02, 0x08, 0x52, 0x72, 0x4d, 0x21, 0xe2, 0xc1, 0x74, 0xaf, 0x30,
    0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02, 0x30,
    0x3d, 0x31, 0x25, 0x30, 0x23, 0x06, 0x03, 0x55, 0x04, 0x03, 0x0c, 0x1c,
    0x4d, 0x61, 0x74, 0x74, 0x65, 0x72, 0x20, 0x44, 0x65, 0x76, 0x20, 0x50,
    0x41, 0x49, 0x20, 0x30, 0x78, 0x46, 0x46, 0x46, 0x31, 0x20, 0x6e, 0x6f,
    0x20, 0x50, 0x49, 0x44, 0x31, 0x14, 0x30, 0x12, 0x06, 0x0a, 0x2b, 0x06,
    0x01, 0x04, 0x01, 0x82, 0xa2, 0x7c, 0x02, 0x01, 0x0c, 0x04, 0x46, 0x46,
    0x46, 0x31, 0x30, 0x20, 0x17, 0x0d, 0x32, 0x32, 0x30, 0x32, 0x30, 0x35,
    0x30, 0x30, 0x30, 0x30, 0x30, 0x30, 0x5a, 0x18, 0x0f, 0x39, 0x39, 0x39,
    0x39, 0x31, 0x32, 0x33, 0x31, 0x32, 0x33, 0x35, 0x39, 0x35, 0x39, 0x5a,
    0x30, 0x53, 0x31, 0x25, 0x30, 0x23, 0x06, 0x03, 0x55, 0x04, 0x03, 0x0c,
    0x1c, 0x4d, 0x61, 0x74, 0x74, 0x65, 0x72, 0x20, 0x44, 0x65, 0x76, 0x20,
    0x44, 0x41, 0x43, 0x20, 0x30, 0x78, 0x46, 0x46, 0x46, 0x31, 0x2f, 0x30,
    0x78, 0x38, 0x30, 0x30, 0x32, 0x31, 0x14, 0x30, 0x12, 0x06, 0x0a, 0x2b,
    0x06, 0x01, 0x04, 0x01, 0x82, 0xa2, 0x7c, 0x02, 0x01, 0x0c, 0x04, 0x46,
    0x46, 0x46, 0x31, 0x31, 0x14, 0x30, 0x12, 0x06, 0x0a, 0x2b, 0x06, 0x01,
    0x04, 0x01, 0x82, 0xa2, 0x7c, 0x02, 0x02, 0x0c, 0x04, 0x38, 0x30, 0x30,
    0x32, 0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d,
    0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07,
    0x03, 0x42, 0x00, 0x04, 0xda, 0x93, 0xf1, 0x67, 0x36, 0x25, 0x67, 0x50,
    0xd9, 0x03, 0xb0, 0x34, 0xba, 0x45, 0x88, 0xab, 0xaf, 0x58, 0x95, 0x4f,
    0x77, 0xaa, 0x9f, 0xd9, 0x98, 0x9d, 0xfd, 0x40, 0x0d, 0x7a, 0xb3, 0xfd,
    0xc9, 0x75, 0x3b, 0x3b, 0x92, 0x1b, 0x29, 0x4c, 0x95, 0x0f, 0xd9, 0xd2,
    0x80, 0xd1, 0x4c, 0x43, 0x86, 0x2f, 0x16, 0xdc, 0x85, 0x4b, 0x00, 0xed,
    0x39, 0xe7, 0x50, 0xba, 0xbf, 0x1d, 0xc4, 0xca, 0xa3, 0x60, 0x30, 0x5e,
    0x30, 0x0c, 0x06, 0x03, 0x55, 0x1d, 0x13, 0x01, 0x01, 0xff, 0x04, 0x02,
    0x30, 0x00, 0x30, 0x0e, 0x06, 0x03, 0x55, 0x1d, 0x0f, 0x01, 0x01, 0xff,
    0x04, 0x04, 0x03, 0x02, 0x07, 0x80, 0x30, 0x1d, 0x06, 0x03, 0x55, 0x1d,
    0x0e, 0x04, 0x16, 0x04, 0x14, 0xef, 0x06, 0x56, 0x11, 0x9c, 0x1c, 0x91,
    0xa7, 0x9a, 0x94, 0xe6, 0xdc, 0xf3, 0x79, 0x79, 0xdb, 0xd0, 0x7f, 0xf8,
    0xa3, 0x30, 0x1f, 0x06, 0x03, 0x55, 0x1d, 0x23, 0x04, 0x18, 0x30, 0x16,
    0x80, 0x14, 0x63, 0x54, 0x0e, 0x47, 0xf6, 0x4b, 0x1c, 0x38, 0xd1, 0x38,
    0x84, 0xa4, 0x62, 0xd1, 0x6c, 0x19, 0x5d, 0x8f, 0xfb, 0x3c, 0x30, 0x0a,
    0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02, 0x03, 0x48,
    0x00, 0x30, 0x45, 0x02, 0x20, 0x46, 0x86, 0x81, 0x07, 0x33, 0xbf, 0x0d,
    0xc8, 0xff, 0x4c, 0xb5, 0x14, 0x5a, 0x6b, 0xfa, 0x1a, 0xec, 0xff, 0xa8,
    0xb6, 0xda, 0xb6, 0xc3, 0x51, 0xaa, 0xee, 0xcd, 0xaf, 0xb8, 0xbe, 0x95,
    0x7d, 0x02, 0x21, 0x00, 0xe8, 0xc2, 0x8d, 0x6b, 0xfc, 0xc8, 0x7a, 0x7d,
    0x54, 0x2e, 0xad, 0x6e, 0xda, 0xca, 0x14, 0x8d, 0x5f, 0xa5, 0x06, 0x1e,
    0x51, 0x7c, 0xbe, 0x4f, 0x24, 0xa7, 0x20, 0xe1, 0xc0, 0x59, 0xde, 0x1a,
];

#[rustfmt::skip]
const PUBLIC_KEY_8002: CanonPkcPublicKeyRef = CanonPkcPublicKeyRef::new(&[
    0x04, 0xda, 0x93, 0xf1, 0x67, 0x36, 0x25, 0x67, 0x50, 0xd9, 0x03, 0xb0,
    0x34, 0xba, 0x45, 0x88, 0xab, 0xaf, 0x58, 0x95, 0x4f, 0x77, 0xaa, 0x9f,
    0xd9, 0x98, 0x9d, 0xfd, 0x40, 0x0d, 0x7a, 0xb3, 0xfd, 0xc9, 0x75, 0x3b,
    0x3b, 0x92, 0x1b, 0x29, 0x4c, 0x95, 0x0f, 0xd9, 0xd2, 0x80, 0xd1, 0x4c,
    0x43, 0x86, 0x2f, 0x16, 0xdc, 0x85, 0x4b, 0x00, 0xed, 0x39, 0xe7, 0x50,
    0xba, 0xbf, 0x1d, 0xc4, 0xca,
]);

#[rustfmt::skip]
const PRIVATE_KEY_8002: CanonPkcSecretKeyRef = CanonPkcSecretKeyRef::new(&[
    0xda, 0xf2, 0x1a, 0x7e, 0xa4, 0x7a, 0x70, 0x48, 0x02, 0xa7, 0xe6, 0x6c,
    0x50, 0xeb, 0x10, 0xba, 0xc3, 0xbd, 0xd1, 0x68, 0x80, 0x39, 0x80, 0x66,
    0xff, 0xda, 0xd7, 0xf5, 0x20, 0x98, 0xb6, 0x85,
]);

#[cfg(test)]
mod tests {
    use super::*;
    use rs_matter::crypto::{
        CanonPkcPublicKey, Crypto, PublicKey as _, SigningSecretKey as _, WeakTestOnlyRand,
        default_crypto,
    };
    use rs_matter::persist::MemKvBlobStore;
    use rs_matter::utils::init::InitMaybeUninit;

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|part| part == needle)
    }

    #[test]
    fn certificates_match_the_product_and_key() {
        for identity in [WIFI, THREAD] {
            let pid = identity.info.pid;
            let certificate = identity.attestation.dac();
            let public_key = identity.attestation.dac_pub_key();

            // The name in the certificate ends in the product ID, in hex.
            let name = format!("Matter Dev DAC 0xFFF1/0x{pid:04X}");
            assert!(contains(certificate, name.as_bytes()), "{pid:#x}: name");
            assert!(contains(certificate, public_key.access()), "{pid:#x}: key");

            let crypto = default_crypto(WeakTestOnlyRand::new_default(), identity.private_key);
            let mut derived = CanonPkcPublicKey::new();
            crypto
                .secret_key(identity.private_key)
                .unwrap()
                .pub_key()
                .unwrap()
                .write_canon(&mut derived)
                .unwrap();
            assert_eq!(derived.access(), public_key.access(), "{pid:#x}: pair");
        }
    }

    #[test]
    fn the_declaration_covers_the_products() {
        // Product IDs are stored as a list of 16-bit little-endian numbers.
        for identity in [WIFI, THREAD] {
            let [low, high] = identity.info.pid.to_le_bytes();
            let declaration = identity.attestation.cert_declaration();
            assert!(contains(declaration, &[0x05, low, high]));
        }
    }

    #[test]
    fn the_mac_address_makes_the_serial_number_and_hostname() {
        let mac = [0x02, 0x00, 0x5e, 0xa1, 0x0b, 0xcf];
        assert_eq!(&serial_number(mac), b"02005EA10BCF");
        assert_eq!(&hostname(mac), b"esp32-A10BCF");
        // Only what a hostname may contain, for every digit.
        for byte in 0..=255 {
            let name = hostname([byte; 6]);
            assert!(name.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'-'));
        }
    }

    #[test]
    fn the_version_fits_and_matches_its_number() {
        let info = WIFI.info("0123456789AB");
        assert_eq!(info.serial_no, "0123456789AB");
        assert!(info.sw_ver_str.len() <= 64);
        assert_eq!(
            info.sw_ver_str.ends_with("+diag"),
            cfg!(feature = "diagnostics")
        );

        let version = info.sw_ver_str.split('+').next().unwrap();
        let number = version
            .split('.')
            .fold(0, |sum, part| sum * 100 + part.parse::<u32>().unwrap());
        assert_eq!(info.sw_ver, number);
    }

    #[test]
    fn other_firmware_raises_the_configuration_version() {
        let store = MemKvBlobStore::new();
        // Starts the device and returns what controllers see.
        let start = |sw_ver_str| {
            let info = Box::leak(Box::new(BasicInfoConfig {
                sw_ver_str,
                ..WIFI.info
            }));
            let matter: &Matter = Box::leak(Box::new_uninit()).init_with(Matter::init(
                info,
                WIFI.pairing().into(),
                &TEST_DEV_ATT,
                0,
            ));
            let kv = matter.kv(store.clone());
            matter.startup(&kv).unwrap();
            note_version(matter, &kv);
            matter.with_state(|state| state.basic_info_settings.configuration_version)
        };

        let first = start("0.1.0+ba528b8");
        for (version, raised) in [
            ("0.1.0+ba528b8", 0),
            ("0.1.0+ba528b8+diag", 1),
            ("0.1.0+ba528b8+diag", 1),
            ("0.1.0+ba528b8", 2),
            ("0.1.0+ba528b8", 2),
            ("0.2.0+1234567", 3),
        ] {
            assert_eq!(start(version), first + raised, "{version}");
        }
    }

    #[test]
    fn the_firmwares_can_be_told_apart() {
        assert_ne!(WIFI.info.pid, THREAD.info.pid);
        assert_ne!(WIFI.info.product_name, THREAD.info.product_name);
        assert_ne!(WIFI.discriminator, THREAD.discriminator);
    }
}
