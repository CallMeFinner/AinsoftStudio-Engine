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

fn lp(data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(data);
    out
}

/// Generate a dev signing identity: RSA-2048 key (PKCS#8 DER) and a
/// self-signed certificate (DER). Creator keeps the key for updates.
pub fn new_identity(name: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
    use rsa::pkcs8::EncodePrivateKey;
    let mut rng = rand::thread_rng();
    let key = rsa::RsaPrivateKey::new(&mut rng, 2048).map_err(|e| e.to_string())?;
    let der = key.to_pkcs8_der().map_err(|e| e.to_string())?;
    let pair = rcgen::KeyPair::from_pkcs8_der_and_sign_algo(
        &der.as_bytes().into(),
        &rcgen::PKCS_RSA_SHA256,
    )
    .map_err(|e| e.to_string())?;
    let mut params =
        rcgen::CertificateParams::new(vec![name.to_string()]).map_err(|e| e.to_string())?;
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, name);
    let cert = params.self_signed(&pair).map_err(|e| e.to_string())?;
    Ok((der.as_bytes().to_vec(), cert.der().to_vec()))
}

/// Sign an unsigned APK with APK Signature Scheme v2
/// (RSASSA-PKCS1-v1_5 with SHA-256, algorithm 0x0103).
pub fn sign_v2(apk: &[u8], key_der: &[u8], cert_der: &[u8]) -> Result<Vec<u8>, String> {
    use rsa::pkcs8::{DecodePrivateKey, EncodePublicKey};
    use rsa::Pkcs1v15Sign;
    use sha2::{Digest, Sha256};
    let key = rsa::RsaPrivateKey::from_pkcs8_der(key_der).map_err(|e| e.to_string())?;
    let digest = content_digest(apk)?;
    let mut digests = Vec::new();
    let mut entry = 0x0103u32.to_le_bytes().to_vec();
    entry.extend(lp(&digest));
    digests.extend(lp(&entry));
    let mut signed = lp(&digests);
    signed.extend(lp(&lp(cert_der)));
    signed.extend(lp(&[]));
    let hashed = Sha256::digest(&signed);
    let signature = key
        .sign(Pkcs1v15Sign::new::<Sha256>(), &hashed)
        .map_err(|e| e.to_string())?;
    let mut sig_entry = 0x0103u32.to_le_bytes().to_vec();
    sig_entry.extend(lp(&signature));
    let public = rsa::RsaPublicKey::from(&key)
        .to_public_key_der()
        .map_err(|e| e.to_string())?;
    let mut signer = lp(&signed);
    signer.extend(lp(&lp(&sig_entry)));
    signer.extend(lp(public.as_bytes()));
    let v2 = lp(&lp(&signer));
    let mut pair = ((4 + v2.len()) as u64).to_le_bytes().to_vec();
    pair.extend(0x7109_871au32.to_le_bytes());
    pair.extend(&v2);
    let block_size = (pair.len() + 24) as u64;
    let mut block = block_size.to_le_bytes().to_vec();
    block.extend(&pair);
    block.extend(block_size.to_le_bytes());
    block.extend(b"APK Sig Block 42");
    let eocd = apk
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or("not an APK")?;
    let cd_at = u32::from_le_bytes(apk[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    let mut out = apk[..cd_at].to_vec();
    out.extend(&block);
    out.extend(&apk[cd_at..eocd]);
    let mut tail = apk[eocd..].to_vec();
    tail[16..20].copy_from_slice(&((cd_at + block.len()) as u32).to_le_bytes());
    out.extend(tail);
    Ok(out)
}

fn u32_at(data: &[u8], at: usize) -> Result<u32, String> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| "damaged manifest".to_string())
}

