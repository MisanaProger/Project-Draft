//! Тесты главного окна: построения через инструменты.
use super::*;

fn id(app: &DgApp, name: &str) -> Id {
    app.scene.objects.iter().find(|o| o.name == name).unwrap().id
}

/// Совпавшие проекции точек: понятный отказ; вырожденное ограничение не мешает остальным.
#[test]
fn dir_pts_coincident_projections() {
    let mut app = DgApp { scene: Scene::demo_constraints(), ..Default::default() };
    let (ke, a, c) = (id(&app, "KE"), id(&app, "A"), id(&app, "C"));
    // C′ ≡ A′
    let pa = app.scene.evaluate()[&a].as_point().unwrap();
    if let Some(Object { def: Def::Point { p }, .. }) = app.scene.get_mut(c) {
        p.x = pa.x;
        p.y = pa.y;
    }
    let n = app.scene.constraints.len();
    app.set_tool(Tool::Parallel);
    for o in [ke, a, c] {
        app.handle_pick(Some(o), Some(Proj::H));
    }
    assert_eq!(app.scene.constraints.len(), n);
    assert!(app.form.message.as_ref().is_some_and(|m| m.1.contains("совпадают")));
    // в π₂ проекции различны — ограничение создаётся
    app.form.reset_input();
    for o in [ke, a, c] {
        app.handle_pick(Some(o), Some(Proj::V));
    }
    assert_eq!(app.scene.constraints.len(), n + 1, "{:?}", app.form.message);
    // вырожденное ограничение (точки совпали в поле) не останавливает решатель
    let mut s = Scene::demo_constraints();
    let (a, c, ke) = (
        s.objects.iter().find(|o| o.name == "A").unwrap().id,
        s.objects.iter().find(|o| o.name == "C").unwrap().id,
        s.objects.iter().find(|o| o.name == "KE").unwrap().id,
    );
    if let Some(Object { def: Def::Point { p }, .. }) = s.get_mut(c) {
        p.x = pa.x;
        p.y = pa.y;
    }
    s.constraints.clear();
    s.add_constraint(CKind::DirPts { line: ke, p: a, q: c, perp: false }, Proj::H);
    let ab = s.objects.iter().find(|o| o.name == "AB").unwrap().id;
    let len = s.add_constraint(CKind::Length { seg: ab, value: 77.0 }, Proj::H);
    constraints::solve(&mut s, &[]);
    let g = s.evaluate();
    let lc = s.constraints.iter().find(|x| x.id == len).unwrap();
    assert!(constraints::error(lc, &g).unwrap() <= constraints::SATISFIED);
}

/// Точка щелчками при нескольких плоскостях: сначала исходная плоскость, затем
/// вторая; второй щелчок переносится на линию связи.
#[test]
fn ordered_point_clicks() {
    let click = |e: (f64, f64)| Click2D { obj: None, obj_proj: None, proj: Proj::H, uv: (0.0, 0.0), raw: (0.0, 0.0), epure: e };
    let p = V3::new(37.0, 21.0, 14.0);
    // пара π₁–π₄, текущая π₄: первый щелчок — в поле π₄
    let mut app = DgApp { scene: Scene::demo_aux(), ..Default::default() };
    let geo = app.scene.evaluate();
    let p4 = app.scene.objects.iter().find(|o| o.def.kind() == Kind::Aux).unwrap().id;
    app.set_tool(Tool::Point);
    app.set_cur_plane(PlaneRef::Aux(p4));
    app.form.pt_axis = Some((PlaneRef::Main(Proj::H), PlaneRef::Aux(p4)));
    let Some(Geo::Aux(a4)) = geo.get(&p4) else { panic!() };
    let (f1, f4) = (a4.base_frame, a4.frame);
    let n0 = app.scene.objects.len();
    app.handle_click_2d(click(f4.epure_of(p)), &geo);
    assert_eq!(app.scene.objects.len(), n0);
    // второй щелчок — мимо линии связи (сдвиг вдоль оси): берётся только расстояние от оси
    let e = f1.epure_of(p);
    app.handle_click_2d(click((e.0 + f4.du.0 * 7.0, e.1 + f4.du.1 * 7.0)), &geo);
    let q = app.scene.objects.last().unwrap();
    let Def::Point { p: got } = q.def else { panic!() };
    assert!((got - p).len() < 0.6, "{got:?}");
    // пара π₁–π₂, текущая π₂: сначала π₂, затем π₁
    app.set_cur_plane(PlaneRef::Main(Proj::V));
    app.form.pt_axis = Some((PlaneRef::Main(Proj::H), PlaneRef::Main(Proj::V)));
    let (fh, fv) = (crate::scene::Frame::main(Proj::H), crate::scene::Frame::main(Proj::V));
    app.handle_click_2d(click(fv.epure_of(p)), &geo);
    let e = fh.epure_of(p);
    app.handle_click_2d(click((e.0 + 5.0, e.1)), &geo);
    let Def::Point { p: got } = app.scene.objects.last().unwrap().def else { panic!() };
    assert!((got - p).len() < 0.6, "{got:?}");
}

/// Способ вращения: отрезок AB вокруг горизонтально-проецирующей оси через A до
/// положения ∥ оси x — во фронтальной проекции натуральная величина.
#[test]
fn rotate_segment_true_length() {
    let mut app = DgApp { scene: Scene::demo_aux(), ..Default::default() };
    let (a, ab) = (id(&app, "A"), id(&app, "AB"));
    app.set_tool(Tool::Rotate);
    app.handle_pick(Some(a), Some(Proj::H));
    app.handle_pick(Some(ab), Some(Proj::H));
    assert_eq!(app.form.slots, vec![a, ab], "{:?}", app.form.message);
    app.form.rot_angle = app.rot_align_angle().unwrap();
    app.create_object();
    let g = app.scene.evaluate();
    let b1 = id(&app, "B₁");
    let seg = app.scene.objects.iter().find(|o| o.name == "AB₁").expect("отрезок AB₁");
    assert!(matches!(seg.def, Def::Segment { .. }));
    let (pa, pb) = (g[&a].as_point().unwrap(), g[&b1].as_point().unwrap());
    let pb0 = g[&id(&app, "B")].as_point().unwrap();
    // y одинаковы (A′B₁′ ∥ x), z у B не изменилась, длина A″B₁″ = |AB|
    assert!((pa.y - pb.y).abs() < 1e-6);
    assert!((pb.z - pb0.z).abs() < 1e-9);
    let front = (pa.x - pb.x).hypot(pa.z - pb.z);
    assert!((front - (pb0 - pa).len()).abs() < 1e-6);
    // повторный поворот даёт B₂
    app.set_tool(Tool::Rotate);
    app.handle_pick(Some(a), Some(Proj::H));
    app.handle_pick(Some(b1), Some(Proj::H));
    app.form.rot_angle = 30.0;
    app.create_object();
    assert!(app.scene.objects.iter().any(|o| o.name == "B₂"));
}

/// Метод прямоугольного треугольника: гипотенуза — натуральная величина отрезка,
/// угол — наклон к плоскости проекций; построение не попадает в 3D.
#[test]
fn right_triangle_method() {
    let (pa, pb) = (V3::new(10.0, 20.0, 5.0), V3::new(50.0, 40.0, 35.0));
    let (mut app, v) = pts_scene(&[("A", pa), ("B", pb)]);
    let ab = app.scene.add("AB".into(), Def::Segment { a: v[0], b: v[1] });
    app.set_tool(Tool::TrueLen);
    app.handle_pick(Some(ab), Some(Proj::H));
    let t1 = app.scene.objects.last().unwrap();
    assert!(matches!(t1.def, Def::TrueLen { field: RotPlane::Main(Proj::H), .. }), "{:?}", app.form.message);
    assert_eq!(t1.name, "|AB|");
    assert_eq!(t1.def.kind(), Kind::Epure);
    let t1 = t1.id;
    app.handle_pick(Some(ab), Some(Proj::V));
    let t2 = app.scene.objects.last().unwrap().id;
    assert_eq!(o_name(&app.scene, t2), "|AB|′");
    let g = app.scene.evaluate();
    let d2 = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    let true_len = (pb - pa).len();
    for (t, dz, ang) in [(t1, 30.0, 30f64.atan2(40f64.hypot(20.0))), (t2, 20.0, 20f64.atan2(40f64.hypot(30.0)))] {
        let Some(Geo::Flat(segs, false)) = g.get(&t) else { panic!("{:?}", g.get(&t)) };
        assert_eq!(segs.len(), 3);
        // катет-проекция, катет Δ ⊥ ему, гипотенуза = |AB|
        let (proj, leg, hyp) = (segs[0], segs[1], segs[2]);
        assert!((d2(leg.0, leg.1) - dz).abs() < 1e-9);
        assert!((d2(hyp.0, hyp.1) - true_len).abs() < 1e-9);
        let (u, w) = ((proj.1.0 - proj.0.0, proj.1.1 - proj.0.1), (leg.1.0 - leg.0.0, leg.1.1 - leg.0.1));
        assert!((u.0 * w.0 + u.1 * w.1).abs() < 1e-9);
        let Def::TrueLen { seg, field, flip } = app.scene.get(t).unwrap().def else { panic!() };
        let Some(Geo::Segment(a, b)) = g.get(&seg) else { panic!() };
        let tri = true_len_tri(&field.frame(&g).unwrap(), *a, *b, flip);
        assert!((tri.angle - ang.to_degrees()).abs() < 1e-9 && (tri.len - true_len).abs() < 1e-9);
    }
    // следует за точками
    if let Def::Point { p } = &mut app.scene.get_mut(v[1]).unwrap().def {
        p.z = 5.0; // AB ∥ π₁: Δz = 0, угол 0, гипотенуза = проекция
    }
    let g = app.scene.evaluate();
    let Some(Geo::Flat(segs, _)) = g.get(&t1) else { panic!() };
    assert!(d2(segs[1].0, segs[1].1) < 1e-9 && (d2(segs[2].0, segs[2].1) - d2(segs[0].0, segs[0].1)).abs() < 1e-9);
}

