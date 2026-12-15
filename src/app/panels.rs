//! Строка меню, панель инструментов, дерево построений и списки.

use super::*;

impl DgApp {
    /// Подменю решённых примеров к задачам домашнего задания.
    fn homework_menu(&mut self, ui: &mut egui::Ui) {
        for ex in crate::homework::EXAMPLES.iter() {
            if ui
                .button(ex.title)
                .on_hover_text(format!("Решённый пример: пошаговый просмотр с пояснением к каждому шагу. Ссылка: #example={}", ex.id))
                .clicked()
            {
                self.load_scene((ex.build)());
                self.play = Some(Play { step: 0, playing: false, last: ui.ctx().input(|i| i.time) });
                ui.close();
            }
        }
    }

    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.horizontal(|ui| {
            let logo = self.logo.get_or_insert_with(|| {
                let n = LOGO_SIZE as usize;
                let img = egui::ColorImage::from_rgba_unmultiplied([n, n], LOGO_RGBA);
                ui.ctx().load_texture("logo", img, egui::TextureOptions::LINEAR)
            });
            let compact = super::is_compact(ui.ctx());
            // дерево построений: показать / скрыть (на телефоне по умолчанию скрыто)
            let tree_open = self.tree_open.unwrap_or(!compact);
            if ui
                .add(egui::Button::new(RichText::new("☰").size(16.0)).frame(false))
                .on_hover_text(crate::i18n::tr("Дерево построений: показать или скрыть"))
                .clicked()
            {
                self.tree_open = Some(!tree_open);
            }
            ui.add(egui::Image::new((logo.id(), egui::vec2(20.0, 20.0))))
                .on_hover_text(crate::i18n::tr("Project Draft — начертательная геометрия"));
            if !compact {
                ui.label(RichText::new("Project Draft").strong());
            }
            ui.separator();
            ui.menu_button(crate::i18n::tr("Файл"), |ui| {
                if ui.button(crate::i18n::tr("Пример: пересечение прямой с плоскостью")).clicked() {
                    self.load_scene(Scene::demo());
                }
                if ui.button(crate::i18n::tr("Пример: ограничения на эпюре")).clicked() {
                    self.load_scene(Scene::demo_constraints());
                }
                if ui.button(crate::i18n::tr("Пример: поверхности")).clicked() {
                    self.load_scene(Scene::demo_surfaces());
                }
                if ui.button(crate::i18n::tr("Пример: перпендикуляр, главные линии плоскости, следы, касательная")).clicked() {
                    self.load_scene(Scene::demo_lines());
                }
                if ui.button(crate::i18n::tr("Пример: замена плоскостей проекций")).clicked() {
                    self.load_scene(Scene::demo_aux());
                }
                if ui.button(crate::i18n::tr("Пример: плоскопараллельное перемещение")).clicked() {
                    self.load_scene(Scene::demo_move());
                }
                if ui.button(crate::i18n::tr("Пример: дуги, эллипсоид, поверхности по сечениям")).clicked() {
                    self.load_scene(Scene::demo_loft());
                }
                if ui.button(crate::i18n::tr("Пример: сечения и пересечения поверхностей")).clicked() {
                    self.load_scene(Scene::demo_sections());
                }
                if ui.button(crate::i18n::tr("Пример: посредники — плоскости уровня, концентрические сферы")).clicked() {
                    self.load_scene(Scene::demo_mediators());
                }
                if ui.button(crate::i18n::tr("Пример: посредники — проецирующая поверхность, теорема Монжа")).clicked() {
                    self.load_scene(Scene::demo_mediators2());
                }
                if ui.button(crate::i18n::tr("Пример: посредники — пучок плоскостей, эксцентрические сферы, рёбра")).clicked() {
                    self.load_scene(Scene::demo_mediators3());
                }
                if ui.button(crate::i18n::tr("Пример: многогранники и развёртки")).clicked() {
                    self.load_scene(Scene::demo_poly());
                }
                ui.menu_button(crate::i18n::tr("Учебные примеры: домашнее задание"), |ui| self.homework_menu(ui));
                ui.separator();
                if ui.button(crate::i18n::tr("Новый (очистить)")).clicked() {
                    self.load_scene(Scene::default());
                }
                ui.separator();
                let sheet = self.settings.sheet_mode;
                if ui
                    .button(crate::i18n::tr(if sheet { "Экспорт листа в PDF…" } else { "Экспорт эпюра в PDF…" }))
                    .on_hover_text(crate::i18n::tr("Векторный PDF для печати: линии по ГОСТ 2.303, подписи чертёжным шрифтом. Печатайте в масштабе 100 %."))
                    .clicked()
                {
                    self.export_kind = "pdf";
                    self.view2d.capture = true;
                    ui.close();
                }
                if ui.button(crate::i18n::tr(if sheet { "Экспорт листа в SVG…" } else { "Экспорт эпюра в SVG…" })).on_hover_text(crate::i18n::tr("Векторный рисунок в мм: для печати, Inkscape, отчётов")).clicked() {
                    self.export_kind = "svg";
                    self.view2d.capture = true;
                    ui.close();
                }
                if ui
                    .button(crate::i18n::tr(if sheet { "Экспорт листа в DXF…" } else { "Экспорт эпюра в DXF…" }))
                    .on_hover_text(
                        crate::i18n::tr("Чертёж в формате DXF (AutoCAD R12), в мм; линии разложены по слоям по типам линий (MAIN, THIN, HIDDEN, CENTER, PHANTOM…). DWG — закрытый формат: откройте DXF в AutoCAD, nanoCAD или КОМПАС и сохраните как DWG."),
                    )
                    .clicked()
                {
                    self.export_kind = "dxf";
                    self.view2d.capture = true;
                    ui.close();
                }
                if ui
                    .button(crate::i18n::tr("Экспорт эпюра в PNG…"))
                    .on_hover_text(crate::i18n::tr("Растровый снимок эпюра в том виде, как он на экране (в разрешении экрана)"))
                    .clicked()
                {
                    self.png_req = Some(true);
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Экспорт 3D-вида в PNG…")).on_hover_text(crate::i18n::tr("Растровый снимок 3D-вида в том виде, как он на экране")).clicked() {
                    self.png_req = Some(false);
                    ui.close();
                }
                for (kind, title) in [("svg", "Экспорт 3D-вида (аксонометрии) в SVG…"), ("pdf", "Экспорт 3D-вида (аксонометрии) в PDF…")] {
                    if ui
                        .button(title)
                        .on_hover_text(crate::i18n::tr("Линии и подписи 3D-вида в векторном виде; 1 единица сцены = 1 мм. Для аксонометрии по ГОСТ 2.317 выберите «Вид → 3D-вид: изометрия / диметрия»."))
                        .clicked()
                    {
                        self.export_kind = kind;
                        self.view3d.capture = true;
                        ui.close();
                    }
                }
                if ui.button(crate::i18n::tr("Лист и основная надпись…")).clicked() {
                    self.sheet_win = true;
                    ui.close();
                }
                ui.separator();
                if ui.button(crate::i18n::tr("Сохранить сцену в файл…")).on_hover_text(crate::i18n::tr("Файл .json со всеми объектами, ограничениями и настройками листа")).clicked() {
                    let text = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
                    self.form.message = Some(match save_text_file("scene.json", "application/json", &text) {
                        Ok(m) => (true, m),
                        Err(e) => (false, format!("Не удалось сохранить: {e}")),
                    });
                    ui.close();
                }
                if can_open_files() && ui.button(crate::i18n::tr("Открыть сцену из файла…")).clicked() {
                    open_text_file(ui.ctx(), "scene", ".json,application/json");
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Экспорт / импорт JSON…")).clicked() {
                    let s = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
                    self.json = Some((s, None));
                }
            });
            ui.menu_button(crate::i18n::tr("Правка"), |ui| {
                let (cu, cr) = self.history.as_ref().map_or((false, false), |h| (h.can_undo(), h.can_redo()));
                if ui.add_enabled(cu, egui::Button::new(crate::i18n::tr("Отменить")).shortcut_text("Ctrl+Z")).clicked() {
                    self.undo();
                }
                if ui.add_enabled(cr, egui::Button::new(crate::i18n::tr("Повторить")).shortcut_text("Ctrl+Y")).clicked() {
                    self.redo();
                }
                ui.separator();
                if ui
                    .add_enabled(!self.sel.is_empty(), egui::Button::new(crate::i18n::tr("Копировать")).shortcut_text("Ctrl+C"))
                    .on_hover_text(crate::i18n::tr("Выделенные объекты вместе со всем, на чём они построены"))
                    .clicked()
                {
                    self.copy_sel(ui.ctx());
                    ui.close();
                }
                if ui.add_enabled(self.clip.is_some(), egui::Button::new(crate::i18n::tr("Вставить")).shortcut_text("Ctrl+V")).clicked() {
                    if let Some(t) = self.clip.clone() {
                        self.paste_text(&t);
                    }
                    ui.close();
                }
            });
            ui.menu_button(crate::i18n::tr("Вид"), |ui| {
                let s = &mut self.settings;
                if ui.checkbox(&mut s.dark, "Тёмная тема").changed() {
                    apply_theme(ui.ctx(), s.dark);
                }
                if ui.button(crate::i18n::tr("Язык: English")).on_hover_text(crate::i18n::tr("Interface language / язык интерфейса (перевод частичный)")).clicked() {
                    s.english = !s.english;
                    crate::i18n::set_english(s.english);
                }
                ui.checkbox(&mut s.full_toolbar, "Все инструменты на панели")
                    .on_hover_text(crate::i18n::tr("Иначе редкие инструменты собраны в группы со списком ▾ — панель короче"));
                ui.checkbox(&mut s.sheet_mode, "Режим листа (ГОСТ)")
                    .on_hover_text(crate::i18n::tr("Чертёж на формате с рамкой и основной надписью: линии по ГОСТ 2.303, шрифт по ГОСТ 2.304, в масштабе листа"));
                if ui.button(crate::i18n::tr("Лист и основная надпись…")).clicked() {
                    self.sheet_win = true;
                    ui.close();
                }
                ui.separator();
                ui.checkbox(&mut s.show_p3, "Профильная плоскость π₃");
                ui.checkbox(&mut s.show_links, "Линии связи");
                ui.checkbox(&mut s.show_traces, "Следы плоскостей");
                ui.checkbox(&mut s.hatch, "Штриховка сечений (ГОСТ 2.306)")
                    .on_hover_text(crate::i18n::tr("Фигуры сечения поверхностей плоскостью и их натуральная величина штрихуются тонкими линиями под 45°"));
                ui.checkbox(&mut s.show_labels, "Подписи");
                ui.checkbox(&mut s.show_constraints, "Значки ограничений");
                ui.checkbox(&mut s.show_grid, "Сетка на эпюре");
                ui.checkbox(&mut s.show_generators, "Образующие поверхностей");
                ui.checkbox(&mut s.show_visibility, "Видимость на эпюре (невидимое — штрихом)")
                    .on_hover_text(crate::i18n::tr("Плоскости, заданные фигурой, и поверхности непрозрачны: закрытые ими участки линий рисуются штриховой линией"));
                ui.checkbox(&mut s.show_competing, "Конкурирующие точки (две выбранные прямые)");
                ui.separator();
                ui.checkbox(&mut s.show_3d_projections, "3D: проекции объектов");
                ui.checkbox(&mut s.show_hidden, "3D: невидимые линии пунктиром");
                ui.label(crate::i18n::tr("3D-вид:"));
                for a in crate::view3d::Axo::ALL {
                    ui.radio_value(&mut self.view3d.axo, a, a.title());
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Шаг привязки:"));
                    ui.add(egui::DragValue::new(&mut s.snap).speed(0.1).range(0.0..=50.0));
                });
                ui.separator();
                if ui.button(crate::i18n::tr("Вписать оба вида")).clicked() {
                    self.view2d.reset();
                    let g = self.scene.evaluate();
                    self.view3d.fit(&work_box(&g));
                }
            });
            ui.menu_button(crate::i18n::tr("Обучение"), |ui| {
                let on = self.play.is_some();
                if ui
                    .selectable_label(on, "Пошаговый просмотр построения")
                    .on_hover_text(crate::i18n::tr("Объекты появляются по одному в порядке построения, с описанием каждого шага"))
                    .clicked()
                {
                    self.play = if on { None } else { Some(Play { step: 1, playing: true, last: ui.ctx().input(|i| i.time) }) };
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Задания…")).clicked() {
                    self.tasks_win = true;
                    ui.close();
                }
                ui.menu_button(crate::i18n::tr("Учебные примеры: домашнее задание"), |ui| self.homework_menu(ui));
            });
            ui.menu_button(crate::i18n::tr("Справка"), |ui| {
                ui.set_max_width(380.0);
                if ui.button(crate::i18n::tr("Первые шаги…")).clicked() {
                    self.welcome = true;
                    ui.close();
                }
                // стартовая страница сайта: описание, скачивание настольной версии, вход в веб-версию;
                // в настольной версии — она же в браузере (там и новые сборки)
                if ui.button(crate::i18n::tr("О программе и скачивание…")).clicked() {
                    let url = if cfg!(target_arch = "wasm32") { "./?home" } else { "https://misanaproger.github.io/Project-Draft/?home" };
                    let open = if cfg!(target_arch = "wasm32") { egui::OpenUrl::same_tab(url) } else { egui::OpenUrl::new_tab(url) };
                    ui.ctx().open_url(open);
                    ui.close();
                }
                ui.separator();
                ui.label(crate::i18n::tr("Эпюр: колесо — масштаб, перетаскивание фона — сдвиг, двойной щелчок — вписать."));
                ui.label(crate::i18n::tr("3D: ЛКМ — вращение, ПКМ/Shift — сдвиг, колесо — масштаб."));
                ui.label(crate::i18n::tr("Esc — отмена / выход в режим выбора, Delete — удалить выбранное."));
                ui.separator();
                ui.label(crate::i18n::tr("Ctrl+C / Ctrl+V — копировать и вставить выделенные объекты."));
                ui.separator();
                ui.label(crate::i18n::tr("Ограничения действуют в проекции, по которой вы щёлкнули: например, параллельность горизонтальных проекций A′B′ ∥ C′D′."));
            });

            ui.separator();
            self.plane_combo(ui);

            // справа — состояние решателя
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let total = self.scene.constraints.iter().filter(|c| c.enabled).count();
                let bad = self
                    .scene
                    .constraints
                    .iter()
                    .filter(|c| c.enabled)
                    .filter(|c| constraints::error(c, geo).is_none_or(|e| e > constraints::SATISFIED))
                    .count();
                if total > 0 {
                    if bad == 0 {
                        ui.colored_label(OK_COLOR, format!("✔ ограничения выполнены ({total})"));
                    } else {
                        ui.colored_label(red(), format!("✖ не выполнено {bad} из {total}"))
                            .on_hover_text(crate::i18n::tr("Ограничения противоречат друг другу или геометрии"));
                    }
                }
            });
        });
    }

    // -----------------------------------------------------------------------
    // Панель инструментов

    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        // при узком окне панель прокручивается по горизонтали
        egui::ScrollArea::horizontal().id_salt("toolbar_scroll").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let (ul, rl) = match &self.history {
                    Some(h) => (h.undo_label().map(str::to_string), h.redo_label().map(str::to_string)),
                    None => (None, None),
                };
                let tip_u = format!("Отменить (Ctrl+Z){}", ul.as_ref().map(|l| format!("\n{l}")).unwrap_or_default());
                let tip_r = format!("Повторить (Ctrl+Y, Ctrl+Shift+Z){}", rl.as_ref().map(|l| format!("\n{l}")).unwrap_or_default());
                if ui.add_enabled_ui(ul.is_some(), |ui| icons::button(ui, Icon::Undo, false, &tip_u)).inner.clicked() {
                    self.undo();
                }
                if ui.add_enabled_ui(rl.is_some(), |ui| icons::button(ui, Icon::Redo, false, &tip_r)).inner.clicked() {
                    self.redo();
                }
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                let topic = self.task_topic();
                if let Some(k) = topic
                    && !self.task_all_tools
                {
                    // решается задание: только инструменты его темы
                    for &t in [Tool::Select].iter().chain(TOPIC_TOOLS[k]) {
                        let tip = format!("{}\n{}", t.title(), t.tip());
                        if icons::button(ui, t.icon(), self.form.tool == t, &tip).clicked() {
                            self.tool_clicked(t);
                        }
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    if ui
                        .small_button(crate::i18n::tr("Все инструменты"))
                        .on_hover_text(crate::i18n::tr("На панели — инструменты, нужные для заданий этой темы. Показать все инструменты"))
                        .clicked()
                    {
                        self.task_all_tools = true;
                    }
                    return;
                }
                if topic.is_some()
                    && ui
                        .small_button(crate::i18n::tr("Для задания"))
                        .on_hover_text(crate::i18n::tr("Оставить на панели только инструменты для заданий этой темы"))
                        .clicked()
                {
                    self.task_all_tools = false;
                }
                if self.settings.full_toolbar {
                    for (gi, group) in Tool::GROUPS.iter().enumerate() {
                        if gi > 0 {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(4.0);
                        }
                        for &t in group.iter() {
                            let tip = format!("{}\n{}", t.title(), t.tip());
                            if icons::button(ui, t.icon(), self.form.tool == t, &tip).clicked() {
                                self.tool_clicked(t);
                            }
                        }
                    }
                } else {
                    for (gi, group) in BAR.iter().enumerate() {
                        if gi > 0 {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(4.0);
                        }
                        for item in group.iter() {
                            match item {
                                BarItem::One(t) => {
                                    let tip = format!("{}\n{}", t.title(), t.tip());
                                    if icons::button(ui, t.icon(), self.form.tool == *t, &tip).clicked() {
                                        self.tool_clicked(*t);
                                    }
                                }
                                BarItem::Many(name, tools) => self.bar_group(ui, name, tools),
                            }
                        }
                    }
                }
            });
        });
    }

    /// Группа инструментов: кнопка последнего выбранного инструмента и стрелка со списком.
    fn bar_group(&mut self, ui: &mut egui::Ui, name: &'static str, tools: &'static [Tool]) {
        let cur = self.form.tool;
        let shown = if tools.contains(&cur) { cur } else { self.bar_last.get(name).copied().unwrap_or(tools[0]) };
        let mut pick = None;
        let tip = format!("{}\n{}\n\nЕщё в группе «{name}» — стрелка справа", shown.title(), shown.tip());
        if icons::button(ui, shown.icon(), cur == shown, &tip).clicked() {
            pick = Some(shown);
        }
        ui.add_space(-2.0);
        let arrow = icons::drop_arrow(ui, tools.contains(&cur)).on_hover_text(name);
        egui::Popup::menu(&arrow).show(|ui| {
            ui.label(RichText::new(name).weak());
            for &t in tools {
                let r = ui
                    .horizontal(|ui| {
                        icons::small_mono(ui, t.icon());
                        ui.selectable_label(cur == t, t.title())
                    })
                    .inner
                    .on_hover_text(t.tip());
                if r.clicked() {
                    pick = Some(t);
                }
            }
        });
        if let Some(t) = pick {
            self.bar_last.insert(name, t);
            self.tool_clicked(t);
        }
    }

    /// Выбор текущей плоскости проекций (в строке меню).
    pub(super) fn plane_combo(&mut self, ui: &mut egui::Ui) {
        let cur = self.cur_plane();
        let mut pick = cur;
        ui.label(crate::i18n::tr("Плоскость:"));
        egui::ComboBox::from_id_salt("cur_plane")
            .width(110.0)
            .selected_text(RichText::new(self.plane_name(cur)).strong())
            .show_ui(ui, |ui| {
                for p in self.planes() {
                    let label = match p {
                        PlaneRef::Aux(id) => match self.plane_parent(id) {
                            Some(b) => format!("{} ⊥ {}", self.plane_name(p), self.plane_name(b)),
                            None => self.plane_name(p),
                        },
                        PlaneRef::Main(_) => self.plane_name(p),
                    };
                    ui.selectable_value(&mut pick, p, label);
                }
            })
            .response
            .on_hover_text(
                "Текущая плоскость проекций: от неё строятся новые доп. плоскости, \
                 точки строятся по её осям перехода. Новая доп. плоскость становится текущей. \
                 Клавиша P — меню замены плоскостей с выбором оси стрелками.",
            );
        if pick != cur {
            self.set_cur_plane(pick);
        }
    }

    // -----------------------------------------------------------------------
    // Дерево построений (слева)

    pub(super) fn feature_tree(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.add_space(4.0);
        ui.label(RichText::new(crate::i18n::tr("Дерево построений")).strong());
        ui.add_space(2.0);
        let mut to_delete = None;
        let mut new_sel = None;
        let mut rename = None;
        for o in self.scene.objects.iter_mut() {
            let invalid = matches!(geo.get(&o.id), Some(Geo::Invalid(_)));
            let sel = self.sel.iter().any(|s| s.0 == o.id);
            let row = ui.horizontal(|ui| {
                icons::small(ui, kind_icon(&o.def));
                let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 4.0, color(o.color));
                let mut txt = RichText::new(&o.name).strong();
                if invalid {
                    txt = txt.color(red());
                } else if !o.visible {
                    txt = txt.weak();
                }
                let r = ui.selectable_label(sel, txt);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::eye(ui, o.visible).on_hover_text(if o.visible { "Скрыть" } else { "Показать" }).clicked() {
                        o.visible = !o.visible;
                    }
                    if !o.comments.is_empty() {
                        let ai = o.comments.iter().filter(|c| c.ai).count();
                        let list: Vec<String> = o
                            .comments
                            .iter()
                            .map(|c| {
                                format!(
                                    "{}{}: {}",
                                    if c.author.is_empty() { "без имени" } else { &c.author },
                                    if c.ai { " (ИИ)" } else { "" },
                                    c.text
                                )
                            })
                            .collect();
                        ui.label(
                            RichText::new(format!("✉ {}", o.comments.len()))
                                .small()
                                .color(themed(Color32::from_rgb(40, 90, 160), Color32::from_rgb(130, 180, 240))),
                        )
                        .on_hover_text(format!("Комментарии к шагу ({ai} от ИИ):\n{}", list.join("\n")));
                    }
                });
                r
            });
            let r = row.inner;
            if r.clicked() {
                new_sel = Some(o.id);
            }
            r.context_menu(|ui| {
                if ui.button(crate::i18n::tr("Переименовать")).clicked() {
                    rename = Some((o.id, o.name.clone()));
                    ui.close();
                }
                if ui.button(if o.visible { "Скрыть" } else { "Показать" }).clicked() {
                    o.visible = !o.visible;
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Удалить")).clicked() {
                    to_delete = Some(o.id);
                    ui.close();
                }
            });
        }
        if let Some(id) = new_sel {
            if self.form.tool == Tool::Select || self.form.tool.is_constraint() {
                if ui.input(|i| i.modifiers.ctrl || i.modifiers.shift || i.modifiers.command) {
                    if let Some(i) = self.sel.iter().position(|s| s.0 == id) {
                        self.sel.remove(i);
                    } else {
                        self.sel.push((id, None));
                    }
                    self.selected_c = None;
                } else {
                    self.select_one(id, None);
                }
            } else {
                self.handle_pick(Some(id), None);
            }
        }
        if let Some(id) = to_delete {
            self.delete_object(id);
        }
        if rename.is_some() {
            self.renaming = rename;
        }

        ui.add_space(8.0);
        ui.separator();
        egui::CollapsingHeader::new(
            RichText::new(format!("{} ({})", crate::i18n::tr("Ограничения"), self.scene.constraints.len())).strong(),
        )
        .default_open(true)
        .show(ui, |ui| self.constraint_list(ui, geo));

        ui.add_space(6.0);
        ui.separator();
        egui::CollapsingHeader::new(RichText::new(format!("{} ({})", crate::i18n::tr("Анализ 3D"), self.measures.len())).strong())
            .default_open(true)
            .show(ui, |ui| self.measure_list(ui, geo));

        ui.add_space(6.0);
        ui.separator();
        let n = self.history.as_ref().map_or(0, |h| h.len() - 1);
        egui::CollapsingHeader::new(RichText::new(format!("История ({n})")).strong())
            .default_open(false)
            .show(ui, |ui| self.history_list(ui));
    }

    pub(super) fn history_list(&mut self, ui: &mut egui::Ui) {
        let Some(h) = &self.history else { return };
        let pos = h.pos();
        let mut go = None;
        // свежие операции — сверху
        let items: Vec<(usize, String)> = h.entries().map(|(i, l)| (i, l.to_string())).collect();
        for (i, label) in items.into_iter().rev() {
            let mut txt = RichText::new(&label);
            if i > pos {
                txt = txt.weak().italics(); // отменённые — можно повторить
            }
            let r = ui.selectable_label(i == pos, txt).on_hover_text(crate::i18n::tr("Вернуться к этому состоянию"));
            if r.clicked() {
                go = Some(i);
            }
        }
        if let Some(i) = go {
            self.history_goto(i);
        }
    }

    pub(super) fn measure_list(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        // измерения удалённых объектов исчезают
        let scene = &self.scene;
        self.measures.retain(|m| scene.get(m.a).is_some() && m.b.is_none_or(|b| scene.get(b).is_some()));
        if self.measures.is_empty() {
            ui.label(
                RichText::new(crate::i18n::tr("Натуральные величины: инструменты справа на панели. На эпюре не показываются.")).weak(),
            );
            return;
        }
        let bx = work_box(geo);
        let mut delete = None;
        for (i, m) in self.measures.iter().enumerate() {
            let text = measure::eval(m, &self.scene, geo, &bx).map(|r| r.text).unwrap_or_else(|| "— не определено".into());
            ui.horizontal(|ui| {
                icons::small(
                    ui,
                    match m.kind {
                        MKind::Dist => Icon::MeasDist,
                        MKind::Angle => Icon::MeasAngle,
                        MKind::PointPlane => Icon::MeasPointPlane,
                        MKind::LinePlane => Icon::MeasLinePlane,
                        MKind::Planes => Icon::MeasPlanes,
                    },
                );
                ui.label(RichText::new(text).color(MEASURE_COLOR));
                if ui.small_button("✖").on_hover_text(crate::i18n::tr("Убрать")).clicked() {
                    delete = Some(i);
                }
            });
        }
        if let Some(i) = delete {
            self.measures.remove(i);
        }
        if ui.small_button("Очистить анализ").clicked() {
            self.measures.clear();
        }
    }

    pub(super) fn constraint_list(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        if self.scene.constraints.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("Нет ограничений. Инструменты — на панели сверху, справа.")).weak());
            return;
        }
        let mut delete = None;
        let mut sel = None;
        let mut toggle = None;
        let mut changed = false;
        let rows: Vec<(Id, String, Option<f64>, CKind, bool)> = self
            .scene
            .constraints
            .iter()
            .map(|c| (c.id, constraints::describe(c, &self.scene), constraints::error(c, geo), c.kind.clone(), c.enabled))
            .collect();
        for (id, desc, err, kind, enabled) in rows {
            let ok = err.is_some_and(|e| e <= constraints::SATISFIED);
            let r = ui
                .horizontal(|ui| {
                    icons::small(ui, constraint_icon(&kind));
                    let col = if !enabled {
                        Color32::GRAY
                    } else if ok {
                        ui.visuals().text_color()
                    } else {
                        red()
                    };
                    let mut txt = RichText::new(desc).color(col);
                    if self.conflicts.contains(&id) {
                        txt = RichText::new(format!("⚠ {}", txt.text()))
                            .color(red())
                            .background_color(themed(Color32::from_rgb(255, 225, 225), Color32::from_rgb(90, 35, 35)));
                    }
                    ui.selectable_label(self.selected_c == Some(id), txt).on_hover_text(match err {
                        Some(_) if ok => "выполнено".to_string(),
                        Some(e) => format!("не выполнено, невязка {}", fmt(e)),
                        None => "геометрия не определена".into(),
                    })
                })
                .inner;
            if r.clicked() {
                sel = Some(id);
            }
            r.context_menu(|ui| {
                if ui.button(if enabled { "Отключить" } else { "Включить" }).clicked() {
                    toggle = Some(id);
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Удалить")).clicked() {
                    delete = Some(id);
                    ui.close();
                }
            });
        }
        if let Some(id) = sel {
            self.selected_c = Some(id);
            self.sel.clear();
        }
        if let Some(id) = toggle {
            self.toggle_constraint(id);
        }
        if let Some(id) = delete {
            self.scene.constraints.retain(|c| c.id != id);
            if self.selected_c == Some(id) {
                self.selected_c = None;
            }
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
    }

    // -----------------------------------------------------------------------
    // Плавающий диалог операции (как диалог фичи в Onshape)

    /// Подсказка в строке состояния (учитывает выбор в режиме выбора).
    pub(super) fn status_hint(&self) -> String {
        if self.form.tool == Tool::Select && !self.sel.is_empty() {
            let names: Vec<String> = self
                .sel
                .iter()
                .map(|(id, pr)| {
                    let n = o_name(&self.scene, *id);
                    match pr {
                        Some(p) => format!("{n} ({})", p.name()),
                        None => n,
                    }
                })
                .collect();
            return format!(
                "Выбрано: {}. Нажмите значок ограничения, чтобы наложить его на выбранное; \
                 щелчок по пустому месту — снять выбор.",
                names.join(", ")
            );
        }
        if self.editing.is_some() {
            return "Введите значение размера и нажмите Enter (Esc — оставить как есть).".into();
        }
        if matches!(self.form.tool, Tool::Parallel | Tool::Perp) && !self.form.slots.is_empty() {
            let kinds: Vec<Kind> = self.form.slots.iter().filter_map(|id| self.scene.get(*id).map(|o| o.def.kind())).collect();
            let pts = kinds.iter().filter(|k| **k == Kind::Point).count();
            let lines = kinds.len() - pts;
            let pr = self.form.cproj.map(|p| format!(" в поле {}", p.name())).unwrap_or_default();
            let t = self.form.tool.title();
            return match (lines, pts) {
                (1, 0) => format!("{t}: щёлкните вторую прямую — или две точки (прямая через них){pr}."),
                (1, 1) => format!("{t}: щёлкните вторую точку{pr} — прямая через две точки."),
                (0, 1) => format!("{t}: щёлкните вторую точку{pr}, затем прямую."),
                (0, 2) => format!("{t}: щёлкните прямую{pr} — она станет ∥/⊥ прямой через эти точки."),
                _ => format!("{t}: укажите объекты{pr}."),
            };
        }
        if matches!(self.form.tool, Tool::Point | Tool::Segment | Tool::Line)
            && self.form.slots.is_empty()
            && let Some((a, b)) = self.point_axis(&self.scene.evaluate())
        {
            let ax = self.axis_label(a, b);
            let (src, dst) = self.point_planes(a, b);
            return match self.form.pending_aux {
                None => format!("Точка по оси {ax}: щёлкните положение проекции на исходной плоскости {}.", self.plane_name(src)),
                Some(_) => {
                    format!("Теперь — положение на плоскости {}: щелчок переносится на линию связи (Esc — отмена).", self.plane_name(dst))
                }
            };
        }
        self.form.hint()
    }
}
