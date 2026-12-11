//! Учебные примеры к домашнему заданию по начертательной геометрии (задачи 1–5):
//! решённые построения по данным одного из вариантов с пояснением к каждому шагу.
//!
//! Пример загружается как обычная сцена и открывается в пошаговом просмотре:
//! в начале — условие (`Scene::about`), на каждом шаге — пояснение объекта
//! (`Object::note`). Построения «живые»: исходные точки можно двигать, и
//! решение перестроится.

use crate::geom::*;
use crate::scene::*;

pub struct Example {
    /// Короткий идентификатор для ссылки `#example=…`.
    pub id: &'static str,
    /// Пункт меню.
    pub title: &'static str,
    pub build: fn() -> Scene,
}

pub const EXAMPLES: [Example; 6] = [
    Example {
        id: "hw1", title: "Задача 1 — треугольник на прямой, углы наклона (вар. 1)", build: task1
    },
    Example {
        id: "hw2", title: "Задача 2 — пирамида заданной высоты, вершина на прямой (вар. 1)", build: task2
    },
    Example {
        id: "hw3", title: "Задача 3 — высота, двугранный угол, натуральная величина (вар. 1)", build: task3
    },
    Example { id: "hw4a", title: "Задача 4а — сфера, конус и цилиндр (по вар. 6)", build: task4a },
    Example { id: "hw4b", title: "Задача 4б — тор и наклонный цилиндр (по вар. 21)", build: task4b },
    Example {
        id: "hw5", title: "Задача 5 — прямая ∩ конус, касательная плоскость и нормаль (вар. 1)", build: task5
    },
];

const BLUE: [u8; 3] = [70, 150, 220];
const ORANGE: [u8; 3] = [220, 140, 60];
const GREEN: [u8; 3] = [120, 180, 90];
const RED: [u8; 3] = [214, 60, 50];

/// Построитель сцены примера.
struct B {
    s: Scene,
}

impl B {
    fn new(about: &str) -> Self {
        let s = Scene { about: about.into(), ..Scene::default() };
        B { s }
    }
    fn add(&mut self, name: &str, def: Def, note: &str) -> Id {
        let id = self.s.add(name.into(), def);
        if let Some(o) = self.s.get_mut(id) {
            o.note = note.into();
        }
        id
    }
    fn pt(&mut self, name: &str, p: V3, note: &str) -> Id {
        self.add(name, Def::Point { p }, note)
    }
    /// Вспомогательный объект, который не показывается (и не входит в шаги просмотра).
    fn aux(&mut self, name: &str, def: Def) -> Id {
        let id = self.s.add(name.into(), def);
        if let Some(o) = self.s.get_mut(id) {
            o.visible = false;
        }
        id
    }
    fn color(&mut self, id: Id, c: [u8; 3]) {
        if let Some(o) = self.s.get_mut(id) {
            o.color = c;
        }
    }
    /// Перпендикуляр к плоскости `pl` через точку `p`: прямая пересечения двух плоскостей,
    /// перпендикулярных горизонтали `h` и фронтали `f` плоскости.
    fn perp(&mut self, name: &str, p: Id, h: Id, f: Id, note: &str) -> Id {
        let a = self.aux("", Def::PlanePerp { p, line: h });
        let b = self.aux("", Def::PlanePerp { p, line: f });
        self.add(name, Def::LinePP { a, b }, note)
    }
    /// Доп. плоскость проекций с осью, связанной с прямой `line` (∥ или ⊥ её проекции).
    fn aux_plane(&mut self, name: &str, parent: Option<Id>, line: Id, perp: bool, at: V3, note: &str) -> Id {
        let g = self.s.evaluate();
        let base = match parent {
            None => Frame::main(Proj::H),
            Some(id) => match g.get(&id) {
                Some(Geo::Aux(a)) => a.frame,
                _ => Frame::main(Proj::H),
            },
        };
        let p = base.st(at);
        // направление оси уточнится связью; начальное — произвольное
        let q = (p.0 + 40.0, p.1);
        let pts: Vec<V3> = g.values().filter_map(|x| x.as_point()).collect();
        let al = AuxAlign { line, to: None, perp, flip: false };
        let q = match align_dir(&al, &base, &g) {
            Some((du, dv)) => {
                let (du, dv) = if perp { (-dv, du) } else { (du, dv) };
                (p.0 + du * 40.0, p.1 + dv * 40.0)
            }
            None => q,
        };
        // округление: координаты оси хранятся в файле сцены
        let r = |x: f64| (x * 1000.0).round() / 1000.0;
        let (p, q) = ((r(p.0), r(p.1)), (r(q.0), r(q.1)));
        let side = base.auto_side(p, q, &pts);
        self.add(name, Def::AuxProj { base: Proj::H, parent, p: [p.0, p.1], q: [q.0, q.1], side, align: Some(al) }, note)
    }
}