/// Линии построения: концы — проекции точек (следуют за ними) или места эпюра,
/// цепочкой; в 3D не строятся. Флажок «только на эпюре» у обычных объектов.
#[test]
fn construction_lines_epure_only() {
    let (mut app, v) = pts_scene(&[("A", V3::new(30.0, 20.0, 40.0)), ("B", V3::new(70.0, 10.0, 15.0))]);
    app.set_tool(Tool::EpLine);
    let click = |obj: Option<Id>, pr: Option<Proj>, w: (f64, f64)| Click2D {
        obj,
        obj_proj: pr,
        proj: Proj::H,
        uv: (0.0, 0.0),
        raw: (0.0, 0.0),
        epure: w,
    };
    app.handle_click_2d(click(Some(v[0]), Some(Proj::V), (0.0, 0.0)), &HashMap::new()); // A″
    app.handle_click_2d(click(None, None, (12.3, 40.1)), &HashMap::new()); // место
    app.handle_click_2d(click(Some(v[1]), Some(Proj::H), (0.0, 0.0)), &HashMap::new()); // B′
    let lines: Vec<&Object> = app.scene.objects.iter().filter(|o| matches!(o.def, Def::EpLine { .. })).collect();
    assert_eq!(lines.len(), 2, "{:?}", app.form.message);
    assert!(lines.iter().all(|o| o.def.kind() == Kind::Epure));
    assert!(matches!(lines[0].def, Def::EpLine { a: EpPt::On(x, RotPlane::Main(Proj::V)), b: EpPt::Fixed([12.5, 40.0]), .. } if x == v[0]));
    assert!(matches!(lines[1].def, Def::EpLine { a: EpPt::Fixed(_), b: EpPt::On(x, RotPlane::Main(Proj::H)), .. } if x == v[1]));
    let (l1, l2) = (lines[0].id, lines[1].id);
    // A″ = (−x, −z) на эпюре
    let g = app.scene.evaluate();
    let Some(Geo::Flat(s1, _)) = g.get(&l1) else { panic!() };
    assert_eq!(s1[0].0, (-30.0, -40.0));
    // точку двигаем — конец линии следует
    if let Def::Point { p } = &mut app.scene.get_mut(v[1]).unwrap().def {
        p.x = 90.0;
    }
    let g = app.scene.evaluate();
    let Some(Geo::Flat(s2, _)) = g.get(&l2) else { panic!() };
    assert_eq!(s2[0].1, (-90.0, 10.0));
    // Esc завершает цепочку
    assert!(app.form.busy());
    app.form.reset_input();
    assert!(!app.form.busy());
    // удаление точки удаляет привязанные линии
    app.scene.remove_cascade(v[0]);
    assert!(app.scene.get(l1).is_none() && app.scene.get(l2).is_some());
    // флажок «только на эпюре» сохраняется, старые файлы без него читаются
    app.scene.get_mut(v[1]).unwrap().hide3d = true;
    let js = serde_json::to_string(&app.scene).unwrap();
    let back: Scene = serde_json::from_str(&js).unwrap();
    assert!(back.get(v[1]).unwrap().hide3d);
    let old: Scene = serde_json::from_str(&js.replace(",\"hide3d\":true", "").replace(",\"hide3d\":false", "")).unwrap();
    assert!(!old.get(v[1]).unwrap().hide3d);
}

/// Способ совмещения: треугольник ABC плоскости общего положения совмещается с π₁
/// вокруг горизонтального следа — A₀B₀C₀ в натуральную величину; другая сторона,
/// промежуточное положение, линия уровня, обратный поворот.
#[test]
fn alignment_true_shape() {
    let (pa, pb, pc) = (V3::new(80.0, 10.0, 15.0), V3::new(40.0, 45.0, 50.0), V3::new(15.0, 20.0, 30.0));
    let (mut app, v) = pts_scene(&[("A", pa), ("B", pb), ("C", pc)]);
    let al = app.scene.add("α".into(), Def::Plane3P { a: v[0], b: v[1], c: v[2] });
    let ab = app.scene.add("AB".into(), Def::Segment { a: v[0], b: v[1] });
    app.set_tool(Tool::Align);
    app.handle_pick(Some(al), Some(Proj::H)); // плоскость
    app.handle_pick(Some(al), Some(Proj::H)); // и она же — объект
    app.handle_pick(Some(ab), Some(Proj::H));
    assert_eq!(app.form.slots, vec![al, al, ab], "{:?}", app.form.message);
    app.create_object();
    let g = app.scene.evaluate();
    let p = |app: &DgApp, n: &str| app.scene.evaluate()[&id(app, n)].as_point().unwrap_or_else(|| panic!("{n}"));
    for n in ["A₀", "B₀", "C₀"] {
        assert!(p(&app, n).z.abs() < 1e-9, "{n} лежит в π₁");
    }
    let side = |app: &DgApp, x: &str, y: &str| (p(app, x) - p(app, y)).len();
    assert!((side(&app, "A₀", "B₀") - (pa - pb).len()).abs() < 1e-9);
    assert!((side(&app, "B₀", "C₀") - (pb - pc).len()).abs() < 1e-9);
    assert!((side(&app, "C₀", "A₀") - (pc - pa).len()).abs() < 1e-9);
    assert!(matches!(app.scene.get(id(&app, "α₀")).unwrap().def, Def::Plane3P { .. }));
    assert!(matches!(app.scene.get(id(&app, "A₀B₀")).unwrap().def, Def::Segment { .. }));
    assert!(matches!(g[&id(&app, "α₀")], Geo::Plane(pl, _) if pl.n.z.abs() > 1.0 - 1e-9));
    // точка на горизонтальном следе остаётся на месте; путь точки ⊥ следу в π₁
    let Geo::Plane(pl, _) = g[&al] else { panic!() };
    let (axis, _) = crate::scene::align_axis(pl, Proj::H, 0.0, false).unwrap();
    let a0 = p(&app, "A₀");
    let d = a0 - pa;
    assert!((d.x * axis.d.x + d.y * axis.d.y).abs() < 1e-9, "A′A₀′ ⊥ h₀");
    // другая сторона — зеркально относительно следа, натуральная величина та же
    let a0_small = a0;
    app.select_one(id(&app, "A₀"), None);
    for o in &mut app.scene.objects {
        if let Def::PointAlign { flip, .. } = &mut o.def {
            *flip = true;
        }
    }
    let a0f = p(&app, "A₀");
    assert!(a0f.z.abs() < 1e-9 && (a0f - a0_small).len() > 1.0);
    assert!((side(&app, "A₀", "B₀") - (pa - pb).len()).abs() < 1e-9);
    // половина поворота: точка на окружности вокруг следа, не в π₁
    for o in &mut app.scene.objects {
        if let Def::PointAlign { flip, frac, .. } = &mut o.def {
            *flip = false;
            *frac = 0.5;
        }
    }
    let half = p(&app, "A₀");
    let foot = axis.p + axis.d * axis.d.dot(pa - axis.p);
    assert!(half.z.abs() > 1.0 && ((half - foot).len() - (pa - foot).len()).abs() < 1e-9);

    // вокруг фронтали через B с π₂: совмещённые точки на фронтальной плоскости y = y_B
    let (mut app, v) = pts_scene(&[("A", pa), ("B", pb), ("C", pc)]);
    let al = app.scene.add("α".into(), Def::Plane3P { a: v[0], b: v[1], c: v[2] });
    app.set_tool(Tool::Align);
    app.form.align_onto = Proj::V;
    app.form.align_level = true;
    for id in [al, v[1], v[0], v[1], v[2]] {
        app.handle_pick(Some(id), Some(Proj::V));
    }
    app.create_object();
    assert!((p(&app, "B₀") - pb).len() < 1e-9, "B на оси — на месте");
    for n in ["A₀", "B₀", "C₀"] {
        assert!((p(&app, n).y - pb.y).abs() < 1e-9);
    }
    assert!(((p(&app, "A₀") - p(&app, "C₀")).len() - (pa - pc).len()).abs() < 1e-9);

    // обратная задача: точка в совмещённой плоскости возвращается на α
    let (mut app, v) = pts_scene(&[("A", pa), ("B", pb), ("C", pc), ("K", V3::new(50.0, 30.0, 0.0))]);
    let al = app.scene.add("α".into(), Def::Plane3P { a: v[0], b: v[1], c: v[2] });
    app.set_tool(Tool::Align);
    app.form.align_back = true;
    app.handle_pick(Some(al), Some(Proj::H));
    app.handle_pick(Some(v[3]), Some(Proj::H));
    app.create_object();
    let k1 = p(&app, "K₁");
    assert!(pl.signed_dist(k1).abs() < 1e-9, "K₁ на плоскости α");
    // и совмещение K₁ снова даёт K
    app.set_tool(Tool::Align);
    app.form.align_back = false;
    app.handle_pick(Some(al), Some(Proj::H));
    app.handle_pick(Some(id(&app, "K₁")), Some(Proj::H));
    app.create_object();
    assert!((p(&app, "K₁₀") - V3::new(50.0, 30.0, 0.0)).len() < 1e-9);

    // плоскость уровня совмещать не нужно
    let (mut app, v) = pts_scene(&[("A", V3::new(0.0, 0.0, 10.0)), ("B", V3::new(10.0, 0.0, 10.0)), ("C", V3::new(0.0, 10.0, 10.0))]);
    let al = app.scene.add("α".into(), Def::Plane3P { a: v[0], b: v[1], c: v[2] });
    let a0 =
        app.scene.add("A₀".into(), Def::PointAlign { p: v[0], plane: al, onto: Proj::H, level: None, flip: false, frac: 1.0, back: false });
    assert!(matches!(app.scene.evaluate().get(&a0), Some(Geo::Invalid(e)) if e.contains("параллельна")));
}

