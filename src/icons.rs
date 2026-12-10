//! Векторные иконки панели инструментов (рисуются средствами egui).

use crate::common::{gray, themed};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Select,
    Point,
    Segment,
    Line,
    Plane,
    LineLine,
    LinePlane,
    PlanePlane,
    Dimension,
    Coincident,
    Parallel,
    Perp,
    Horizontal,
    Vertical,
    Equal,
    Fix,
    Plane3,
    Circle,
    Spline,
    Bezier,
    CurveEq,
    Arc,
    Loft,
    Sweep,
    Align,
    TrueLen,
    EpLine,
    Annot,
    Ruled,
    NonRuled,
    AuxPlane,
    MeasDist,
    MeasAngle,
    MeasPointPlane,
    MeasLinePlane,
    MeasPlanes,
    Undo,
    Redo,
    Rotate,
    Move,
    SurfPlane,
    Prism,
    Pyramid,
    Unfold,
    LineSurf,
    SurfSurf,
    PointSurf,
    PerpLine,
    PlaneLines,
    Tangent,
}

/// Нарисовать иконку в квадрате `r` цветом `c` (акцент — `acc`).
pub fn paint(p: &Painter, r: Rect, icon: Icon, c: Color32, acc: Color32) {
    let s = r.width() / 24.0;
    let at = |x: f32, y: f32| -> Pos2 { r.min + vec2(x * s, y * s) };
    let st = Stroke::new(1.6 * s.max(0.8), c);
    let thin = Stroke::new(1.1 * s.max(0.8), c);
    let dot = |q: Pos2, rad: f32, col: Color32| {
        p.circle_filled(q, rad * s, col);
    };
    let line = |a: Pos2, b: Pos2, stroke: Stroke| {
        p.line_segment([a, b], stroke);
    };
    let quad = |pts: [Pos2; 4], fill: Color32| {
        p.add(Shape::convex_polygon(pts.to_vec(), fill, thin));
    };
    let fill = Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), 70);

    match icon {
        Icon::Select => {
            let pts = vec![
                at(6.0, 3.0),
                at(6.0, 19.0),
                at(10.0, 15.0),
                at(13.0, 21.0),
                at(15.5, 20.0),
                at(12.5, 14.0),
                at(18.0, 14.0),
            ];
            p.add(Shape::closed_line(pts, st));
        }
        Icon::Point => {
            line(at(4.0, 12.0), at(20.0, 12.0), thin);
            line(at(12.0, 4.0), at(12.0, 20.0), thin);
            dot(at(12.0, 12.0), 3.4, acc);
        }
        Icon::Segment => {
            line(at(5.0, 18.0), at(19.0, 6.0), st);
            dot(at(5.0, 18.0), 2.6, acc);
            dot(at(19.0, 6.0), 2.6, acc);
        }
        Icon::Line => {
            line(at(2.0, 21.0), at(22.0, 3.0), st);
            dot(at(7.5, 16.0), 2.4, acc);
            dot(at(16.5, 8.0), 2.4, acc);
        }
        Icon::Plane => {
            quad([at(3.0, 17.0), at(9.0, 7.0), at(21.0, 7.0), at(15.0, 17.0)], fill);
        }
        Icon::LineLine => {
            line(at(3.0, 18.0), at(21.0, 6.0), st);
            line(at(3.0, 6.0), at(21.0, 18.0), st);
            dot(at(12.0, 12.0), 2.8, acc);
        }
        Icon::LinePlane => {
            quad([at(2.0, 18.0), at(7.0, 10.0), at(22.0, 10.0), at(17.0, 18.0)], fill);
            line(at(12.0, 2.0), at(12.0, 22.0), st);
            dot(at(12.0, 14.0), 2.6, acc);
        }
        Icon::PlanePlane => {
            quad([at(2.0, 16.0), at(7.0, 9.0), at(18.0, 9.0), at(13.0, 16.0)], fill);
            quad([at(9.0, 21.0), at(9.0, 4.0), at(15.0, 4.0), at(15.0, 21.0)], fill);
            line(at(9.0, 12.5), at(15.0, 12.5), Stroke::new(2.2 * s, acc));
        }
        Icon::Dimension => {
            line(at(4.0, 6.0), at(4.0, 18.0), thin);
            line(at(20.0, 6.0), at(20.0, 18.0), thin);
            line(at(4.0, 12.0), at(20.0, 12.0), st);
            for (tip, dir) in [(at(4.0, 12.0), 1.0f32), (at(20.0, 12.0), -1.0)] {
                p.add(Shape::convex_polygon(
                    vec![tip, tip + vec2(4.5 * dir * s, -2.5 * s), tip + vec2(4.5 * dir * s, 2.5 * s)],
                    c,
                    Stroke::NONE,
                ));
            }
            p.text(
                at(12.0, 7.5),
                egui::Align2::CENTER_CENTER,
                "50",
                egui::FontId::proportional(7.5 * s),
                acc,
            );
        }
        Icon::Coincident => {
            line(at(3.0, 19.0), at(21.0, 5.0), st);
            p.circle_stroke(at(12.0, 12.0), 4.5 * s, Stroke::new(1.4 * s, acc));
            dot(at(12.0, 12.0), 2.2, acc);
        }
        Icon::Parallel => {
            line(at(4.0, 18.0), at(14.0, 4.0), st);
            line(at(10.0, 20.0), at(20.0, 6.0), Stroke::new(1.6 * s, acc));
        }
        Icon::Perp => {
            line(at(4.0, 19.0), at(20.0, 19.0), st);
            line(at(12.0, 4.0), at(12.0, 19.0), Stroke::new(1.6 * s, acc));
            p.add(Shape::line(
                vec![at(12.0, 15.0), at(16.0, 15.0), at(16.0, 19.0)],
                thin,
            ));
        }
        Icon::Horizontal => {
            line(at(3.0, 14.0), at(21.0, 14.0), Stroke::new(1.8 * s, acc));
            dot(at(6.0, 14.0), 2.3, c);
            dot(at(18.0, 14.0), 2.3, c);
            p.text(at(12.0, 7.0), egui::Align2::CENTER_CENTER, "H", egui::FontId::proportional(8.0 * s), c);
        }
        Icon::Vertical => {
            line(at(12.0, 3.0), at(12.0, 21.0), Stroke::new(1.8 * s, acc));
            dot(at(12.0, 6.0), 2.3, c);
            dot(at(12.0, 18.0), 2.3, c);
            p.text(at(18.0, 12.0), egui::Align2::CENTER_CENTER, "V", egui::FontId::proportional(8.0 * s), c);
        }
        Icon::Equal => {
            line(at(5.0, 9.0), at(19.0, 9.0), Stroke::new(2.2 * s, acc));
            line(at(5.0, 15.0), at(19.0, 15.0), Stroke::new(2.2 * s, acc));
        }
        Icon::Plane3 => {
            p.add(Shape::convex_polygon(
                vec![at(4.0, 19.0), at(12.0, 4.0), at(20.0, 16.0)],
                fill,
                thin,
            ));
            dot(at(4.0, 19.0), 2.4, acc);
            dot(at(12.0, 4.0), 2.4, acc);
            dot(at(20.0, 16.0), 2.4, acc);
        }
        Icon::Circle => {
            p.circle_stroke(at(12.0, 12.0), 8.0 * s, st);
            dot(at(12.0, 12.0), 1.8, acc);
            line(at(12.0, 12.0), at(18.0, 7.0), thin);
        }
        Icon::Spline => {
            let pts: Vec<Pos2> = (0..=20)
                .map(|k| {
                    let t = k as f32 / 20.0;
                    at(3.0 + 18.0 * t, 12.0 - 7.0 * (t * std::f32::consts::TAU * 0.9).sin())
                })
                .collect();
            p.add(Shape::line(pts, st));
            dot(at(3.0, 12.0), 2.2, acc);
            dot(at(21.0, 12.0 - 7.0 * (std::f32::consts::TAU * 0.9).sin()), 2.2, acc);
        }
        Icon::TrueLen => {
            // прямоугольный треугольник: катет-проекция, катет Δ, гипотенуза — НВ
            line(at(3.0, 19.0), at(20.0, 19.0), st);
            line(at(20.0, 19.0), at(20.0, 6.0), Stroke::new(1.4 * s, c));
            line(at(3.0, 19.0), at(20.0, 6.0), Stroke::new(2.0 * s, acc));
            p.add(Shape::line(vec![at(17.0, 19.0), at(17.0, 16.0), at(20.0, 16.0)], thin));
            let arc: Vec<Pos2> = (0..=8)
                .map(|k| {
                    let a = -(k as f32 / 8.0) * 37.4f32.to_radians();
                    at(3.0 + 7.0 * a.cos(), 19.0 + 7.0 * a.sin())
                })
                .collect();
            p.add(Shape::line(arc, thin));
        }
        Icon::EpLine => {
            // лист эпюра с линией построения, без 3D
            p.add(Shape::rect_stroke(
                egui::Rect::from_min_max(at(3.0, 4.0), at(21.0, 20.0)),
                1.0 * s,
                thin,
                egui::StrokeKind::Middle,
            ));
            p.extend(Shape::dashed_line(&[at(5.0, 17.0), at(19.0, 7.0)], Stroke::new(1.6 * s, acc), 2.5 * s, 1.5 * s));
            dot(at(5.0, 17.0), 2.0, c);
            dot(at(19.0, 7.0), 2.0, c);
        }
        Icon::Annot => {
            // размер: выносные линии, размерная линия со стрелками и число
            line(at(4.0, 21.0), at(4.0, 8.0), thin);
            line(at(20.0, 21.0), at(20.0, 8.0), thin);
            line(at(4.0, 11.0), at(20.0, 11.0), Stroke::new(1.0 * s, c));
            for (tip, k) in [(at(4.0, 11.0), 1.0f32), (at(20.0, 11.0), -1.0)] {
                p.add(Shape::convex_polygon(
                    vec![tip, tip + vec2(4.0 * k * s, -1.5 * s), tip + vec2(4.0 * k * s, 1.5 * s)],
                    c,
                    Stroke::NONE,
                ));
            }
            line(at(8.5, 7.5), at(8.5, 3.0), Stroke::new(1.3 * s, acc));
            line(at(12.0, 3.0), at(15.5, 3.0), Stroke::new(1.3 * s, acc));
            line(at(15.5, 3.0), at(12.0, 7.5), Stroke::new(1.3 * s, acc));
            line(at(12.0, 7.5), at(15.5, 7.5), Stroke::new(1.3 * s, acc));
        }
        Icon::Align => {
            // наклонная плоскость (треугольник) поворачивается вокруг следа и ложится на π₁
            line(at(2.0, 20.0), at(22.0, 20.0), thin);
            p.add(Shape::convex_polygon(
                vec![at(4.0, 20.0), at(14.0, 6.0), at(18.0, 20.0)],
                c.gamma_multiply(0.25),
                Stroke::new(1.3 * s, c),
            ));
            let arc: Vec<Pos2> = (0..=12)
                .map(|k| {
                    let a = (-55.0 + 55.0 * k as f32 / 12.0).to_radians();
                    at(4.0 + 17.2 * a.cos(), 20.0 + 17.2 * a.sin())
                })
                .collect();
            p.extend(Shape::dashed_line(&arc, Stroke::new(1.2 * s, acc), 2.0 * s, 1.5 * s));
            dot(at(21.2, 20.0), 2.2, acc);
        }
        Icon::Arc => {
            let pts: Vec<Pos2> = (0..=20)
                .map(|k| {
                    let a = (200.0 + 140.0 * k as f32 / 20.0).to_radians();
                    at(12.0 + 9.0 * a.cos(), 15.0 + 9.0 * a.sin())
                })
                .collect();
            let (a0, a1) = (pts[0], pts[20]);
            p.add(Shape::line(pts, st));
            line(at(12.0, 15.0), a0, thin);
            line(at(12.0, 15.0), a1, thin);
            dot(at(12.0, 15.0), 1.8, acc);
            dot(a0, 2.0, acc);
            dot(a1, 2.0, acc);
        }
        Icon::Prism => {
            // треугольная призма
            let (a, b, e) = (at(4.0, 18.0), at(14.0, 21.0), at(20.0, 16.0));
            let up = vec2(0.0, -12.0 * s);
            quad([a, b, b + up, a + up], fill);
            quad([b, e, e + up, b + up], fill);
            line(a + up, e + up, st);
            line(a, e, Stroke::new(1.0 * s, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 110)));
        }
        Icon::Pyramid => {
            let (a, b, c, t) = (at(3.0, 18.0), at(14.0, 21.0), at(21.0, 16.0), at(11.0, 3.0));
            p.add(Shape::convex_polygon(vec![a, b, t], fill, thin));
            p.add(Shape::convex_polygon(vec![b, c, t], fill, thin));
            line(a, t, st);
            line(b, t, st);
            line(c, t, st);
            line(a, b, st);
            line(b, c, st);
        }
        Icon::Unfold => {
            // развёртка: полоса граней и два основания
            for k in 0..3 {
                let x = 4.0 + k as f32 * 5.5;
                quad([at(x, 8.0), at(x + 5.5, 8.0), at(x + 5.5, 16.0), at(x, 16.0)], fill);
            }
            p.add(Shape::convex_polygon(vec![at(9.5, 8.0), at(15.0, 8.0), at(12.2, 3.0)], Color32::TRANSPARENT, Stroke::new(1.3 * s, acc)));
            p.add(Shape::convex_polygon(vec![at(9.5, 16.0), at(15.0, 16.0), at(12.2, 21.0)], Color32::TRANSPARENT, Stroke::new(1.3 * s, acc)));
        }
        Icon::SurfPlane => {
            // цилиндр и наклонное сечение
            line(at(6.0, 5.0), at(6.0, 19.0), st);
            line(at(18.0, 5.0), at(18.0, 19.0), st);
            let ell = |cy: f32, tilt: f32| -> Vec<Pos2> {
                (0..=24)
                    .map(|k| {
                        let a = k as f32 / 24.0 * std::f32::consts::TAU;
                        at(12.0 + 6.0 * a.cos(), cy + 1.8 * a.sin() - tilt * a.cos())
                    })
                    .collect()
            };
            p.add(Shape::line(ell(5.0, 0.0), thin));
            p.add(Shape::line(ell(19.0, 0.0), thin));
            p.add(Shape::convex_polygon(ell(12.0, 3.5), fill, Stroke::new(1.5 * s, acc)));
        }
        Icon::LineSurf => {
            // шар, прямая насквозь, точки входа и выхода
            p.circle_stroke(at(12.0, 12.0), 7.5 * s, st);
            line(at(2.0, 17.0), at(22.0, 7.0), thin);
            dot(at(5.5, 15.2), 2.0, acc);
            dot(at(18.5, 8.8), 2.0, acc);
        }
        Icon::SurfSurf => {
            // две поверхности и линия пересечения
            p.circle_stroke(at(9.0, 12.0), 6.5 * s, st);
            p.circle_stroke(at(15.0, 12.0), 6.5 * s, st);
            let lens: Vec<Pos2> = (0..=16)
                .map(|k| {
                    let a = (k as f32 / 16.0 - 0.5) * 2.0;
                    at(12.0 + 0.8 * (1.0 - a * a), 12.0 + a * 4.6)
                })
                .collect();
            p.add(Shape::line(lens, Stroke::new(1.8 * s, acc)));
        }
        Icon::PointSurf => {
            // конус, параллель и точка на ней
            line(at(12.0, 3.0), at(4.0, 20.0), st);
            line(at(12.0, 3.0), at(20.0, 20.0), st);
            let par: Vec<Pos2> = (0..=16)
                .map(|k| {
                    let a = k as f32 / 16.0 * std::f32::consts::PI;
                    at(12.0 - 5.2 * a.cos(), 14.0 + 1.5 * a.sin())
                })
                .collect();
            p.add(Shape::line(par, Stroke::new(1.1 * s, acc)));
            dot(at(14.5, 15.4), 2.2, acc);
        }
        Icon::PerpLine => {
            // плоскость, перпендикуляр из точки и знак прямого угла у основания
            quad([at(2.0, 19.0), at(7.0, 12.0), at(22.0, 12.0), at(17.0, 19.0)], fill);
            line(at(12.0, 3.0), at(12.0, 15.5), st);
            line(at(12.0, 12.5), at(15.0, 12.5), thin);
            line(at(15.0, 12.5), at(15.0, 15.5), thin);
            dot(at(12.0, 3.5), 2.4, acc);
            dot(at(12.0, 15.5), 2.2, acc);
        }
        Icon::PlaneLines => {
            // треугольник плоскости, горизонталь h и линия ската
            p.add(Shape::convex_polygon(vec![at(3.0, 20.0), at(12.0, 3.0), at(21.0, 16.0)], fill, thin));
            line(at(7.5, 11.5), at(18.6, 12.5), Stroke::new(1.8 * s, acc));
            line(at(12.6, 12.0), at(11.0, 19.0), st);
            p.text(at(20.5, 8.0), egui::Align2::CENTER_CENTER, "h", egui::FontId::proportional(7.0 * s), acc);
        }
        Icon::Tangent => {
            // сфера, касательная плоскость и нормаль
            p.circle_stroke(at(10.0, 14.0), 7.0 * s, st);
            quad([at(9.0, 9.0), at(17.0, 3.0), at(23.0, 6.5), at(15.0, 12.5)], fill);
            line(at(15.0, 8.0), at(20.0, 15.0), Stroke::new(1.6 * s, acc));
            dot(at(15.0, 8.0), 2.2, acc);
        }
        Icon::Loft => {
            // три сечения-эллипса и образующие между ними
            let ell = |cy: f32, rx: f32| -> Vec<Pos2> {
                (0..=24)
                    .map(|k| {
                        let a = k as f32 / 24.0 * std::f32::consts::TAU;
                        at(12.0 + rx * a.cos(), cy + 1.8 * a.sin())
                    })
                    .collect()
            };
            p.add(Shape::line(ell(5.0, 5.0), Stroke::new(1.3 * s, acc)));
            p.add(Shape::line(ell(12.0, 8.5), Stroke::new(1.3 * s, acc)));
            p.add(Shape::line(ell(19.0, 6.0), Stroke::new(1.3 * s, acc)));
            for sx in [-1.0f32, 1.0] {
                let side: Vec<Pos2> = [(5.0, 5.0), (12.0, 8.5), (19.0, 6.0)]
                    .iter()
                    .map(|(y, r)| at(12.0 + sx * r, *y))
                    .collect();
                p.add(Shape::line(side, st));
            }
        }
        Icon::Sweep => {
            // сечение-окружность и две направляющие
            p.circle_stroke(at(6.0, 17.0), 3.5 * s, Stroke::new(1.4 * s, acc));
            let g = |dy: f32| -> Vec<Pos2> {
                (0..=12)
                    .map(|k| {
                        let t = k as f32 / 12.0;
                        at(6.0 + 15.0 * t, 17.0 + dy - 12.0 * t * t)
                    })
                    .collect()
            };
            p.add(Shape::line(g(-3.5), st));
            p.add(Shape::line(g(3.5), st));
        }
        Icon::Bezier => {
            // опорная ломаная (штрих) и кривая Безье
            let (a, b, cc, d) = (at(3.0, 19.0), at(7.0, 4.0), at(17.0, 4.0), at(21.0, 19.0));
            for (u, v) in [(a, b), (b, cc), (cc, d)] {
                p.extend(Shape::dashed_line(&[u, v], Stroke::new(1.0 * s, c.gamma_multiply(0.6)), 2.0 * s, 1.5 * s));
            }
            let pts: Vec<Pos2> = (0..=20)
                .map(|k| {
                    let t = k as f32 / 20.0;
                    let m = 1.0 - t;
                    let w = [m * m * m, 3.0 * m * m * t, 3.0 * m * t * t, t * t * t];
                    let x = w[0] * a.x + w[1] * b.x + w[2] * cc.x + w[3] * d.x;
                    let y = w[0] * a.y + w[1] * b.y + w[2] * cc.y + w[3] * d.y;
                    Pos2::new(x, y)
                })
                .collect();
            p.add(Shape::line(pts, st));
            for q in [a, b, cc, d] {
                dot(q, 1.9, acc);
            }
        }
        Icon::CurveEq => {
            // f(t) и виток винтовой линии
            let pts: Vec<Pos2> = (0..=24)
                .map(|k| {
                    let t = k as f32 / 24.0 * std::f32::consts::TAU * 1.5;
                    at(15.0 + 5.5 * t.cos(), 20.0 - 1.6 * t - 2.0 * t.sin())
                })
                .collect();
            p.add(Shape::line(pts, st));
            p.text(
                at(6.0, 9.0),
                egui::Align2::CENTER_CENTER,
                "ƒ",
                egui::FontId::proportional(13.0 * s),
                acc,
            );
        }
        Icon::Ruled => {
            // две направляющие и образующие между ними
            let top: Vec<Pos2> = (0..=10).map(|k| at(3.0 + k as f32 * 1.8, 5.0 + ((k as f32) * 0.6).sin() * 2.0)).collect();
            let bot: Vec<Pos2> = (0..=10).map(|k| at(3.0 + k as f32 * 1.8, 19.0 - ((k as f32) * 0.5).cos() * 1.5)).collect();
            for k in (0..=10).step_by(2) {
                line(top[k], bot[k], Stroke::new(1.0 * s, acc));
            }
            p.add(Shape::line(top, st));
            p.add(Shape::line(bot, st));
        }
        Icon::NonRuled => {
            p.circle_filled(at(12.0, 12.0), 9.0 * s, fill);
            p.circle_stroke(at(12.0, 12.0), 9.0 * s, st);
            let eq: Vec<Pos2> = (0..=24)
                .map(|k| {
                    let a = k as f32 / 24.0 * std::f32::consts::TAU;
                    at(12.0 + 9.0 * a.cos(), 12.0 + 3.0 * a.sin())
                })
                .collect();
            p.add(Shape::line(eq, Stroke::new(1.0 * s, acc)));
        }
        Icon::Undo | Icon::Redo => {
            // дуга со стрелкой
            let flip: f32 = if icon == Icon::Redo { -1.0 } else { 1.0 };
            let c0 = (12.0, 14.0);
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = (200.0 - i as f32 * 13.0f32).to_radians();
                    at(c0.0 + flip * 7.0 * a.cos(), c0.1 - 7.0 * a.sin())
                })
                .collect();
            let tip = pts[0];
            p.add(Shape::line(pts, st));
            line(tip, tip + vec2(-4.0 * s, -4.0 * s), st);
            line(tip, tip + vec2(4.0 * s, -4.0 * s), st);
        }
        Icon::Rotate => {
            // центр вращения, дуга со стрелкой и точка на ней
            let c0 = at(12.0, 12.0);
            dot(c0, 1.8, c);
            let pts: Vec<Pos2> = (0..=18)
                .map(|i| {
                    let a = (-20.0 + i as f32 * 14.0f32).to_radians();
                    at(12.0 + 8.0 * a.cos(), 12.0 - 8.0 * a.sin())
                })
                .collect();
            let tip = *pts.last().unwrap();
            p.add(Shape::line(pts, st));
            // наконечник по касательной (против часовой стрелки)
            line(tip, tip + vec2(3.5 * s, 1.0 * s), st);
            line(tip, tip + vec2(0.5 * s, -3.8 * s), st);
            line(c0, at(19.5, 14.7), Stroke::new(1.0 * s, acc));
            dot(at(19.5, 14.7), 2.4, acc);
        }
        Icon::Move => {
            // треугольник и его перемещённая (повёрнутая) копия, стрелка сдвига
            p.add(Shape::closed_line(vec![at(2.0, 20.0), at(10.0, 20.0), at(4.0, 12.0)], thin));
            p.add(Shape::closed_line(vec![at(13.0, 13.0), at(20.0, 9.0), at(20.0, 18.0)], st));
            line(at(7.0, 8.0), at(15.0, 4.0), Stroke::new(1.0 * s, acc));
            line(at(15.0, 4.0), at(11.5, 3.6), Stroke::new(1.0 * s, acc));
            line(at(15.0, 4.0), at(13.0, 7.0), Stroke::new(1.0 * s, acc));
            dot(at(13.0, 13.0), 2.2, acc);
        }
        Icon::AuxPlane => {
            // ось x12, новая ось x14 и проекции точки: A' → Aᴵⱽ
            line(at(2.0, 9.0), at(22.0, 9.0), thin);
            line(at(3.0, 21.0), at(21.0, 4.0), st);
            let a1 = at(6.0, 13.0);
            dot(a1, 2.2, c);
            // перпендикуляр к новой оси
            let foot = at(10.6, 13.8);
            line(a1, at(16.0, 19.5), Stroke::new(1.0 * s, acc));
            let _ = foot;
            dot(at(16.0, 19.5), 2.6, acc);
        }
        Icon::MeasDist => {
            // линейка с размером «3D»
            p.add(Shape::convex_polygon(
                vec![at(2.0, 14.0), at(22.0, 14.0), at(22.0, 20.0), at(2.0, 20.0)],
                fill,
                thin,
            ));
            for i in 0..6 {
                let x = 4.0 + i as f32 * 3.4;
                line(at(x, 14.0), at(x, if i % 2 == 0 { 17.5 } else { 16.0 }), thin);
            }
            line(at(3.0, 7.0), at(21.0, 7.0), Stroke::new(1.4 * s, acc));
            for (tip, dir) in [(at(3.0, 7.0), 1.0f32), (at(21.0, 7.0), -1.0)] {
                p.add(Shape::convex_polygon(
                    vec![tip, tip + vec2(3.5 * dir * s, -2.2 * s), tip + vec2(3.5 * dir * s, 2.2 * s)],
                    acc,
                    Stroke::NONE,
                ));
            }
        }
        Icon::MeasAngle => {
            line(at(4.0, 20.0), at(22.0, 20.0), st);
            line(at(4.0, 20.0), at(18.0, 5.0), st);
            let arc: Vec<Pos2> = (0..=12)
                .map(|k| {
                    let a = -(k as f32 / 12.0) * 0.82;
                    at(4.0 + 11.0 * a.cos(), 20.0 + 11.0 * a.sin())
                })
                .collect();
            p.add(Shape::line(arc, Stroke::new(1.5 * s, acc)));
        }
        Icon::MeasPointPlane => {
            quad([at(2.0, 20.0), at(7.0, 13.0), at(22.0, 13.0), at(17.0, 20.0)], fill);
            p.extend(Shape::dashed_line(&[at(12.0, 4.0), at(12.0, 16.5)], Stroke::new(1.3 * s, acc), 2.0 * s, 1.5 * s));
            dot(at(12.0, 4.0), 2.6, acc);
            dot(at(12.0, 16.5), 1.6, c);
        }
        Icon::MeasLinePlane => {
            quad([at(2.0, 20.0), at(7.0, 13.0), at(22.0, 13.0), at(17.0, 20.0)], fill);
            line(at(6.0, 3.0), at(14.0, 16.5), st);
            let arc: Vec<Pos2> = (0..=8)
                .map(|k| {
                    let a = std::f32::consts::PI + (k as f32 / 8.0) * 1.0;
                    at(14.0 + 6.0 * a.cos(), 16.5 + 6.0 * a.sin())
                })
                .collect();
            p.add(Shape::line(arc, Stroke::new(1.4 * s, acc)));
        }
        Icon::MeasPlanes => {
            quad([at(2.0, 20.0), at(7.0, 14.0), at(22.0, 14.0), at(17.0, 20.0)], fill);
            quad([at(7.0, 14.0), at(12.0, 3.0), at(23.0, 3.0), at(22.0, 14.0)], fill);
            let arc: Vec<Pos2> = (0..=8)
                .map(|k| {
                    let a = -(k as f32 / 8.0) * 1.1;
                    at(7.0 + 6.0 * a.cos(), 14.0 + 6.0 * a.sin())
                })
                .collect();
            p.add(Shape::line(arc, Stroke::new(1.5 * s, acc)));
        }
        Icon::Fix => {
            // точка на «земле» с штриховкой
            line(at(12.0, 6.0), at(12.0, 15.0), st);
            dot(at(12.0, 6.0), 2.8, acc);
            line(at(4.0, 15.0), at(20.0, 15.0), st);
            for i in 0..5 {
                let x = 5.0 + i as f32 * 3.5;
                line(at(x, 15.0), at(x - 3.0, 20.0), thin);
            }
        }
    }
}