/// Основание перпендикуляра из `p` на прямую `ab`.
fn foot(p: V3, a: V3, b: V3) -> V3 {
    let u = (b - a).normalized();
    a + u * (p - a).dot(u)
}

/// Задача 1 (вариант 1): равносторонний треугольник ABC, сторона BC на прямой MN.
fn task1() -> Scene {
    let (a, m, n) = (V3::new(60.0, 105.0, 70.0), V3::new(150.0, 60.0, 20.0), V3::new(0.0, 20.0, 20.0));
    let mut b = B::new(
        "Задача 1, вариант 1. Построить проекции равностороннего треугольника ABC, сторона BC \
         которого лежит на прямой MN; определить углы наклона высоты AH и плоскости треугольника \
         к плоскостям проекций π₁ и π₂. A(60; 105; 70), M(150; 60; 20), N(0; 20; 20).",
    );
    let ia = b.pt("A", a, "Вершина A по координатам.");
    let im = b.pt("M", m, "Точка M прямой.");
    let inn = b.pt("N", n, "Точка N прямой. У M и N одинаковые z = 20: MN — горизонталь, на π₁ она в натуральную величину.");
    let mn = b.add("m", Def::Line { a: im, b: inn }, "Прямая MN, на которой лежит сторона BC.");
    let beta = b.add(
        "β",
        Def::PlanePerp { p: ia, line: mn },
        "Плоскость β через A перпендикулярно MN. MN — горизонталь, поэтому β — горизонтально-проецирующая: её след на π₁ ⊥ M′N′.",
    );
    b.color(beta, GREEN);
    let ih = b.add("H", Def::PointLP { line: mn, plane: beta }, "H = MN ∩ β — основание высоты треугольника.");
    let ah = b.add(
        "h",
        Def::Segment { a: ia, b: ih },
        "Высота AH. Она перпендикулярна горизонтали MN, значит это линия ската плоскости треугольника.",
    );
    b.color(ah, RED);
    b.add(
        "AH₀",
        Def::TrueLen { seg: ah, field: RotPlane::Main(Proj::H), flip: false },
        "Метод прямоугольного треугольника на π₁: гипотенуза — натуральная величина AH, угол α — наклон AH к π₁. \
         AH — линия ската, поэтому α — это и угол наклона плоскости треугольника к π₁.",
    );
    b.add(
        "AH₀″",
        Def::TrueLen { seg: ah, field: RotPlane::Main(Proj::V), flip: false },
        "Тот же треугольник на π₂: угол β — наклон высоты AH к π₂.",
    );
    let hp = foot(a, m, n);
    let half = (a - hp).len() / 3f64.sqrt();
    let u = (n - m).normalized();
    let ib =
        b.pt("B", hp - u * half, "BH = AH/√3 (половина стороны). Отрезок откладываем от H′ по M′N′: MN ∥ π₁, длины на ней неискажены.");
    let ic = b.pt("C", hp + u * half, "HC = BH — вторая вершина на MN.");
    let tri = b.add("ABC", Def::Plane3P { a: ia, b: ib, c: ic }, "Искомый треугольник ABC.");
    b.color(tri, BLUE);
    // угол плоскости с π₂: фронталь и линия ската относительно π₂
    let lvl = b.aux("", Def::PlaneLevel { axis: Axis::Y, value: a.y });
    let f = b.add(
        "f",
        Def::LinePP { a: tri, b: lvl },
        "Фронталь f плоскости треугольника через A (сечение фронтальной плоскостью уровня y = 105).",
    );
    let g_pl = b.aux("", Def::PlanePerp { p: ia, line: f });
    let g = b.add(
        "g",
        Def::LinePP { a: tri, b: g_pl },
        "Линия ската g относительно π₂: прямая плоскости, перпендикулярная фронтали (g″ ⊥ f″).",
    );
    let ik = b.add("K", Def::PointLL { a: g, b: mn }, "K = g ∩ MN.");
    let ak = b.add("k", Def::Segment { a: ia, b: ik }, "Отрезок AK линии ската.");
    b.color(ak, RED);
    b.add(
        "AK₀″",
        Def::TrueLen { seg: ak, field: RotPlane::Main(Proj::V), flip: false },
        "Прямоугольный треугольник на π₂: угол β между AK и π₂ — угол наклона плоскости треугольника к π₂. Углы подписаны на чертеже и в свойствах объектов.",
    );
    b.s
}