/// Инструменты позиционных задач: сечение, прямая ∩ поверхность (все точки сразу),
/// пересечение поверхностей, натуральная величина сечения.
#[test]
fn surface_position_tools() {
    let (mut app, p) = pts_scene(&[
        ("O", V3::new(0.0, 0.0, 30.0)),
        ("A", V3::new(-40.0, 0.0, 20.0)),
        ("B", V3::new(40.0, 0.0, 40.0)),
        ("C", V3::new(0.0, 30.0, 30.0)),
        ("D", V3::new(-50.0, 2.0, 31.0)),
        ("E", V3::new(50.0, 3.0, 29.0)),
    ]);
    app.scene.add("Σ".into(), Def::Sphere { c: p[0], r: 20.0 });
    let sph = id(&app, "Σ");
    let pl = build(&mut app, Tool::Plane3, &[p[1], p[2], p[3]]);
    let sec = build(&mut app, Tool::SurfPlane, &[sph, pl]);
    let g = app.scene.evaluate();
    assert!(matches!(&g[&sec], Geo::Curves(v) if v.len() == 1 && v[0].1), "{:?}", app.form.message);
    // прямая DE протыкает сферу — две точки
    let de = build(&mut app, Tool::Segment, &[p[4], p[5]]);
    let before = app.scene.objects.len();
    build(&mut app, Tool::LineSurf, &[de, sph]);
    assert_eq!(app.scene.objects.len(), before + 2, "{:?}", app.form.message);
    let g = app.scene.evaluate();
    for o in &app.scene.objects[before..] {
        let q = g[&o.id].as_point().unwrap();
        assert!(((q - V3::new(0.0, 0.0, 30.0)).len() - 20.0).abs() < 0.3);
    }
    // натуральная величина сечения из свойств: сечение большого круга сферы — окружность R = 20
    app.scene.add("m₀".into(), Def::SectionTrue { sect: sec, onto: Proj::H, flip: false });
    let g = app.scene.evaluate();
    let Geo::Flat(segs, _) = &g[&id(&app, "m₀")] else { panic!() };
    let len: f64 = segs.iter().map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).sum();
    let Geo::Curves(c) = &g[&sec] else { panic!() };
    let r = len / std::f64::consts::TAU;
    assert!((r - crate::sections::poly_len(&c[0].0, true) / std::f64::consts::TAU).abs() < 1e-6);
}

/// Призма и пирамида щелчками, развёртка: площадь развёртки = площадь поверхности тела;
/// сечение пирамиды и точки на ней работают как с поверхностью.
#[test]
fn polyhedra_and_unfold() {
    let (mut app, p) = pts_scene(&[
        ("A", V3::new(0.0, 0.0, 0.0)),
        ("B", V3::new(40.0, 0.0, 0.0)),
        ("C", V3::new(20.0, 30.0, 0.0)),
        ("S", V3::new(20.0, 10.0, 40.0)),
        ("A₁", V3::new(5.0, 5.0, 30.0)),
        ("D", V3::new(-10.0, 10.0, 20.0)),
        ("E", V3::new(50.0, 12.0, 18.0)),
    ]);
    app.set_tool(Tool::Pyramid);
    for id in [p[0], p[1], p[2], p[0], p[3]] {
        app.handle_pick(Some(id), Some(Proj::H));
    }
    let pyr = app.scene.objects.last().unwrap().id;
    let g = app.scene.evaluate();
    let Some(Geo::Poly(pg)) = g.get(&pyr) else { panic!("{:?}", app.form.message) };
    assert_eq!((pg.faces.len(), pg.edges().len()), (4, 6));
    app.set_tool(Tool::Prism);
    for id in [p[0], p[1], p[2], p[0], p[4]] {
        app.handle_pick(Some(id), Some(Proj::H));
    }
    let pr = app.scene.objects.last().unwrap().id;
    let g = app.scene.evaluate();
    let Some(Geo::Poly(pp)) = g.get(&pr) else { panic!("{:?}", app.form.message) };
    assert_eq!((pp.faces.len(), pp.edges().len()), (5, 9));
    // развёртки
    for solid in [pyr, pr] {
        app.set_tool(Tool::Unfold);
        app.handle_pick(Some(solid), Some(Proj::H));
        let u = app.scene.objects.last().unwrap().id;
        let g = app.scene.evaluate();
        let (Some(Geo::Sheet(sh)), Some(Geo::Poly(pg))) = (g.get(&u), g.get(&solid)) else { panic!("{:?}", app.form.message) };
        let area: f64 = pg.tris().iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).len() / 2.0).sum();
        assert!((sh.area() - area).abs() < 1e-6 * area, "{} {area}", sh.area());
        // под чертежом: ниже поля π₁
        assert!(sh.outline.iter().all(|(a, b)| a.1 > 30.0 && b.1 > 30.0));
    }
    // прямая через пирамиду — две точки
    let de = build(&mut app, Tool::Segment, &[p[5], p[6]]);
    let before = app.scene.objects.len();
    build(&mut app, Tool::LineSurf, &[de, pyr]);
    assert_eq!(app.scene.objects.len(), before + 2, "{:?}", app.form.message);
}

fn pts_scene(pts: &[(&str, V3)]) -> (DgApp, Vec<Id>) {
    let mut s = Scene::default();
    let ids = pts.iter().map(|(n, p)| s.add(n.to_string(), Def::Point { p: *p })).collect();
    (DgApp { scene: s, ..Default::default() }, ids)
}
fn build(app: &mut DgApp, tool: Tool, picks: &[Id]) -> Id {
    app.set_tool(tool);
    for id in picks {
        app.handle_pick(Some(*id), Some(Proj::H));
    }
    if !app.form.slots.is_empty() {
        app.create_object();
    }
    let o = app.scene.objects.last().unwrap();
    assert!(!picks.contains(&o.id), "объект не создан: {:?}", app.form.message);
    o.id
}

/// Окружность по центру, точке и плоскости; дуги через три точки и по центру.
#[test]
fn circles_and_arcs() {
    let (c, a, b) = (V3::new(50.0, 30.0, 20.0), V3::new(80.0, 30.0, 40.0), V3::new(50.0, 60.0, 20.0));
    let (mut app, v) = pts_scene(&[("O", c), ("A", a), ("B", b)]);
    let r = (a - c).len();
    let nrm = (a - c).cross(b - c).normalized();
    app.form.circle_mode = CircleMode::CenterPoint;
    let k = build(&mut app, Tool::Circle, &v);
    let g = app.scene.evaluate();
    let (pts, closed) = g[&k].as_path().unwrap();
    assert!(closed && (pts[0] - a).len() < 1e-9);
    for p in &pts {
        assert!(((*p - c).len() - r).abs() < 1e-9 && (*p - c).dot(nrm).abs() < 1e-9);
    }
    // дуга по центру: от A до луча OB — четверть окружности (OA ⊥ OB), большая — три четверти
    app.form.arc_mode = ArcMode::Center;
    let arc = build(&mut app, Tool::Arc, &v);
    let len = |app: &DgApp, id: Id| {
        let (p, _) = app.scene.evaluate()[&id].as_path().unwrap();
        (p.windows(2).map(|w| (w[1] - w[0]).len()).sum::<f64>(), p[0], p[p.len() - 1])
    };
    let (l, p0, p1) = len(&app, arc);
    assert!((l - r * std::f64::consts::FRAC_PI_2).abs() < 0.01 * r, "{l}");
    assert!((p0 - a).len() < 1e-9 && (p1 - (c + (b - c).normalized() * r)).len() < 1e-9);
    if let Def::ArcC { big, .. } = &mut app.scene.get_mut(arc).unwrap().def {
        *big = true;
    }
    let (l2, _, p2) = len(&app, arc);
    assert!((l2 - r * 1.5 * std::f64::consts::PI).abs() < 0.01 * r && (p2 - p1).len() < 1e-9, "{l2}");
    // дуга через три точки проходит через среднюю
    let m = c + ((a - c).normalized() * -1.0 + nrm * 0.0) * r; // диаметрально противоположная A
    let (mut app, v) = pts_scene(&[("A", a), ("M", (a + m) * 0.5 + (b - c).normalized() * r), ("C", m)]);
    app.form.arc_mode = ArcMode::ThreePoints;
    let arc = build(&mut app, Tool::Arc, &v);
    let g = app.scene.evaluate();
    let (p, closed) = g[&arc].as_path().unwrap();
    let mid = g[&v[1]].as_point().unwrap();
    assert!(!closed && (p[0] - a).len() < 1e-9 && (p[p.len() - 1] - m).len() < 1e-9);
    assert!(p.iter().map(|q| (*q - mid).len()).fold(f64::INFINITY, f64::min) < 0.05 * r);
    // вторая точка с другой стороны — дуга идёт через неё (другая половина окружности)
    if let Def::Point { p } = &mut app.scene.get_mut(v[1]).unwrap().def {
        *p = (a + m) * 0.5 - (b - c).normalized() * r;
    }
    let g = app.scene.evaluate();
    let (p, _) = g[&arc].as_path().unwrap();
    let mid = g[&v[1]].as_point().unwrap();
    assert!(p.iter().map(|q| (*q - mid).len()).fold(f64::INFINITY, f64::min) < 0.05 * r);
}

/// Сфера через точку и эллипсоид.
#[test]
fn sphere_through_point_and_ellipsoid() {
    let (mut app, v) = pts_scene(&[("O", V3::new(50.0, 40.0, 30.0)), ("A", V3::new(50.0, 40.0, 55.0))]);
    app.form.surf_mode = SurfMode::SphereCP;
    let sph = build(&mut app, Tool::NonRuled, &v);
    let g = app.scene.evaluate();
    let Some(Geo::Surface(sg)) = g.get(&sph) else { panic!() };
    assert!(sg.points().all(|p| ((*p - V3::new(50.0, 40.0, 30.0)).len() - 25.0).abs() < 1e-9));
    app.form.surf_mode = SurfMode::Ellipsoid;
    app.set_tool(Tool::NonRuled);
    app.form.semi = [40.0, 20.0, 10.0];
    app.handle_pick(Some(v[0]), Some(Proj::H));
    let e = app.scene.objects.last().unwrap().id;
    assert!(matches!(app.scene.get(e).unwrap().def, Def::Ellipsoid { .. }), "{:?}", app.form.message);
    let g = app.scene.evaluate();
    let Some(Geo::Surface(sg)) = g.get(&e) else { panic!() };
    for p in sg.points() {
        let d = *p - V3::new(50.0, 40.0, 30.0);
        assert!(((d.x / 40.0).powi(2) + (d.y / 20.0).powi(2) + (d.z / 10.0).powi(2) - 1.0).abs() < 1e-9);
    }
}

