//! The header's picture, drawn by the program: a castle's towers in the fog, a few lit windows
//! and souls adrift. Nothing in it comes from the game's files.

use eframe::egui::{Color32, ColorImage};

pub const SIZE: [usize; 2] = [1600, 460];

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    smooth(((x - a) / (b - a)).clamp(0.0, 1.0))
}

fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (u, v) = (smooth(x - xi), smooth(y - yi));
    let (xi, yi) = (xi as i32, yi as i32);
    let at = |i, j| hash(xi + i, yi + j, seed);
    let a = at(0, 0) + (at(1, 0) - at(0, 0)) * u;
    let b = at(0, 1) + (at(1, 1) - at(0, 1)) * u;
    a + (b - a) * v
}

fn fog(x: f32, y: f32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut f) = (0.0, 0.5, 1.0);
    for o in 0..5 {
        sum += amp * noise(x * f, y * f, seed + o);
        amp *= 0.5;
        f *= 2.0;
    }
    sum
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// A tower: its middle, half width, top, and its roof's height (0: battlements).
struct Tower {
    x: f32,
    half: f32,
    top: f32,
    roof: f32,
}

/// One depth of the castle: its towers, its wall's top and its colour.
struct Layer {
    towers: Vec<Tower>,
    wall: f32,
    colour: [f32; 3],
    mist: f32,
    windows: u32,
}

impl Layer {
    /// How high the stone stands at column `x` (a smaller y is higher).
    fn top(&self, x: f32) -> f32 {
        let merlon = |top: f32, w: f32| if (x / w).rem_euclid(2.0) < 1.0 { top } else { top + w * 0.8 };
        let mut y = merlon(self.wall + 10.0 * noise(x / 90.0, 0.0, 77), 7.0);
        for t in &self.towers {
            let d = (x - t.x).abs();
            if t.roof > 0.0 {
                // (The roof's eaves stand a little out of the wall; a thin spire ends it.)
                let eaves = t.half * 1.22;
                if d < eaves {
                    let k = d / eaves;
                    y = y.min(t.top - t.roof * (1.0 - k).powf(1.25));
                }
                if d < 1.0 {
                    y = y.min(t.top - t.roof - 14.0);
                }
            } else if d < t.half * 1.12 {
                y = y.min(merlon(t.top, (t.half / 3.5).max(4.0)));
            }
        }
        y
    }

    /// Whether a lit window is at this point: narrow slits inside the towers.
    fn window(&self, x: f32, y: f32) -> bool {
        self.towers.iter().enumerate().any(|(i, t)| {
            let (cx, cy) = ((x - t.x) / 11.0, (y - t.top - 16.0) / 30.0);
            let (gx, gy) = (cx.round(), cy.floor());
            gy >= 0.0 && gy < 6.0 && (gx * 11.0).abs() < t.half - 6.0 && (cx - gx).abs() < 0.13 && (0.3..0.62).contains(&(cy - gy)) && hash(gx as i32 + 50 * i as i32, gy as i32, self.windows) > 0.88
        })
    }
}

fn towers(v: &[(f32, f32, f32, f32)]) -> Vec<Tower> {
    v.iter().map(|&(x, half, top, roof)| Tower { x, half, top, roof }).collect()
}