/// Задача 2 (вариант 1): пирамида SABC высотой 80, вершина S на прямой EF.
fn task2() -> Scene {
    let (pa, pb, pc) = (V3::new(140.0, 30.0, 80.0), V3::new(25.0, 45.0, 40.0), V3::new(85.0, 140.0, 20.0));
    let (pe, pf) = (V3::new(70.0, 80.0, 60.0), V3::new(25.0, 125.0, 105.0));
    let mut b = B::new(
        "Задача 2, вариант 1. Построить проекции пирамиды SABC высотой 80 мм, вершина S которой \
         лежит на прямой EF (без преобразования чертежа). A(140; 30; 80), B(25; 45; 40), C(85; 140; 20), \
         E(70; 80; 60), F(25; 125; 105). Идея: S — точка пересечения EF с плоскостью, параллельной \
         основанию и удалённой от него на 80 мм.",
    );
    let ia = b.pt("A", pa, "Вершины основания по координатам.");
    let ib = b.pt("B", pb, "");
    let ic = b.pt("C", pc, "");
    let alpha = b.add("α", Def::Plane3P { a: ia, b: ib, c: ic }, "Плоскость основания α(ABC).");
    b.color(alpha, BLUE);
    let ie = b.pt("E", pe, "");
    let iff = b.pt("F", pf, "");
    let ef = b.add("e", Def::Line { a: ie, b: iff }, "Прямая EF, на которой лежит вершина S.");
    let lz = b.aux("", Def::PlaneLevel { axis: Axis::Z, value: pa.z });
    let h = b.add("h", Def::LinePP { a: alpha, b: lz }, "Горизонталь h плоскости α через A.");
    let ly = b.aux("", Def::PlaneLevel { axis: Axis::Y, value: pa.y });
    let f = b.add("f", Def::LinePP { a: alpha, b: ly }, "Фронталь f плоскости α через A.");
    let nl = b.perp("n", ia, h, f, "Перпендикуляр n к α из A: n′ ⊥ h′, n″ ⊥ f″.");
    b.color(nl, RED);
    // точка D на перпендикуляре в 80 мм от A — со стороны, где плоскость пересекает EF
    let nv = (pb - pa).cross(pc - pa).normalized();
    let t_of = |sg: f64| {
        let d = (pf - pe).dot(nv);
        (sg * 80.0 - (pe - pa).dot(nv)) / d
    };
    let sg = if (t_of(1.0) - 0.5).abs() <= (t_of(-1.0) - 0.5).abs() { 1.0 } else { -1.0 };
    let id = b.pt(
        "D",
        pa + nv * (80.0 * sg),
        "На перпендикуляре отложено AD = 80 мм: натуральная величина AD — гипотенуза прямоугольного треугольника (следующий шаг).",
    );
    let ad = b.add("d", Def::Segment { a: ia, b: id }, "Отрезок AD на перпендикуляре.");
    b.add(
        "AD₀",
        Def::TrueLen { seg: ad, field: RotPlane::Main(Proj::H), flip: false },
        "Проверка методом прямоугольного треугольника: |AD| = 80.",
    );
    let beta = b.add("β", Def::PlanePar { p: id, plane: alpha }, "Плоскость β ∥ α через D — все её точки удалены от основания на 80 мм.");
    b.color(beta, GREEN);
    let is = b.add(
        "S",
        Def::PointLP { line: ef, plane: beta },
        "S = EF ∩ β — вершина пирамиды (пересечение прямой с плоскостью общего положения).",
    );
    let pyr = b.add("Φ", Def::Pyramid { base: vec![ia, ib, ic], apex: is }, "Искомая пирамида SABC с учётом видимости рёбер.");
    b.color(pyr, BLUE);
    b.s
}

