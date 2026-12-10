//! Действия: выбор инструмента, создание объектов, ограничений, вращение и совмещение.

use super::*;

impl DgApp {
    pub(super) fn set_tool(&mut self, t: Tool) {
        if self.form.tool != t {
            self.form.tool = t;
            self.form.reset_input();
            self.form.message = None;
            self.form.last_dim = None;
            self.form.name = self.scene.suggest_name(t.result_kind());
            if self.form.radius <= 0.0 {
                self.form.radius = 25.0;
                self.form.small = 8.0;
            }
            if t == Tool::Align && self.form.align_frac <= 0.0 {
                self.form.align_frac = 1.0;
            }
            if self.form.semi[0] <= 0.0 {
                self.form.semi = [40.0, 25.0, 18.0];
            }
            if t == Tool::CurveEq && self.form.eq[0].is_empty() {
                self.form.set_eq_preset(0);
            }
        }
    }

    /// Выбрать один объект (вместо текущего выбора).
    pub(super) fn select_one(&mut self, id: Id, proj: Option<Proj>) {
        self.sel = vec![(id, proj)];
        self.selected_c = None;
    }

    /// Единственный выбранный объект.
    pub(super) fn single(&self) -> Option<Id> {
        match self.sel[..] {
            [(id, _)] => Some(id),
            _ => None,
        }
    }

    /// Щелчок по иконке инструмента. Для ограничений — как в скетчере Onshape:
    /// если подходящие объекты уже выбраны, ограничение накладывается сразу,
    /// иначе инструмент включается и ждёт выбора объектов.
    pub(super) fn tool_clicked(&mut self, t: Tool) {
        if self.form.tool == t {
            self.set_tool(Tool::Select);
            return;
        }
        if t.measure().is_some() && !self.sel.is_empty() {
            let sel = std::mem::take(&mut self.sel);
            self.set_tool(t);
            self.form.slots = sel.iter().map(|s| s.0).collect();
            if self.advance_measure() {
                let msg = self.form.message.take();
                self.set_tool(Tool::Select);
                self.form.message = msg;
            }
            return;
        }
        if t.is_constraint() && !self.sel.is_empty() {
            let sel = std::mem::take(&mut self.sel);
            self.set_tool(t);
            if self.try_aux_align(t, &sel) {
                if self.form.slots.is_empty() {
                    let msg = self.form.message.take();
                    self.set_tool(Tool::Select);
                    self.form.message = msg;
                }
                return;
            }
            let projs: Vec<Option<Proj>> = sel.iter().map(|s| s.1).collect();
            let pr = projs[0];
            if projs.iter().any(|p| *p != pr) {
                self.set_tool(t);
                self.form.message = Some((
                    false,
                    "Ограничение не может связывать объекты разных полей эпюра — выберите объекты заново".into(),
                ));
                return;
            }
            let Some(pr) = pr else {
                self.set_tool(t);
                self.form.message =
                    Some((false, "Ограничения задаются на эпюре — щёлкните проекции объектов".into()));
                return;
            };
            self.set_tool(t);
            self.form.slots = sel.iter().map(|s| s.0).collect();
            self.form.cproj = Some(pr);
            match self.form.constraint_step(&self.scene, true) {
                Step::Done(k) => {
                    self.create_constraint(k);
                    // предвыбор израсходован — возвращаемся в режим выбора
                    let msg = self.form.message.take();
                    let ed = self.editing.take();
                    self.set_tool(Tool::Select);
                    self.form.message = msg;
                    self.editing = ed;
                }
                Step::Wait => {}
                Step::Err(e) => {
                    self.form.message = Some((false, e));
                    self.form.reset_input();
                }
            }
            return;
        }
        self.set_tool(t);
    }

    pub(super) fn load_scene(&mut self, s: Scene) {
        self.scene = s;
        self.form.aux_base = None;
        self.form.pt_axis = None;
        self.sel.clear();
        self.selected_c = None;
        self.editing = None;
        self.form.reset_input();
        self.form.last_dim = None;
        self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
        self.dirty = true;
        self.view2d.reset();
        let g = self.scene.evaluate();
        self.view3d.fit(&work_box(&g));
    }