/// Кнопка-иконка панели инструментов.
pub fn button(ui: &mut egui::Ui, icon: Icon, active: bool, tip: &str) -> egui::Response {
    let size = Vec2::splat(30.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let visuals = ui.visuals();
    let bg = if active {
        themed(Color32::from_rgb(210, 228, 250), Color32::from_rgb(40, 70, 110))
    } else if resp.hovered() {
        gray(232)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 4.0, bg);
    if active {
        ui.painter().rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, Color32::from_rgb(70, 130, 210)),
            egui::StrokeKind::Inside,
        );
    }
    let c = if active {
        themed(Color32::from_rgb(20, 70, 150), Color32::from_rgb(170, 210, 255))
    } else {
        visuals.text_color()
    };
    let acc = Color32::from_rgb(33, 118, 220);
    paint(ui.painter(), rect.shrink(4.0), icon, c, acc);
    resp.on_hover_text(tip)
}

/// Кнопка-значок без фона и рамки: знак шрифта (✔, ✖), при наведении — темнее.
pub fn glyph_button(ui: &mut egui::Ui, glyph: &str, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::click());
    let v = ui.visuals();
    let c = if resp.is_pointer_button_down_on() {
        themed(Color32::from_rgb(20, 70, 150), Color32::from_rgb(170, 210, 255))
    } else if resp.hovered() {
        v.strong_text_color()
    } else {
        v.text_color()
    };
    let size = if resp.hovered() { 18.0 } else { 17.0 };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(size), c);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

