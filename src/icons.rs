//! Small outline symbols in a common 24-unit grid.
#![allow(dead_code)]
use crate::draw::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Sun,
    Moon,
    Refresh,
    Reset,
    Grid,
    Box,
    Trash,
    Search,
    Sliders,
    Undo,
    Folder,
    Right,
    Left,
    Down,
    Up,
    Check,
    X,
    Plus,
    Minus,
    Max,
    Restore,
    Open,
    Info,
    Warn,
    Clock,
    Pause,
    Play,
    Cpu,
    Gpu,
    Disk,
    Memory,
    Board,
    Temperature,
    Wave,
    Monitor,
    Power,
    Windows,
    Archive,
    Shield,
    Pin,
    Copy,
    Arrow,
    Sort,
    Close,
}
impl Frame {
    pub fn logo(&self, x: i32, y: i32, s: i32, accent: Color) {
        let shape = |pts: &[(i32, i32)], col| {
            let pts: Vec<_> = pts
                .iter()
                .map(|(a, b)| {
                    (
                        x as f32 + *a as f32 * s as f32 / 24.,
                        y as f32 + *b as f32 * s as f32 / 24.,
                    )
                })
                .collect();
            self.polygon(&pts, col, 255);
        };
        shape(
            &[(0, 11), (9, 2), (24, 2), (20, 6), (11, 6), (6, 11)],
            self.p.ink,
        );
        shape(&[(5, 15), (11, 9), (20, 9), (14, 15)], accent);
        shape(&[(0, 22), (5, 17), (20, 17), (15, 22)], self.p.ink);
    }
    pub fn icon(&self, icon: Icon, cx: i32, cy: i32, size: i32, c: Color) {
        use Icon::*;
        let s = size as f32 / 24.;
        let xx = |n: i32| cx as f32 + (n - 12) as f32 * s;
        let yy = |n: i32| cy as f32 + (n - 12) as f32 * s;
        let w = (s * 1.7).max(1.15);
        let line = |pts: &[(i32, i32)]| {
            let mapped: Vec<_> = pts.iter().map(|(x, y)| (xx(*x), yy(*y))).collect();
            self.line(&mapped, c, w);
        };
        let circle = |x: i32, y: i32, r: i32| self.circle(xx(x), yy(y), r as f32 * s, c, w);
        let rect = |a, b, d, e| line(&[(a, b), (d, b), (d, e), (a, e), (a, b)]);
        let dot = |x, y| self.circle(xx(x), yy(y), s * 1.28, c, 0.);
        match icon {
            Sun => {
                circle(12, 12, 4);
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    let p = |k: f32| (cx as f32 + s * k * a.cos(), cy as f32 + s * k * a.sin());
                    self.line(&[p(8.), p(10.5)], c, w)
                }
            }
            Moon => line(&[
                (20, 14),
                (18, 15),
                (14, 15),
                (10, 13),
                (8, 9),
                (8, 6),
                (10, 3),
                (6, 5),
                (3, 10),
                (3, 14),
                (5, 18),
                (9, 21),
                (14, 21),
                (18, 18),
                (20, 14),
            ]),
            Refresh => {
                line(&[(21, 4), (21, 10), (15, 10)]);
                line(&[(21, 10), (19, 6), (15, 4), (10, 4), (6, 6), (4, 9)]);
                line(&[(3, 20), (3, 14), (9, 14)]);
                line(&[(3, 14), (5, 18), (9, 20), (14, 20), (18, 18), (20, 15)])
            }
            Undo | Reset => {
                line(&[(3, 4), (3, 10), (9, 10)]);
                line(&[
                    (3, 10),
                    (6, 5),
                    (10, 3),
                    (14, 3),
                    (19, 6),
                    (21, 11),
                    (20, 16),
                    (16, 20),
                    (10, 21),
                    (6, 19),
                    (4, 16),
                ])
            }
            Grid => {
                for x in [3, 14] {
                    for y in [3, 14] {
                        rect(x, y, x + 7, y + 7)
                    }
                }
            }
            Windows => {
                rect(3, 3, 21, 21);
                line(&[(12, 3), (12, 21)]);
                line(&[(3, 12), (21, 12)])
            }
            Box => {
                line(&[
                    (3, 7),
                    (12, 2),
                    (21, 7),
                    (21, 17),
                    (12, 22),
                    (3, 17),
                    (3, 7),
                    (12, 12),
                    (21, 7),
                ]);
                line(&[(12, 12), (12, 22)]);
                line(&[(7, 5), (16, 10)])
            }
            Trash => {
                line(&[(3, 6), (21, 6)]);
                line(&[(6, 6), (7, 21), (17, 21), (18, 6)]);
                line(&[(9, 6), (9, 3), (15, 3), (15, 6)]);
                line(&[(10, 10), (10, 17)]);
                line(&[(14, 10), (14, 17)])
            }
            Search => {
                circle(10, 10, 7);
                line(&[(15, 15), (21, 21)])
            }
            Sliders => {
                for (y, x) in [(5, 8), (12, 16), (19, 10)] {
                    circle(x, y, 2);
                    line(&[(2, y), (x - 2, y)]);
                    line(&[(x + 2, y), (22, y)])
                }
            }
            Folder => line(&[
                (2, 6),
                (2, 19),
                (21, 19),
                (21, 7),
                (11, 7),
                (9, 4),
                (3, 4),
                (2, 6),
            ]),
            Right => line(&[(9, 5), (16, 12), (9, 19)]),
            Left => line(&[(15, 5), (8, 12), (15, 19)]),
            Up => line(&[(5, 15), (12, 8), (19, 15)]),
            Down => line(&[(5, 9), (12, 16), (19, 9)]),
            Check => line(&[(4, 13), (10, 18), (20, 6)]),
            Close | X => {
                line(&[(5, 5), (19, 19)]);
                line(&[(19, 5), (5, 19)])
            }
            Plus => {
                line(&[(4, 12), (20, 12)]);
                line(&[(12, 4), (12, 20)])
            }
            Minus => line(&[(4, 12), (20, 12)]),
            Max => rect(5, 5, 19, 19),
            Restore => {
                rect(4, 8, 16, 20);
                line(&[(8, 8), (8, 4), (20, 4), (20, 16), (16, 16)])
            }
            Open => {
                line(&[(14, 3), (21, 3), (21, 10)]);
                line(&[(10, 14), (21, 3)]);
                line(&[(10, 5), (4, 5), (4, 20), (19, 20), (19, 14)])
            }
            Info => {
                circle(12, 12, 9);
                dot(12, 8);
                line(&[(12, 12), (12, 16)])
            }
            Warn => {
                line(&[(12, 3), (22, 20), (2, 20), (12, 3)]);
                line(&[(12, 10), (12, 13)]);
                dot(12, 17)
            }
            Clock => {
                circle(12, 12, 9);
                line(&[(12, 6), (12, 12), (16, 14)])
            }
            Play => line(&[(7, 4), (20, 12), (7, 20), (7, 4)]),
            Pause => {
                rect(6, 5, 9, 19);
                rect(15, 5, 18, 19)
            }
            Cpu => {
                rect(5, 5, 19, 19);
                rect(9, 9, 15, 15);
                for a in [8, 12, 16] {
                    line(&[(a, 2), (a, 5)]);
                    line(&[(a, 19), (a, 22)]);
                    line(&[(2, a), (5, a)]);
                    line(&[(19, a), (22, a)])
                }
            }
            Gpu => {
                rect(3, 6, 22, 17);
                circle(15, 12, 3);
                line(&[(1, 3), (3, 3), (3, 20)]);
                line(&[(7, 20), (14, 20)]);
                line(&[(6, 10), (8, 10)]);
                line(&[(6, 13), (8, 13)])
            }
            Disk => {
                line(&[(2, 13), (6, 5), (18, 5), (22, 13)]);
                rect(2, 13, 22, 20);
                dot(17, 16);
                dot(13, 16)
            }
            Memory => {
                rect(2, 6, 22, 17);
                for a in [6, 10, 14, 18] {
                    line(&[(a, 9), (a, 13)]);
                    line(&[(a, 17), (a, 20)])
                }
            }
            Board => {
                rect(3, 3, 21, 21);
                rect(6, 6, 12, 12);
                line(&[(16, 6), (16, 14)]);
                line(&[(6, 17), (16, 17)])
            }
            Temperature => {
                line(&[
                    (9, 13),
                    (9, 5),
                    (10, 3),
                    (14, 3),
                    (15, 5),
                    (15, 13),
                    (17, 16),
                    (16, 20),
                    (12, 22),
                    (8, 20),
                    (7, 16),
                    (9, 13),
                ]);
                line(&[(12, 9), (12, 16)]);
                dot(12, 17)
            }
            Wave => line(&[(2, 12), (6, 12), (10, 3), (14, 21), (18, 12), (22, 12)]),
            Monitor => {
                rect(2, 4, 22, 17);
                line(&[(12, 17), (12, 21)]);
                line(&[(7, 21), (17, 21)])
            }
            Power => {
                line(&[
                    (6, 6),
                    (3, 10),
                    (3, 15),
                    (7, 20),
                    (12, 21),
                    (17, 20),
                    (21, 15),
                    (21, 10),
                    (18, 6),
                ]);
                line(&[(12, 2), (12, 12)])
            }
            Archive => {
                rect(3, 4, 21, 9);
                rect(5, 9, 19, 20);
                line(&[(10, 13), (14, 13)])
            }
            Shield => {
                line(&[
                    (12, 2),
                    (20, 6),
                    (20, 13),
                    (17, 18),
                    (12, 22),
                    (7, 18),
                    (4, 13),
                    (4, 6),
                    (12, 2),
                ]);
                line(&[(8, 12), (11, 15), (16, 9)])
            }
            Pin => {
                line(&[
                    (7, 3),
                    (17, 3),
                    (16, 10),
                    (20, 15),
                    (4, 15),
                    (8, 10),
                    (7, 3),
                ]);
                line(&[(12, 15), (12, 22)])
            }
            Copy => {
                rect(8, 8, 21, 21);
                line(&[(4, 15), (3, 15), (3, 3), (15, 3), (15, 4)])
            }
            Arrow => {
                line(&[(3, 12), (21, 12)]);
                line(&[(15, 6), (21, 12), (15, 18)])
            }
            Sort => {
                line(&[(2, 6), (22, 6)]);
                line(&[(5, 12), (19, 12)]);
                line(&[(9, 18), (15, 18)])
            }
        }
    }
    pub fn tool(&mut self, id: usize, a: Rect, icon: Icon, hint: &str, on: bool) {
        let hot = self.hit(id, a, hint);
        if hot || on {
            self.round(a, 5, if on { self.p.selected } else { self.p.hover }, None);
        }
        self.icon(
            icon,
            a.x + a.w / 2,
            a.y + a.h / 2,
            17,
            if on || hot {
                self.p.brand
            } else {
                self.p.muted
            },
        );
    }
}