/// Поверхность по трём сечениям-окружностям и кинематическая поверхность
/// по одной и по двум направляющим.
#[test]
fn loft_and_sweep() {
    let mut s = Scene::default();
    let mut circ = Vec::new();
    for (i, (z, r)) in [(10.0, 20.0), (30.0, 35.0), (50.0, 15.0)].iter().enumerate() {
        let c = s.add(format!("O{i}"), Def::Point { p: V3::new(50.0, 40.0, *z) });
        circ.push(s.add(format!("k{i}"), Def::Circle { c, axis: Axis::Z, r: *r }));
    }
    let mut app = DgApp { scene: s, ..Default::default() };
    let loft = build(&mut app, Tool::Loft, &circ);
    let g = app.scene.evaluate();
    let Some(Geo::Surface(sg)) = g.get(&loft) else { panic!("{:?}", g.get(&loft)) };
    assert!(sg.closed_u && !sg.ruled);
    let rad = |p: V3| (p.x - 50.0).hypot(p.y - 40.0);
    let nv = sg.nv();
    for col in &sg.grid {
        assert!((rad(col[0]) - 20.0).abs() < 1e-6 && (col[0].z - 10.0).abs() < 1e-9);
        assert!((rad(col[nv - 1]) - 15.0).abs() < 1e-6 && (col[nv - 1].z - 50.0).abs() < 1e-9);
        // проходит через среднее сечение
        assert!(col.iter().any(|p| (p.z - 30.0).abs() < 1e-9 && (rad(*p) - 35.0).abs() < 1e-6));
    }
    // повторный щелчок убирает сечение
    app.set_tool(Tool::Loft);
    app.handle_pick(Some(circ[0]), Some(Proj::H));
    app.handle_pick(Some(circ[1]), Some(Proj::H));
    app.handle_pick(Some(circ[0]), Some(Proj::H));
    assert_eq!(app.form.slots, vec![circ[1]]);
    app.create_object();
    assert!(app.form.message.as_ref().is_some_and(|m| !m.0));

    // кинематическая: сечение — отрезок AB, направляющие из A и из B
    let (a, b) = (V3::new(80.0, 20.0, 10.0), V3::new(20.0, 20.0, 10.0));
    let (a2, b2) = (V3::new(80.0, 60.0, 40.0), V3::new(30.0, 50.0, 20.0));
    let (mut app, v) = pts_scene(&[("A", a), ("B", b), ("A₂", a2), ("B₂", b2)]);
    app.scene.add("AB".into(), Def::Segment { a: v[0], b: v[1] });
    let ab = app.scene.objects.last().unwrap().id;
    let ga = app.scene.add("g".into(), Def::Segment { a: v[0], b: v[2] });
    let gb = app.scene.add("h".into(), Def::Segment { a: v[3], b: v[1] }); // задом наперёд
    // одна направляющая — параллельный перенос
    app.set_tool(Tool::Sweep);
    app.handle_pick(Some(ab), Some(Proj::H));
    app.handle_pick(Some(ga), Some(Proj::H));
    assert_eq!(app.form.slots.len(), 2, "не строится сразу — можно добавить направляющие");
    app.create_object();
    let sw1 = app.scene.objects.last().unwrap().id;
    let g = app.scene.evaluate();
    let Some(Geo::Surface(sg)) = g.get(&sw1) else { panic!("{:?}", app.form.message) };
    let last = sg.nv() - 1;
    assert!((sg.grid[0][last] - a2).len() < 1e-6);
    assert!((sg.grid[sg.nu() - 1][last] - (b + (a2 - a))).len() < 1e-6);
    // две направляющие: концы сечения скользят по обеим
    let sw2 = build(&mut app, Tool::Sweep, &[ab, ga, gb]);
    assert!(matches!(&app.scene.get(sw2).unwrap().def, Def::SurfSweep { guides, .. } if guides.len() == 2));
    let g = app.scene.evaluate();
    let Some(Geo::Surface(sg)) = g.get(&sw2) else { panic!() };
    let (nu, last) = (sg.nu(), sg.nv() - 1);
    assert!((sg.grid[0][last] - a2).len() < 1e-6 && (sg.grid[nu - 1][last] - b2).len() < 1e-6);
    for j in 0..=last {
        let t = j as f64 / last as f64;
        assert!((sg.grid[0][j] - (a + (a2 - a) * t)).len() < 1e-6);
        assert!((sg.grid[nu - 1][j] - (b + (b2 - b) * t)).len() < 1e-6);
    }
}

/// Кривая Безье по щелчкам: проходит через крайние точки, касается опорной ломаной,
/// следует за опорными точками; щелчок по первой точке замыкает кривую.
#[test]
fn bezier_by_clicks() {
    let mut s = Scene::default();
    let pa = V3::new(80.0, 10.0, 10.0);
    let pb = V3::new(60.0, 50.0, 60.0);
    let pc = V3::new(30.0, 50.0, 60.0);
    let pd = V3::new(10.0, 10.0, 20.0);
    let v: Vec<Id> = [("A", pa), ("B", pb), ("C", pc), ("D", pd)].iter().map(|(n, p)| s.add(n.to_string(), Def::Point { p: *p })).collect();
    let mut app = DgApp { scene: s, ..Default::default() };
    app.set_tool(Tool::Bezier);
    for id in &v {
        app.handle_pick(Some(*id), Some(Proj::V));
    }
    app.create_object();
    let b = app.scene.objects.last().unwrap();
    assert!(matches!(&b.def, Def::Bezier { pts } if *pts == v), "{:?}", app.form.message);
    let bid = b.id;
    let g = app.scene.evaluate();
    let (pts, closed) = g[&bid].as_path().unwrap();
    assert!(!closed);
    assert!((pts[0] - pa).len() < 1e-9 && (pts[pts.len() - 1] - pd).len() < 1e-9);
    // кубическая: B(1/2) = (A + 3B + 3C + D) / 8; касательная в начале ∥ AB
    let mid = pts[pts.len() / 2];
    assert!((mid - (pa + pb * 3.0 + pc * 3.0 + pd) * 0.125).len() < 1e-9);
    let t0 = (pts[1] - pts[0]).normalized();
    assert!((t0 - (pb - pa).normalized()).len() < 0.05);
    // перемещение опорной точки меняет кривую
    if let Def::Point { p } = &mut app.scene.get_mut(v[1]).unwrap().def {
        p.z = 0.0;
    }
    let g2 = app.scene.evaluate();
    assert!((g2[&bid].as_path().unwrap().0[pts.len() / 2] - mid).len() > 1.0);
    // замыкание щелчком по первой точке
    app.set_tool(Tool::Bezier);
    for id in [v[0], v[1], v[2], v[0]] {
        app.handle_pick(Some(id), Some(Proj::V));
    }
    let b2 = app.scene.objects.last().unwrap();
    assert!(matches!(&b2.def, Def::Bezier { pts } if pts.len() == 4 && pts[3] == v[0]));
    assert!(app.scene.evaluate()[&b2.id].as_path().is_some());
    assert!(app.scene.describe(&b2.def).contains("Безье 3-й степени"), "{}", app.scene.describe(&b2.def));
}

/// Кривая по уравнениям: винтовая линия из готовых, проверка формул, отсчёт от точки.
#[test]
fn curve_by_equations() {
    let mut app = DgApp { scene: Scene::default(), ..Default::default() };
    app.set_tool(Tool::CurveEq);
    assert_eq!(app.form.eq[0], EQ_PRESETS[0].1[0], "по умолчанию — винтовая линия");
    app.create_object();
    let h = app.scene.objects.last().expect("винтовая линия").id;
    let g = app.scene.evaluate();
    let (pts, closed) = g[&h].as_path().unwrap();
    assert!(!closed);
    // все точки на цилиндре R = 25 с осью (50, 40), шаг 4·2π
    for p in &pts {
        assert!(((p.x - 50.0).hypot(p.y - 40.0) - 25.0).abs() < 1e-9);
    }
    assert!((pts[0] - V3::new(75.0, 40.0, 10.0)).len() < 1e-9);
    assert!((pts[pts.len() - 1].z - (10.0 + 16.0 * std::f64::consts::PI)).abs() < 1e-9);
    // замкнутая окружность распознаётся
    app.set_tool(Tool::CurveEq);
    app.form.set_eq_preset(2);
    app.create_object();
    let c = app.scene.objects.last().unwrap().id;
    assert!(app.scene.evaluate()[&c].as_path().unwrap().1, "окружность замкнута");
    // ошибка в формуле — объект не создаётся
    let n = app.scene.objects.len();
    app.set_tool(Tool::CurveEq);
    app.form.eq[1] = "40 + sin(".into();
    app.create_object();
    assert_eq!(app.scene.objects.len(), n);
    assert!(app.form.message.as_ref().is_some_and(|m| !m.0 && m.1.starts_with("y(t)")), "{:?}", app.form.message);
    app.form.eq_t = ["0".into(), "t".into()];
    app.form.eq[1] = "0".into();
    app.create_object();
    assert_eq!(app.scene.objects.len(), n);
    // отсчёт от точки: кривая следует за точкой
    let o = app.scene.add("O".into(), Def::Point { p: V3::new(10.0, 20.0, 30.0) });
    app.set_tool(Tool::CurveEq);
    app.form.eq = ["10cos(t)".into(), "10sin(t)".into(), "2t".into()];
    app.form.eq_t = ["0".into(), "2pi".into()];
    app.form.eq_origin = true;
    app.handle_pick(Some(o), Some(Proj::H));
    let e = app.scene.objects.last().unwrap();
    assert!(matches!(e.def, Def::CurveEq { origin: Some(x), .. } if x == o), "{:?}", app.form.message);
    let e = e.id;
    let first = |app: &DgApp| app.scene.evaluate()[&e].as_path().unwrap().0[0];
    assert!((first(&app) - V3::new(20.0, 20.0, 30.0)).len() < 1e-9);
    if let Def::Point { p } = &mut app.scene.get_mut(o).unwrap().def {
        p.x = 0.0;
    }
    assert!((first(&app) - V3::new(10.0, 20.0, 30.0)).len() < 1e-9);
    // удаление точки удаляет и кривую
    app.scene.remove_cascade(o);
    assert!(app.scene.get(e).is_none());
}

