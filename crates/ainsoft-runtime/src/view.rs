//! Turns a scene into what the renderer draws, plus key names.

use ainsoft_core::glam::Vec3;
use ainsoft_core::{NodeId, NodeKind, Scene};
use ainsoft_renderer::scene_renderer::{ObjectKind, SceneObject};
use winit::keyboard::{Key, NamedKey};

use crate::play::Play;

/// Half size of a node's mesh at scale 1.
pub fn base_half(kind: NodeKind) -> Vec3 {
    match kind {
        NodeKind::Cylinder | NodeKind::Cone => Vec3::new(0.4, 0.5, 0.4),
        NodeKind::Plane => Vec3::new(0.5, 0.02, 0.5),
        NodeKind::Capsule => Vec3::new(0.35, 0.65, 0.35),
        NodeKind::Torus => Vec3::new(0.48, 0.16, 0.48),
        _ => Vec3::splat(0.5),
    }
}

/// Every visible non-ground node as a renderer object, with the node
/// ids in the same order (for tap picking). Shapes come from the
/// stored kind, not the name.
pub fn scene_objects(
    scene: &Scene,
    play: Option<&Play>,
    srgb_surface: bool,
) -> (Vec<SceneObject>, Vec<NodeId>) {
    let mut objects = Vec::new();
    let mut ids = Vec::new();
    for node in scene.nodes() {
        if !node.visible || matches!(node.kind, NodeKind::Ground | NodeKind::Group) {
            continue;
        }
        let kind = match node.kind {
            NodeKind::Sphere => ObjectKind::Sphere,
            NodeKind::Cylinder => ObjectKind::Cylinder,
            NodeKind::Plane => ObjectKind::Plane,
            NodeKind::Cone => ObjectKind::Cone,
            NodeKind::Capsule => ObjectKind::Capsule,
            NodeKind::Torus => ObjectKind::Torus,
            _ => ObjectKind::Cube,
        };
        let transform = play.map_or(node.transform, |play| play.transform(node));
        objects.push(SceneObject {
            kind,
            center: transform.position,
            half: base_half(node.kind),
            rotation: transform.rotation,
            scale: transform.scale,
            tint: tint(node.material.base_color, srgb_surface),
            surface: [
                1.0 - node.material.roughness,
                node.material.metallic,
                node.material.emission,
            ],
        });
        ids.push(node.id);
    }
    (objects, ids)
}

/// Vertex color for a linear material color. An sRGB surface encodes on
/// write; any other surface needs the value encoded here, or the object
/// comes out much darker than its Inspector swatch.
fn tint(base: [f32; 4], srgb_surface: bool) -> [f32; 3] {
    [base[0], base[1], base[2]].map(|channel| {
        let linear = channel.clamp(0.0, 1.0);
        if srgb_surface {
            linear
        } else if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    })
}

/// The script name of a key: `a`, `1`, `space`, `up`, `enter`, ...
pub fn key_name(key: &Key) -> Option<String> {
    match key {
        Key::Character(text) => Some(text.to_lowercase()),
        Key::Named(NamedKey::Space) => Some("space".into()),
        Key::Named(NamedKey::Enter) => Some("enter".into()),
        Key::Named(NamedKey::ArrowUp) => Some("up".into()),
        Key::Named(NamedKey::ArrowDown) => Some("down".into()),
        Key::Named(NamedKey::ArrowLeft) => Some("left".into()),
        Key::Named(NamedKey::ArrowRight) => Some("right".into()),
        _ => None,
    }
}