/// Узкая кнопка-стрелка ▾ рядом с кнопкой группы инструментов.
pub fn drop_arrow(ui: &mut egui::Ui, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(11.0, 30.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, gray(232));
    }
    let c = if active {
        themed(Color32::from_rgb(20, 70, 150), Color32::from_rgb(170, 210, 255))
    } else {
        ui.visuals().weak_text_color()
    };
    let m = rect.center() + Vec2::new(0.0, 1.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![m + Vec2::new(-3.5, -2.0), m + Vec2::new(3.5, -2.0), m + Vec2::new(0.0, 2.5)],
        c,
        Stroke::NONE,
    ));
    resp
}

/// Малый значок для дерева построений.
pub fn small(ui: &mut egui::Ui, icon: Icon) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    paint(
        ui.painter(),
        rect,
        icon,
        ui.visuals().text_color(),
        Color32::from_rgb(33, 118, 220),
    );
}

/// Кнопки проигрывателя (монохромные): в начало, назад, пуск, пауза, вперёд, в конец.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Media {
    Start,
    Prev,
    Play,
    Pause,
    Next,
    End,
}

/// Монохромная кнопка проигрывателя.
pub fn media_button(ui: &mut egui::Ui, m: Media, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 22.0), egui::Sense::click());
    let bg = if resp.hovered() { gray(225) } else { gray(238) };
    ui.painter().rect_filled(rect, 3.0, bg);
    let c = ui.visuals().text_color();
    let p = ui.painter();
    let o = rect.center();
    let tri = |dir: f32, x: f32| {
        let (w, h) = (6.0, 5.5);
        vec![Pos2::new(o.x + x - dir * w * 0.5, o.y - h), Pos2::new(o.x + x + dir * w * 0.5, o.y), Pos2::new(o.x + x - dir * w * 0.5, o.y + h)]
    };
    let bar = |x: f32| Rect::from_center_size(Pos2::new(o.x + x, o.y), Vec2::new(2.0, 11.0));
    match m {
        Media::Start => {
            p.rect_filled(bar(-4.5), 0.0, c);
            let _ = p.add(Shape::convex_polygon(tri(-1.0, 1.5), c, Stroke::NONE));
        }
        Media::Prev => {
            let _ = p.add(Shape::convex_polygon(tri(-1.0, 0.0), c, Stroke::NONE));
        }
        Media::Play => {
            let _ = p.add(Shape::convex_polygon(tri(1.0, 0.5), c, Stroke::NONE));
        }
        Media::Pause => {
            p.rect_filled(bar(-2.5), 0.0, c);
            p.rect_filled(bar(2.5), 0.0, c);
        }
        Media::Next => {
            let _ = p.add(Shape::convex_polygon(tri(1.0, 0.0), c, Stroke::NONE));
        }
        Media::End => {
            let _ = p.add(Shape::convex_polygon(tri(1.0, -1.5), c, Stroke::NONE));
            p.rect_filled(bar(4.5), 0.0, c);
        }
    }
    resp.on_hover_text(tip)
}