/// Несколько объектов вращаются вместе: параллелограмм ABCD из четырёх отрезков
/// вокруг внешней точки O — общие вершины поворачиваются один раз, фигура остаётся
/// параллелограммом; ограничение на одну сторону поворачивает всю фигуру.
#[test]
fn rotate_parallelogram_together() {
    let mut s = Scene::default();
    let pa = V3::new(20.0, 10.0, 30.0);
    let pb = V3::new(60.0, 15.0, 40.0);
    let pc = V3::new(80.0, 40.0, 25.0);
    let pd = pa + pc - pb;
    let o = s.add("O".into(), Def::Point { p: V3::new(5.0, 5.0, 5.0) });
    let v: Vec<Id> = [("A", pa), ("B", pb), ("C", pc), ("D", pd)].iter().map(|(n, p)| s.add(n.to_string(), Def::Point { p: *p })).collect();
    let sides: Vec<Id> = (0..4)
        .map(|i| {
            let (a, b) = (v[i], v[(i + 1) % 4]);
            let n = format!("{}{}", o_name(&s, a), o_name(&s, b));
            s.add(n, Def::Segment { a, b })
        })
        .collect();
    let before = s.evaluate();
    let n0 = s.objects.len();
    let mut app = DgApp { scene: s, ..Default::default() };
    app.set_tool(Tool::Rotate);
    app.handle_pick(Some(o), Some(Proj::H));
    for sd in &sides {
        app.handle_pick(Some(*sd), Some(Proj::H));
    }
    // повторный щелчок убирает объект, ещё один — возвращает
    app.handle_pick(Some(sides[2]), Some(Proj::H));
    assert_eq!(app.form.slots.len(), 4);
    app.handle_pick(Some(sides[2]), Some(Proj::H));
    assert_eq!(app.form.slots.len(), 5, "{:?}", app.form.message);
    assert_eq!(app.rot_preview(&before).len(), 4, "по дуге на каждую вершину");
    app.form.rot_angle = 40.0;
    app.create_object();
    // 4 новые точки + 4 стороны
    assert_eq!(app.scene.objects.len(), n0 + 8, "{:?}", app.form.message);
    assert_eq!(app.sel.len(), 4);
    let g = app.scene.evaluate();
    let p = |n: &str| g[&id(&app, n)].as_point().unwrap();
    for (sn, a, b) in [("A₁B₁", "A₁", "B₁"), ("B₁C₁", "B₁", "C₁"), ("C₁D₁", "C₁", "D₁"), ("D₁A₁", "D₁", "A₁")]
    {
        let Def::Segment { a: sa, b: sb } = app.scene.get(id(&app, sn)).unwrap().def else { panic!("{sn}") };
        assert_eq!((sa, sb), (id(&app, a), id(&app, b)), "{sn} соединяет общие повёрнутые вершины");
    }
    // форма сохранена: длины сторон, параллелограмм, высоты z не меняются (ось ⊥ π₁)
    for (x, y) in [("A", "B"), ("B", "C"), ("C", "D"), ("D", "A")] {
        let (x1, y1) = (format!("{x}₁"), format!("{y}₁"));
        assert!(((p(&x1) - p(&y1)).len() - (p(x) - p(y)).len()).abs() < 1e-9);
        assert!((p(&x1).z - p(x).z).abs() < 1e-9);
    }
    assert!((p("A₁") + p("C₁") - p("B₁") - p("D₁")).len() < 1e-9);
    // одна сторона ∥ x в π₁ — поворачивается вся фигура одним углом
    app.set_tool(Tool::Horizontal);
    app.handle_pick(Some(id(&app, "A₁B₁")), Some(Proj::H));
    constraints::solve(&mut app.scene, &[]);
    let g = app.scene.evaluate();
    let p = |n: &str| g[&id(&app, n)].as_point().unwrap();
    assert!((p("A₁").y - p("B₁").y).abs() < 1e-6, "A′₁B′₁ ∥ x");
    assert!((p("C₁").y - p("D₁").y).abs() < 1e-6, "C′₁D′₁ тоже ∥ x");
    assert!((p("A₁") + p("C₁") - p("B₁") - p("D₁")).len() < 1e-6, "по-прежнему параллелограмм");
    let angles: Vec<f64> = app
        .scene
        .objects
        .iter()
        .filter_map(|o| match o.def {
            Def::PointRot { angle, .. } => Some(angle),
            _ => None,
        })
        .collect();
    assert_eq!(angles.len(), 4);
    assert!(angles.iter().all(|a| (a - angles[0]).abs() < 1e-9) && (angles[0] - 40.0).abs() > 1.0, "{angles:?}");
    for n in ["O", "A", "B", "C", "D"] {
        let i = id(&app, n);
        assert!((g[&i].as_point().unwrap() - before[&i].as_point().unwrap()).len() < 1e-6, "{n} сдвинулась");
    }
}

/// Треугольник ABC (три стороны и плоскость ABC) вокруг своей вершины A:
/// A остаётся, B и C поворачиваются по одному разу, все объекты на общих вершинах.
#[test]
fn rotate_triangle_together() {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(70.0, 20.0, 10.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 50.0, 45.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(15.0, 15.0, 30.0) });
    let ab = s.add("AB".into(), Def::Segment { a, b });
    let bc = s.add("BC".into(), Def::Segment { a: b, b: c });
    let ca = s.add("CA".into(), Def::Segment { a: c, b: a });
    let abc = s.add("ABC".into(), Def::Plane3P { a, b, c });
    let n0 = s.objects.len();
    let before = s.evaluate();
    let mut app = DgApp { scene: s, ..Default::default() };
    app.set_tool(Tool::Rotate);
    app.set_cur_plane(PlaneRef::Main(Proj::V)); // ось ⊥ π₂
    app.handle_pick(Some(a), Some(Proj::V));
    for o in [ab, bc, ca, abc] {
        app.handle_pick(Some(o), Some(Proj::V));
    }
    app.handle_pick(Some(a), Some(Proj::V)); // центр не становится объектом
    assert_eq!(app.form.slots, vec![a, ab, bc, ca, abc]);
    app.form.rot_angle = -65.0;
    app.create_object();
    assert_eq!(app.scene.objects.len(), n0 + 2 + 4, "B₁, C₁ и четыре объекта: {:?}", app.form.message);
    assert!(!app.scene.objects.iter().any(|o| o.name == "A₁"), "центр не поворачивается");
    let (b1, c1) = (id(&app, "B₁"), id(&app, "C₁"));
    let def = |n: &str| app.scene.get(id(&app, n)).unwrap().def.clone();
    assert!(matches!(def("AB₁"), Def::Segment { a: x, b: y } if x == a && y == b1));
    assert!(matches!(def("B₁C₁"), Def::Segment { a: x, b: y } if x == b1 && y == c1));
    assert!(matches!(def("C₁A"), Def::Segment { a: x, b: y } if x == c1 && y == a));
    assert!(matches!(def("AB₁C₁"), Def::Plane3P { a: x, b: y, c: z } if x == a && y == b1 && z == c1));
    let g = app.scene.evaluate();
    let p = |i: Id| g[&i].as_point().unwrap();
    // треугольник конгруэнтен, y (удаление от π₂) не изменились
    let side = |x: Id, y: Id| (p(x) - p(y)).len();
    assert!((side(a, b1) - side(a, b)).abs() < 1e-9);
    assert!((side(b1, c1) - side(b, c)).abs() < 1e-9);
    assert!((side(c1, a) - side(c, a)).abs() < 1e-9);
    assert!((p(b1).y - p(b).y).abs() < 1e-9 && (p(c1).y - p(c).y).abs() < 1e-9);
    // фронтальная проекция повёрнута на один угол для обеих вершин
    let ang = |x: V3| (x.z - p(a).z).atan2(x.x - p(a).x);
    let d1 = ang(p(b1)) - ang(p(b));
    let d2 = ang(p(c1)) - ang(p(c));
    let w = |d: f64| (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    assert!((w(d1 - d2)).abs() < 1e-9 && w(d1).abs() > 0.5);
    assert!(g.contains_key(&id(&app, "AB₁C₁")));
    let _ = before;
}

/// Угол поворота подбирается решателем по ограничениям ∥ / ⊥ / ∥ оси на повёрнутый
/// отрезок; исходные точки остаются на месте.
#[test]
fn rotation_angle_by_constraints() {
    let setup = || {
        let mut app = DgApp { scene: Scene::demo_aux(), ..Default::default() };
        let (a, ab) = (id(&app, "A"), id(&app, "AB"));
        app.set_tool(Tool::Rotate);
        app.handle_pick(Some(a), Some(Proj::H));
        app.handle_pick(Some(ab), Some(Proj::H));
        app.form.rot_angle = 10.0;
        app.create_object();
        app
    };
    let dir_h = |app: &DgApp, n: &str| {
        let g = app.scene.evaluate();
        let l = g[&id(app, n)].as_line().unwrap();
        let (u, v) = Proj::H.uv(l.d);
        let k = u.hypot(v);
        (u / k, v / k)
    };
    let angle = |app: &DgApp| match app.scene.get(id(app, "B₁")).unwrap().def {
        Def::PointRot { angle, .. } => angle,
        _ => panic!(),
    };
    let before = Scene::demo_aux().evaluate();
    let still = |app: &DgApp| {
        let g = app.scene.evaluate();
        for n in ["A", "B"] {
            let i = id(app, n);
            assert!((g[&i].as_point().unwrap() - before[&i].as_point().unwrap()).len() < 1e-6, "{n} сдвинулась");
        }
    };
    // ∥ оси x (горизонтальность в π₁)
    let mut app = setup();
    let ab1 = id(&app, "AB₁");
    app.set_tool(Tool::Horizontal);
    app.handle_pick(Some(ab1), Some(Proj::H));
    constraints::solve(&mut app.scene, &[]);
    assert!(dir_h(&app, "AB₁").1.abs() < 1e-6, "{:?} {:?}", dir_h(&app, "AB₁"), app.form.message);
    assert!((angle(&app) - 10.0).abs() > 1.0);
    still(&app);
    // ⊥ исходному отрезку в π₁: поворот на ±90°
    let mut app = setup();
    let (ab, ab1) = (id(&app, "AB"), id(&app, "AB₁"));
    app.set_tool(Tool::Perp);
    app.handle_pick(Some(ab1), Some(Proj::H));
    app.handle_pick(Some(ab), Some(Proj::H));
    constraints::solve(&mut app.scene, &[]);
    let (d0, d1) = (dir_h(&app, "AB"), dir_h(&app, "AB₁"));
    assert!((d0.0 * d1.0 + d0.1 * d1.1).abs() < 1e-6, "{:?}", app.form.message);
    assert!((angle(&app).abs() - 90.0).abs() < 1e-3, "{}", angle(&app));
    still(&app);
    // ∥ исходному: угол 0 (или 180)
    let mut app = setup();
    let (ab, ab1) = (id(&app, "AB"), id(&app, "AB₁"));
    app.set_tool(Tool::Parallel);
    app.handle_pick(Some(ab1), Some(Proj::H));
    app.handle_pick(Some(ab), Some(Proj::H));
    constraints::solve(&mut app.scene, &[]);
    let a = angle(&app).rem_euclid(180.0);
    assert!(!(1e-3..=180.0 - 1e-3).contains(&a), "{}", angle(&app));
    still(&app);
}

