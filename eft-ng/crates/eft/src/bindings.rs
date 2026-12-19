pub type Vec3 = [f32; 3];
pub type Mat4 = [[f32; 4]; 4];

pub struct Player {
    pub root: usize,
    pub origin: Vec3,
    pub distance: f32,
}

pub fn view_projection() -> Option<Mat4> {
    None
}

pub fn players(_max: usize) -> Vec<Player> {
    Vec::new()
}

pub fn project(p: Vec3, vp: &Mat4, w: f32, h: f32) -> Option<egui::Pos2> {
    let mut c = [0.0f32; 4];
    for (r, row) in vp.iter().enumerate() {
        c[r] = row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3];
    }
    if c[3] <= 0.001 {
        return None;
    }
    let x = c[0] / c[3];
    let y = c[1] / c[3];
    let z = c[2] / c[3];
    if !(0.0..=1.0).contains(&z) {
        return None;
    }
    Some(egui::pos2((x + 1.0) * 0.5 * w, (1.0 - y) * 0.5 * h))
}