/// Малый монохромный значок (для диалогов): акцентные детали — цветом текста.
pub fn small_mono(ui: &mut egui::Ui, icon: Icon) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    let c = ui.visuals().text_color();
    paint(ui.painter(), rect, icon, c, c);
}

/// Монохромный значок видимости («глаз»; скрытый — перечёркнутый). Возвращает отклик щелчка.
pub fn eye(ui: &mut egui::Ui, visible: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, 16.0), egui::Sense::click());
    let base = ui.visuals().text_color();
    let c = if resp.hovered() {
        base
    } else if visible {
        base.gamma_multiply(0.75)
    } else {
        base.gamma_multiply(0.4)
    };
    let p = ui.painter();
    let ctr = rect.center();
    let (w, h) = (7.5f32, 4.6f32);
    let st = Stroke::new(1.3, c);
    // контур глаза — две дуги
    let n = 14;
    for sign in [-1.0f32, 1.0] {
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let t = -1.0 + 2.0 * i as f32 / n as f32;
                Pos2::new(ctr.x + t * w, ctr.y + sign * h * (1.0 - t * t))
            })
            .collect();
        p.add(Shape::line(pts, st));
    }
    if visible {
        p.circle_filled(ctr, 2.2, c);
    } else {
        p.line_segment([ctr + vec2(-6.0, 5.0), ctr + vec2(6.0, -5.0)], st);
    }
    resp
}