/// Меню замены плоскостей: оси всех пар смежных плоскостей, выбор делает плоскость текущей.
#[test]
fn plane_menu_axes() {
    let mut app = DgApp { scene: Scene::demo_aux(), ..Default::default() };
    let geo = app.scene.evaluate();
    let axes = app.all_axes(&geo);
    assert_eq!(axes.len(), 3); // x₁₂, x₁₄, x₄₅
    let p4 = app.scene.objects.iter().find(|o| o.def.kind() == Kind::Aux).unwrap().id;
    assert_eq!(axes[1], (PlaneRef::Main(Proj::H), PlaneRef::Aux(p4)));
    app.open_plane_menu(&geo);
    assert_eq!(app.plane_menu, Some((0, 0)));
    app.apply_plane_menu(axes[2], 0);
    assert_eq!(app.cur_plane(), PlaneRef::Aux(p4));
    assert_eq!(app.form.pt_axis, Some(axes[2]));
    assert!(app.plane_menu.is_none());
    app.open_plane_menu(&geo);
    assert_eq!(app.plane_menu, Some((2, 0)));
    let ov = app.overlay(&geo, &work_box(&geo));
    assert_eq!(ov.hl_planes.len(), 2);
    assert!(ov.hl_planes[0].1 && !ov.hl_planes[1].1);
}

/// ∥ / ⊥ по прямой и двум точкам — щелчками в разном порядке и через предвыбор.
#[test]
fn dir_pts_via_clicks() {
    for perp in [false, true] {
        let tool = if perp { Tool::Perp } else { Tool::Parallel };
        for order in [[0usize, 1, 2], [1, 2, 0], [1, 0, 2]] {
            for pre in [false, true] {
                let mut app = DgApp { scene: Scene::demo_constraints(), ..Default::default() };
                app.scene.constraints.clear();
                let objs = [id(&app, "KE"), id(&app, "A"), id(&app, "C")];
                if pre {
                    app.set_tool(Tool::Select);
                    for i in order {
                        app.handle_pick(Some(objs[i]), Some(Proj::H));
                    }
                    app.tool_clicked(tool);
                } else {
                    app.set_tool(tool);
                    for i in order {
                        app.handle_pick(Some(objs[i]), Some(Proj::H));
                    }
                }
                let msg = app.form.message.clone();
                let c = app.scene.constraints.iter().find(|c| matches!(c.kind, CKind::DirPts { .. })).cloned();
                assert!(c.is_some(), "perp={perp} order={order:?} pre={pre}: {msg:?}");
                constraints::solve(&mut app.scene, &[]);
                let g = app.scene.evaluate();
                let e = constraints::error(&c.unwrap(), &g).unwrap();
                assert!(e <= constraints::SATISFIED, "perp={perp} order={order:?}: невязка {e}");
                // точки A и C остаются на месте — поворачивается прямая
                let before = Scene::demo_constraints().evaluate();
                for n in ["A", "C"] {
                    let i = id(&app, n);
                    let d = (g[&i].as_point().unwrap() - before[&i].as_point().unwrap()).len();
                    assert!(d < 1.0, "{n} сдвинулась на {d}");
                }
            }
        }
    }
}

/// Большая сцена для замера скорости кадра: `n` точек, отрезки между соседними,
/// плоскости по тройкам и пара демо-поверхностей.
pub(crate) fn big_scene(n: usize) -> Scene {
    let mut s = Scene::demo_surfaces();
    let mut prev: Option<Id> = None;
    let mut pts = Vec::new();
    for i in 0..n {
        let t = i as f64 * 0.37;
        let p = V3::new(10.0 + (i % 40) as f64 * 3.0, 10.0 + 30.0 * (t.sin() + 1.0), 10.0 + 25.0 * (t.cos() + 1.0));
        let id = s.add(String::new(), Def::Point { p });
        if let Some(q) = prev {
            s.add(String::new(), Def::Segment { a: q, b: id });
        }
        prev = Some(id);
        pts.push(id);
    }
    for w in pts.chunks(30) {
        if w.len() >= 3 {
            s.add(String::new(), Def::Plane3P { a: w[0], b: w[1], c: w[2] });
        }
    }
    s
}

/// Замер: `cargo test --release bench_frame -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_frame() {
    let ns: Vec<usize> =
        std::env::var("BENCH_N").ok().map_or(vec![100, 300, 600], |v| v.split(',').filter_map(|x| x.parse().ok()).collect());
    for n in ns {
        let mut app = DgApp { scene: big_scene(n), ..Default::default() };
        let ctx = egui::Context::default();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
            ..Default::default()
        };
        let run = |app: &mut DgApp| {
            let mut out = ctx.run_ui(input(), |ui| app.frame_ui(ui));
            out.textures_delta.clear();
            let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
        };
        run(&mut app);
        if std::env::var("BENCH_ZOOM_ONLY").is_ok() {
            let t = std::time::Instant::now();
            let k = std::env::var("BENCH_K").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
            let fast = std::env::var("BENCH_NOFAST").is_err();
            for i in 0..k {
                app.view2d.scale *= if i % 2 == 0 { 1.03 } else { 1.0 / 1.02 };
                if fast {
                    app.view2d.last_zoom = ctx.input(|i| i.time);
                }
                run(&mut app);
            }
            println!("n={n:4} zoom only (fast={fast}): {:8.2} ms", t.elapsed().as_secs_f64() * 1000.0 / k as f64);
            continue;
        }
        let t = std::time::Instant::now();
        let k = std::env::var("BENCH_K").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
        for _ in 0..k {
            run(&mut app);
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / k as f64;
        // «перетаскивание»: точка сдвигается каждый кадр — кэши не помогают
        let p0 = app.scene.objects.iter().rev().find(|o| matches!(o.def, Def::Point { .. })).unwrap().id;
        let t = std::time::Instant::now();
        app.view2d.drag_point = Some((p0, Proj::H));
        for i in 0..k {
            if let Some(Object { def: Def::Point { p }, .. }) = app.scene.get_mut(p0) {
                p.x += if i % 2 == 0 { 0.7 } else { -0.7 };
            }
            run(&mut app);
        }
        let drag = t.elapsed().as_secs_f64() * 1000.0 / k as f64;
        app.view2d.drag_point = None;
        let t = std::time::Instant::now();
        for _ in 0..k {
            app.view2d.offset.x += 3.0;
            run(&mut app);
        }
        let pan = t.elapsed().as_secs_f64() * 1000.0 / k as f64;
        // «масштабирование»: масштаб меняется каждый кадр
        let t = std::time::Instant::now();
        for i in 0..k {
            app.view2d.scale *= if i % 2 == 0 { 1.03 } else { 1.0 / 1.02 };
            app.view2d.last_zoom = ctx.input(|i| i.time);
            run(&mut app);
        }
        let zoom = t.elapsed().as_secs_f64() * 1000.0 / k as f64;
        let t = std::time::Instant::now();
        for _ in 0..k {
            let _ = app.scene.evaluate();
        }
        let ev = t.elapsed().as_secs_f64() * 1000.0 / k as f64;
        println!(
            "n={n:4}  objects={:5}  idle={ms:8.2} ms  drag={drag:8.2} ms  pan={pan:8.2} ms  zoom={zoom:8.2} ms  evaluate={ev:7.2} ms",
            app.scene.objects.len()
        );
    }
}

fn pt(g: &HashMap<Id, Geo>, id: Id) -> V3 {
    g[&id].as_point().unwrap()
}

/// Перпендикуляр к плоскости и к прямой (с основанием), прямая ∥ прямой.
#[test]
fn perpendiculars_and_parallel() {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(10.0, 10.0, 0.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(80.0, 20.0, 30.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(40.0, 60.0, 10.0) });
    let pl = s.add("α".into(), Def::Plane3P { a, b, c });
    let d = s.add("D".into(), Def::Point { p: V3::new(30.0, 20.0, 60.0) });
    let ab = s.add("AB".into(), Def::Segment { a, b });
    let k = s.add("K".into(), Def::PointFoot { p: d, to: pl });
    let m = s.add("M".into(), Def::PointFoot { p: d, to: ab });
    let n = s.add("n".into(), Def::LinePerp { p: d, to: ab });
    let q = s.add("q".into(), Def::LinePar { p: d, line: ab });
    let g = s.evaluate();
    let plane = g[&pl].as_plane().unwrap();
    let (pd, pk) = (pt(&g, d), pt(&g, k));
    assert!(plane.signed_dist(pk).abs() < 1e-9);
    assert!((pd - pk).normalized().cross(plane.n).len() < 1e-9, "DK ∥ нормали");
    assert!(((pd - pk).len() - plane.signed_dist(pd).abs()).abs() < 1e-9);
    let dir = pt(&g, b) - pt(&g, a);
    assert!((pt(&g, m) - pd).dot(dir).abs() < 1e-6, "DM ⊥ AB");
    let ln = g[&n].as_line().unwrap();
    assert!(ln.d.dot(dir).abs() < 1e-9);
    assert!(g[&q].as_line().unwrap().d.cross(dir.normalized()).len() < 1e-9);

    // инструмент: точка D, плоскость α → основание и отрезок-перпендикуляр
    let mut app = DgApp { scene: s, ..Default::default() };
    app.set_tool(Tool::Through);
    let n0 = app.scene.objects.len();
    app.handle_pick(Some(d), None);
    app.handle_pick(Some(pl), None);
    assert_eq!(app.scene.objects.len(), n0 + 2, "{:?}", app.form.message);
    let last = app.scene.objects.last().unwrap();
    assert!(matches!(last.def, Def::Segment { a, .. } if a == d));
    assert!(app.form.message.as_ref().unwrap().1.contains("расстояние"));
    // точка на плоскости — вместо отрезка прямая ⊥ плоскости
    let n1 = app.scene.objects.len();
    app.handle_pick(Some(a), None);
    app.handle_pick(Some(pl), None);
    assert_eq!(app.scene.objects.len(), n1 + 1);
    assert!(matches!(app.scene.objects.last().unwrap().def, Def::LinePerp { .. }));
}

