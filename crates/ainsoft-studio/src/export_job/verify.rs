//! Checks a signed APK's v2 signature: the RSA signature over the
//! signed data, and the signed digest against the APK's real bytes.

use rsa::pkcs8::DecodePublicKey;
use rsa::{Pkcs1v15Sign, RsaPublicKey};
use sha2::{Digest, Sha256};

use crate::export::content_digest;

const MAGIC: &[u8] = b"APK Sig Block 42";
const V2_ID: u32 = 0x7109_871a;
const RSA_SHA256: u32 = 0x0103;

fn damaged() -> String {
    "signature block is damaged".to_string()
}

fn take<'a>(data: &mut &'a [u8], len: usize) -> Result<&'a [u8], String> {
    let (head, tail) = data.split_at_checked(len).ok_or_else(damaged)?;
    *data = tail;
    Ok(head)
}

fn word(data: &mut &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(take(data, 4)?.try_into().unwrap()))
}

fn long(data: &mut &[u8]) -> Result<usize, String> {
    let value = u64::from_le_bytes(take(data, 8)?.try_into().unwrap());
    usize::try_from(value).map_err(|_| damaged())
}

/// One u32-length-prefixed field.
fn field<'a>(data: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let len = word(data)? as usize;
    take(data, len)
}

/// The value of an `(algorithm, bytes)` record.
fn record(mut sequence: &[u8]) -> Result<&[u8], String> {
    let mut record = field(&mut sequence)?;
    if word(&mut record)? != RSA_SHA256 {
        return Err("unexpected signature algorithm".into());
    }
    field(&mut record)
}

pub(super) fn check_signature(apk: &[u8]) -> Result<(), String> {
    let eocd = apk
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or("not an APK")?;
    let cd_at = apk
        .get(eocd + 16..eocd + 20)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        .filter(|&at| at <= eocd && at >= 32)
        .ok_or_else(damaged)?;
    if &apk[cd_at - 16..cd_at] != MAGIC {
        return Err("signature block missing".into());
    }
    let size = long(&mut &apk[cd_at - 24..])?;
    let start = size
        .checked_add(8)
        .and_then(|total| cd_at.checked_sub(total))
        .filter(|_| size >= 24)
        .ok_or_else(damaged)?;
    let mut pairs = &apk[start..cd_at - 24];
    if long(&mut pairs)? != size {
        return Err(damaged());
    }
    let mut v2 = loop {
        let len = long(&mut pairs)?;
        let mut pair = take(&mut pairs, len)?;
        if word(&mut pair)? == V2_ID {
            break pair;
        }
    };

    let mut signers = field(&mut v2)?;
    let mut signer = field(&mut signers)?;
    let signed = field(&mut signer)?;
    let signature = record(field(&mut signer)?)?;
    let public = field(&mut signer)?;

    let key = RsaPublicKey::from_public_key_der(public).map_err(|e| e.to_string())?;
    key.verify(
        Pkcs1v15Sign::new::<Sha256>(),
        &Sha256::digest(signed),
        signature,
    )
    .map_err(|_| "signature does not match".to_string())?;

    let mut signed = signed;
    let digest = record(field(&mut signed)?)?;
    let certificate = field(&mut field(&mut signed)?)?;
    // The certificate carries the same public key bytes.
    if !certificate.windows(public.len()).any(|w| w == public) {
        return Err("certificate does not match the signing key".into());
    }

    // Rebuild the APK as it was before the block was inserted.
    let mut unsigned = apk[..start].to_vec();
    unsigned.extend_from_slice(&apk[cd_at..]);
    let offset_at = eocd - (cd_at - start) + 16;
    unsigned[offset_at..offset_at + 4].copy_from_slice(&(start as u32).to_le_bytes());
    if content_digest(&unsigned)?.as_slice() != digest {
        return Err("APK contents do not match the signature".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{new_identity, sign_v2};

    /// An empty-directory ZIP with some leading content.
    fn unsigned() -> Vec<u8> {
        let mut apk = b"game contents".to_vec();
        let cd_at = apk.len() as u32;
        apk.extend_from_slice(b"PK\x05\x06");
        apk.extend_from_slice(&[0; 12]);
        apk.extend_from_slice(&cd_at.to_le_bytes());
        apk.extend_from_slice(&[0; 2]);
        apk
    }

    fn flipped(apk: &[u8], at: usize) -> Vec<u8> {
        let mut bad = apk.to_vec();
        bad[at] ^= 1;
        bad
    }

    #[test]
    fn accepts_good_and_rejects_tampered_apks() {
        let (key, cert) = new_identity("Ainsoft Dev").unwrap();
        let apk = sign_v2(&unsigned(), &key, &cert).unwrap();
        assert_eq!(check_signature(&apk), Ok(()));
        assert!(check_signature(&unsigned()).is_err());
        // Contents.
        assert!(check_signature(&flipped(&apk, 0)).is_err());
        // Every byte of the signing block's v2 entry, sizes and magic.
        let cd_at = apk.len() - 22;
        for at in 13..cd_at {
            assert!(check_signature(&flipped(&apk, at)).is_err(), "byte {at}");
        }
    }
}