/// Задача 3 (вариант 1): высота и двугранный угол — заменой плоскостей проекций,
/// натуральная величина основания и угол ребра с основанием — вращением вокруг горизонтали.
fn task3() -> Scene {
    let (pa, pb, pc, ps) = (V3::new(80.0, 10.0, 20.0), V3::new(0.0, 30.0, 30.0), V3::new(50.0, 40.0, 10.0), V3::new(30.0, 50.0, 50.0));
    let mut b = B::new(
        "Задача 3, вариант 1. Пирамида SABC: A(80; 10; 20), B(0; 30; 30), C(50; 40; 10), S(30; 50; 50). \
         Способом замены плоскостей проекций найти 1) высоту пирамиды, 2) угол между гранью SAB и основанием; \
         вращением вокруг линии уровня — 3) натуральную величину основания ABC, 4) угол между ребром SA и основанием.",
    );
    let ia = b.pt("A", pa, "");
    let ib = b.pt("B", pb, "");
    let ic = b.pt("C", pc, "");
    let is = b.pt("S", ps, "");
    let pyr = b.add("Φ", Def::Pyramid { base: vec![ia, ib, ic], apex: is }, "Пирамида SABC.");
    b.color(pyr, BLUE);
    let alpha = b.aux("α", Def::Plane3P { a: ia, b: ib, c: ic });
    // 1) высота: π₄ ⊥ горизонтали — основание становится проецирующим
    let i1 = b.pt("1", (pb + pc) * 0.5, "Точка 1 на BC на высоте точки A (z = 20).");
    let h = b.add("h", Def::Segment { a: ia, b: i1 }, "Горизонталь h = A1 плоскости основания.");
    b.color(h, GREEN);
    b.aux_plane(
        "π₄",
        None,
        h,
        true,
        pa + V3::new(45.0, -20.0, 0.0),
        "1) π₄ ⊥ π₁, ось x₁₄ ⊥ h′. На π₄ горизонталь — точка, а основание ABC — прямая (вырождается).",
    );
    let lz = b.aux("", Def::PlaneLevel { axis: Axis::Y, value: pb.y });
    let f = b.aux("f", Def::LinePP { a: alpha, b: lz });
    let nl = b.perp("n", is, h, f, "Перпендикуляр из S к основанию: n′ ⊥ h′, n″ ⊥ f″ (на π₄ он ⊥ прямой основания).");
    b.color(nl, RED);
    let io = b.add("O", Def::PointLP { line: nl, plane: alpha }, "O — основание высоты.");
    let so = b.add("SO", Def::Segment { a: is, b: io }, "Высота SO. На π₄ она проецируется в натуральную величину (SO ∥ π₄).");
    b.color(so, RED);
    // 2) двугранный угол при ребре AB: AB — прямая уровня на π₅, точка на π₆
    let ab = b.aux("AB", Def::Segment { a: ia, b: ib });
    let p5 = b.aux_plane(
        "π₅",
        None,
        ab,
        false,
        pa + V3::new(0.0, 75.0, 0.0),
        "2) π₅ ∥ AB (x₁₅ ∥ A′B′): ребро AB проецируется на π₅ в натуральную величину.",
    );
    b.aux_plane(
        "π₆",
        Some(p5),
        ab,
        true,
        pb + V3::new(-40.0, 10.0, 0.0),
        "π₆ ⊥ AB (x₅₆ ⊥ AᵛBᵛ): ребро AB — точка, грани SAB и ABC — прямые; угол между ними — искомый двугранный угол.",
    );
    // 3) натуральная величина ABC вращением вокруг горизонтали h
    let al = |p| Def::PointAlign { p, plane: alpha, onto: Proj::H, level: Some(ia), flip: false, frac: 1.0, back: false };
    let b0 = b.add("B₀", al(ib), "3) Вращение вокруг горизонтали h до положения ∥ π₁: B движется по окружности в плоскости ⊥ h; радиус — натуральная величина расстояния до h.");
    let c0 = b.add("C₀", al(ic), "Точка C — так же. Точки A и 1 лежат на оси вращения и остаются на месте.");
    let t0 = b.add("ABC₀", Def::Plane3P { a: ia, b: b0, c: c0 }, "Натуральная величина основания: A′B₀′C₀′.");
    b.color(t0, GREEN);
    // 4) угол SA с основанием: треугольник SAO вращением вокруг его горизонтали
    let sao = b.aux("σ", Def::Plane3P { a: is, b: ia, c: io });
    let al2 = |p| Def::PointAlign { p, plane: sao, onto: Proj::H, level: Some(ia), flip: false, frac: 1.0, back: false };
    let s0 = b.add("S₀", al2(is), "4) Угол SA с основанием — угол при A в прямоугольном треугольнике SAO. Поворачиваем его вокруг горизонтали через A до положения ∥ π₁.");
    let o0 = b.add("O₀", al2(io), "Основание высоты O в повёрнутом положении.");
    let sa0 = b.add("s₀", Def::Segment { a: ia, b: s0 }, "A′S₀′ — натуральная величина ребра SA.");
    b.color(sa0, RED);
    let oa0 = b.add("o₀", Def::Segment { a: ia, b: o0 }, "A′O₀′ — проекция ребра на основание; угол S₀′A′O₀′ — искомый.");
    b.color(oa0, RED);
    b.s
}