/// Горизонталь, фронталь и линия ската плоскости треугольника.
#[test]
fn plane_main_lines() {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(10.0, 10.0, 5.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(80.0, 20.0, 40.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(40.0, 60.0, 25.0) });
    let pl = s.add("α".into(), Def::Plane3P { a, b, c });
    // через средние по высоте / глубине вершины: линии пересекают треугольник
    let h = s.add("h".into(), Def::PlaneLine { plane: pl, p: c, kind: PlaneLineKind::H });
    let f = s.add("f".into(), Def::PlaneLine { plane: pl, p: b, kind: PlaneLineKind::F });
    let sl = s.add("s".into(), Def::PlaneLine { plane: pl, p: c, kind: PlaneLineKind::SlopeH });
    let g = s.evaluate();
    let plane = g[&pl].as_plane().unwrap();
    // внутри треугольника — отрезки, лежащие в плоскости
    let Geo::Segment(h0, h1) = g[&h] else { panic!("{:?}", g[&h]) };
    assert!((h0.z - 25.0).abs() < 1e-9 && (h1.z - 25.0).abs() < 1e-9, "горизонталь на высоте C");
    assert!(plane.signed_dist(h0).abs() < 1e-9 && plane.signed_dist(h1).abs() < 1e-9);
    assert!((h0 - pt(&g, c)).len() < 1e-6 || (h1 - pt(&g, c)).len() < 1e-6, "через вершину C");
    let Geo::Segment(f0, f1) = g[&f] else { panic!() };
    assert!((f0.y - f1.y).abs() < 1e-9);
    let ls = g[&sl].as_line().unwrap();
    assert!(ls.d.dot(h1 - h0).abs() < 1e-6, "линия ската ⊥ горизонтали");
    // угол линии ската с π₁ = углу плоскости с π₁
    let line_ang = ls.d.normalized().z.abs().asin();
    let plane_ang = plane.n.z.abs().acos();
    assert!((line_ang - plane_ang).abs() < 1e-9);
    // горизонтальная плоскость: горизонтали не определены — понятная ошибка
    let mut s2 = Scene::default();
    let lv = s2.add("β".into(), Def::PlaneLevel { axis: Axis::Z, value: 10.0 });
    let p = s2.add("P".into(), Def::Point { p: V3::new(1.0, 2.0, 3.0) });
    let x = s2.add("x".into(), Def::PlaneLine { plane: lv, p, kind: PlaneLineKind::SlopeH });
    assert!(matches!(&s2.evaluate()[&x], Geo::Invalid(e) if e.contains("наклона")));
}

/// Плоскость по следам: следы проходят через точку схода под заданными углами.
#[test]
fn plane_by_traces() {
    let pl = crate::scene::traces_plane(90.0, 30.0, 45.0).unwrap();
    assert!(pl.signed_dist(V3::new(90.0, 0.0, 0.0)).abs() < 1e-9);
    let h = 30f64.to_radians();
    assert!(pl.signed_dist(V3::new(90.0 + 50.0 * h.cos(), 50.0 * h.sin(), 0.0)).abs() < 1e-9);
    let f = 45f64.to_radians();
    assert!(pl.signed_dist(V3::new(90.0 + 50.0 * f.cos(), 0.0, 50.0 * f.sin())).abs() < 1e-9);
    assert!(crate::scene::traces_plane(10.0, 0.0, 180.0).is_none());
    // инструмент «Плоскость» в режиме «следами»
    let mut app = DgApp::default();
    app.set_tool(Tool::Plane);
    app.form.plane_mode = PlaneMode::Traces;
    app.form.traces = [90.0, 30.0, 45.0];
    app.create_object();
    let o = app.scene.objects.last().unwrap();
    assert!(matches!(o.def, Def::PlaneTraces { .. }));
    assert!(matches!(app.scene.evaluate()[&o.id], Geo::Plane(..)));
}

/// Касательная плоскость и нормаль: к сфере — точно, к конусу — по сетке.
#[test]
fn tangent_plane_and_normal() {
    let mut s = Scene::default();
    let c = s.add("O".into(), Def::Point { p: V3::new(50.0, 40.0, 40.0) });
    let sph = s.add("Φ".into(), Def::Sphere { c, r: 30.0 });
    let dir = V3::new(1.0, 2.0, 2.0).normalized();
    let p = s.add("M".into(), Def::Point { p: V3::new(50.0, 40.0, 40.0) + dir * 30.0 });
    let tp = s.add("τ".into(), Def::PlaneTangent { surf: sph, p });
    let nl = s.add("n".into(), Def::LineNormal { surf: sph, p });
    // конус вращения: вершина S, основание — окружность R = 30 на z = 0
    let o2 = s.add("O2".into(), Def::Point { p: V3::new(150.0, 40.0, 0.0) });
    let k = s.add("k".into(), Def::Circle { c: o2, axis: Axis::Z, r: 30.0 });
    let apex = s.add("S".into(), Def::Point { p: V3::new(150.0, 40.0, 60.0) });
    let cone = s.add("Ψ".into(), Def::SurfCone { dir: k, apex });
    // точка на образующей посередине (z = 30, радиус 15)
    let a = 0.7f64;
    let on = V3::new(150.0 + 15.0 * a.cos(), 40.0 + 15.0 * a.sin(), 30.0);
    let pc = s.add("N".into(), Def::Point { p: on });
    let tc = s.add("σ".into(), Def::PlaneTangent { surf: cone, p: pc });
    let off = s.add("Q".into(), Def::Point { p: V3::new(0.0, 0.0, 0.0) });
    let bad = s.add("β".into(), Def::PlaneTangent { surf: sph, p: off });
    let g = s.evaluate();
    let pl = g[&tp].as_plane().unwrap();
    assert!(pl.n.cross(dir).len() < 1e-9, "нормаль сферы — по радиусу");
    assert!(g[&nl].as_line().unwrap().d.cross(dir).len() < 1e-9);
    // касательная плоскость конуса содержит образующую S–N и вершину
    let pc_pl = g[&tc].as_plane().unwrap();
    let genr = (on - V3::new(150.0, 40.0, 60.0)).normalized();
    assert!(pc_pl.n.dot(genr).abs() < 0.03, "{}", pc_pl.n.dot(genr));
    assert!(pc_pl.signed_dist(V3::new(150.0, 40.0, 60.0)).abs() < 1.5);
    assert!(matches!(&g[&bad], Geo::Invalid(e) if e.contains("не лежит")));
}

/// Плоскость по точкам → та же плоскость следами.
#[test]
fn plane_to_traces_roundtrip() {
    use crate::geom::Plane3;
    use crate::scene::{plane_to_traces, traces_plane};
    for (n, p) in [
        (V3::new(1.0, 2.0, 3.0), V3::new(10.0, 5.0, 7.0)),
        (V3::new(-2.0, 1.0, 0.5), V3::new(-30.0, 20.0, 4.0)),
        (V3::new(1.0, 0.0, 1.0), V3::new(0.0, 0.0, 40.0)),
        (V3::new(1.0, 1.0, 0.0), V3::new(15.0, 0.0, 0.0)),
    ] {
        let pl = Plane3::from_point_normal(p, n).unwrap();
        let (x, ah, af) = plane_to_traces(pl).unwrap();
        assert!((0.0..=180.0).contains(&ah) && (0.0..=180.0).contains(&af));
        let q = traces_plane(x, ah, af).unwrap();
        assert!(q.n.cross(pl.n).len() < 1e-9, "та же нормаль");
        assert!(q.signed_dist(p).abs() < 1e-6, "та же плоскость");
    }
    // плоскость ∥ оси x — точки схода нет
    assert!(plane_to_traces(Plane3::from_point_normal(V3::new(0.0, 5.0, 5.0), V3::new(0.0, 1.0, 1.0)).unwrap()).is_none());
}

/// Плоскопараллельное перемещение ∥ π₁: горизонтальная проекция треугольника сохраняет
/// форму и размеры, высоты точек не меняются, опорная точка сдвигается на заданный сдвиг.
#[test]
fn plane_parallel_move() {
    let (pa, pb, pc) = (V3::new(10.0, 20.0, 5.0), V3::new(50.0, 40.0, 35.0), V3::new(30.0, 60.0, 15.0));
    let (mut app, v) = pts_scene(&[("A", pa), ("B", pb), ("C", pc)]);
    let ab = app.scene.add("AB".into(), Def::Segment { a: v[0], b: v[1] });
    let bc = app.scene.add("BC".into(), Def::Segment { a: v[1], b: v[2] });
    app.set_tool(Tool::Move);
    app.handle_pick(Some(v[0]), Some(Proj::H));
    app.handle_pick(Some(ab), Some(Proj::H));
    app.handle_pick(Some(bc), Some(Proj::H));
    assert_eq!(app.form.slots, vec![v[0], ab, bc], "{:?}", app.form.message);
    app.form.rot_angle = 35.0;
    app.form.move_shift = (40.0, -15.0);
    app.create_object();
    let g = app.scene.evaluate();
    let p = |n: &str| g[&id(&app, n)].as_point().unwrap();
    let (a1, b1, c1) = (p("A₁"), p("B₁"), p("C₁"));
    assert!(app.scene.objects.iter().any(|o| o.name == "A₁B₁") && app.scene.objects.iter().any(|o| o.name == "B₁C₁"));
    let h = |a: V3, b: V3| (a.x - b.x).hypot(a.y - b.y);
    assert!((h(a1, b1) - h(pa, pb)).abs() < 1e-9 && (h(b1, c1) - h(pb, pc)).abs() < 1e-9 && (h(a1, c1) - h(pa, pc)).abs() < 1e-9);
    assert!((a1.z - pa.z).abs() < 1e-12 && (b1.z - pb.z).abs() < 1e-12 && (c1.z - pc.z).abs() < 1e-12);
    // на эпюре (−x, y): сдвиг вправо на 40 — x меньше на 40, вниз на −15 — y меньше на 15
    assert!((a1.x - (pa.x - 40.0)).abs() < 1e-9 && (a1.y - (pa.y - 15.0)).abs() < 1e-9);
    // правка в свойствах меняет сдвиг у всех точек перемещения
    for o in &mut app.scene.objects {
        if let Def::PointMove { shift, .. } = &mut o.def {
            *shift = (0.0, 0.0);
        }
    }
    let g = app.scene.evaluate();
    assert!((g[&id(&app, "A₁")].as_point().unwrap() - pa).len() < 1e-9);
}

