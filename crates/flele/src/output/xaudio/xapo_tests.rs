use std::mem::{offset_of, size_of};

use windows_core::{GUID, Interface};

use super::{
    IXAPO, IXAPOParameters, XAPO_LOCKFORPROCESS_PARAMETERS as Lock,
    XAPO_PROCESS_BUFFER_PARAMETERS as Buffer, XAPO_REGISTRATION_PROPERTIES as Registration,
};

#[test]
fn registration_properties_match_the_sdk_layout() {
    assert_eq!(size_of::<Registration>(), 1068);
    let offsets = [
        offset_of!(Registration, clsid),
        offset_of!(Registration, FriendlyName),
        offset_of!(Registration, CopyrightInfo),
        offset_of!(Registration, MajorVersion),
        offset_of!(Registration, MinorVersion),
        offset_of!(Registration, Flags),
        offset_of!(Registration, MinInputBufferCount),
        offset_of!(Registration, MaxInputBufferCount),
        offset_of!(Registration, MinOutputBufferCount),
        offset_of!(Registration, MaxOutputBufferCount),
    ];
    assert_eq!(
        offsets,
        [0, 16, 528, 1040, 1044, 1048, 1052, 1056, 1060, 1064]
    );
}

#[test]
fn lock_for_process_parameters_match_the_sdk_layout() {
    assert_eq!(size_of::<Lock>(), 12);
    assert_eq!(
        [offset_of!(Lock, pFormat), offset_of!(Lock, MaxFrameCount)],
        [0, 8]
    );
}

#[test]
fn process_buffer_parameters_match_the_sdk_layout() {
    assert_eq!(size_of::<Buffer>(), 16);
    let offsets = [
        offset_of!(Buffer, pBuffer),
        offset_of!(Buffer, BufferFlags),
        offset_of!(Buffer, ValidFrameCount),
    ];
    assert_eq!(offsets, [0, 8, 12]);
}

#[test]
fn interface_ids_match_the_sdk() {
    assert_eq!(
        IXAPO::IID,
        GUID::from_u128(0xA410B984_9839_4819_A0BE_2856AE6B3ADB)
    );
    assert_eq!(
        IXAPOParameters::IID,
        GUID::from_u128(0x26D95C66_80F2_499A_AD54_5AE7F01C6D98)
    );
}