/// Окружность уровня с центром `c`.
fn circle(b: &mut B, name: &str, center: &str, c: V3, axis: Axis, r: f64) -> Id {
    let ic = b.aux(center, Def::Point { p: c });
    b.aux(name, Def::Circle { c: ic, axis, r })
}

/// Задача 4а (по варианту 6): сфера, конус и вертикальный цилиндр.
fn task4a() -> Scene {
    let mut b = B::new(
        "Задача 4а (по варианту 6: Dк = 140, Xк = 35, Yк = 0, Xц = 40, Yц = 40; сфера Ø160, цилиндр Ø60). \
         Построить проекции линий пересечения поверхностей. Конус и сфера соосны относительно вертикали — \
         их рассекают горизонтальные плоскости уровня (каждая режет обе по окружностям). Цилиндр ⊥ π₁ — \
         проецирующий: на π₁ линия пересечения совпадает с его окружностью, вторые проекции точек находят по \
         параллелям сферы. Шаги посредников листаются в свойствах линии (◀ ▶).",
    );
    let o = V3::new(110.0, 75.0, 0.0);
    let io = b.pt("O", o, "Центр сферы.");
    let sph = b.add("Σ", Def::Sphere { c: io, r: 80.0 }, "Сфера Ø160 (в задании — полусфера над π₁).");
    b.color(sph, GREEN);
    let k1 = circle(&mut b, "k₁", "K₁", o + V3::new(-35.0, 0.0, 0.0), Axis::Z, 70.0);
    // усечённый конус Dк = 140, dк = 50, высота 100 ⇒ вершина на высоте 100·70/45
    let is = b.pt(
        "S",
        o + V3::new(-35.0, 0.0, 100.0 * 70.0 / 45.0),
        "Вершина конуса Dк = 140, dк = 50 на высоте 100 (продолжение образующих до вершины).",
    );
    let cone = b.add("Λ", Def::SurfCone { dir: k1, apex: is }, "Конус: основание Ø140 на π₁, ось смещена на Xк = 35 от центра сферы.");
    b.color(cone, BLUE);
    b.add(
        "l",
        Def::SurfInter { a: sph, b: cone, method: InterMethod::Planes(Axis::Z), meds: 4, step: 0 },
        "Линия пересечения сферы и конуса: горизонтальные плоскости Γ режут сферу и конус по окружностям; \
         точки пересечения окружностей на π₁ — точки линии. Опорные точки — на главном меридиане (высшая и низшая).",
    );
    let k2 = circle(&mut b, "k₂", "K₂", o + V3::new(40.0, 40.0, 0.0), Axis::Z, 30.0);
    let g0 = b.aux("G₀", Def::Point { p: o + V3::new(40.0, 40.0, 0.0) });
    let g1 = b.aux("G₁", Def::Point { p: o + V3::new(40.0, 40.0, 100.0) });
    let genr = b.aux("g", Def::Segment { a: g0, b: g1 });
    let cyl = b.add("Φ", Def::SurfCyl { dir: k2, genr, bound: None }, "Цилиндр Ø60 высотой 100, ось ⊥ π₁ (Xц = 40, Yц = 40).");
    b.color(cyl, ORANGE);
    b.add(
        "m",
        Def::SurfInter { a: sph, b: cyl, method: InterMethod::Projecting, meds: 4, step: 0 },
        "Цилиндр — проецирующий: горизонтальная проекция линии m — дуга его окружности. Через её точки \
         проводим фронтальные плоскости уровня: они режут сферу по окружностям, на которых и лежат точки m.",
    );
    b.s
}

