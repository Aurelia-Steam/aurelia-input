use super::super::*;

#[test]
fn hid_id_reads_vendor_and_product() {
    let uevent = "DRIVER=hid-steam\nHID_ID=0003:000028DE:00001304\nHID_NAME=Valve Software Steam Controller Puck\n";
    assert_eq!(hid_id(uevent), Some((0x28de, 0x1304)));
    assert_eq!(hid_id("HID_NAME=x\n"), None);
    assert_eq!(hid_id("HID_ID=0003:zz:1\n"), None);
}
