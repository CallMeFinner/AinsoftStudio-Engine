//! `game.pack`: the exported-game bundle the runtime template loads.
//! Header + scene JSON today; assets join the same container later.

use crate::scene::Scene;

const MAGIC: &[u8; 8] = b"AINPACK1";

pub fn pack(scene: &Scene) -> Result<Vec<u8>, String> {
    let json = scene.to_json().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(MAGIC.len() + json.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(json.as_bytes());
    Ok(out)
}

pub fn unpack(bytes: &[u8]) -> Result<Scene, String> {
    let Some(rest) = bytes.strip_prefix(MAGIC.as_slice()) else {
        return Err("not a game.pack file".to_string());
    };
    let text = std::str::from_utf8(rest).map_err(|_| "game.pack is damaged".to_string())?;
    Scene::from_json(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_round_trips_a_scene() {
        let scene = Scene::starter();
        let bytes = pack(&scene).expect("pack");
        let back = unpack(&bytes).expect("unpack");
        assert_eq!(back.nodes().len(), scene.nodes().len());
        assert_eq!(back.script, scene.script);
    }

    #[test]
    fn unpack_rejects_other_files() {
        assert!(unpack(b"hello").is_err());
        assert!(unpack(b"AINPACK1not json").is_err());
    }
}