/// Задача 4б (по варианту 21): тор и наклонный цилиндр — эксцентрические сферы.
fn task4b() -> Scene {
    let mut b = B::new(
        "Задача 4б (по варианту 21: Dт = 80, Rт = 60, Dц = 60, ось цилиндра под 60°). Построить линию \
         пересечения тора и цилиндра. Ось тора ⊥ π₂, ось цилиндра лежит во фронтальной плоскости симметрии тора, \
         но не пересекает ось тора — концентрические сферы не годятся. Способ эксцентрических сфер: \
         фронтально-проецирующая плоскость через ось тора режет его по окружности; сфера через эту окружность \
         с центром на оси цилиндра режет цилиндр по окружности; на π₂ обе окружности — отрезки.",
    );
    let o = V3::new(130.0, 60.0, 0.0);
    let io = b.pt("O", o, "Центр тора.");
    let tor = b.add(
        "Θ",
        Def::Torus { c: io, axis: Axis::Y, big: 60.0, small: 40.0 },
        "Тор: ось ⊥ π₂, радиус образующей окружности 40 (Dт = 80), радиус центров Rт = 60.",
    );
    b.color(tor, GREEN);
    let (s60, c60) = (60f64.to_radians().sin(), 60f64.to_radians().cos());
    let d = V3::new(c60, 0.0, -s60); // вниз к тору
    let perp = V3::new(s60, 0.0, c60);
    let top = o + V3::new(-55.0, 0.0, 85.0) - d * 35.0;
    let iq = b.pt("Q", top, "Центр верхнего основания цилиндра.");
    let qa = b.aux("Q₁", Def::Point { p: top + perp * 30.0 });
    let qb = b.aux("Q₂", Def::Point { p: top + V3::Y * 30.0 });
    let k = b.aux("k", Def::CircleCPP { c: iq, a: qa, b: qb });
    let g1 = b.aux("Q₀", Def::Point { p: top + d * 90.0 });
    let genr = b.aux("g", Def::Segment { a: iq, b: g1 });
    let cyl = b.add(
        "Φ",
        Def::SurfCyl { dir: k, genr, bound: None },
        "Цилиндр Ø60, ось наклонена к π₁ под 60° и лежит во фронтальной плоскости через центр тора.",
    );
    b.color(cyl, ORANGE);
    b.add(
        "l",
        Def::SurfInter { a: tor, b: cyl, method: InterMethod::Eccentric, meds: 3, step: 0 },
        "Линия пересечения способом эксцентрических сфер: для каждой окружности тора — своя сфера с центром Oₖ на оси цилиндра. \
         Шаги листаются в свойствах (◀ ▶).",
    );
    b.s
}