    pub(super) fn undo(&mut self) {
        if let Some(s) = self.history.as_mut().and_then(|h| h.undo()) {
            self.restore(s);
        }
    }
    pub(super) fn redo(&mut self) {
        if let Some(s) = self.history.as_mut().and_then(|h| h.redo()) {
            self.restore(s);
        }
    }
    pub(super) fn history_goto(&mut self, i: usize) {
        if let Some(s) = self.history.as_mut().and_then(|h| h.goto(i)) {
            self.restore(s);
        }
    }
    /// Восстановить состояние из истории (без запуска решателя — снимок уже согласован).
    pub(super) fn restore(&mut self, s: Scene) {
        self.scene = s;
        self.sel.retain(|x| self.scene.get(x.0).is_some());
        self.selected_c = None;
        self.editing = None;
        self.conflicts.clear();
        self.lock = None;
        self.form.reset_input();
        self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
        if self.form.aux_base.is_some_and(|b| self.scene.get(b).is_none()) {
            self.form.aux_base = None;
        }
    }

    // --- способ вращения

    /// Плоскость, перпендикулярно которой направлена ось вращения.
    pub(super) fn rot_plane(&self) -> PlaneRef {
        let planes = self.planes();
        self.form.rot_plane.filter(|p| planes.contains(p)).unwrap_or(self.cur_plane())
    }
    pub(super) fn rot_plane_ref(p: PlaneRef) -> RotPlane {
        match p {
            PlaneRef::Main(pr) => RotPlane::Main(pr),
            PlaneRef::Aux(id) => RotPlane::Aux(id),
        }
    }
    /// Точки, задающие преобразуемый объект: сама точка или точки, по которым объект
    /// построен (отрезок, прямая, плоскость по трём точкам, окружность, дуга, кривая по точкам).
    pub(super) fn rot_points(&self, obj: Id) -> Result<Vec<Id>, String> {
        let o = self.scene.get(obj).ok_or("объект не найден")?;
        if o.def.kind() == Kind::Point {
            return Ok(vec![obj]);
        }
        if remap_def(&o.def, &|p| p).is_none() {
            return Err(format!(
                "{}: преобразуются точки и объекты, построенные по точкам (отрезок, прямая через две \
                 точки, плоскость по трём точкам, окружность или дуга по точкам, кривая по точкам)",
                o.name
            ));
        }
        let mut v: Vec<Id> = Vec::new();
        for p in o.def.deps() {
            if !v.contains(&p) {
                v.push(p);
            }
        }
        Ok(v)
    }
    /// Все точки всех вращаемых объектов (без повторов, в порядке выбора).
    pub(super) fn rot_all_points(&self) -> Result<Vec<Id>, String> {
        let mut out: Vec<Id> = Vec::new();
        for &o in self.form.slots.iter().skip(1) {
            for p in self.rot_points(o)? {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }
    /// Имя повёрнутой точки: A → A₁ (A₁ → A₂…), первое свободное.
    pub(super) fn rot_name(&self, n: &str) -> String {
        let base = n.trim_end_matches(|ch: char| ('₀'..='₉').contains(&ch));
        (1..=9)
            .map(|i| format!("{base}{}", crate::view2d::subscript(i)))
            .find(|c| !self.scene.objects.iter().any(|o| &o.name == c))
            .unwrap_or_else(|| format!("{base}*"))
    }
    /// Угол, при котором проекция объекта станет параллельной оси проекций
    /// (для точки — проекция ляжет на прямую через центр ∥ оси).
    pub(super) fn rot_align_angle(&self) -> Option<f64> {
        let (&c, &obj) = (self.form.slots.first()?, self.form.slots.get(1)?);
        let g = self.scene.evaluate();
        let f = Self::rot_plane_ref(self.rot_plane()).frame(&g)?;
        let pts = self.rot_points(obj).ok()?;
        let pt = |id: Id| g.get(&id).and_then(|x| x.as_point());
        let (a, b) = if pts.len() == 1 { (pt(c)?, pt(pts[0])?) } else { (pt(pts[0])?, pt(pts[1])?) };
        align_angle(&f, a, b)
    }
    /// Предпросмотр вращения в диалоге: дуги для всех точек объекта.
    pub(super) fn rot_preview(&self, geo: &HashMap<Id, Geo>) -> Vec<(Frame, V3, V3, f64)> {
        if self.form.tool != Tool::Rotate || self.form.slots.len() < 2 {
            return Vec::new();
        }
        let c = self.form.slots[0];
        let (Some(f), Some(pc), Ok(pts)) = (
            Self::rot_plane_ref(self.rot_plane()).frame(geo),
            geo.get(&c).and_then(|x| x.as_point()),
            self.rot_all_points(),
        ) else {
            return Vec::new();
        };
        pts.iter()
            .filter(|p| **p != c)
            .filter_map(|p| geo.get(p).and_then(|x| x.as_point()))
            .map(|pp| (f, pc, pp, self.form.rot_angle))
            .collect()
    }
    /// Копии объектов с преобразованными точками: `mk` задаёт определение новой точки
    /// по исходной, `fixed` — точки, остающиеся на месте. Общие вершины преобразуются
    /// один раз. Возвращает пары (имя исходного, новый объект).
    pub(super) fn transform_copies(
        &mut self,
        objs: &[Id],
        fixed: &[Id],
        name: &dyn Fn(&Self, &str) -> String,
        mk: &dyn Fn(Id) -> Def,
    ) -> Result<Vec<(String, Id)>, String> {
        let mut all: Vec<Id> = Vec::new();
        for &o in objs {
            for p in self.rot_points(o)? {
                if !all.contains(&p) {
                    all.push(p);
                }
            }
        }
        let mut map: HashMap<Id, Id> = fixed.iter().map(|f| (*f, *f)).collect();
        for p in all {
            if map.contains_key(&p) {
                continue;
            }
            let n = name(self, &o_name(&self.scene, p));
            let color = self.scene.get(p).map(|o| o.color);
            let id = self.scene.add(n, mk(p));
            if let (Some(col), Some(o)) = (color, self.scene.get_mut(id)) {
                o.color = col;
            }
            map.insert(p, id);
        }
        let mut out = Vec::new();
        for &obj in objs {
            let src = self.scene.get(obj).cloned().unwrap();
            let result = match remap_def(&src.def, &|p| map[&p]) {
                Some(d) => {
                    let pts = self.rot_points(obj).unwrap_or_default();
                    let old_names: String = pts.iter().map(|p| o_name(&self.scene, *p)).collect();
                    let new_name = if src.name == old_names {
                        pts.iter().map(|p| o_name(&self.scene, map[p])).collect::<String>()
                    } else {
                        name(self, &src.name)
                    };
                    let id = self.scene.add(new_name, d);
                    if let Some(o) = self.scene.get_mut(id) {
                        o.color = src.color;
                    }
                    id
                }
                None => map[&obj],
            };
            out.push((src.name, result));
        }
        Ok(out)
    }

    pub(super) fn finish_copies(&mut self, res: Vec<(String, Id)>, what: String) {
        let names: Vec<String> = res.iter().map(|(n, r)| format!("{n} → {}", o_name(&self.scene, *r))).collect();
        self.form.message = Some((true, format!("{}: {what}", names.join(", "))));
        self.form.reset_input();
        self.sel = res.into_iter().map(|(_, r)| (r, None)).collect();
        self.selected_c = None;
        self.dirty = true;
    }

    pub(super) fn create_rotation(&mut self) {
        let spec = self.form.slot_spec();
        if self.form.slots.len() < spec.len() {
            self.form.message = Some((false, format!("Укажите: {}", spec[self.form.slots.len()].0.to_lowercase())));
            return;
        }
        let c = self.form.slots[0];
        let objs: Vec<Id> = self.form.slots[1..].to_vec();
        let plane = Self::rot_plane_ref(self.rot_plane());
        let angle = self.form.rot_angle;
        // центр остаётся на месте
        match self.transform_copies(&objs, &[c], &|a, n| a.rot_name(n), &|p| Def::PointRot { p, c, plane, angle }) {
            Ok(res) => {
                let what = format!(
                    "поворот на {}° вокруг оси ⊥ {} через {}",
                    fmt(angle),
                    self.plane_name(self.rot_plane()),
                    o_name(&self.scene, c)
                );
                self.finish_copies(res, what);
            }
            Err(e) => self.form.message = Some((false, e)),
        }
    }

    /// Плоскопараллельное перемещение: копии объектов, повёрнутые вокруг проецирующей оси
    /// через опорную точку и сдвинутые параллельно плоскости проекций.
    pub(super) fn create_move(&mut self) {
        let spec = self.form.slot_spec();
        if self.form.slots.len() < spec.len() {
            self.form.message = Some((false, format!("Укажите: {}", spec[self.form.slots.len()].0.to_lowercase())));
            return;
        }
        let c = self.form.slots[0];
        let objs: Vec<Id> = self.form.slots[1..].to_vec();
        let plane = Self::rot_plane_ref(self.rot_plane());
        let (angle, shift) = (self.form.rot_angle, self.form.move_shift);
        match self.transform_copies(&objs, &[], &|a, n| a.rot_name(n), &|p| Def::PointMove { p, c, plane, angle, shift }) {
            Ok(res) => {
                let what = format!(
                    "плоскопараллельное перемещение ∥ {} (поворот {}°, сдвиг {}; {}) — перетащите копию, чтобы сдвинуть",
                    self.plane_name(self.rot_plane()),
                    fmt(angle),
                    fmt(shift.0),
                    fmt(shift.1)
                );
                self.finish_copies(res, what);
            }
            Err(e) => self.form.message = Some((false, e)),
        }
    }

    /// Способ совмещения: копии объектов плоскости, повёрнутые вместе с ней до положения,
    /// параллельного плоскости проекций (или обратно).
    pub(super) fn create_alignment(&mut self) {
        let spec = self.form.slot_spec();
        if self.form.slots.len() < spec.len() {
            self.form.message = Some((false, format!("Укажите: {}", spec[self.form.slots.len()].0.to_lowercase())));
            return;
        }
        let n0 = spec.len() - 1;
        let plane = self.form.slots[0];
        let level = self.form.align_level.then(|| self.form.slots[1]);
        let objs: Vec<Id> = self.form.slots[n0..].to_vec();
        let (onto, flip, frac, back) = (self.form.align_onto, self.form.align_flip, self.form.align_frac, self.form.align_back);
        let name: &dyn Fn(&Self, &str) -> String = if back { &|a, n| a.rot_name(n) } else { &|a, n| a.align_name(n) };
        match self.transform_copies(&objs, &[], name, &|p| Def::PointAlign { p, plane, onto, level, flip, frac, back }) {
            Ok(res) => {
                let axis = match level {
                    Some(k) => format!(
                        "{} через {}",
                        match onto {
                            Proj::H => "горизонтали",
                            Proj::V => "фронтали",
                            Proj::W => "профильной прямой",
                        },
                        o_name(&self.scene, k)
                    ),
                    None => "следа".into(),
                };
                let what = if back {
                    format!("возврат из совмещения с {} (вокруг {axis}) на плоскость {}", onto.name(), o_name(&self.scene, plane))
                } else {
                    format!("совмещение с {} вокруг {axis} — натуральная величина", onto.name())
                };
                self.finish_copies(res, what);
            }
            Err(e) => self.form.message = Some((false, e)),
        }
    }

    /// Развёртка тела: ставится под чертежом, левее всего.
    pub(super) fn create_unfold(&mut self, solid: Id) {
        let name = format!("{}₀", o_name(&self.scene, solid));
        let id = self.scene.add(name, Def::Unfold { solid, at: [0.0, 0.0] });
        let sc = self.scene.get(solid).map(|s| s.color).unwrap_or([0, 0, 0]);
        if let Some(o) = self.scene.get_mut(id) {
            o.color = sc;
        }
        match self.scene.place_unfold(id) {
            Ok(()) => {
                self.form.message = Some((true, format!("Развёртка {} — под чертежом; место — в свойствах", o_name(&self.scene, id))));
                self.select_one(id, None);
            }
            Err(e) => {
                self.form.message = Some((false, e));
                self.scene.remove_cascade(id);
            }
        }
        self.dirty = true;
    }

    /// Точки пересечения прямой с поверхностью — все сразу (вход, выход…).
    pub(super) fn create_line_surf(&mut self) {
        let (line, surf) = match self.form.slots[..] {
            [l, s, ..] => (l, s),
            _ => return,
        };
        self.form.reset_input();
        let mut names = Vec::new();
        let mut last = None;
        for index in 0..8 {
            let def = Def::PointLS { line, surf, index };
            let id = self.scene.add(self.scene.suggest_name(Kind::Point), def);
            if matches!(self.scene.evaluate().get(&id), Some(Geo::Invalid(_))) {
                self.scene.remove_cascade(id);
                break;
            }
            names.push(o_name(&self.scene, id));
            last = Some(id);
        }
        let (ln, sn) = (o_name(&self.scene, line), o_name(&self.scene, surf));
        self.form.message = Some(match last {
            Some(id) => {
                self.select_one(id, None);
                (true, format!("{ln} ∩ {sn}: {}", names.join(", ")))
            }
            None => (false, format!("{ln} не пересекает {sn}")),
        });
        self.form.name = self.scene.suggest_name(Kind::Point);
        self.dirty = true;
    }

    /// Точка на поверхности: щелчок в поле задаёт одну её проекцию.
    pub(super) fn point_surf_click(&mut self, c: &Click2D) {
        let Some(&surf) = self.form.slots.first() else {
            match c.obj {
                Some(id) if self.scene.get(id).is_some_and(|o| o.def.kind() == Kind::Surface) => {
                    self.form.slots.push(id);
                    self.form.message =
                        Some((true, "Щёлкните место точки в любом поле (внутри проекции поверхности).".into()));
                }
                _ => self.form.message = Some((false, "Сначала щёлкните поверхность".into())),
            }
            return;
        };
        let r = |v: f64| (v * 100.0).round() / 100.0;
        let def = Def::PointSurf { surf, proj: c.proj, uv: (r(c.uv.0), r(c.uv.1)), back: self.form.surf_back };
        let id = self.scene.add(self.form.name.clone(), def);
        if let Some(Geo::Invalid(e)) = self.scene.evaluate().get(&id) {
            self.form.message = Some((false, e.clone()));
            self.scene.remove_cascade(id);
            return;
        }
        let n = o_name(&self.scene, id);
        self.form.message = Some((true, format!("Точка {n} на {} — щёлкните ещё или Esc", o_name(&self.scene, surf))));
        self.form.name = self.scene.suggest_name(Kind::Point);
        self.dirty = true;
    }

    /// Имя совмещённой точки: A → A₀ (если занято — A₀₁, A₀₂…).
    pub(super) fn align_name(&self, n: &str) -> String {
        let free = |c: &String| !self.scene.objects.iter().any(|o| &o.name == c);
        let first = format!("{n}₀");
        if free(&first) {
            return first;
        }
        (1..=9)
            .map(|i| format!("{n}₀{}", crate::view2d::subscript(i)))
            .find(free)
            .unwrap_or_else(|| format!("{n}₀*"))
    }

    pub(super) fn delete_object(&mut self, id: Id) {
        self.scene.remove_cascade(id);
        self.sel.retain(|s| self.scene.get(s.0).is_some());
        self.form.reset_input();
        self.dirty = true;
    }

    pub(super) fn create_object(&mut self) {
        if self.form.tool == Tool::Rotate {
            self.create_rotation();
            return;
        }
        if self.form.tool == Tool::Move {
            self.create_move();
            return;
        }
        if self.form.tool == Tool::Align {
            self.create_alignment();
            return;
        }
        if self.form.tool == Tool::LineSurf {
            self.create_line_surf();
            return;
        }
        let mut def = match self.form.build_object() {
            Ok(d) => d,
            Err(e) => {
                self.form.message = Some((false, e));
                return;
            }
        };
        if let Def::Spline { closed, .. } = &mut def {
            *closed = self.form.spline_closed;
        }
        self.form.spline_closed = false;
        let kind = def.kind();
        // имя по умолчанию — по виду объекта; линии плоскости — h, f, p (h1, h2…), s — линия ската
        let default_name = self.form.name == self.scene.suggest_name(self.form.tool.result_kind());
        let name = match def {
            _ if !default_name => self.form.name.clone(),
            Def::PlaneLine { kind: lk, .. } => self.scene.free_name(match lk {
                PlaneLineKind::H => "h",
                PlaneLineKind::F => "f",
                PlaneLineKind::P => "p",
                PlaneLineKind::SlopeH | PlaneLineKind::SlopeV => "s",
            }),
            _ => self.scene.suggest_name(kind),
        };
        let foot = matches!(def, Def::PointFoot { .. });
        let p0 = match def {
            Def::PointFoot { p, .. } => Some(p),
            _ => None,
        };
        let mut id = self.scene.add(name, def);
        if foot && let Some(p) = p0 {
            let g = self.scene.evaluate();
            let at = |i: Id| g.get(&i).and_then(|x| x.as_point());
            match (at(p), at(id)) {
                (Some(a), Some(b)) if (a - b).len() > 1e-6 * (1.0 + a.len()) => {
                    // отрезок PK — сам перпендикуляр (его длина — расстояние)
                    let seg = self.scene.suggest_name(Kind::Linear);
                    id = self.scene.add(seg, Def::Segment { a: p, b: id });
                }
                (Some(_), Some(_)) => {
                    // точка на плоскости / прямой: основание совпадает с ней
                    self.scene.objects.retain(|o| o.id != id);
                    if let Some(Def::PointFoot { to, .. }) = self.form.build_object().ok() {
                        let to_plane = g.get(&to).and_then(|x| x.as_plane()).is_some();
                        if to_plane {
                            let nm = self.scene.suggest_name(Kind::Linear);
                            id = self.scene.add(nm, Def::LinePerp { p, to });
                        } else {
                            self.form.message = Some((
                                false,
                                "Точка лежит на прямой — перпендикуляров к прямой через неё много; \
                                 постройте плоскость через точку ⊥ прямой (инструмент «Плоскость»)"
                                    .into(),
                            ));
                            self.form.reset_input();
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
        let name = self.scene.get(id).map(|o| o.name.clone()).unwrap_or_default();
        let g = self.scene.evaluate();
        self.form.message = Some(match g.get(&id) {
            Some(Geo::Invalid(e)) => (false, format!("{name}: {e}")),
            _ => match (&self.scene.get(id).map(|o| &o.def), g.get(&id)) {
                (Some(Def::Segment { .. }), Some(Geo::Segment(a, b))) if foot => {
                    (true, format!("Построен перпендикуляр {name}: расстояние {}", fmt((*a - *b).len())))
                }
                _ => (true, format!("Создан объект {name}")),
            },
        });
        self.select_one(id, None);
        self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
        self.form.reset_input();
    }

    pub(super) fn create_constraint(&mut self, mut kind: CKind) {
        let proj = self.form.cproj.unwrap_or(Proj::V);
        self.form.reset_input();
        if let Err(e) = constraints::validate(&kind, &self.scene) {
            self.form.message = Some((false, e));
            return;
        }
        let g = self.scene.evaluate();
        if let CKind::DirPts { line, p, q, .. } = kind {
            let uv = |id: Id| g.get(&id).and_then(|x| x.as_point()).map(|v| proj.uv(v));
            let i = proj.index();
            if let (Some(a), Some(b)) = (uv(p), uv(q))
                && (a.0 - b.0).hypot(a.1 - b.1) < 1e-6
            {
                let (pn, qn) = (o_name(&self.scene, p), o_name(&self.scene, q));
                self.form.message = Some((
                    false,
                    format!(
                        "Проекции {} и {} совпадают — прямая через них не определена. \
                         Выберите другие точки или задайте ограничение в другом поле.",
                        crate::common::sub(&pn, i),
                        crate::common::sub(&qn, i)
                    ),
                ));
                return;
            }
            if let Some(l) = g.get(&line).and_then(|x| x.as_line()) {
                let (a, b) = (proj.uv(l.p), proj.uv(l.p + l.d));
                if (a.0 - b.0).hypot(a.1 - b.1) < 1e-9 * l.d.len().max(1.0) {
                    let ln = o_name(&self.scene, line);
                    self.form.message = Some((
                        false,
                        format!("Прямая {} проецируется в точку — направление не определено", crate::common::sub(&ln, i)),
                    ));
                    return;
                }
            }
        }
        if let (Some(m), Some(v)) = (constraints::measure(&kind, proj, &g), kind.value_mut()) {
            *v = (m * 100.0).round() / 100.0;
        }
        if let Some(dup) = constraints::duplicate(&self.scene, &kind, proj) {
            self.form.message = Some((false, "Такое ограничение уже наложено".into()));
            self.conflicts = vec![dup];
            return;
        }
        let value = kind.value();
        // что должно остаться на месте: две точки (∥/⊥ по точкам — поворачивается прямая),
        // первая из двух прямых (как в Onshape — подстраивается вторая)
        let keep_ids: Vec<Id> = match kind {
            CKind::DirPts { p, q, .. } => vec![p, q],
            CKind::Parallel { a, .. } | CKind::Perp { a, .. } => self.scene.get(a).map(|o| o.def.deps()).unwrap_or_default(),
            _ => vec![],
        };
        let keep: Vec<(Id, [bool; 3])> = keep_ids.into_iter().map(|i| (i, [true; 3])).collect();
        let mut id = 0;
        let res = self.apply_checked_keeping(
            |s| {
                id = s.add_constraint(kind, proj);
                id
            },
            &keep,
        );
        if let Err(e) = res {
            self.form.message = Some((false, e));
            return;
        }
        let text = self
            .scene
            .constraints
            .iter()
            .find(|c| c.id == id)
            .map(|c| constraints::describe(c, &self.scene))
            .unwrap_or_default();
        self.form.last_dim = value.is_some().then_some(id);
        // размер — сразу открыть поле ввода значения на чертеже (как в Onshape)
        if let Some(v) = value {
            self.editing = Some((id, fmt(v)));
        }
        self.dirty = true;
        self.form.message = Some((true, text));
    }

    /// Изменить систему ограничений с проверкой совместности. `f` вносит
    /// изменение и возвращает затронутое ограничение. Если после изменения
    /// ограничения невыполнимы (а до него выполнялись) — изменение отменяется,
    /// а конфликтующие ограничения подсвечиваются.
    pub(super) fn apply_checked(&mut self, f: impl FnOnce(&mut Scene) -> Id) -> Result<(), String> {
        self.apply_checked_keeping(f, &[])
    }

    /// Как `apply_checked`; `keep` — точки, которые решатель по возможности не двигает.
    pub(super) fn apply_checked_keeping(
        &mut self,
        f: impl FnOnce(&mut Scene) -> Id,
        keep: &[(Id, [bool; 3])],
    ) -> Result<(), String> {
        let before_ok = constraints::max_error(&self.scene) <= constraints::SATISFIED;
        let snapshot = self.scene.clone();
        let subject = f(&mut self.scene);
        self.dirty = true;
        if !before_ok {
            // система и так не выполнялась — проверять нечего
            self.conflicts.clear();
            return Ok(());
        }
        if let Some(solved) = constraints::try_solve_keeping(&self.scene, keep) {
            self.scene = solved;
            self.conflicts.clear();
            return Ok(());
        }
        let culprits = constraints::conflict_set(&self.scene, subject);
        let desc = |id: Id| {
            self.scene
                .constraints
                .iter()
                .find(|c| c.id == id)
                .map(|c| constraints::describe(c, &self.scene))
                .unwrap_or_default()
        };
        let what = desc(subject);
        let msg = if culprits.is_empty() {
            format!("«{what}» невыполнимо при остальных ограничениях — изменение отменено")
        } else {
            let list: Vec<String> = culprits.iter().map(|c| format!("«{}»", desc(*c))).collect();
            format!(
                "Конфликт: «{what}» противоречит {} — изменение отменено. \
                 Удалите или отключите одно из них.",
                list.join(", ")
            )
        };
        self.scene = snapshot;
        self.conflicts = culprits;
        Err(msg)
    }

    /// Изменить значение размера с проверкой совместности.
    pub(super) fn set_dim_value(&mut self, cid: Id, v: f64) -> bool {
        let res = self.apply_checked(|s| {
            if let Some(c) = s.constraints.iter_mut().find(|c| c.id == cid)
                && let Some(x) = c.kind.value_mut()
            {
                *x = v;
            }
            cid
        });
        match res {
            Ok(()) => true,
            Err(e) => {
                self.form.message = Some((false, e));
                false
            }
        }
    }

    /// Включить / выключить ограничение с проверкой совместности.
    pub(super) fn toggle_constraint(&mut self, cid: Id) {
        let enable = self.scene.constraints.iter().any(|c| c.id == cid && !c.enabled);
        let res = self.apply_checked(|s| {
            if let Some(c) = s.constraints.iter_mut().find(|c| c.id == cid) {
                c.enabled = !c.enabled;
            }
            cid
        });
        if let Err(e) = res {
            self.form.message = Some((false, e));
        } else if enable {
            self.form.message = Some((true, "Ограничение включено".into()));
        }
    }

    /// Анализ 3D: попытаться создать измерение по выбранным объектам.
    /// Возвращает true, если измерение создано.
    pub(super) fn advance_measure(&mut self) -> bool {
        let Some(kind) = self.form.tool.measure() else { return false };
        let picks: Vec<(Id, Kind, bool)> = self
            .form
            .slots
            .iter()
            .filter_map(|id| {
                let o = self.scene.get(*id)?;
                Some((*id, o.def.kind(), matches!(o.def, Def::Segment { .. })))
            })
            .collect();
        match measure::step(kind, &picks) {
            MStep::Wait => false,
            MStep::Done(m) => {
                self.form.reset_input();
                let g = self.scene.evaluate();
                let bx = work_box(&g);
                match measure::eval(&m, &self.scene, &g, &bx) {
                    Some(r) => {
                        self.form.message = Some((true, r.text));
                        let same = |x: &Measure| x.kind == m.kind && x.a == m.a && x.b == m.b;
                        if !self.measures.iter().any(same) {
                            self.measures.push(m);
                        }
                        true
                    }
                    None => {
                        self.form.message = Some((false, "Не удалось измерить: геометрия не определена".into()));
                        false
                    }
                }
            }
            MStep::Err(e) => {
                self.form.message = Some((false, e));
                self.form.reset_input();
                false
            }
        }
    }

    /// Ограничение: попытаться завершить ввод.
    pub(super) fn advance_constraint(&mut self, finish: bool) {
        match self.form.constraint_step(&self.scene, finish) {
            Step::Wait => {
                if finish && !self.form.slots.is_empty() {
                    self.form.message = Some((false, "Выбрано недостаточно объектов".into()));
                }
            }
            Step::Done(k) => self.create_constraint(k),
            Step::Err(e) => {
                self.form.message = Some((false, e));
                self.form.reset_input();
            }
        }
    }

    /// ∥/⊥ между осью дополнительной плоскости и проекцией прямой.
    /// ∥/⊥ между осью дополнительной плоскости и проекцией прямой (или прямой
    /// через проекции двух точек). Возвращает `true`, если выбор относится к доп.
    /// плоскости (обработан здесь).
    pub(super) fn try_aux_align(&mut self, tool: Tool, picks: &[(Id, Option<Proj>)]) -> bool {
        let is_aux = |s: &Scene, id: Id| s.get(id).is_some_and(|o| matches!(o.def, Def::AuxProj { .. }));
        let Some(&(aux, aux_pr)) = picks.iter().find(|p| is_aux(&self.scene, p.0)) else { return false };
        self.form.reset_input();
        if !matches!(tool, Tool::Parallel | Tool::Perp) {
            self.form.message =
                Some((false, "К оси доп. плоскости применимы только параллельность и перпендикулярность".into()));
            return true;
        }
        let g = self.scene.evaluate();
        let Some(Geo::Aux(ag)) = g.get(&aux) else {
            self.form.message = Some((false, "Плоскость не определена".into()));
            return true;
        };
        let ag = **ag;
        let others: Vec<(Id, Option<Proj>)> = picks.iter().copied().filter(|p| p.0 != aux).collect();
        if others.iter().any(|p| p.0 == aux || is_aux(&self.scene, p.0)) {
            self.form.message = Some((false, "Укажите одну доп. плоскость и прямую (или две точки)".into()));
            return true;
        }
        // для π₄ от основной плоскости — проекции берутся в поле этой плоскости
        if ag.parent.is_none()
            && let Some((_, Some(pr))) = others.iter().find(|p| p.1.is_some_and(|pr| pr != ag.base))
        {
            let an = o_name(&self.scene, aux);
            self.form.message = Some((
                false,
                format!(
                    "Ось {an} лежит в поле {} — укажите проекции там, а не в поле {}",
                    ag.base.name(),
                    pr.name()
                ),
            ));
            return true;
        }
        let kind = |id: Id| self.scene.get(id).map(|o| o.def.kind());
        let wait = |me: &mut Self, msg: &str| {
            me.form.slots = picks.iter().map(|p| p.0).collect();
            me.form.slot_projs = picks.iter().map(|p| p.1).collect();
            me.form.cproj = aux_pr;
            me.form.message = Some((true, msg.into()));
        };
        let (line, to) = match others.iter().map(|p| kind(p.0)).collect::<Vec<_>>()[..] {
            [] => {
                wait(self, "Теперь щёлкните прямую (отрезок) или две точки");
                return true;
            }
            [Some(Kind::Point)] => {
                wait(self, "Щёлкните вторую точку");
                return true;
            }
            [Some(Kind::Linear)] => (others[0].0, None),
            [Some(Kind::Point), Some(Kind::Point)] => (others[0].0, Some(others[1].0)),
            _ => {
                self.form.message =
                    Some((false, "Ось доп. плоскости связывается с прямой (отрезком) или двумя точками".into()));
                return true;
            }
        };
        let deps = self.scene.dependents(aux);
        if deps.contains(&line) || to.is_some_and(|t| deps.contains(&t)) {
            self.form.message = Some((false, "Объект построен на этой плоскости — связь создала бы цикл".into()));
            return true;
        }
        let perp = tool == Tool::Perp;
        let mut al = AuxAlign { line, to, perp, flip: false };
        let Some((mut du, mut dv)) = align_dir(&al, &ag.base_frame, &g) else {
            self.form.message = Some((
                false,
                if to.is_some() {
                    "Проекции точек совпадают — направление не определено".into()
                } else {
                    "Прямая проецируется в точку — направление не определено".into()
                },
            ));
            return true;
        };
        if perp {
            (du, dv) = (-dv, du);
        }
        // ось сохраняет своё направление (а новые проекции — свою сторону)
        let (o0, o1) = (ag.base_frame.st(ag.frame.o3), ag.base_frame.st(ag.frame.o3 + ag.frame.eu));
        al.flip = du * (o1.0 - o0.0) + dv * (o1.1 - o0.1) < 0.0;
        let old = self.scene.objects.clone();
        // прямая и точки должны вычисляться раньше плоскости: переносим плоскость
        // и всё зависящее от неё в конец
        let pos = |s: &Scene, id: Id| s.objects.iter().position(|o| o.id == id);
        let ai = pos(&self.scene, aux).unwrap_or(0);
        if al.refs().iter().any(|r| pos(&self.scene, *r).is_some_and(|i| i > ai)) {
            let (mv, keep): (Vec<Object>, Vec<Object>) =
                self.scene.objects.drain(..).partition(|o| deps.contains(&o.id));
            self.scene.objects = keep;
            self.scene.objects.extend(mv);
        }
        if let Some(Object { def: Def::AuxProj { align, .. }, .. }) = self.scene.get_mut(aux) {
            *align = Some(al);
        }
        let g = self.scene.evaluate();
        if !matches!(g.get(&aux), Some(Geo::Aux(_))) {
            self.scene.objects = old;
            self.form.message = Some((false, "Не удалось выровнять ось".into()));
            return true;
        }
        let an = o_name(&self.scene, aux);
        self.form.message =
            Some((true, format!("Ось {an} {} {}", if perp { "⊥" } else { "∥" }, align_name(&self.scene, &al, None))));
        self.dirty = true;
        true
    }
}
