//! Decodes the base64-carried binary assets (fonts + logo PNGs) into
//! OUT_DIR so the repository itself stays plain UTF-8 text.
//! Source files live beside the asset they encode: `<asset>.b64`.

use std::{env, fs, path::PathBuf};

const ASSETS: [&str; 8] = [
    "assets/fonts/Geist-Regular.ttf",
    "assets/fonts/Geist-SemiBold.ttf",
    "assets/fonts/Geist-Variable.woff2",
    "assets/fonts/GeistMono-Variable.woff2",
    "assets/fonts/InstrumentSerif-Italic.ttf",
    "assets/fonts/InstrumentSerif-Regular.ttf",
    "assets/crewdiary-logo-1024.png",
    "assets/crewdiary-logo-512.png",
];

fn value(byte: u8) -> u32 {
    match byte {
        b'A'..=b'Z' => u32::from(byte - b'A'),
        b'a'..=b'z' => u32::from(byte - b'a' + 26),
        b'0'..=b'9' => u32::from(byte - b'0' + 52),
        b'+' => 62,
        b'/' => 63,
        _ => 0,
    }
}

fn decode(text: &str) -> Vec<u8> {
    let bytes: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let padding = chunk.iter().filter(|&&c| c == b'=').count();
        let mut acc: u32 = 0;
        for &c in chunk {
            acc = (acc << 6) | value(c);
        }
        out.push((acc >> 16) as u8);
        if padding < 2 {
            out.push((acc >> 8) as u8);
        }
        if padding < 1 {
            out.push(acc as u8);
        }
    }
    out
}

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let out_root = PathBuf::from(env::var("OUT_DIR").expect("out dir")).join("assets");
    for rel in ASSETS {
        let input = root.join(format!("{rel}.b64"));
        println!("cargo:rerun-if-changed={}", input.display());
        let encoded = fs::read_to_string(&input).expect("read .b64 asset");
        let dest = out_root.join(rel);
        fs::create_dir_all(dest.parent().expect("asset parent")).expect("create asset dir");
        fs::write(&dest, decode(&encoded)).expect("write decoded asset");
    }
}