/// Задача 5 (вариант 1): прямая AB ∩ конус, касательная плоскость и нормаль в точке K.
fn task5() -> Scene {
    let mut b = B::new(
        "Задача 5, вариант 1. 1) Построить точки пересечения прямой AB с конусом (высота 120, основание Ø100 \
         на высоте 10, ось x = 90, y = 60). 2) Построить касательную плоскость и нормаль к конусу в одной из точек. \
         A(155; 45; 125), B(20; 115; 20).",
    );
    let n = V3::new(90.0, 60.0, 10.0);
    let inn = b.pt("N", n, "Центр основания конуса.");
    let k = b.aux("k", Def::Circle { c: inn, axis: Axis::Z, r: 50.0 });
    let is = b.pt("S", n + V3::new(0.0, 0.0, 120.0), "Вершина конуса.");
    let cone = b.add("Λ", Def::SurfCone { dir: k, apex: is }, "Конус: основание Ø100, высота 120.");
    b.color(cone, BLUE);
    let ia = b.pt("A", V3::new(155.0, 45.0, 125.0), "");
    let ib = b.pt("B", V3::new(20.0, 115.0, 20.0), "");
    let ab = b.add("a", Def::Segment { a: ia, b: ib }, "Прямая AB.");
    let ik = b.add(
        "K",
        Def::PointLS { line: ab, surf: cone, index: 0 },
        "1) Через AB проводят вспомогательную плоскость через вершину S — она режет конус по двум образующим \
         (простейшее сечение). Точки пересечения образующих с AB — точки входа K и выхода L.",
    );
    b.color(ik, RED);
    let il = b.add("L", Def::PointLS { line: ab, surf: cone, index: 1 }, "Точка выхода L. Видимость AB меняется в K и L.");
    b.color(il, RED);
    let sk = b.add("s", Def::Line { a: is, b: ik }, "2) Образующая SK — первая прямая касательной плоскости.");
    let base = b.aux("π₀", Def::PlaneLevel { axis: Axis::Z, value: n.z });
    let ig = b.add("G", Def::PointLP { line: sk, plane: base }, "G — точка образующей SK на окружности основания.");
    let ng = b.aux("", Def::Segment { a: inn, b: ig });
    let ng_perp = b.aux("", Def::PlanePerp { p: ig, line: ng });
    let t = b.add("t", Def::LinePP { a: base, b: ng_perp }, "Касательная t к окружности основания в G: горизонталь, t′ ⊥ N′G′.");
    let tau = b.add("τ", Def::PlaneLL { a: sk, b: t }, "Касательная плоскость τ(SK, t): касается конуса вдоль всей образующей SK.");
    b.color(tau, GREEN);
    let nl = b.perp("n", ik, t, sk, "Нормаль n в K перпендикулярна τ: n ⊥ t (горизонталь τ, n′ ⊥ t′) и n ⊥ SK.");
    b.color(nl, RED);
    b.s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geo(s: &Scene, name: &str) -> Geo {
        let g = s.evaluate();
        let o = s.objects.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{name}"));
        g[&o.id].clone()
    }

    #[test]
    fn examples_build_without_errors() {
        for ex in EXAMPLES.iter() {
            let s = (ex.build)();
            assert!(!s.about.is_empty(), "{}", ex.title);
            let g = s.evaluate();
            for o in &s.objects {
                if let Some(Geo::Invalid(e)) = g.get(&o.id) {
                    panic!("{}: {} — {}", ex.title, o.name, e);
                }
            }
            // пример сохраняется и читается обратно
            let json = serde_json::to_string(&s).unwrap();
            let back: Scene = serde_json::from_str(&json).unwrap();
            assert_eq!(back, s);
        }
    }

    #[test]
    fn task1_equilateral() {
        let s = task1();
        let p = |n: &str| geo(&s, n).as_point().unwrap();
        let (a, bb, c) = (p("A"), p("B"), p("C"));
        let (ab, bc, ca) = ((a - bb).len(), (bb - c).len(), (c - a).len());
        assert!((ab - bc).abs() < 1e-9 && (bc - ca).abs() < 1e-9);
    }

    #[test]
    fn task2_height_80() {
        let s = task2();
        let p = |n: &str| geo(&s, n).as_point().unwrap();
        let pl = Plane3::from_points(p("A"), p("B"), p("C")).unwrap();
        assert!((pl.signed_dist(p("S")).abs() - 80.0).abs() < 1e-6);
    }

    #[test]
    fn task3_true_shape_and_height() {
        let s = task3();
        let p = |n: &str| geo(&s, n).as_point().unwrap();
        let (a, bb, c) = (p("A"), p("B"), p("C"));
        assert!(((p("B₀") - a).len() - (bb - a).len()).abs() < 1e-6);
        assert!(((p("C₀") - p("B₀")).len() - (c - bb).len()).abs() < 1e-6);
        assert!((p("B₀").z - a.z).abs() < 1e-6 && (p("C₀").z - a.z).abs() < 1e-6);
        let pl = Plane3::from_points(a, bb, c).unwrap();
        assert!(((p("S") - p("O")).len() - pl.signed_dist(p("S")).abs()).abs() < 1e-6);
    }

    #[test]
    fn task5_normal_and_tangent() {
        let s = task5();
        let k = geo(&s, "K").as_point().unwrap();
        let tau = geo(&s, "τ").as_plane().unwrap();
        assert!(tau.signed_dist(k).abs() < 1e-6);
        let Geo::Line(n) = geo(&s, "n") else { panic!("n") };
        assert!(n.d.normalized().cross(tau.n.normalized()).len() < 1e-6);
    }

    #[test]
    fn intersections_have_mediators() {
        for f in [task4a, task4b] {
            let s = f();
            let g = s.evaluate();
            for o in s.objects.iter().filter(|o| matches!(o.def, Def::SurfInter { .. })) {
                let r = crate::mediators::for_object(&s, &g, o.id).expect("построение");
                match &*r {
                    Ok(bd) => assert!(bd.steps.len() >= 3, "{}: {} шагов", o.name, bd.steps.len()),
                    Err(e) => panic!("{}: {e}", o.name),
                }
            }
        }
    }
}
