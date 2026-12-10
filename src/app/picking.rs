//! Выбор объектов щелчком, построение по щелчкам на эпюре, плоскости проекций и их меню.

use super::*;

impl DgApp {
    /// Выбор объекта щелчком (`proj` — проекция, если щёлкнули на эпюре).
    pub(super) fn handle_pick(&mut self, picked: Option<Id>, proj: Option<Proj>) {
        let tool = self.form.tool;
        if tool == Tool::Select {
            self.selected_c = None;
            match picked {
                None => self.sel.clear(),
                Some(id) => match self.sel.iter().position(|s| s.0 == id) {
                    Some(i) if self.sel[i].1 == proj => {
                        self.sel.remove(i);
                    }
                    Some(i) => self.sel[i].1 = proj,
                    None => self.sel.push((id, proj)),
                },
            }
            return;
        }
        if tool.measure().is_some() {
            match picked {
                Some(id) if !self.form.slots.contains(&id) => {
                    self.form.slots.push(id);
                    self.form.message = None;
                    self.advance_measure();
                }
                Some(_) => {}
                None => self.form.reset_input(),
            }
            return;
        }
        if tool.is_constraint() {
            let Some(id) = picked else {
                if tool == Tool::Dimension && !self.form.slots.is_empty() {
                    self.advance_constraint(true);
                } else {
                    self.form.reset_input();
                }
                return;
            };
            if self.form.slots.contains(&id) {
                return;
            }
            let mut picks: Vec<(Id, Option<Proj>)> = self
                .form
                .slots
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, self.form.slot_projs.get(i).copied().flatten()))
                .collect();
            picks.push((id, proj));
            if self.try_aux_align(tool, &picks) {
                return;
            }
            let Some(pr) = proj else {
                self.form.message = Some((false, "Ограничения задаются на эпюре — щёлкните проекцию".into()));
                return;
            };
            if let Some(cp) = self.form.cproj
                && cp != pr
                && !self.form.slots.is_empty()
            {
                self.form.message = Some((
                    false,
                    format!(
                        "Ограничение не может связывать объекты разных полей эпюра: первый объект выбран в {}, \
                         этот — в {}",
                        cp.name(),
                        pr.name()
                    ),
                ));
                return;
            }
            if self.form.slots.contains(&id) {
                return;
            }
            self.form.cproj = Some(pr);
            self.form.message = None;
            self.form.slots.push(id);
            self.form.slot_projs.push(proj);
            self.advance_constraint(false);
            return;
        }
        let Some(id) = picked else { return };
        let Some(kind) = self.scene.get(id).map(|o| o.def.kind()) else { return };
        if tool == Tool::TrueLen {
            if kind == Kind::Linear {
                self.create_true_len(id, proj);
            } else {
                self.form.message = Some((false, "Щёлкните проекцию отрезка".into()));
            }
            return;
        }
        if tool == Tool::Align {
            let spec = self.form.slot_spec();
            let n0 = spec.len() - 1;
            let k = self.form.slots.len();
            if k < n0 {
                // плоскость, точка линии уровня
                if spec[k].1.contains(&kind) && !self.form.slots.contains(&id) {
                    self.form.slots.push(id);
                    self.form.message = None;
                } else {
                    self.form.message = Some((false, format!("Нужно указать: {}", spec[k].0.to_lowercase())));
                }
                return;
            }
            // объекты плоскости (можно и саму плоскость): щелчок добавляет, повторный — убирает
            if let Some(i) = self.form.slots[n0..].iter().position(|s| *s == id) {
                self.form.slots.remove(n0 + i);
            } else if let Err(e) = self.rot_points(id) {
                self.form.message = Some((false, e));
            } else {
                self.form.slots.push(id);
                self.form.message = Some((true, "Щёлкните ещё объекты плоскости или нажмите ✔ / Enter.".into()));
            }
            return;
        }
        if tool == Tool::Loft || (tool == Tool::Sweep && self.form.slots.len() >= 2) {
            // список сечений / дополнительные направляющие: щелчок добавляет, повторный — убирает
            if DIRX.contains(&kind) {
                match self.form.slots.iter().position(|s| *s == id) {
                    Some(i) if tool == Tool::Loft || i >= 2 => {
                        self.form.slots.remove(i);
                    }
                    Some(_) => {}
                    None => self.form.slots.push(id),
                }
            }
            return;
        }
        if matches!(tool, Tool::Prism | Tool::Pyramid) {
            if kind != Kind::Point {
                self.form.message = Some((false, "Щёлкайте точки".into()));
                return;
            }
            if !self.form.poly_closed {
                if self.form.slots.first() == Some(&id) && self.form.slots.len() >= 3 {
                    self.form.poly_closed = true;
                    let first = o_name(&self.scene, id);
                    self.form.message = Some((
                        true,
                        if tool == Tool::Prism {
                            format!("Основание замкнуто. Щёлкните вершину верхнего основания над {first} (боковое ребро).")
                        } else {
                            "Основание замкнуто. Щёлкните вершину пирамиды.".into()
                        },
                    ));
                } else if !self.form.slots.contains(&id) {
                    self.form.slots.push(id);
                    self.form.message = Some((
                        true,
                        if self.form.slots.len() >= 3 {
                            "Щёлкните следующую вершину основания или первую — замкнуть.".into()
                        } else {
                            "Щёлкните следующую вершину основания.".into()
                        },
                    ));
                }
                return;
            }
            if self.form.slots.contains(&id) {
                self.form.message = Some((false, "Вершина не может быть точкой основания".into()));
                return;
            }
            let base = self.form.slots.clone();
            let def = if tool == Tool::Prism { Def::Prism { base, top: id } } else { Def::Pyramid { base, apex: id } };
            let nid = self.scene.add(self.form.name.clone(), def);
            let name = o_name(&self.scene, nid);
            self.form.message = Some(match self.scene.evaluate().get(&nid) {
                Some(Geo::Invalid(e)) => (false, format!("{name}: {e}")),
                _ => (true, format!("Создан объект {name}")),
            });
            self.select_one(nid, None);
            self.form.reset_input();
            self.form.name = self.scene.suggest_name(Kind::Surface);
            self.dirty = true;
            return;
        }
        if tool == Tool::Unfold {
            if kind == Kind::Surface {
                self.create_unfold(id);
            } else {
                self.form.message = Some((false, "Щёлкните тело: призму, пирамиду, цилиндр или конус".into()));
            }
            return;
        }
        if matches!(tool, Tool::Spline | Tool::Bezier) {
            if kind != Kind::Point {
                return;
            }
            if self.form.slots.first() == Some(&id) && self.form.slots.len() >= 3 {
                // замкнуть: сплайн — признаком, Безье — повтором первой опорной точки
                if tool == Tool::Spline {
                    self.form.spline_closed = true;
                } else {
                    self.form.slots.push(id);
                }
                self.create_object();
            } else if !self.form.slots.contains(&id) {
                self.form.slots.push(id);
            }
            return;
        }
        // вращение: после центра и первого объекта щелчки добавляют / убирают объекты —
        // все поворачиваются вместе, общие вершины — один раз
        if matches!(tool, Tool::Rotate | Tool::Move) && self.form.slots.len() >= 2 {
            if ROT.contains(&kind) && id != self.form.slots[0] {
                if let Some(i) = self.form.slots.iter().position(|s| *s == id) {
                    if self.form.slots.len() > 2 {
                        self.form.slots.remove(i);
                    }
                } else {
                    self.form.slots.push(id);
                }
                self.form.refocus = true;
            }
            return;
        }
        // построения: заполняем слоты по видам
        let spec = self.form.slot_spec();
        if let Some((_, kinds)) = spec.get(self.form.slots.len())
            && kinds.contains(&kind)
            && !self.form.slots.contains(&id)
        {
            self.form.slots.push(id);
            if self.form.slots.len() == spec.len() {
                if tool == Tool::Move {
                    self.form.message = Some((true, "Задайте поворот и сдвиг (или ещё объекты) и нажмите ✔ / Enter.".into()));
                    self.form.refocus = true;
                } else if tool == Tool::Rotate {
                    // сначала угол: ввод сразу в поле угла, ✔ / Enter — повернуть
                    self.form.message = Some((true, "Задайте угол (или «∥ оси») и нажмите ✔ / Enter.".into()));
                    self.form.refocus = true;
                } else if tool == Tool::Sweep {
                    self.form.message =
                        Some((true, "Щёлкните ещё направляющие или нажмите ✔ / Enter.".into()));
                } else {
                    self.create_object();
                }
            }
        } else if let Some((n, _)) = spec.get(self.form.slots.len()) {
            self.form.message = Some((false, format!("Нужно указать: {}", n.to_lowercase())));
        }
    }

    /// Щелчок на эпюре.
    pub(super) fn handle_click_2d(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        let tool = self.form.tool;
        if tool == Tool::AuxPlane {
            self.aux_click(c, geo);
            return;
        }
        if matches!(tool, Tool::Segment | Tool::Line) {
            self.segment_click(c, geo);
            return;
        }
        if tool == Tool::EpLine {
            self.ep_click(c);
            return;
        }
        if tool == Tool::Annot {
            self.annot_click(c, geo);
            return;
        }
        if tool == Tool::PointSurf {
            self.point_surf_click(&c);
            return;
        }
        if tool != Tool::Point {
            self.handle_pick(c.obj, c.obj_proj);
            return;
        }
        // точка на прямой: щелчок по проекции прямой
        if let Some(id) = c.obj
            && let Some(o) = self.scene.get(id)
        {
            match o.def.kind() {
                Kind::Point => {
                    self.select_one(id, c.obj_proj);
                    return;
                }
                Kind::Linear => {
                    let pr = c.obj_proj.unwrap_or(c.proj);
                    if let Some(p) = geo
                        .get(&id)
                        .and_then(|g| g.as_line())
                        .and_then(|l| point_on_line_from_projection(l, pr, c.raw))
                    {
                        let r = |v: f64| (v * 100.0).round() / 100.0;
                        let p = V3::new(r(p.x), r(p.y), r(p.z));
                        let pid = self.scene.add(self.form.name.clone(), Def::Point { p });
                        // точка принадлежит прямой, если её проекции лежат на проекциях прямой
                        self.scene.add_constraint(CKind::Coincident { a: pid, b: id }, Proj::H);
                        self.scene.add_constraint(CKind::Coincident { a: pid, b: id }, Proj::V);
                        let (pn, ln) = (o_name(&self.scene, pid), o_name(&self.scene, id));
                        self.form.message = Some((true, format!("Точка {pn} ∈ {ln} (в π₁ и π₂)")));
                        self.form.name = self.scene.suggest_name(Kind::Point);
                        self.form.pending = None;
                        self.select_one(pid, None);
                        self.dirty = true;
                        return;
                    }
                }
                _ => {}
            }
        }
        if let Some(id) = self.point_by_clicks(&c, geo) {
            self.select_one(id, None);
        }
    }

    /// Отрезок/прямая без диалога: точки берутся щелчком по проекциям или
    /// создаются двумя щелчками в разных полях; отрезки строятся цепочкой.
    pub(super) fn segment_click(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        let tool = self.form.tool;
        let pid = match c.obj {
            Some(id) if self.scene.get(id).is_some_and(|o| o.def.kind() == Kind::Point) => {
                self.form.pending = None;
                Some(id)
            }
            _ => self.point_by_clicks(&c, geo),
        };
        let Some(pid) = pid else { return };
        if self.form.slots.last() == Some(&pid) {
            return;
        }
        self.form.slots.push(pid);
        if self.form.slots.len() < 2 {
            self.form.message = None;
            return;
        }
        self.form.name = self.scene.suggest_name(tool.result_kind());
        self.create_object();
        self.sel.clear();
        if tool == Tool::Segment {
            // продолжаем ломаную от конца
            self.form.slots = vec![pid];
        }
    }

    /// Точка эпюра по щелчку: проекция точки (привязка к ней) или место чертежа.
    fn ep_of_click(&self, c: &Click2D) -> EpPt {
        match (c.obj, c.obj_proj) {
            (Some(id), Some(pr)) if self.scene.get(id).is_some_and(|o| o.def.kind() == Kind::Point) => {
                EpPt::On(id, RotPlane::Main(pr))
            }
            _ => {
                let r = |v: f64| (v * 2.0).round() / 2.0;
                EpPt::Fixed([r(c.epure.0), r(c.epure.1)])
            }
        }
    }

    /// Размер, надпись или надпись с выноской — по щелчкам на эпюре.
    pub(super) fn annot_click(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        let pt = self.ep_of_click(&c);
        let text = self.form.annot_text.trim().to_string();
        let def = match (self.form.annot_mode, self.form.annot_pts.as_slice()) {
            (AnnotMode::Dim, []) | (AnnotMode::Dim, [_]) | (AnnotMode::Leader, []) => {
                if self.form.annot_pts.last() != Some(&pt) {
                    self.form.annot_pts.push(pt);
                }
                self.form.message = None;
                return;
            }
            (AnnotMode::Dim, [a, b, ..]) => {
                let (Some(pa), Some(pb)) = (a.resolve(geo), b.resolve(geo)) else {
                    self.form.reset_input();
                    return;
                };
                let l = (pb.0 - pa.0).hypot(pb.1 - pa.1);
                if l < 1e-9 {
                    self.form.message = Some((false, "Концы размера совпадают".into()));
                    self.form.reset_input();
                    return;
                }
                // относ — проекция щелчка на нормаль к ab (как в view2d)
                let n = ((pb.1 - pa.1) / l, -(pb.0 - pa.0) / l);
                let off = (c.epure.0 - pa.0) * n.0 + (c.epure.1 - pa.1) * n.1;
                let off = (off * 2.0).round() / 2.0;
                Def::Dim { a: *a, b: *b, off, text }
            }
            (AnnotMode::Note, _) => {
                if text.is_empty() {
                    self.form.message = Some((false, "Введите текст надписи в диалоге".into()));
                    return;
                }
                Def::Note { at: EpPt::Fixed(match pt {
                    EpPt::Fixed(w) => w,
                    EpPt::On(..) => [c.epure.0, c.epure.1],
                }), text, leader: None }
            }
            (AnnotMode::Leader, [target, ..]) => {
                if text.is_empty() {
                    self.form.message = Some((false, "Введите текст надписи в диалоге".into()));
                    return;
                }
                Def::Note { at: EpPt::Fixed([c.epure.0, c.epure.1]), text, leader: Some(*target) }
            }
        };
        let name = self.scene.suggest_name(Kind::Epure);
        let id = self.scene.add(name, def);
        if let Some(o) = self.scene.get_mut(id) {
            o.color = [128, 128, 128];
        }
        self.form.annot_pts.clear();
        self.form.message = Some((true, format!("{} добавлен(а) — её можно перетаскивать; текст — в свойствах.", o_name(&self.scene, id))));
        self.dirty = true;
    }

    /// Линия построения: щелчок по проекции точки — конец привязан к ней, по пустому
    /// месту — конец в этом месте чертежа.
    pub(super) fn ep_click(&mut self, c: Click2D) {
        let pt = self.ep_of_click(&c);
        let Some(a) = self.form.ep_first else {
            self.form.ep_first = Some(pt);
            self.form.message = None;
            return;
        };
        if a == pt {
            return;
        }
        let name = self.scene.suggest_name(Kind::Epure);
        let id = self.scene.add(name, Def::EpLine { a, b: pt, dashed: self.form.ep_dashed, ext: self.form.ep_ext });
        if let Some(o) = self.scene.get_mut(id) {
            o.color = [110, 110, 110];
        }
        // цепочкой — от конца
        self.form.ep_first = Some(pt);
        self.form.message = Some((true, format!("Линия {} построена (только на эпюре). Esc — завершить.", o_name(&self.scene, id))));
        self.dirty = true;
    }

    /// Метод прямоугольного треугольника на проекции отрезка `seg` в поле `pr`.
    pub(super) fn create_true_len(&mut self, seg: Id, pr: Option<Proj>) {
        if !matches!(self.scene.get(seg).map(|o| &o.def), Some(Def::Segment { .. })) {
            self.form.message = Some((false, "Нужен отрезок (щёлкните проекцию отрезка)".into()));
            return;
        }
        let field = match self.cur_plane() {
            PlaneRef::Aux(a) if pr.is_none() => RotPlane::Aux(a),
            _ => RotPlane::Main(pr.unwrap_or(Proj::H)),
        };
        let sn = o_name(&self.scene, seg);
        let mut name = format!("|{sn}|");
        while self.scene.objects.iter().any(|o| o.name == name) {
            name.push('′');
        }
        let id = self.scene.add(name, Def::TrueLen { seg, field, flip: false });
        if let Some(col) = self.scene.get(seg).map(|o| o.color)
            && let Some(o) = self.scene.get_mut(id)
        {
            o.color = col;
        }
        let g = self.scene.evaluate();
        if let (Some(Geo::Segment(a, b)), Some(f)) = (g.get(&seg), field.frame(&g)) {
            let t = true_len_tri(&f, *a, *b, false);
            self.form.message = Some((
                true,
                format!("{sn}: натуральная величина {}, угол наклона к {} — {}°", fmt(t.len), self.field_name(field), fmt(t.angle)),
            ));
        }
        self.select_one(id, None);
        self.dirty = true;
    }

    pub(super) fn field_name(&self, f: RotPlane) -> String {
        match f {
            RotPlane::Main(pr) => pr.name().to_string(),
            RotPlane::Aux(a) => o_name(&self.scene, a),
        }
    }

    /// Новая точка двумя щелчками в разных полях эпюра (первый — запоминается).
    pub(super) fn point_by_clicks(&mut self, c: &Click2D, geo: &HashMap<Id, Geo>) -> Option<Id> {
        // по порядку «исходная (текущая) плоскость → вторая плоскость оси»
        if let Some((pa, pb)) = self.point_axis(geo) {
            let p = self.aux_point_click(c, pa, pb, geo)?;
            return Some(self.add_point_at(p));
        }
        let (a, b) = c.uv;
        let Some((pp, pa, pb)) = self.form.pending else {
            self.form.pending = Some((c.proj, a, b));
            return None;
        };
        use Proj::*;
        let xyz = match (pp, c.proj) {
            (V, H) => Some((pa, b, pb)),
            (H, V) => Some((pa, pb, b)),
            (V, W) => Some((pa, a, pb)),
            (W, V) => Some((a, pa, pb)),
            (H, W) => Some((pa, pb, b)),
            (W, H) => Some((a, pa, pb)),
            _ => None,
        };
        match xyz {
            Some((x, y, z)) => Some(self.add_point_at(V3::new(x, y, z))),
            None => {
                self.form.pending = Some((c.proj, a, b));
                None
            }
        }
    }

    pub(super) fn add_point_at(&mut self, p: V3) -> Id {
        let name = if self.form.tool == Tool::Point {
            self.form.name.clone()
        } else {
            self.scene.suggest_name(Kind::Point)
        };
        let id = self.scene.add(name, Def::Point { p });
        let n = o_name(&self.scene, id);
        self.form.message = Some((true, format!("Точка {n} ({}; {}; {})", fmt(p.x), fmt(p.y), fmt(p.z))));
        if self.form.tool == Tool::Point {
            self.form.name = self.scene.suggest_name(Kind::Point);
        }
        self.form.pending = None;
        self.dirty = true;
        id
    }

    // --- текущая плоскость и оси перехода

    pub(super) fn cur_plane(&self) -> PlaneRef {
        match self.form.aux_base {
            Some(id) => PlaneRef::Aux(id),
            None => PlaneRef::Main(self.form.cur_main),
        }
    }
    pub(super) fn set_cur_plane(&mut self, p: PlaneRef) {
        if p == self.cur_plane() {
            return;
        }
        match p {
            PlaneRef::Main(pr) => {
                self.form.aux_base = None;
                self.form.cur_main = pr;
            }
            PlaneRef::Aux(id) => self.form.aux_base = Some(id),
        }
        self.form.pt_axis = None;
        self.form.reset_input();
    }
    /// Все плоскости проекций сцены (для выбора текущей).
    pub(super) fn planes(&self) -> Vec<PlaneRef> {
        let mut v = vec![PlaneRef::Main(Proj::H), PlaneRef::Main(Proj::V)];
        if self.settings.show_p3 {
            v.push(PlaneRef::Main(Proj::W));
        }
        v.extend(self.scene.objects.iter().filter(|o| o.def.kind() == Kind::Aux).map(|o| PlaneRef::Aux(o.id)));
        v
    }
    pub(super) fn plane_name(&self, p: PlaneRef) -> String {
        match p {
            PlaneRef::Main(pr) => pr.name().to_string(),
            PlaneRef::Aux(id) => o_name(&self.scene, id),
        }
    }
    pub(super) fn plane_index(&self, p: PlaneRef) -> u8 {
        match p {
            PlaneRef::Main(pr) => pr.index(),
            PlaneRef::Aux(id) => self.scene.aux_index(id),
        }
    }
    /// Базовая плоскость доп. плоскости.
    pub(super) fn plane_parent(&self, id: Id) -> Option<PlaneRef> {
        match self.scene.get(id).map(|o| &o.def) {
            Some(Def::AuxProj { parent: Some(p), .. }) => Some(PlaneRef::Aux(*p)),
            Some(Def::AuxProj { base, .. }) => Some(PlaneRef::Main(*base)),
            _ => None,
        }
    }
    /// Оси перехода от текущей плоскости: пары (база, вторая плоскость).
    pub(super) fn point_axes(&self) -> Vec<(PlaneRef, PlaneRef)> {
        use PlaneRef::*;
        let cur = self.cur_plane();
        let mut v = Vec::new();
        match cur {
            Main(Proj::H) => v.push((Main(Proj::H), Main(Proj::V))),
            Main(Proj::V) => {
                v.push((Main(Proj::H), Main(Proj::V)));
                if self.settings.show_p3 {
                    v.push((Main(Proj::V), Main(Proj::W)));
                }
            }
            Main(Proj::W) => v.push((Main(Proj::V), Main(Proj::W))),
            Aux(id) => v.extend(self.plane_parent(id).map(|p| (p, cur))),
        }
        for o in &self.scene.objects {
            if o.def.kind() == Kind::Aux && self.plane_parent(o.id) == Some(cur) {
                v.push((cur, Aux(o.id)));
            }
        }
        v
    }
    /// Выбранная ось перехода (по умолчанию — первая).
    pub(super) fn point_axis(&self, geo: &HashMap<Id, Geo>) -> Option<(PlaneRef, PlaneRef)> {
        let axes: Vec<_> = self.point_axes().into_iter().filter(|a| self.axis_geom(a.0, a.1, geo).is_some()).collect();
        self.form.pt_axis.filter(|a| axes.contains(a)).or(axes.first().copied())
    }
    /// Все оси эпюра: пары смежных плоскостей (база, вторая).
    pub(super) fn all_axes(&self, geo: &HashMap<Id, Geo>) -> Vec<(PlaneRef, PlaneRef)> {
        use PlaneRef::*;
        let mut v = vec![(Main(Proj::H), Main(Proj::V))];
        if self.settings.show_p3 {
            v.push((Main(Proj::V), Main(Proj::W)));
        }
        for o in self.scene.objects.iter().filter(|o| o.def.kind() == Kind::Aux) {
            if let Some(p) = self.plane_parent(o.id) {
                v.push((p, Aux(o.id)));
            }
        }
        v.retain(|a| self.axis_geom(a.0, a.1, geo).is_some());
        v
    }
    pub(super) fn hl_plane(&self, p: PlaneRef, geo: &HashMap<Id, Geo>) -> Option<HlPlane> {
        match p {
            PlaneRef::Main(pr) => Some(HlPlane::Main(pr)),
            PlaneRef::Aux(_) => self.plane_frame(p, geo).map(HlPlane::Aux),
        }
    }
    /// Открыть меню замены плоскостей: выделена ось текущей плоскости.
    pub(super) fn open_plane_menu(&mut self, geo: &HashMap<Id, Geo>) {
        let axes = self.all_axes(geo);
        let cur = self.cur_plane();
        let pref = self.form.pt_axis.filter(|a| a.0 == cur || a.1 == cur);
        let i = pref
            .and_then(|p| axes.iter().position(|a| *a == p))
            .or_else(|| axes.iter().position(|a| a.1 == cur))
            .or_else(|| axes.iter().position(|a| a.0 == cur))
            .unwrap_or(0);
        let side = axes.get(i).map(|a| usize::from(a.1 == cur)).unwrap_or(0);
        self.plane_menu = Some((i, side));
    }
    /// Клавиши меню замены плоскостей: ↑↓ — ось, ←→ — плоскость, Enter — выбрать.
    pub(super) fn plane_menu_keys(&mut self, ctx: &egui::Context, geo: &HashMap<Id, Geo>) {
        let Some((mut i, mut side)) = self.plane_menu else { return };
        let axes = self.all_axes(geo);
        if axes.is_empty() {
            self.plane_menu = None;
            return;
        }
        use egui::{Key, Modifiers as M};
        let (up, down, left, right, enter, close) = ctx.input_mut(|inp| {
            (
                inp.consume_key(M::NONE, Key::ArrowUp),
                inp.consume_key(M::NONE, Key::ArrowDown),
                inp.consume_key(M::NONE, Key::ArrowLeft),
                inp.consume_key(M::NONE, Key::ArrowRight),
                inp.consume_key(M::NONE, Key::Enter),
                inp.consume_key(M::NONE, Key::Escape) || inp.consume_key(M::NONE, Key::P),
            )
        });
        let n = axes.len();
        i = i.min(n - 1);
        if up {
            i = (i + n - 1) % n;
        }
        if down {
            i = (i + 1) % n;
        }
        if left || right {
            side = 1 - side;
        }
        self.plane_menu = Some((i, side));
        if enter {
            self.apply_plane_menu(axes[i], side);
        } else if close {
            self.plane_menu = None;
        }
    }
    pub(super) fn apply_plane_menu(&mut self, axis: (PlaneRef, PlaneRef), side: usize) {
        let p = if side == 0 { axis.0 } else { axis.1 };
        self.set_cur_plane(p);
        self.form.pt_axis = Some(axis);
        self.plane_menu = None;
        self.form.message = Some((
            true,
            format!("Текущая плоскость {}, ось {}", self.plane_name(p), self.axis_label(axis.0, axis.1)),
        ));
    }
    /// Окно меню замены плоскостей.
    pub(super) fn plane_menu_window(&mut self, ctx: &egui::Context, anchor: egui::Pos2, geo: &HashMap<Id, Geo>) {
        let Some((i, side)) = self.plane_menu else { return };
        let axes = self.all_axes(geo);
        let mut pick: Option<((PlaneRef, PlaneRef), usize)> = None;
        let mut close = false;
        egui::Area::new(egui::Id::unique("plane_menu"))
            .fixed_pos(anchor)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Замена плоскостей проекций");
                        if ui.small_button("✖").clicked() {
                            close = true;
                        }
                    });
                    ui.label(
                        RichText::new("↑↓ — ось, ←→ — плоскость, Enter — выбрать, Esc — закрыть")
                            .small()
                            .color(gray(110)),
                    );
                    ui.separator();
                    egui::Grid::new("plane_menu_grid").spacing([10.0, 4.0]).show(ui, |ui| {
                        for (k, a) in axes.iter().enumerate() {
                            use crate::view2d::subscript;
                            let cur = k == i;
                            let t = format!("x{}{}", subscript(self.plane_index(a.0)), subscript(self.plane_index(a.1)));
                            ui.label(if cur { RichText::new(t).strong() } else { RichText::new(t) });
                            for (sd, p) in [(0usize, a.0), (1, a.1)] {
                                let on = cur && sd == side;
                                let txt = if self.cur_plane() == p { format!("{} •", self.plane_name(p)) } else { self.plane_name(p) };
                                if ui.selectable_label(on, txt).clicked() {
                                    pick = Some((*a, sd));
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
            });
        if let Some((a, sd)) = pick {
            self.apply_plane_menu(a, sd);
        } else if close {
            self.plane_menu = None;
        }
    }
    pub(super) fn axis_label(&self, a: PlaneRef, b: PlaneRef) -> String {
        use crate::view2d::subscript;
        format!(
            "x{}{} ({} / {})",
            subscript(self.plane_index(a)),
            subscript(self.plane_index(b)),
            self.plane_name(a),
            self.plane_name(b)
        )
    }
    pub(super) fn plane_frame(&self, p: PlaneRef, geo: &HashMap<Id, Geo>) -> Option<Frame> {
        match p {
            PlaneRef::Main(pr) => Some(Frame::main(pr)),
            PlaneRef::Aux(id) => match geo.get(&id) {
                Some(Geo::Aux(ag)) => Some(ag.frame),
                _ => None,
            },
        }
    }
    /// Ось между плоскостями `a` (база) и `b`: точка эпюра `o2`, направление `du`,
    /// `dv` — нормаль к оси в сторону поля `b`.
    pub(super) fn axis_geom(&self, a: PlaneRef, b: PlaneRef, geo: &HashMap<Id, Geo>) -> Option<Frame> {
        use PlaneRef::*;
        self.plane_frame(a, geo)?;
        match (a, b) {
            (Main(Proj::H), Main(Proj::V)) => Some(Frame { o2: (0.0, 0.0), du: (1.0, 0.0), dv: (0.0, -1.0), ..Frame::main(Proj::V) }),
            (Main(Proj::V), Main(Proj::W)) => Some(Frame { o2: (0.0, 0.0), du: (0.0, 1.0), dv: (1.0, 0.0), ..Frame::main(Proj::W) }),
            (_, Aux(_)) => self.plane_frame(b, geo),
            _ => None,
        }
    }

    /// Исходная (текущая) и вторая плоскость пары `a`–`b`.
    pub(super) fn point_planes(&self, a: PlaneRef, b: PlaneRef) -> (PlaneRef, PlaneRef) {
        if self.cur_plane() == b { (b, a) } else { (a, b) }
    }

    /// Точка по двум щелчкам в паре плоскостей `a`–`b`: первый щелчок — положение
    /// проекции на исходной (текущей) плоскости, второй — на второй плоскости
    /// пары; он переносится на линию связи (важно лишь расстояние от оси).
    pub(super) fn aux_point_click(&mut self, c: &Click2D, a: PlaneRef, b: PlaneRef, geo: &HashMap<Id, Geo>) -> Option<V3> {
        let (src, dst) = self.point_planes(a, b);
        let (fs, fd, ax) = (self.plane_frame(src, geo)?, self.plane_frame(dst, geo)?, self.axis_geom(a, b, geo)?);
        let snap = self.settings.snap;
        let rnd = |v: f64| if snap > 0.0 { (v / snap).round() * snap } else { v };
        let w = c.epure;
        let Some((_, e1)) = self.form.pending_aux else {
            let st = fs.st_of(w);
            self.form.pending_aux = Some((false, fs.epure((rnd(st.0), rnd(st.1)))));
            self.form.message = None;
            return None;
        };
        let along = |e: (f64, f64)| (e.0 - ax.o2.0) * ax.dv.0 + (e.1 - ax.o2.1) * ax.dv.1;
        let k = rnd(along(w)) - along(e1);
        let e2 = (e1.0 + ax.dv.0 * k, e1.1 + ax.dv.1 * k);
        let p = point_from_projections(&fs, e1, &fd, e2);
        let r = |v: f64| (v * 100.0).round() / 100.0;
        self.form.pending_aux = None;
        Some(V3::new(r(p.x), r(p.y), r(p.z)))
    }

    /// Базовая плоскость для новой дополнительной плоскости проекций:
    /// выбранная в диалоге дополнительная или None — основная по полю щелчка.
    pub(super) fn aux_base(&self, geo: &HashMap<Id, Geo>) -> Option<(Id, crate::scene::AuxGeo)> {
        let id = self.form.aux_base?;
        match geo.get(&id) {
            Some(Geo::Aux(ag)) => Some((id, **ag)),
            _ => None,
        }
    }

    /// Инструмент «Дополнительная плоскость проекций»: две точки новой оси
    /// в поле базовой плоскости (π₁, π₂, π₃ или уже построенной π₄, π₅…).
    pub(super) fn aux_click(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        let points: Vec<V3> = geo.values().filter_map(|g| g.as_point()).collect();
        let aux = self.aux_base(geo);
        // точка эпюра щелчка, с привязкой к проекциям точек
        let (w, field) = match aux {
            Some((_, ag)) => {
                let tol = 10.0 / self.view2d.scale as f64;
                let near = points
                    .iter()
                    .map(|p| ag.frame.epure_of(*p))
                    .map(|q| (q, (q.0 - c.epure.0).hypot(q.1 - c.epure.1)))
                    .filter(|x| x.1 < tol)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                (near.map(|x| x.0).unwrap_or(c.epure), None)
            }
            None => {
                if let (Some(id), Some(op)) = (c.obj, c.obj_proj)
                    && let Some(p) = geo.get(&id).and_then(|g| g.as_point())
                {
                    (Frame::main(op).epure_of(p), Some(op))
                } else {
                    (Frame::main(c.proj).epure(c.uv), Some(c.proj))
                }
            }
        };
        let Some(w0) = self.form.aux_first else {
            self.form.aux_first = Some(w);
            self.form.aux_field = field;
            self.form.message = None;
            return;
        };
        if field != self.form.aux_field
            && let (Some(a), Some(b)) = (self.form.aux_field, field)
        {
            self.form.message = Some((
                false,
                format!("Обе точки новой оси должны быть в одном поле ({}, а не {})", a.name(), b.name()),
            ));
            return;
        }
        if (w.0 - w0.0).hypot(w.1 - w0.1) < 1e-6 {
            return;
        }
        let (frame, base, parent, bname) = match aux {
            Some((pid, ag)) => (ag.frame, ag.base, Some(pid), o_name(&self.scene, pid)),
            None => {
                let pr = field.unwrap_or(Proj::H);
                (Frame::main(pr), pr, None, pr.name().to_string())
            }
        };
        let (p, q) = (frame.st_of(w0), frame.st_of(w));
        // новые проекции — по другую сторону оси от проекций на базовой плоскости
        let side = frame.auto_side(p, q, &points);
        let def = Def::AuxProj { base, parent, p: [p.0, p.1], q: [q.0, q.1], side, align: None };
        let id = self.scene.add(self.form.name.clone(), def);
        let n = o_name(&self.scene, id);
        self.form.message = Some((
            true,
            format!("Создана плоскость {n} ⊥ {bname}. Следующая будет строиться от {n} (база — в диалоге)."),
        ));
        self.form.name = self.scene.suggest_name(Kind::Aux);
        self.form.reset_input();
        // дальнейший перенос — от только что построенной плоскости
        self.form.aux_base = Some(id);
        self.select_one(id, None);
    }

    // -----------------------------------------------------------------------
    // Строка меню
}
