//! Вспомогательный построитель low-poly 3D-мешей с вершинными цветами (`ATTRIBUTE_COLOR`)
//! для гибридного Bevy-рендера (`flowers`, `effects`, `characters`, `world`).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Индексированный буфер вершин с позициями, нормалями и линейными вершинными цветами.
#[derive(Debug, Default, Clone)]
pub struct ColorMeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl ColorMeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn color_rgba(color: Color) -> [f32; 4] {
        LinearRgba::from(color).to_f32_array()
    }

    /// Добавляет треугольник, гарантируя направление нормали близкое к `outward_hint`.
    pub fn push_tri_oriented(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        outward_hint: Vec3,
        color: Color,
    ) {
        let mut ab = b - a;
        let mut ac = c - a;
        let mut n = ab.cross(ac);
        let (vb, vc) = if n.dot(outward_hint) < 0.0 {
            ab = c - a;
            ac = b - a;
            n = ab.cross(ac);
            (c, b)
        } else {
            (b, c)
        };
        let n_arr = n.normalize_or_zero().to_array();
        let c_arr = Self::color_rgba(color);
        let base = self.positions.len() as u32;
        self.positions
            .extend_from_slice(&[a.to_array(), vb.to_array(), vc.to_array()]);
        self.normals.extend_from_slice(&[n_arr, n_arr, n_arr]);
        self.colors.extend_from_slice(&[c_arr, c_arr, c_arr]);
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// Добавляет четырёхугольник `(a, b, c, d)` в порядке обхода с желаемой нормалью `outward_hint`.
    pub fn push_quad_oriented(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        outward_hint: Vec3,
        color: Color,
    ) {
        self.push_tri_oriented(a, b, c, outward_hint, color);
        self.push_tri_oriented(a, c, d, outward_hint, color);
    }

    /// Добавляет параллелепипед со скруглённым ощущением или строгий `Cuboid`, центрированный по `center`.
    pub fn push_box(&mut self, center: Vec3, size: Vec3, color: Color) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let p000 = center + Vec3::new(-hx, -hy, -hz);
        let p100 = center + Vec3::new(hx, -hy, -hz);
        let p110 = center + Vec3::new(hx, hy, -hz);
        let p010 = center + Vec3::new(-hx, hy, -hz);
        let p001 = center + Vec3::new(-hx, -hy, hz);
        let p101 = center + Vec3::new(hx, -hy, hz);
        let p111 = center + Vec3::new(hx, hy, hz);
        let p011 = center + Vec3::new(-hx, hy, hz);

        // Верх / низ
        self.push_quad_oriented(p010, p110, p111, p011, Vec3::Y, color);
        self.push_quad_oriented(p001, p101, p100, p000, Vec3::NEG_Y, color);
        // Перед (+Z) / зад (-Z)
        self.push_quad_oriented(p001, p011, p111, p101, Vec3::Z, color);
        self.push_quad_oriented(p100, p110, p010, p000, Vec3::NEG_Z, color);
        // Право (+X) / лево (-X)
        self.push_quad_oriented(p101, p111, p110, p100, Vec3::X, color);
        self.push_quad_oriented(p000, p010, p011, p001, Vec3::NEG_X, color);
    }

    /// Добавляет вертикальный low-poly цилиндр (или усечённый конус) от `y0` до `y1`.
    pub fn push_tapered_cylinder(
        &mut self,
        center_xz: Vec2,
        y0: f32,
        y1: f32,
        r_bottom: f32,
        r_top: f32,
        segments: usize,
        color: Color,
        cap_top: bool,
    ) {
        let segs = segments.max(3);
        let c_top = Vec3::new(center_xz.x, y1, center_xz.y);
        let c_bot = Vec3::new(center_xz.x, y0, center_xz.y);
        for i in 0..segs {
            let a0 = (i as f32) * std::f32::consts::TAU / (segs as f32);
            let a1 = ((i + 1) as f32) * std::f32::consts::TAU / (segs as f32);
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();

            let b0 = Vec3::new(center_xz.x + c0 * r_bottom, y0, center_xz.y + s0 * r_bottom);
            let b1 = Vec3::new(center_xz.x + c1 * r_bottom, y0, center_xz.y + s1 * r_bottom);
            let t0 = Vec3::new(center_xz.x + c0 * r_top, y1, center_xz.y + s0 * r_top);
            let t1 = Vec3::new(center_xz.x + c1 * r_top, y1, center_xz.y + s1 * r_top);

            let mid_ang = (a0 + a1) * 0.5;
            let outward = Vec3::new(mid_ang.cos(), 0.25, mid_ang.sin());
            self.push_quad_oriented(b0, t0, t1, b1, outward, color);
            if cap_top && r_top > 0.0001 {
                self.push_tri_oriented(c_top, t1, t0, Vec3::Y, color);
            }
            if r_bottom > 0.0001 {
                self.push_tri_oriented(c_bot, b0, b1, Vec3::NEG_Y, color);
            }
        }
    }

    /// Добавляет фасочный 3D-параллелепипед (`chamfer`-скругление всех 12 рёбер и 8 углов).
    pub fn push_beveled_box(&mut self, center: Vec3, size: Vec3, chamfer: f32, color: Color) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let c = chamfer.max(0.0).min(hx * 0.42).min(hy * 0.42).min(hz * 0.42);
        if c <= 1e-5 {
            self.push_box(center, size, color);
            return;
        }
        let ix = hx - c;
        let iy = hy - c;
        let iz = hz - c;

        let vx = |sx: f32, sy: f32, sz: f32| center + Vec3::new(sx * hx, sy * iy, sz * iz);
        let vy = |sx: f32, sy: f32, sz: f32| center + Vec3::new(sx * ix, sy * hy, sz * iz);
        let vz = |sx: f32, sy: f32, sz: f32| center + Vec3::new(sx * ix, sy * iy, sz * hz);

        // 6 основных граней
        self.push_quad_oriented(vy(-1.0, 1.0, -1.0), vy(1.0, 1.0, -1.0), vy(1.0, 1.0, 1.0), vy(-1.0, 1.0, 1.0), Vec3::Y, color);
        self.push_quad_oriented(vy(-1.0, -1.0, 1.0), vy(1.0, -1.0, 1.0), vy(1.0, -1.0, -1.0), vy(-1.0, -1.0, -1.0), Vec3::NEG_Y, color);
        self.push_quad_oriented(vz(-1.0, -1.0, 1.0), vz(-1.0, 1.0, 1.0), vz(1.0, 1.0, 1.0), vz(1.0, -1.0, 1.0), Vec3::Z, color);
        self.push_quad_oriented(vz(1.0, -1.0, -1.0), vz(1.0, 1.0, -1.0), vz(-1.0, 1.0, -1.0), vz(-1.0, -1.0, -1.0), Vec3::NEG_Z, color);
        self.push_quad_oriented(vx(1.0, -1.0, 1.0), vx(1.0, 1.0, 1.0), vx(1.0, 1.0, -1.0), vx(1.0, -1.0, -1.0), Vec3::X, color);
        self.push_quad_oriented(vx(-1.0, -1.0, -1.0), vx(-1.0, 1.0, -1.0), vx(-1.0, 1.0, 1.0), vx(-1.0, -1.0, 1.0), Vec3::NEG_X, color);

        // 12 фасок на рёбрах и 8 угловых треугольников
        for sx in [-1.0_f32, 1.0] {
            for sy in [-1.0_f32, 1.0] {
                self.push_quad_oriented(
                    vx(sx, sy, -1.0),
                    vx(sx, sy, 1.0),
                    vy(sx, sy, 1.0),
                    vy(sx, sy, -1.0),
                    Vec3::new(sx, sy, 0.0),
                    color,
                );
                for sz in [-1.0_f32, 1.0] {
                    self.push_tri_oriented(
                        vx(sx, sy, sz),
                        vy(sx, sy, sz),
                        vz(sx, sy, sz),
                        Vec3::new(sx, sy, sz),
                        color,
                    );
                }
            }
            for sz in [-1.0_f32, 1.0] {
                self.push_quad_oriented(
                    vx(sx, -1.0, sz),
                    vx(sx, 1.0, sz),
                    vz(sx, 1.0, sz),
                    vz(sx, -1.0, sz),
                    Vec3::new(sx, 0.0, sz),
                    color,
                );
            }
        }
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                self.push_quad_oriented(
                    vy(-1.0, sy, sz),
                    vy(1.0, sy, sz),
                    vz(1.0, sy, sz),
                    vz(-1.0, sy, sz),
                    Vec3::new(0.0, sy, sz),
                    color,
                );
            }
        }
    }

    /// Добавляет ориентированный 3D-сегмент конечности/рога/хвоста между точками `a` и `b` с закруглёнными торцами.
    pub fn push_capsule_segment(
        &mut self,
        a: Vec3,
        b: Vec3,
        r_a: f32,
        r_b: f32,
        segments: usize,
        color: Color,
    ) {
        let diff = b - a;
        let len = diff.length();
        if len <= 1e-5 {
            self.push_oriented_ellipsoid(a, Vec3::splat(r_a.max(r_b)), 0.0, 0.0, 0.0, 2, segments.max(6), color);
            return;
        }
        let dir = diff / len;
        let rot = Quat::from_rotation_arc(Vec3::Y, dir);
        let segs = segments.max(6);
        let apex_a = a - dir * (r_a * 0.42);
        let apex_b = b + dir * (r_b * 0.42);

        for i in 0..segs {
            let t0 = (i as f32) * std::f32::consts::TAU / (segs as f32);
            let t1 = ((i + 1) as f32) * std::f32::consts::TAU / (segs as f32);
            let (s0, c0) = t0.sin_cos();
            let (s1, c1) = t1.sin_cos();
            let dir0 = rot * Vec3::new(c0, 0.0, s0);
            let dir1 = rot * Vec3::new(c1, 0.0, s1);

            let p_a0 = a + dir0 * r_a;
            let p_a1 = a + dir1 * r_a;
            let p_b0 = b + dir0 * r_b;
            let p_b1 = b + dir1 * r_b;

            let mid = (dir0 + dir1) * 0.5;
            self.push_quad_oriented(p_a0, p_b0, p_b1, p_a1, mid, color);
            if r_a > 0.0001 {
                self.push_tri_oriented(apex_a, p_a0, p_a1, -dir, color);
            }
            if r_b > 0.0001 {
                self.push_tri_oriented(apex_b, p_b1, p_b0, dir, color);
            }
        }
    }

    /// Добавляет приплюснутый эллиптический диск/лепесток в локальной системе, повернутый по `yaw` и `pitch`.
    pub fn push_oriented_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        yaw: f32,
        pitch: f32,
        roll: f32,
        rings: usize,
        sectors: usize,
        color: Color,
    ) {
        let r_cnt = rings.max(2);
        let s_cnt = sectors.max(4);
        let rot = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);

        let pt = |u_idx: usize, v_idx: usize| -> Vec3 {
            let theta = (u_idx as f32) * std::f32::consts::PI / (r_cnt as f32);
            let phi = (v_idx as f32) * std::f32::consts::TAU / (s_cnt as f32);
            let st = theta.sin();
            let ct = theta.cos();
            let local = Vec3::new(
                radii.x * st * phi.cos(),
                radii.y * ct,
                radii.z * st * phi.sin(),
            );
            center + rot * local
        };

        for u in 0..r_cnt {
            for v in 0..s_cnt {
                let p00 = pt(u, v);
                let p10 = pt(u + 1, v);
                let p11 = pt(u + 1, v + 1);
                let p01 = pt(u, v + 1);
                let out = ((p00 + p10 + p11 + p01) * 0.25) - center;
                if u == 0 {
                    self.push_tri_oriented(p00, p11, p10, out, color);
                } else if u + 1 == r_cnt {
                    self.push_tri_oriented(p00, p01, p10, out, color);
                } else {
                    self.push_quad_oriented(p00, p01, p11, p10, out, color);
                }
            }
        }
    }

    /// Добавляет звездообразную плоскую/объёмную корону-многоугольник с чередующимися радиусами.
    pub fn push_star_prism(
        &mut self,
        center: Vec3,
        points_count: usize,
        outer_r: f32,
        inner_r: f32,
        height: f32,
        angle_offset: f32,
        color: Color,
        side_color: Color,
    ) {
        let n = points_count.max(4);
        let hy = height * 0.5;
        let top_c = center + Vec3::new(0.0, hy, 0.0);
        let bot_c = center - Vec3::new(0.0, hy, 0.0);

        for i in 0..n {
            let a0 = angle_offset + (i as f32) * std::f32::consts::TAU / (n as f32);
            let a1 = angle_offset + ((i + 1) as f32) * std::f32::consts::TAU / (n as f32);
            let r0 = if i % 2 == 0 { outer_r } else { inner_r };
            let r1 = if (i + 1) % 2 == 0 { outer_r } else { inner_r };

            let p0 = Vec3::new(a0.cos() * r0, 0.0, a0.sin() * r0);
            let p1 = Vec3::new(a1.cos() * r1, 0.0, a1.sin() * r1);
            let t0 = center + p0 + Vec3::Y * hy;
            let t1 = center + p1 + Vec3::Y * hy;
            let b0 = center + p0 - Vec3::Y * hy;
            let b1 = center + p1 - Vec3::Y * hy;

            self.push_tri_oriented(top_c, t1, t0, Vec3::Y, color);
            self.push_tri_oriented(bot_c, b0, b1, Vec3::NEG_Y, side_color);
            let mid = ((p0 + p1) * 0.5).normalize_or_zero();
            self.push_quad_oriented(b0, t0, t1, b1, mid, side_color);
        }
    }

    /// Добавляет тонкое кольцо (для BloomPop-ореола внутри меша).
    pub fn push_ring_band(
        &mut self,
        center: Vec3,
        inner_r: f32,
        outer_r: f32,
        thickness: f32,
        segments: usize,
        color: Color,
    ) {
        let segs = segments.max(8);
        let hy = thickness * 0.5;
        for i in 0..segs {
            let a0 = (i as f32) * std::f32::consts::TAU / (segs as f32);
            let a1 = ((i + 1) as f32) * std::f32::consts::TAU / (segs as f32);
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();

            let it0 = center + Vec3::new(c0 * inner_r, hy, s0 * inner_r);
            let it1 = center + Vec3::new(c1 * inner_r, hy, s1 * inner_r);
            let ot0 = center + Vec3::new(c0 * outer_r, hy, s0 * outer_r);
            let ot1 = center + Vec3::new(c1 * outer_r, hy, s1 * outer_r);

            let ob0 = center + Vec3::new(c0 * outer_r, -hy, s0 * outer_r);
            let ob1 = center + Vec3::new(c1 * outer_r, -hy, s1 * outer_r);

            self.push_quad_oriented(it0, ot0, ot1, it1, Vec3::Y, color);
            let out = Vec3::new((c0 + c1) * 0.5, 0.0, (s0 + s1) * 0.5);
            self.push_quad_oriented(ob0, ot0, ot1, ob1, out, color);
        }
    }

    /// Собирает готовый `Mesh` с `ATTRIBUTE_POSITION`, `ATTRIBUTE_NORMAL`, `ATTRIBUTE_COLOR`.
    pub fn build(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}
