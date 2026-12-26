//! Links the app without the C runtime's startup code (its entry point is `start`; the linker takes only the few
//! routines the code calls, such as memcpy, from the static runtime) and with its resources, written here as a .res
//! file so no resource compiler is needed: the manifest, the icon (the macOS app's own PNGs) and the version.

use std::{env, fs, path::PathBuf};

const ICONS: &str = "../App/Resources/Assets.xcassets/AppIcon.appiconset";

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("writer.res");
    let mut res = vec![0, 0, 0, 0, 32, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0];
    res.resize(32, 0);
    let mut group = vec![0, 0, 1, 0, 4, 0];
    for (n, (file, px)) in
        [("mac-16@1x", 16), ("mac-32@1x", 32), ("mac-32@2x", 64), ("mac-128@1x", 128)].iter().enumerate()
    {
        let path = format!("{ICONS}/{file}.png");
        println!("cargo:rerun-if-changed={path}");
        let png = fs::read(&path).unwrap();
        group.extend([*px as u8, *px as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((png.len() as u32).to_le_bytes());
        group.extend((n as u16 + 1).to_le_bytes());
        resource(&mut res, 3, n as u16 + 1, &png);
    }
    resource(&mut res, 14, 1, &group);
    resource(&mut res, 16, 1, &version());
    println!("cargo:rerun-if-changed=writer.manifest");
    let manifest = fs::read_to_string("writer.manifest").unwrap();
    // The manifest names the version as well: a release that changes only Cargo.toml stops here.
    let named = format!("name=\"Slyy.Writer\" version=\"{}.0\"", env::var("CARGO_PKG_VERSION").unwrap());
    assert!(manifest.contains(&named), "writer.manifest should say {named}");
    resource(&mut res, 24, 1, manifest.as_bytes());
    fs::write(&out, res).unwrap();
    // /Brepro: no link time in the file, so the same source builds the same bytes. /DEPENDENTLOADFLAG: the DLLs
    // Writer imports come from System32 only, never from the folder it was started in (such as Downloads).
    let link = ["/ENTRY:start", "/Brepro", "/DEPENDENTLOADFLAG:0x800", "libvcruntime.lib", "libcmt.lib"];
    for arg in link.into_iter().chain([out.to_str().unwrap()]) {
        println!("cargo:rustc-link-arg-bins={arg}");
    }
    // Unoptimised builds keep alloc code that names strlen; release builds drop it and need no C library.
    if env::var("PROFILE").as_deref() == Ok("debug") {
        println!("cargo:rustc-link-arg-bins=libucrt.lib");
    }
}

/// A resource with a numeric type and id, US English.
fn resource(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    let words = [data.len() as u32, 32, 0xFFFF | (kind as u32) << 16, 0xFFFF | (id as u32) << 16, 0, 0x0409_1030, 0, 0];
    res.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    res.extend(data);
    pad(res);
}

fn pad(v: &mut Vec<u8>) {
    v.resize(v.len().next_multiple_of(4), 0);
}

/// VS_VERSIONINFO: the numbers (Cargo.toml's version), and the names Explorer and Task Manager show.
fn version() -> Vec<u8> {
    let part = |name: &str| env::var(name).unwrap().parse::<u32>().unwrap();
    let [major, minor, patch] =
        ["CARGO_PKG_VERSION_MAJOR", "CARGO_PKG_VERSION_MINOR", "CARGO_PKG_VERSION_PATCH"].map(part);
    let fixed =
        [0xFEEF04BD, 0x10000, major << 16 | minor, patch << 16, major << 16 | minor, patch << 16, 0x3F, 0, 0x40004, 1];
    let fixed: Vec<u8> = fixed.iter().chain(&[0, 0, 0]).flat_map(|w: &u32| w.to_le_bytes()).collect();
    let text = |s: &str| s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    let number = format!("{major}.{minor}.{patch}");
    let strings = [
        ("CompanyName", "wapsol GmbH"),
        ("FileDescription", "Slyy Writer"),
        ("FileVersion", &number),
        ("LegalCopyright", "Copyright (c) 2026 wapsol GmbH, MIT License"),
        ("OriginalFilename", "Writer.exe"),
        ("ProductName", "Slyy Writer"),
        ("ProductVersion", &number),
    ];
    let strings: Vec<Vec<u8>> = strings.iter().map(|(k, v)| node(k, true, &text(v), &[])).collect();
    let table = node("StringFileInfo", true, &[], &[node("040904B0", true, &[], &strings)]);
    let var = node("VarFileInfo", true, &[], &[node("Translation", false, &[0x09, 0x04, 0xB0, 0x04], &[])]);
    node("VS_VERSION_INFO", false, &fixed, &[table, var])
}

/// One version block: length, value length (characters for text), type, key, value, children; 4-byte aligned.
fn node(key: &str, text: bool, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0; 6];
    v.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    pad(&mut v);
    v.extend(value);
    for child in children {
        pad(&mut v);
        v.extend(child);
    }
    let value_len = if text { value.len() / 2 } else { value.len() };
    for (at, n) in [(0, v.len()), (2, value_len), (4, text as usize)] {
        v[at..at + 2].copy_from_slice(&(n as u16).to_le_bytes());
    }
    v
}