/// Пример плоскопараллельного перемещения: после первого перемещения плоскость
/// фронтально-проецирующая, после второго — горизонтальная (натуральная величина).
#[test]
fn demo_move_true_shape() {
    let app = DgApp { scene: Scene::demo_move(), ..Default::default() };
    let g = app.scene.evaluate();
    let p = |n: &str| g[&id(&app, n)].as_point().unwrap();
    let (a1, b1, c1) = (p("A₁"), p("B₁"), p("C₁"));
    // A₁″, B₁″, C₁″ на одной прямой
    let cr = (b1.x - a1.x) * (c1.z - a1.z) - (b1.z - a1.z) * (c1.x - a1.x);
    assert!(cr.abs() < 1e-6, "{cr}");
    let (a2, b2, c2) = (p("A₂"), p("B₂"), p("C₂"));
    assert!((a2.z - b2.z).abs() < 1e-6 && (a2.z - c2.z).abs() < 1e-6, "плоскость горизонтальна");
    let (a, b, c) = (p("A"), p("B"), p("C"));
    for (u, v, u0, v0) in [(a2, b2, a, b), (b2, c2, b, c), (c2, a2, c, a)] {
        assert!(((u - v).len() - (u0 - v0).len()).abs() < 1e-6);
    }
}

/// Размер (ГОСТ 2.307) и надпись с выноской: создаются щелчками, следуют за точками,
/// попадают в SVG.
#[test]
fn dimensions_and_notes() {
    use crate::scene::EpPt;
    let (mut app, v) = pts_scene(&[("A", V3::new(60.0, 10.0, 10.0)), ("B", V3::new(20.0, 40.0, 10.0))]);
    app.set_tool(Tool::Annot);
    let g = app.scene.evaluate();
    let click = |obj: Option<Id>, proj: Option<Proj>, w: (f64, f64)| crate::view2d::Click2D {
        obj,
        obj_proj: proj,
        proj: Proj::H,
        uv: (-w.0, w.1),
        raw: (-w.0, w.1),
        epure: w,
    };
    // A′ = (−60, 10), B′ = (−20, 40) на эпюре; размерная линия — щелчком в стороне
    app.handle_click_2d(click(Some(v[0]), Some(Proj::H), (-60.0, 10.0)), &g);
    app.handle_click_2d(click(Some(v[1]), Some(Proj::H), (-20.0, 40.0)), &g);
    app.handle_click_2d(click(None, None, (-50.0, 45.0)), &g);
    let dim = app.scene.objects.iter().find(|o| matches!(o.def, Def::Dim { .. })).expect("размер");
    let Def::Dim { a, b, off, .. } = dim.def.clone() else { unreachable!() };
    assert_eq!((a, b), (EpPt::On(v[0], RotPlane::Main(Proj::H)), EpPt::On(v[1], RotPlane::Main(Proj::H))));
    assert!(off.abs() > 5.0, "{off}");
    // надпись с выноской
    app.form.annot_mode = AnnotMode::Leader;
    app.form.annot_text = "Пл. α".into();
    app.handle_click_2d(click(Some(v[0]), Some(Proj::H), (-60.0, 10.0)), &g);
    app.handle_click_2d(click(None, None, (-90.0, -20.0)), &g);
    assert!(app.scene.objects.iter().any(|o| matches!(&o.def, Def::Note { text, leader: Some(_), .. } if text == "Пл. α")));
    // размерное число — длина |A′B′| = 50, наклонное; надпись — в экспорте (SVG)
    let g = app.scene.evaluate();
    let (texts, svg) = crate::view2d::annotations_svg(&app.scene, &g);
    assert!(texts.iter().any(|(t, a)| t == "50" && a.abs() > 0.1), "{texts:?}");
    assert!(texts.iter().any(|(t, _)| t == "Пл. α"));
    assert!(svg.contains("<title>50</title>"));
}

/// Снимок 3D-вида в изометрии: линии и подписи попадают в SVG.
#[test]
fn axonometry_export() {
    let scene = Scene::demo_poly();
    let g = scene.evaluate();
    let bx = work_box(&g);
    let mut v = crate::view3d::View3D::default();
    v.axo = crate::view3d::Axo::Iso;
    v.capture = true;
    let ctx = egui::Context::default();
    ctx.run_ui(
        egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0))), ..Default::default() },
        |ui| {
            let r = ui.max_rect();
            let _ = v.show(ui, r, &scene, &g, &bx, &crate::common::Settings::default(), &[], &[]);
        },
    )
    .textures_delta
    .clear();
    let cap = v.captured.take().expect("снимок 3D");
    assert!(cap.shapes.len() > 20, "{}", cap.shapes.len());
    assert!(cap.texts.iter().any(|t| t.text == "Z"), "подписи осей");
    let svg = crate::export::to_svg(&cap);
    assert!(svg.matches("<polyline").count() + svg.matches("<path").count() > 20);
}

/// Окно задания с вариантом и пошаговой проверкой отрисовывается.
#[test]
fn task_window_steps() {
    let mut app = DgApp { task_variant: 4, ..Default::default() };
    let k = crate::tasks::TASKS.iter().position(|t| t.id == "point-plane-distance").unwrap();
    app.start_task(TaskSrc::Builtin(k));
    let geo = app.scene.evaluate();
    if let Some(ts) = &mut app.task {
        assert_eq!(ts.variant, 4);
        ts.steps = Some(crate::tasks::check_steps(&crate::tasks::TASKS[k], &app.scene, &geo, &ts.given));
    }
    app.tasks_win = true;
    let ctx = egui::Context::default();
    for _ in 0..2 {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        )
        .textures_delta
        .clear();
    }
    assert!(app.task.as_ref().unwrap().steps.as_ref().unwrap()[0].1 == Some(false));
}

/// Снимок эпюра (как при экспорте) для сцены `scene`.
fn epure_capture(mut scene: Scene, sheet: bool) -> crate::dxf::Capture {
    let g = scene.evaluate();
    let bx = work_box(&g);
    let mut v = crate::view2d::View2D::default();
    v.capture = true;
    let st = crate::common::Settings { sheet_mode: sheet, ..Default::default() };
    let ctx = egui::Context::default();
    ctx.run_ui(
        egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0))), ..Default::default() },
        |ui| {
            let r = ui.max_rect();
            let _ = v.show(ui, r, &mut scene, &g, &bx, &st, &[], &crate::common::Overlay::default());
        },
    )
    .textures_delta
    .clear();
    v.captured.take().expect("снимок эпюра")
}

/// Сравнить экспорт с эталоном из `tests/golden`: числа — с допуском 0,01, остальное —
/// дословно. `UPDATE_GOLDEN=1 cargo test golden` переписывает эталоны.
fn check_golden(name: &str, text: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() || !path.exists() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap();
    let tokens = |s: &str| -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut num = false;
        for ch in s.chars() {
            let is_num = ch.is_ascii_digit() || ch == '.' || (ch == '-' && cur.is_empty());
            if is_num != num && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            if !ch.is_whitespace() {
                num = is_num;
                cur.push(ch);
            } else if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
        out.push(cur);
        out
    };
    let (a, b) = (tokens(text), tokens(&want));
    assert_eq!(a.len(), b.len(), "{name}: другое число элементов, чем в эталоне (UPDATE_GOLDEN=1 — обновить)");
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        let same = match (x.parse::<f64>(), y.parse::<f64>()) {
            (Ok(p), Ok(q)) => (p - q).abs() <= 0.011,
            _ => x == y,
        };
        assert!(same, "{name}: элемент {i}: «{x}» вместо «{y}» (UPDATE_GOLDEN=1 — обновить эталон)");
    }
}

/// Экспорт в SVG, DXF и PDF совпадает с эталонами.
#[test]
fn golden_exports() {
    let cap = epure_capture(Scene::demo(), false);
    check_golden("demo-epure.svg", &crate::export::to_svg(&cap));
    check_golden("demo-epure.dxf", &crate::dxf::to_dxf(&cap));
    let sheet = epure_capture(Scene::demo_move(), true);
    check_golden("move-sheet.svg", &crate::export::to_svg(&sheet));
    check_golden("move-sheet.pdf", &crate::export::to_pdf(&sheet));
}

fn run_frames(app: &mut DgApp, ctx: &egui::Context, n: usize) {
    for _ in 0..n {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        )
        .textures_delta
        .clear();
    }
}

/// Первые шаги, ссылка на задание, панель инструментов темы, отметка «решено».
#[test]
fn welcome_task_link_and_toolbar() {
    let ctx = egui::Context::default();
    let mut app = DgApp { welcome: true, ..Default::default() };
    run_frames(&mut app, &ctx, 2);
    assert!(app.welcome, "окно «Первые шаги» открыто, пока его не закрыли");

    // ссылка #task= открывает задание с вариантом и закрывает «Первые шаги»
    app.open_link(&ctx, super::link::parse("task=line-plane&v=3").unwrap());
    assert!(!app.welcome);
    let ts = app.task.as_ref().unwrap();
    assert_eq!(ts.variant, 3);
    assert_eq!(app.task_topic(), Some(2));
    app.tasks_win = true;
    run_frames(&mut app, &ctx, 2);

    // решаем инструментом — задание отмечается решённым
    let (d, a) =
        (app.scene.objects.iter().find(|o| o.name == "d").unwrap().id, app.scene.objects.iter().find(|o| o.name == "α").unwrap().id);
    app.scene.add("K".into(), Def::PointLP { line: d, plane: a });
    let geo = app.scene.evaluate();
    let i = crate::tasks::TASKS.iter().position(|t| t.id == "line-plane").unwrap();
    let ans = (crate::tasks::TASKS[i].answer)(&app.scene, &geo);
    let ts = app.task.as_ref().unwrap();
    assert!(crate::tasks::check_answers(ans, &app.scene, &geo, &ts.given).iter().all(|v| v.ok));

    // у каждой темы — свой набор инструментов, все из списка инструментов
    for tools in TOPIC_TOOLS {
        assert!(tools.iter().all(|t| Tool::GROUPS.iter().any(|g| g.contains(t))));
    }
    app.task_all_tools = true;
    run_frames(&mut app, &ctx, 1);
}

/// Тема из настроек приложения не меняется вслед за темой системы (браузера):
/// панели, кнопки и чертёж — в одной теме.
#[test]
fn theme_follows_settings_not_system() {
    for (dark, system) in [(true, egui::Theme::Light), (false, egui::Theme::Dark)] {
        let ctx = egui::Context::default();
        super::apply_theme(&ctx, dark);
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput { system_theme: Some(system), ..Default::default() }, |_| {}).textures_delta.clear();
        }
        assert_eq!(ctx.global_style().visuals.dark_mode, dark, "тёмная тема: {dark}, система: {system:?}");
        assert_eq!(crate::common::is_dark(), dark);
    }
}