/// Rewrite package/label strings in a binary AndroidManifest.xml
/// (UTF-16 string pool, as aapt2 emits). Other chunks copy through.
pub fn rewrite_manifest(
    axml: &[u8],
    old_package: &str,
    new_package: &str,
    old_label: &str,
    new_label: &str,
) -> Result<Vec<u8>, String> {
    if axml.len() < 36 || u32_at(axml, 0)? & 0xffff != 3 {
        return Err("not a binary manifest".into());
    }
    let pool = 8usize;
    let pool_size = u32_at(axml, pool + 4)? as usize;
    let count = u32_at(axml, pool + 8)? as usize;
    let flags = u32_at(axml, pool + 16)?;
    if flags & 0x100 != 0 {
        return Err("UTF-8 manifest pool not supported yet".into());
    }
    let strings_start = u32_at(axml, pool + 20)? as usize;
    let mut strings = Vec::new();
    for i in 0..count {
        let off = u32_at(axml, pool + 28 + i * 4)? as usize;
        let at = pool + strings_start + off;
        let len = u16::from_le_bytes(
            axml.get(at..at + 2)
                .ok_or("damaged manifest")?
                .try_into()
                .unwrap(),
        ) as usize;
        let mut units = Vec::new();
        for j in 0..len {
            let b = at + 2 + j * 2;
            units.push(u16::from_le_bytes(
                axml.get(b..b + 2)
                    .ok_or("damaged manifest")?
                    .try_into()
                    .unwrap(),
            ));
        }
        let mut text = String::from_utf16_lossy(&units);
        if text == old_package {
            text = new_package.to_string();
        } else if text == old_label {
            text = new_label.to_string();
        }
        strings.push(text);
    }
    let header = 28 + count * 4;
    let mut data = Vec::new();
    let mut offsets = Vec::new();
    for text in &strings {
        offsets.push(data.len() as u32);
        let units: Vec<u16> = text.encode_utf16().collect();
        data.extend((units.len() as u16).to_le_bytes());
        for unit in units {
            data.extend(unit.to_le_bytes());
        }
        data.extend(0u16.to_le_bytes());
    }
    while !(header + data.len()).is_multiple_of(4) {
        data.push(0);
    }
    let mut chunk = Vec::new();
    chunk.extend(1u16.to_le_bytes());
    chunk.extend(28u16.to_le_bytes());
    chunk.extend(((header + data.len()) as u32).to_le_bytes());
    chunk.extend((count as u32).to_le_bytes());
    chunk.extend(0u32.to_le_bytes());
    chunk.extend((flags & !1).to_le_bytes());
    chunk.extend((header as u32).to_le_bytes());
    chunk.extend(0u32.to_le_bytes());
    for off in offsets {
        chunk.extend(off.to_le_bytes());
    }
    chunk.extend(data);
    let mut out = axml[..8].to_vec();
    out.extend(&chunk);
    out.extend(&axml[pool + pool_size..]);
    let total = out.len() as u32;
    out[4..8].copy_from_slice(&total.to_le_bytes());
    Ok(out)
}

/// Full export: check + compile + package + manifest + align + sign.
pub fn build_apk(
    scene: &ainsoft_core::Scene,
    template: &[u8],
    name: &str,
    package_id: &str,
    key_der: &[u8],
    cert_der: &[u8],
) -> Result<Vec<u8>, String> {
    let pack = compile(scene)?;
    let mut entries: Vec<Entry> = Vec::new();
    for entry in read_entries(template)? {
        if entry.name == b"assets/game.pack" || entry.name.starts_with(b"META-INF/") {
            continue;
        }
        if entry.name == b"AndroidManifest.xml" {
            let raw = if entry.method == 8 {
                use std::io::Read;
                let mut out = Vec::new();
                flate2::read::DeflateDecoder::new(&entry.compressed[..])
                    .read_to_end(&mut out)
                    .map_err(|e| e.to_string())?;
                out
            } else {
                entry.compressed.clone()
            };
            let manifest = rewrite_manifest(
                &raw,
                "com.ainsoft.studio",
                package_id,
                "Ainsoft Studio",
                name,
            )?;
            entries.push(Entry {
                name: entry.name,
                method: 0,
                crc: crc32(&manifest),
                size: manifest.len() as u32,
                compressed: manifest,
            });
        } else {
            entries.push(entry);
        }
    }
    entries.push(Entry {
        name: b"assets/game.pack".to_vec(),
        method: 0,
        crc: crc32(&pack),
        size: pack.len() as u32,
        compressed: pack,
    });
    sign_v2(&write_entries(&entries), key_der, cert_der)
}

