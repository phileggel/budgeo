use super::*;

#[test]
fn test_decode_reads_windows_1252() {
    assert_eq!(decode(&[0x80, b' ', 0xe9]), "€ é");
}
