//! Ainsoft Compiler: check AE, build `game.pack`, and package it into
//! a template APK on the phone. Signing is the next stage.

use ainsoft_core::Scene;

pub fn compile(scene: &Scene) -> Result<Vec<u8>, String> {
    let mut source = scene.script.clone();
    for node in scene.nodes() {
        if !node.script.trim().is_empty() {
            source.push('\n');
            source.push_str(&node.script);
        }
    }
    ainsoft_script::parse(&source).map_err(|e| e.to_string())?;
    ainsoft_core::pack::pack(scene)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

struct Entry {
    name: Vec<u8>,
    method: u16,
    crc: u32,
    compressed: Vec<u8>,
    size: u32,
}

fn read_entries(template: &[u8]) -> Result<Vec<Entry>, String> {
    let eocd = template
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or("template is not an APK")?;
    let count = u16::from_le_bytes([template[eocd + 10], template[eocd + 11]]) as usize;
    let mut at = u32::from_le_bytes(template[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    let mut entries = Vec::new();
    for _ in 0..count {
        if template.get(at..at + 4) != Some(b"PK\x01\x02") {
            return Err("template APK is damaged".into());
        }
        let method = u16::from_le_bytes([template[at + 10], template[at + 11]]);
        let crc = u32::from_le_bytes(template[at + 16..at + 20].try_into().unwrap());
        let csize = u32::from_le_bytes(template[at + 20..at + 24].try_into().unwrap()) as usize;
        let size = u32::from_le_bytes(template[at + 24..at + 28].try_into().unwrap());
        let nlen = u16::from_le_bytes([template[at + 28], template[at + 29]]) as usize;
        let elen = u16::from_le_bytes([template[at + 30], template[at + 31]]) as usize;
        let clen = u16::from_le_bytes([template[at + 32], template[at + 33]]) as usize;
        let local = u32::from_le_bytes(template[at + 42..at + 46].try_into().unwrap()) as usize;
        let name = template[at + 46..at + 46 + nlen].to_vec();
        let lnlen = u16::from_le_bytes([template[local + 26], template[local + 27]]) as usize;
        let lelen = u16::from_le_bytes([template[local + 28], template[local + 29]]) as usize;
        let start = local + 30 + lnlen + lelen;
        let compressed = template
            .get(start..start + csize)
            .ok_or("template APK is damaged")?
            .to_vec();
        entries.push(Entry {
            name,
            method,
            crc,
            compressed,
            size,
        });
        at += 46 + nlen + elen + clen;
    }
    Ok(entries)
}

fn write_entries(entries: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        let offset = out.len() as u32;
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&entry.method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&entry.crc.to_le_bytes());
        out.extend_from_slice(&(entry.compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&entry.size.to_le_bytes());
        out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        // zipalign: stored data starts on a 4-byte boundary.
        let data_at = out.len() + 2 + entry.name.len();
        let pad = if entry.method == 0 {
            (4 - data_at % 4) % 4
        } else {
            0
        };
        out.extend_from_slice(&(pad as u16).to_le_bytes());
        out.extend_from_slice(&entry.name);
        out.resize(out.len() + pad, 0);
        out.extend_from_slice(&entry.compressed);

        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&entry.method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&entry.crc.to_le_bytes());
        central.extend_from_slice(&(entry.compressed.len() as u32).to_le_bytes());
        central.extend_from_slice(&entry.size.to_le_bytes());
        central.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(&entry.name);
    }
    let central_at = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Unsigned APK bytes: template with `assets/game.pack` replaced.
/// Old signature entries are dropped; signing adds fresh ones.
pub fn package(template: &[u8], pack: &[u8]) -> Result<Vec<u8>, String> {
    let mut entries: Vec<Entry> = read_entries(template)?
        .into_iter()
        .filter(|e| e.name != b"assets/game.pack" && !e.name.starts_with(b"META-INF/"))
        .collect();
    entries.push(Entry {
        name: b"assets/game.pack".to_vec(),
        method: 0,
        crc: crc32(pack),
        compressed: pack.to_vec(),
        size: pack.len() as u32,
    });
    Ok(write_entries(&entries))
}

/// APK v2 content digest: chunked SHA-256 over entries, central
/// directory, and EOCD with its directory offset pointing at the
/// signing block start.
pub fn content_digest(apk: &[u8]) -> Result<[u8; 32], String> {
    use sha2::{Digest, Sha256};
    let eocd = apk
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or("not an APK")?;
    let cd_at = u32::from_le_bytes(apk[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    let mut eocd_bytes = apk[eocd..].to_vec();
    // Directory offset becomes signing-block start (= cd_at here,
    // before the block is inserted).
    eocd_bytes[16..20].copy_from_slice(&(cd_at as u32).to_le_bytes());
    let mut chunks: Vec<[u8; 32]> = Vec::new();
    for part in [&apk[..cd_at], &apk[cd_at..eocd], &eocd_bytes[..]] {
        for chunk in part.chunks(1024 * 1024) {
            let mut h = Sha256::new();
            h.update([0xa5]);
            h.update((chunk.len() as u32).to_le_bytes());
            h.update(chunk);
            chunks.push(h.finalize().into());
        }
    }
    let mut top = Sha256::new();
    top.update([0x5a]);
    top.update((chunks.len() as u32).to_le_bytes());
    for chunk in chunks {
        top.update(chunk);
    }
    Ok(top.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_checks_ae_first() {
        let mut scene = Scene::starter();
        scene.script = "on start:\n    if 1:\n        say hi\n".into();
        assert!(compile(&scene).is_err());
        scene.script = "on start:\n    say hi\n".into();
        assert!(compile(&scene).is_ok());
    }

    #[test]
    fn stored_entries_are_aligned_and_digest_changes() {
        let template = write_entries(&[Entry {
            name: b"a.txt".to_vec(),
            method: 0,
            crc: crc32(b"hi"),
            compressed: b"hi".to_vec(),
            size: 2,
        }]);
        let data_at = 30 + 5;
        let pad = u16::from_le_bytes([template[28], template[29]]) as usize;
        assert_eq!((data_at + pad) % 4, 0);
        let one = content_digest(&template).unwrap();
        let two = content_digest(&package(&template, b"x").unwrap()).unwrap();
        assert_ne!(one, two);
    }

    #[test]
    fn package_replaces_pack_and_drops_signature() {
        let template = write_entries(&[
            Entry {
                name: b"AndroidManifest.xml".to_vec(),
                method: 0,
                crc: crc32(b"m"),
                compressed: b"m".to_vec(),
                size: 1,
            },
            Entry {
                name: b"META-INF/CERT.SF".to_vec(),
                method: 0,
                crc: crc32(b"s"),
                compressed: b"s".to_vec(),
                size: 1,
            },
            Entry {
                name: b"assets/game.pack".to_vec(),
                method: 0,
                crc: crc32(b"old"),
                compressed: b"old".to_vec(),
                size: 3,
            },
        ]);
        let apk = package(&template, b"new-pack").expect("package");
        let entries = read_entries(&apk).expect("read back");
        assert_eq!(entries.len(), 2);
        let pack = entries
            .iter()
            .find(|e| e.name == b"assets/game.pack")
            .unwrap();
        assert_eq!(pack.compressed, b"new-pack");
        assert_eq!(pack.crc, crc32(b"new-pack"));
    }
}