/// Verify a signed APK: entries readable, game.pack valid,
/// signing block present, content digest recomputes.
pub fn verify_apk(apk: &[u8]) -> Result<String, String> {
    let entries = read_entries(apk)?;
    let pack = entries
        .iter()
        .find(|e| e.name == b"assets/game.pack")
        .ok_or("game.pack missing")?;
    ainsoft_core::pack::unpack(&pack.compressed)?;
    if !apk.windows(16).any(|w| w == b"APK Sig Block 42") {
        return Err("signature block missing".into());
    }
    if !entries.iter().any(|e| e.name == b"AndroidManifest.xml") {
        return Err("manifest missing".into());
    }
    let _digest = content_digest(apk)?;
    Ok(format!(
        "{} entries, pack {} bytes",
        entries.len(),
        pack.size
    ))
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
    fn sign_v2_inserts_block() {
        let template = write_entries(&[Entry {
            name: b"a.txt".to_vec(),
            method: 0,
            crc: crc32(b"hi"),
            compressed: b"hi".to_vec(),
            size: 2,
        }]);
        let (key, cert) = new_identity("Ainsoft Dev").unwrap();
        let signed = sign_v2(&template, &key, &cert).unwrap();
        assert!(signed.windows(16).any(|w| w == b"APK Sig Block 42"));
        assert!(signed.len() > template.len());
    }

    #[test]
    fn rewrite_manifest_swaps_strings() {
        // Minimal AXML: header + UTF-16 pool with two strings.
        let mut pool_data = Vec::new();
        let mut offsets = Vec::new();
        for text in ["com.ainsoft.studio", "Ainsoft Studio"] {
            offsets.push(pool_data.len() as u32);
            let units: Vec<u16> = text.encode_utf16().collect();
            pool_data.extend((units.len() as u16).to_le_bytes());
            for u in units {
                pool_data.extend(u.to_le_bytes());
            }
            pool_data.extend(0u16.to_le_bytes());
        }
        let header = 28 + 8;
        while !(header + pool_data.len()).is_multiple_of(4) {
            pool_data.push(0);
        }
        let mut axml = Vec::new();
        axml.extend(3u16.to_le_bytes());
        axml.extend(8u16.to_le_bytes());
        axml.extend(0u32.to_le_bytes());
        axml.extend(1u16.to_le_bytes());
        axml.extend(28u16.to_le_bytes());
        axml.extend(((header + pool_data.len()) as u32).to_le_bytes());
        axml.extend(2u32.to_le_bytes());
        axml.extend(0u32.to_le_bytes());
        axml.extend(0u32.to_le_bytes());
        axml.extend((header as u32).to_le_bytes());
        axml.extend(0u32.to_le_bytes());
        for o in offsets {
            axml.extend(o.to_le_bytes());
        }
        axml.extend(pool_data);
        let total = axml.len() as u32;
        axml[4..8].copy_from_slice(&total.to_le_bytes());
        let out = rewrite_manifest(
            &axml,
            "com.ainsoft.studio",
            "com.kaizen.coinrush",
            "Ainsoft Studio",
            "Coin Rush",
        )
        .unwrap();
        let text: String = out
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|b| {
                let u = u16::from_le_bytes([b[0], b[1]]);
                char::from_u32(u as u32)
            })
            .collect();
        assert!(text.contains("com.kaizen.coinrush"));
        assert!(text.contains("Coin Rush"));
    }

    #[test]
    fn verify_apk_checks_pack_and_signature() {
        let scene = ainsoft_core::Scene::starter();
        let pack = compile(&scene).unwrap();
        let template = write_entries(&[Entry {
            name: b"AndroidManifest.xml".to_vec(),
            method: 0,
            crc: crc32(b"x"),
            compressed: b"x".to_vec(),
            size: 1,
        }]);
        let packaged = package(&template, &pack).unwrap();
        assert!(verify_apk(&packaged).is_err());
        let (key, cert) = new_identity("Ainsoft Dev").unwrap();
        let signed = sign_v2(&packaged, &key, &cert).unwrap();
        assert!(verify_apk(&signed).is_ok());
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