pub fn draw() -> ColorImage {
    let [w, h] = SIZE;
    let (fw, fh) = (w as f32, h as f32);
    let bg = [13.0, 20.0, 24.0];
    let layers = [
        Layer {
            towers: towers(&[(820.0, 17.0, 190.0, 60.0), (905.0, 26.0, 160.0, 0.0), (1010.0, 20.0, 120.0, 74.0), (1095.0, 34.0, 96.0, 0.0), (1160.0, 18.0, 70.0, 56.0), (1235.0, 30.0, 110.0, 0.0), (1330.0, 18.0, 140.0, 66.0), (1450.0, 26.0, 170.0, 0.0), (1540.0, 16.0, 180.0, 60.0), (560.0, 16.0, 250.0, 50.0), (680.0, 24.0, 236.0, 0.0)]),
            wall: 250.0,
            colour: [92.0, 117.0, 132.0],
            mist: 0.55,
            windows: 3,
        },
        Layer {
            towers: towers(&[(1120.0, 40.0, 176.0, 0.0), (1060.0, 20.0, 190.0, 78.0), (1196.0, 24.0, 150.0, 92.0), (1300.0, 46.0, 226.0, 0.0), (1400.0, 24.0, 206.0, 84.0), (930.0, 30.0, 262.0, 0.0), (840.0, 17.0, 270.0, 62.0), (1530.0, 34.0, 240.0, 0.0), (420.0, 22.0, 318.0, 0.0), (640.0, 16.0, 300.0, 54.0)]),
            wall: 318.0,
            colour: [52.0, 68.0, 79.0],
            mist: 0.42,
            windows: 11,
        },
        Layer {
            towers: towers(&[(1480.0, 44.0, 250.0, 0.0), (1570.0, 28.0, 214.0, 96.0), (1250.0, 28.0, 330.0, 0.0), (1000.0, 18.0, 346.0, 58.0), (740.0, 30.0, 366.0, 0.0), (240.0, 18.0, 366.0, 50.0)]),
            wall: 388.0,
            colour: [20.0, 29.0, 36.0],
            mist: 0.22,
            windows: 29,
        },
    ];
    let tops: Vec<Vec<f32>> = layers.iter().map(|l| (0..w).map(|x| l.top(x as f32)).collect()).collect();
    let souls: Vec<(f32, f32, f32)> = (0..70).map(|i| (fw * (0.35 + 0.65 * hash(i, 1, 5)), fh * (0.35 + 0.6 * hash(i, 2, 5)), 0.8 + 1.6 * hash(i, 3, 5).powi(3))).collect();

    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            let clouds = fog(fx / 260.0, fy / 95.0, 40);
            // The sky: light behind the castle, darker around it.
            let glow = (-((fx - 1140.0) / 430.0).powi(2) - ((fy - 130.0) / 190.0).powi(2)).exp();
            let mut c = mix([34.0, 47.0, 57.0], [156.0, 185.0, 202.0], (0.16 + 0.85 * glow) * (0.45 + 0.9 * clouds));
            for (i, l) in layers.iter().enumerate() {
                // (Its edge softened over a pixel.)
                let cover = (fy - tops[i][x] + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let grain = 0.93 + 0.14 * fog(fx / 34.0, fy / 22.0, 9 + i as u32);
                    let mut s = l.colour.map(|v| v * grain);
                    if l.window(fx, fy) {
                        s = [218.0, 130.0, 76.0];
                    }
                    c = mix(c, s, cover);
                }
                // The fog before this depth, thicker low down.
                let f = fog(fx / 210.0 + 7.0 * i as f32, fy / 62.0, 60 + i as u32);
                let low = step(120.0 + 70.0 * i as f32, 360.0 + 40.0 * i as f32, fy);
                c = mix(c, [108.0, 136.0, 153.0], (l.mist * low * (0.25 + 1.5 * f)).clamp(0.0, 0.8));
            }
            for &(sx, sy, r) in &souls {
                let d2 = (fx - sx).powi(2) + (fy - sy).powi(2);
                if d2 < 120.0 {
                    let k = (-d2 / (r * r)).exp() + 0.22 * (-d2 / (14.0 * r)).exp();
                    c = mix(c, [186.0, 230.0, 247.0], k.min(0.9));
                }
            }
            // Dark under the title on the left, and down into the window's background.
            c = mix(c, bg, 0.94 * (1.0 - step(0.12 * fw, 0.62 * fw, fx)));
            c = mix(c, bg, step(0.62 * fh, fh, fy));
            c = c.map(|v| v * 0.86);
            c = mix(c, bg, step(0.9 * fh, fh, fy));
            // (A grain of one step: no bands in the dark gradients.)
            let g = hash(x as i32, y as i32, 99) - 0.5;
            let q = |v: f32| (v + g).round().clamp(0.0, 255.0) as u8;
            px.push(Color32::from_rgb(q(c[0]), q(c[1]), q(c[2])));
        }
    }
    ColorImage::new(SIZE, px)
}
