use crate::types::Transform;

/// Multiplica dos transformaciones afines.
pub fn multiply(parent: &Transform, local: &Transform) -> Transform {
    Transform {
        a: parent.a * local.a + parent.c * local.b,
        b: parent.b * local.a + parent.d * local.b,
        c: parent.a * local.c + parent.c * local.d,
        d: parent.b * local.c + parent.d * local.d,
        tx: parent.a * local.tx + parent.c * local.ty + parent.tx,
        ty: parent.b * local.tx + parent.d * local.ty + parent.ty,
    }
}

/// Invierte una transformación. Devuelve `None` si es singular.
pub fn invert(t: &Transform) -> Option<Transform> {
    let det = t.a * t.d - t.b * t.c;
    if det.abs() < 1e-10 {
        return None;
    }
    let inv_det = 1.0 / det;
    Some(Transform {
        a: t.d * inv_det,
        b: -t.b * inv_det,
        c: -t.c * inv_det,
        d: t.a * inv_det,
        tx: (t.c * t.ty - t.d * t.tx) * inv_det,
        ty: (t.b * t.tx - t.a * t.ty) * inv_det,
    })
}

/// Aplica una transformación alrededor de un pivote.
pub fn apply_pivot(t: &Transform, px: f64, py: f64) -> Transform {
    if px == 0.0 && py == 0.0 {
        return *t;
    }
    Transform {
        tx: t.tx + px - (t.a * px + t.c * py),
        ty: t.ty + py - (t.b * px + t.d * py),
        ..*t
    }
}
