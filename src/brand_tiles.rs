pub(crate) fn brand_tiles(development: bool) -> [(f32, f32, [u8; 3]); 6] {
    let (top, mid, bot) = if development {
        ([0xf5, 0xc5, 0x42], [0xc9, 0xa2, 0x3b], [0x95, 0x7a, 0x31])
    } else {
        ([0x6b, 0x8f, 0xff], [0x5e, 0x78, 0xd4], [0x44, 0x58, 0x9b])
    };
    let cursor = [0xe6, 0xe6, 0xe6];

    [
        (2.0_f32, 2.5_f32, top),
        (9.25_f32, 2.5_f32, top),
        (16.5_f32, 2.5_f32, top),
        (9.25_f32, 9.25_f32, mid),
        (9.25_f32, 16.0_f32, bot),
        (16.5_f32, 16.0_f32, cursor),
    ]
}
