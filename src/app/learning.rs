//! Учебный режим: пошаговый просмотр и задания.

use super::*;

impl DgApp {
    /// Объекты, подсвечиваемые в видах.
    /// Шаги просмотра: видимые объекты в порядке построения.
    pub(super) fn play_steps(&self) -> Vec<Id> {
        self.scene.steps()
    }

    /// Панель пошагового просмотра (над строкой состояния).
    pub(super) fn play_panel(&mut self, ui: &mut egui::Ui) {
        let steps = self.play_steps();
        let n = steps.len();
        let now = ui.ctx().input(|i| i.time);
        let Some(p) = &mut self.play else {
            if self.spoken.take().is_some() {
                voice::stop();
            }
            return;
        };
        p.step = p.step.min(n);
        let voice_on = self.settings.voice && voice::available();
        if voice_on {
            voice::set_prefs(&self.settings.voice_name, self.settings.voice_rate);
        }
        if p.playing {
            // с озвучкой шаг не меняется, пока пояснение не дочитано до конца
            // (событие `end` синтеза речи); затем — пауза 0,7 с
            if voice_on && voice::busy() {
                p.last = now;
            }
            if now - p.last > if voice_on { 0.7 } else { 1.6 } {
                p.step += 1;
                p.last = now;
                if p.step >= n {
                    p.step = n;
                    p.playing = false;
                }
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
        }
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Пошаговый просмотр").strong());
            if icons::media_button(ui, icons::Media::Start, "К началу").clicked() {
                p.step = 0;
                p.playing = false;
            }
            if icons::media_button(ui, icons::Media::Prev, "Шаг назад (←)").clicked() {
                p.step = p.step.saturating_sub(1);
                p.playing = false;
            }
            let m = if p.playing { icons::Media::Pause } else { icons::Media::Play };
            if icons::media_button(ui, m, "Воспроизведение (пробел)").clicked() {
                if !p.playing && p.step >= n {
                    p.step = 0;
                }
                p.playing = !p.playing;
                p.last = now;
            }
            if icons::media_button(ui, icons::Media::Next, "Шаг вперёд (→)").clicked() {
                p.step = (p.step + 1).min(n);
                p.playing = false;
            }
            if icons::media_button(ui, icons::Media::End, "Всё построение").clicked() {
                p.step = n;
                p.playing = false;
            }
            let mut k = p.step;
            if ui.add(egui::Slider::new(&mut k, 0..=n).show_value(false)).changed() {
                p.step = k;
                p.playing = false;
            }
            ui.label(format!("шаг {} из {n}", p.step));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Закрыть").clicked() {
                    close = true;
                }
                if voice::available() {
                    let r = ui
                        .checkbox(&mut self.settings.voice, "Озвучивать")
                        .on_hover_text("Читать условие и пояснения шагов русским голосом (синтез речи браузера)");
                    if r.changed() {
                        if self.settings.voice {
                            self.spoken = None;
                        } else {
                            voice::stop();
                        }
                    }
                    egui::containers::menu::MenuButton::new(voice_button(ui, &self.settings))
                        // меню не закрывается при выборе: виден ход загрузки голоса
                        .config(egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
                        .ui(ui, |ui| voice_menu(ui, &mut self.settings))
                        .0
                        .on_hover_text("Выбор голоса и скорости озвучки");
                }
            });
        });
        // пояснение к шагу (у учебных примеров — своё, иначе — описание объекта)
        let text = step_text(&self.scene, &steps, p.step);
        // озвучка: новое пояснение — прочитать (предыдущее прерывается), следующее —
        // синтезировать заранее (нейросетевой голос), чтобы не ждать
        if voice_on && self.spoken.as_deref() != Some(text.as_str()) {
            voice::speak(&text);
            self.spoken = Some(text.clone());
            if p.step < n {
                voice::prefetch(&step_text(&self.scene, &steps, p.step + 1));
            }
        }
        ui.add(
            egui::Label::new(RichText::new(text).color(themed(Color32::from_rgb(40, 90, 160), Color32::from_rgb(130, 180, 240)))).wrap(),
        );
        // комментарии к шагу: пользователей (здесь) и ИИ-агентов (window.projectDraft.addComment)
        let step_id = p.step.checked_sub(1).and_then(|i| steps.get(i)).copied();
        let list = self.scene.comments_mut(step_id).map(|c| c.clone()).unwrap_or_default();
        let mut remove = None;
        for (i, c) in list.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let who = if c.author.trim().is_empty() { "без имени" } else { c.author.as_str() };
                let tag = RichText::new(if c.ai { format!("{who} · ИИ") } else { who.to_string() }).small().strong();
                ui.label(if c.ai { tag.color(themed(Color32::from_rgb(120, 70, 170), Color32::from_rgb(190, 150, 240))) } else { tag });
                if !c.time.is_empty() {
                    ui.label(RichText::new(short_time(&c.time)).small().weak());
                }
                ui.label(&c.text);
                if ui.small_button("×").on_hover_text("Удалить комментарий").clicked() {
                    remove = Some(i);
                }
            });
        }
        let mut add = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Комментарий").small());
            ui.add(egui::TextEdit::singleline(&mut self.settings.author).hint_text("ваше имя").desired_width(100.0))
                .on_hover_text("Имя автора комментариев (запоминается)");
            let w = (ui.available_width() - 90.0).max(120.0);
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.comment_draft)
                    .hint_text(if p.step == 0 {
                        "вопрос или замечание к условию…"
                    } else {
                        "вопрос или замечание к этому шагу…"
                    })
                    .desired_width(w),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(!self.comment_draft.trim().is_empty(), egui::Button::new("Добавить")).clicked() || enter {
                add = true;
            }
        });
        if add && !self.comment_draft.trim().is_empty() {
            let c = Comment {
                author: self.settings.author.trim().to_string(),
                text: std::mem::take(&mut self.comment_draft).trim().to_string(),
                ai: false,
                time: now_iso(),
            };
            if let Some(v) = self.scene.comments_mut(step_id) {
                v.push(c);
                self.dirty = true;
            }
        }
        if let Some(i) = remove
            && let Some(v) = self.scene.comments_mut(step_id)
            && i < v.len()
        {
            v.remove(i);
            self.dirty = true;
        }
        // клавиши: ← → и пробел
        let (left, right, space) = ui
            .ctx()
            .input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::Space)));
        if ui.ctx().memory(|m| m.focused().is_none()) {
            if left {
                p.step = p.step.saturating_sub(1);
                p.playing = false;
            }
            if right {
                p.step = (p.step + 1).min(n);
                p.playing = false;
            }
            if space {
                p.playing = !p.playing;
                p.last = now;
            }
        }
        if close {
            self.play = None;
            voice::stop();
            self.spoken = None;
        }
    }

    /// Объекты, ещё не показанные при пошаговом просмотре, и текущий шаг.
    pub(super) fn play_hidden(&self) -> (Vec<Id>, Option<Id>) {
        let Some(p) = &self.play else { return (vec![], None) };
        let steps = self.play_steps();
        let cur = p.step.checked_sub(1).and_then(|i| steps.get(i)).copied();
        (steps.into_iter().skip(p.step).collect(), cur)
    }

    /// Название, условие и подсказка текущего задания.
    fn task_texts(&self, src: TaskSrc) -> Option<(String, String, String)> {
        match src {
            TaskSrc::Builtin(i) => crate::tasks::TASKS.get(i).map(|t| (t.title.to_string(), t.text.to_string(), t.hint.to_string())),
            TaskSrc::Custom(i) => self.custom_tasks.get(i).map(|t| (t.title.clone(), t.text.clone(), t.hint.clone())),
        }
    }

    fn task_count(&self, src: TaskSrc) -> usize {
        match src {
            TaskSrc::Builtin(_) => crate::tasks::TASKS.len(),
            TaskSrc::Custom(_) => self.custom_tasks.len(),
        }
    }

    /// Окно со списком заданий, текущее задание, импорт и создание заданий.
    pub(super) fn tasks_window(&mut self, ctx: &egui::Context) {
        use crate::tasks::TASKS;
        if self.tasks_win {
            let mut open = true;
            let mut start = None;
            let mut remove = None;
            let (mut import, mut author, mut export) = (false, false, false);
            egui::Window::new("Задания").open(&mut open).default_width(380.0).show(ctx, |ui| {
                ui.label("Выберите задание: загрузятся исходные данные. Постройте ответ любыми инструментами и нажмите «Проверить».");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Встроенные").strong());
                    ui.label("— вариант");
                    ui.add(egui::DragValue::new(&mut self.task_variant).range(0..=9999)).on_hover_text(
                        "0 — исходные данные; другой номер — свои координаты точек (задача решается, ответ проверяется так же)",
                    );
                    if ui.small_button("🎲").on_hover_text("Случайный вариант").clicked() {
                        let t = ui.input(|i| i.time);
                        self.task_variant = 1 + ((t * 1000.0) as u64 % 9999) as u32;
                    }
                });
                let cur_topic = self.task_topic();
                egui::ScrollArea::vertical().id_salt("task_bank").max_height(380.0).show(ui, |ui| {
                    for (k, topic) in crate::tasks::TOPICS.iter().enumerate() {
                        let items: Vec<usize> = (0..TASKS.len()).filter(|&i| TASKS[i].topic == k).collect();
                        let done = items.iter().filter(|&&i| self.is_solved(TASKS[i].id)).count();
                        let head = format!("{}. {topic} — {done} из {}", k + 1, items.len());
                        egui::CollapsingHeader::new(head)
                            .id_salt(("task_topic", k))
                            .default_open(cur_topic.map_or(k == 0, |c| c == k))
                            .show(ui, |ui| {
                                for i in items {
                                    let t = &TASKS[i];
                                    ui.horizontal(|ui| {
                                        if self.is_solved(t.id) {
                                            ui.colored_label(OK_COLOR, "✔").on_hover_text("Решено");
                                        } else {
                                            ui.label(RichText::new("·").weak());
                                        }
                                        if ui.button(format!("{}. {}", i + 1, t.title)).on_hover_text(t.text).clicked() {
                                            start = Some(TaskSrc::Builtin(i));
                                        }
                                    });
                                }
                            });
                    }
                });
                ui.separator();
                ui.label(RichText::new("Мои задания").strong());
                if self.custom_tasks.is_empty() {
                    ui.label(RichText::new("Пока нет. Импортируйте задания из JSON или создайте из текущей сцены.").weak());
                }
                for (i, t) in self.custom_tasks.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button(format!("{}. {}", i + 1, t.title)).on_hover_text(&t.text).clicked() {
                            start = Some(TaskSrc::Custom(i));
                        }
                        if ui.small_button("✖").on_hover_text("Удалить из списка").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    import = ui.button("Импорт из JSON…").clicked();
                    author = ui
                        .button("Создать из текущей сцены…")
                        .on_hover_text("Постройте решение, отметьте исходные данные и ответы — получится задание в JSON")
                        .clicked();
                    export = ui.add_enabled(!self.custom_tasks.is_empty(), egui::Button::new("Сохранить мои задания…")).clicked();
                });
            });
            if let Some(i) = remove {
                self.custom_tasks.remove(i);
                if matches!(self.task.as_ref().map(|t| t.src), Some(TaskSrc::Custom(_))) {
                    self.task = None;
                }
            }
            if import {
                self.task_import = Some((String::new(), None));
            }
            if author {
                self.task_author = Some(Author::new(&self.scene));
            }
            if export {
                let all = serde_json::json!({ "tasks": self.custom_tasks });
                let text = serde_json::to_string_pretty(&all).unwrap_or_default();
                self.form.message = Some(match save_text_file("tasks.json", "application/json", &text) {
                    Ok(m) => (true, m),
                    Err(e) => (false, format!("Не удалось сохранить: {e}")),
                });
            }
            if let Some(src) = start {
                self.start_task(src);
                open = false;
            }
            if !open {
                self.tasks_win = false;
            }
        }
        self.task_import_window(ctx);
        self.task_author_window(ctx);
        let Some(ts) = &self.task else { return };
        let src = ts.src;
        let Some((title, text, hint_text)) = self.task_texts(src) else {
            self.task = None;
            return;
        };
        let n = self.task_count(src);
        let idx = src.index();
        let mut open = true;
        let (mut check, mut restart, mut hint, mut next) = (false, false, false, false);
        let mut check_steps = false;
        let mut copied = false;
        let mut ask_ai = false;
        let mut copied_prompt = false;
        let mut tutor_close = false;
        let variant = ts.variant;
        let vtitle = if variant > 0 && matches!(src, TaskSrc::Builtin(_)) { format!(" (вариант {variant})") } else { String::new() };
        egui::Window::new(format!("Задание {}: {}{vtitle}", idx + 1, title))
            .open(&mut open)
            .default_width(440.0)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 110.0))
            .show(ctx, |ui| {
                ui.label(RichText::new(&text).strong());
                if ts.hint && !hint_text.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("Подсказка: {hint_text}")).italics());
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    check = ui.button("✔ Проверить").clicked();
                    if !hint_text.is_empty() {
                        hint = ui.button("Подсказка").clicked();
                    }
                    if matches!(src, TaskSrc::Builtin(_)) {
                        check_steps = ui.button("По шагам").on_hover_text("Какие шаги решения уже сделаны и что делать дальше").clicked();
                    }
                    restart = ui.button("Начать заново").on_hover_text("Удалить построения и вернуть исходные данные").clicked();
                    if matches!(src, TaskSrc::Builtin(_)) {
                        ask_ai = ui
                            .button("Спросить ИИ")
                            .on_hover_text(
                                "Вопрос ИИ-репетитору: условие, ваше построение и итог проверки. Он подскажет, а не решит за вас",
                            )
                            .clicked();
                    }
                    if let TaskSrc::Builtin(i) = src {
                        let link = format!("{}#task={}&v={variant}", super::link::page_url(), crate::tasks::TASKS[i].id);
                        if ui.button("Ссылка").on_hover_text(format!("Скопировать ссылку на это задание и вариант:\n{link}")).clicked()
                        {
                            ui.ctx().copy_text(link);
                            copied = true;
                        }
                    }
                });
                if let Some(st) = &ts.steps {
                    ui.separator();
                    let next_i = st.iter().position(|x| x.1 != Some(true));
                    for (i, (text, done)) in st.iter().enumerate() {
                        let (mark, col) = match done {
                            Some(true) => ("✔", OK_COLOR),
                            _ if Some(i) == next_i => ("➜", ui.visuals().strong_text_color()),
                            _ => ("·", ui.visuals().weak_text_color()),
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(col, format!("{mark} {}.", i + 1));
                            if Some(i) == next_i {
                                ui.label(RichText::new(text).strong());
                            } else if *done == Some(true) {
                                ui.colored_label(col, text);
                            } else {
                                ui.label(RichText::new("…").weak());
                            }
                        });
                    }
                    match next_i {
                        Some(i) => {
                            ui.label(RichText::new(format!("Следующий шаг — {}.", i + 1)).italics());
                        }
                        None => {
                            ui.colored_label(OK_COLOR, "Все шаги сделаны — нажмите «Проверить».");
                        }
                    }
                }
                if let Some(q) = &ts.tutor {
                    ui.separator();
                    ui.label(RichText::new("Вопрос ИИ-репетитору").strong());
                    ui.label(
                        RichText::new(
                            "Текст ниже — условие, ваше построение и итог проверки. Скопируйте его в любой ИИ-чат \
                             или откройте Claude: репетитор подскажет следующий шаг, а не решит за вас.",
                        )
                        .weak(),
                    );
                    egui::ScrollArea::vertical().id_salt("tutor_prompt").max_height(140.0).show(ui, |ui| {
                        ui.label(RichText::new(q).small());
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Копировать").clicked() {
                            ui.ctx().copy_text(q.clone());
                            copied_prompt = true;
                        }
                        if ui
                            .button("Открыть в Claude")
                            .on_hover_text("Откроется claude.ai с этим вопросом (нужен вход в аккаунт)")
                            .clicked()
                        {
                            let url = format!("https://claude.ai/new?q={}", pct_encode(q));
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        }
                        if ui.button("Скрыть").clicked() {
                            tutor_close = true;
                        }
                    });
                }
                if let Some(v) = &ts.verdict {
                    ui.separator();
                    for x in v {
                        let (mark, col) = if x.ok { ("✔", OK_COLOR) } else { ("✘", red()) };
                        let by = x.by.as_ref().map(|b| format!(" — объект {b}")).unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.label(mark);
                            ui.colored_label(col, format!("{}{by}", x.what));
                        });
                        if let Some(d) = &x.diag {
                            ui.label(RichText::new(format!("    {d}")).italics());
                        }
                    }
                    if v.iter().all(|x| x.ok) {
                        ui.colored_label(OK_COLOR, RichText::new("Задание решено верно!").strong());
                        if idx + 1 < n {
                            next = ui.button("Следующее задание →").clicked();
                        }
                    } else {
                        ui.label("Не найдено объекта, совпадающего с ответом. Проверьте построение (допуск 1 мм).");
                    }
                }
            });
        if check {
            let geo = self.scene.evaluate();
            let ans = match src {
                TaskSrc::Builtin(i) => (crate::tasks::TASKS[i].answer)(&self.scene, &geo),
                TaskSrc::Custom(i) => self.custom_tasks[i].answers(&self.scene),
            };
            if let Some(ts) = &mut self.task {
                let v = crate::tasks::check_answers(ans, &self.scene, &geo, &ts.given);
                if let TaskSrc::Builtin(i) = src
                    && v.iter().all(|x| x.ok)
                {
                    let id = crate::tasks::TASKS[i].id.to_string();
                    if !self.settings.solved.contains(&id) {
                        self.settings.solved.push(id);
                    }
                }
                ts.verdict = Some(v);
            }
        }
        if check_steps && let TaskSrc::Builtin(i) = src {
            let geo = self.scene.evaluate();
            if let Some(ts) = &mut self.task {
                ts.steps = Some(crate::tasks::check_steps(&crate::tasks::TASKS[i], &self.scene, &geo, &ts.given));
            }
        }
        if ask_ai {
            let q = self.task_report().map(|r| crate::tasks::tutor_prompt(&r));
            if let Some(ts) = &mut self.task {
                ts.tutor = q;
            }
        }
        if tutor_close && let Some(ts) = &mut self.task {
            ts.tutor = None;
        }
        if copied_prompt {
            self.form.message = Some((true, "Вопрос для ИИ скопирован — вставьте его в чат".into()));
        }
        if copied {
            self.form.message = Some((true, "Ссылка на задание скопирована: по ней откроется тот же вариант".into()));
        }
        if hint && let Some(ts) = &mut self.task {
            ts.hint = !ts.hint;
        }
        if restart {
            self.task_variant = variant;
            self.start_task(src);
        }
        if next {
            self.task_variant = variant;
            self.start_task(src.with_index(idx + 1));
        }
        if !open {
            self.task = None;
        }
    }

    /// Тема решаемого встроенного задания (для панели инструментов).
    pub(super) fn task_topic(&self) -> Option<usize> {
        match self.task.as_ref()?.src {
            TaskSrc::Builtin(i) => crate::tasks::TASKS.get(i).map(|t| t.topic),
            TaskSrc::Custom(_) => None,
        }
    }

    /// Отчёт о решении встроенного задания (для ИИ-репетитора и `getTaskReport()`).
    pub(super) fn task_report(&self) -> Option<serde_json::Value> {
        let ts = self.task.as_ref()?;
        match ts.src {
            TaskSrc::Builtin(i) => Some(crate::tasks::report(&crate::tasks::TASKS[i], ts.variant, &self.scene)),
            TaskSrc::Custom(_) => None,
        }
    }

    fn is_solved(&self, id: &str) -> bool {
        self.settings.solved.iter().any(|s| s == id)
    }

    /// Окно «Первые шаги»: открывается при первом запуске и из меню «Справка».
    pub(super) fn welcome_window(&mut self, ctx: &egui::Context) {
        if !self.welcome {
            return;
        }
        let mut open = true;
        let mut action = None;
        // на узком экране — по его ширине, с прокруткой
        let width = 470.0f32.min(ctx.content_rect().width() - 24.0);
        egui::Window::new("Первые шаги")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(width)
            .max_width(width)
            .max_height(ctx.content_rect().height() - 40.0)
            .vscroll(true)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(
                    "Project Draft — начертательная геометрия: слева эпюр Монжа (комплексный чертёж), справа — \
                     то же в 3D. Виды связаны: сдвиньте точку — пересчитается всё построение.",
                );
                ui.add_space(6.0);
                ui.label(RichText::new("С чего начать").strong());
                let n = crate::tasks::TASKS.len();
                let big = |ui: &mut egui::Ui, title: &str, sub: &str| {
                    ui.add_sized([ui.available_width(), 0.0], egui::Button::new(format!("{title}\n{sub}")).wrap()).clicked()
                };
                if big(ui, "Решать задания", &format!("{n} задач по темам курса: проверка ответа, подсказки, разбор по шагам"))
                {
                    action = Some(0);
                }
                if big(ui, "Посмотреть решённый пример", "построение по шагам с пояснениями, можно озвучить")
                {
                    action = Some(1);
                }
                if big(ui, "Строить самому", "пустой чертёж; инструменты — на панели сверху")
                {
                    action = Some(2);
                }
                ui.separator();
                ui.label(RichText::new("Коротко об управлении").strong());
                for t in [
                    "Точка на эпюре — двумя щелчками: проекция на π₁, затем высота на π₂.",
                    "Отрезок и прямая — щелчками по точкам; Esc — закончить, вернуться к выбору.",
                    "Проекции точек можно перетаскивать; Ctrl+Z — отменить.",
                    "Колесо — масштаб, перетаскивание фона — сдвиг; в 3D левая кнопка — вращение.",
                    "Во время задания на панели только нужные инструменты; остальные — кнопкой «Все инструменты».",
                ] {
                    ui.label(format!("•  {t}"));
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Это окно открывается снова: «Справка → Первые шаги».").weak());
            });
        if action.is_some() || !open {
            self.welcome = false;
            self.settings.welcomed = true;
        }
        match action {
            Some(0) => self.tasks_win = true,
            Some(1) => {
                let e = &crate::homework::EXAMPLES[0];
                self.load_scene((e.build)());
                self.play = Some(Play { step: 0, playing: false, last: ctx.input(|i| i.time) });
                self.form.message = Some((true, format!("Открыто: {} — кнопки ◀ ▶ под эпюром листают шаги", e.title)));
            }
            Some(2) => {
                self.load_scene(Scene::default());
                self.task = None;
            }
            _ => {}
        }
    }

    pub(super) fn start_task(&mut self, src: TaskSrc) {
        let (s, given) = match src {
            TaskSrc::Builtin(i) => {
                let s = crate::tasks::variant(&crate::tasks::TASKS[i], self.task_variant);
                let given = s.objects.iter().map(|o| o.id).collect();
                (s, given)
            }
            TaskSrc::Custom(i) => {
                let Some(t) = self.custom_tasks.get(i) else { return };
                (t.student_scene(), t.given_ids())
            }
        };
        self.load_scene(s);
        self.play = None;
        self.task_author = None;
        let variant = if matches!(src, TaskSrc::Builtin(_)) { self.task_variant } else { 0 };
        self.task = Some(TaskState { src, given, verdict: None, hint: false, variant, steps: None, tutor: None });
    }

    /// Импорт заданий: вставка текста JSON или файл.
    fn task_import_window(&mut self, ctx: &egui::Context) {
        let Some((text, msg)) = &mut self.task_import else { return };
        let mut open = true;
        let mut load = false;
        let mut pick = false;
        egui::Window::new("Импорт заданий").open(&mut open).default_size([460.0, 380.0]).show(ctx, |ui| {
            ui.label("Вставьте JSON с заданием, массивом заданий или объектом {\"tasks\": […]} — или откройте файл.");
            ui.horizontal(|ui| {
                load = ui.button("Загрузить").clicked();
                if can_open_files() {
                    pick = ui.button("Открыть файл…").clicked();
                }
            });
            if let Some((good, m)) = msg {
                ui.colored_label(if *good { OK_COLOR } else { red() }, m.as_str());
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(text).code_editor().desired_width(f32::INFINITY).desired_rows(14));
            });
        });
        if pick {
            open_text_file(ctx, "tasks", ".json,application/json");
        }
        if load {
            match crate::tasks::parse_tasks(text) {
                Ok(v) => {
                    let n = v.len();
                    self.custom_tasks.extend(v);
                    *msg = Some((true, format!("Добавлено заданий: {n}. Они в списке «Мои задания».")));
                    self.tasks_win = true;
                }
                Err(e) => *msg = Some((false, e)),
            }
        }
        if !open {
            self.task_import = None;
        }
    }

    /// Создание задания из текущей сцены.
    fn task_author_window(&mut self, ctx: &egui::Context) {
        let Some(a) = &mut self.task_author else { return };
        let mut open = true;
        let (mut save, mut copy, mut add) = (false, false, false);
        let scene = &self.scene;
        egui::Window::new("Новое задание из сцены").open(&mut open).default_width(420.0).show(ctx, |ui| {
            egui::Grid::new("author_grid").num_columns(2).show(ui, |ui| {
                ui.label("Название");
                ui.add(egui::TextEdit::singleline(&mut a.title).desired_width(280.0));
                ui.end_row();
                ui.label("Условие");
                ui.add(egui::TextEdit::multiline(&mut a.text).desired_width(280.0).desired_rows(2));
                ui.end_row();
                ui.label("Подсказка");
                ui.add(egui::TextEdit::multiline(&mut a.hint).desired_width(280.0).desired_rows(2));
                ui.end_row();
            });
            ui.separator();
            ui.label("Для каждого объекта: «дано» — получит ученик, «ответ» — что он должен построить, «—» — ход решения (скрыт).");
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                egui::Grid::new("author_roles").num_columns(4).striped(true).show(ui, |ui| {
                    for o in &scene.objects {
                        let r = a.roles.entry(o.id).or_insert(Role::Hidden);
                        ui.label(&o.name);
                        ui.selectable_value(r, Role::Given, "дано");
                        ui.selectable_value(r, Role::Answer, "ответ");
                        ui.selectable_value(r, Role::Hidden, "—");
                        ui.end_row();
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                add = ui.button("Добавить в мои задания").clicked();
                save = ui.button("Сохранить JSON…").clicked();
                copy = ui.button("Копировать JSON").clicked();
            });
            if let Some((good, m)) = &a.msg {
                ui.colored_label(if *good { OK_COLOR } else { red() }, m.as_str());
            }
        });
        if save || copy || add {
            let ids = |r: Role| -> Vec<Id> { scene.objects.iter().filter(|o| a.roles.get(&o.id) == Some(&r)).map(|o| o.id).collect() };
            let answers = ids(Role::Answer);
            let text = if a.text.trim().is_empty() {
                let names: Vec<String> = answers.iter().map(|&id| o_name(scene, id)).collect();
                format!("Постройте: {}.", names.join(", "))
            } else {
                a.text.clone()
            };
            let tf = crate::tasks::task_from_scene(scene, &a.title, &text, &a.hint, &ids(Role::Given), &answers);
            match tf.validate() {
                Err(e) => a.msg = Some((false, e)),
                Ok(()) => {
                    let text = serde_json::to_string_pretty(&tf).unwrap_or_default();
                    if copy {
                        ctx.copy_text(text.clone());
                        a.msg = Some((true, "JSON скопирован в буфер обмена".into()));
                    }
                    if save {
                        a.msg = Some(match save_text_file("task.json", "application/json", &text) {
                            Ok(m) => (true, m),
                            Err(e) => (false, e),
                        });
                    }
                    if add {
                        self.custom_tasks.push(tf);
                        a.msg = Some((true, "Задание добавлено в «Мои задания» (меню «Обучение → Задания…»)".into()));
                    }
                }
            }
        }
        if !open {
            self.task_author = None;
        }
    }
}

/// Роль объекта в создаваемом задании.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Role {
    Given,
    Answer,
    Hidden,
}

/// Окно создания задания.
pub(super) struct Author {
    title: String,
    text: String,
    hint: String,
    roles: HashMap<Id, Role>,
    msg: Option<(bool, String)>,
}

impl Author {
    /// По умолчанию: свободные точки и то, что построено только по ним, — «дано»,
    /// последний объект — «ответ», остальное — ход решения.
    pub(super) fn new(s: &Scene) -> Self {
        let mut roles = HashMap::new();
        let mut given: HashSet<Id> = HashSet::new();
        for o in &s.objects {
            let free = matches!(o.def, Def::Point { .. });
            let simple = !o.def.deps().is_empty()
                && o.def.deps().iter().all(|d| given.contains(d) && s.get(*d).is_some_and(|x| matches!(x.def, Def::Point { .. })));
            if free || simple {
                given.insert(o.id);
                roles.insert(o.id, Role::Given);
            } else {
                roles.insert(o.id, Role::Hidden);
            }
        }
        if let Some(last) = s.objects.last() {
            roles.insert(last.id, Role::Answer);
        }
        Self { title: "Новое задание".into(), text: String::new(), hint: String::new(), roles, msg: None }
    }
}

/// «2026-12-10T09:30:00Z» → «2026-12-10 09:30».
fn short_time(t: &str) -> String {
    let t = t.replace('T', " ");
    t.get(..16).unwrap_or(&t).to_string()
}

/// Пояснение к шагу `k` пошагового просмотра (0 — условие): у учебных примеров — своё,
/// иначе — описание объекта.
fn step_text(scene: &Scene, steps: &[Id], k: usize) -> String {
    match k.checked_sub(1).and_then(|i| steps.get(i)).and_then(|id| scene.get(*id)) {
        // пояснение, начинающееся с имени объекта («H = MN ∩ β…»), — без повтора имени
        Some(o) if o.note.starts_with(&o.name) => o.note.clone(),
        Some(o) if !o.note.trim().is_empty() => format!("{} — {}", o.name, o.note),
        Some(o) => format!("{} — {}", o.name, scene.describe(&o.def)),
        None if !scene.about.trim().is_empty() => scene.about.clone(),
        None => "исходное состояние: пустой эпюр".into(),
    }
}

/// Надпись кнопки «Голос»: с ходом загрузки нейросетевого голоса.
fn voice_button(ui: &egui::Ui, settings: &Settings) -> String {
    if settings.voice_name.starts_with(voice::PIPER)
        && let Some(st) = voice::piper_status()
        && st.state == "loading"
    {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        return format!("Голос: загрузка {:.0}%", st.progress * 100.0);
    }
    "Голос".into()
}

/// Настройки озвучки: нейросетевой голос или голос браузера, скорость, проверка.
fn voice_menu(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.set_min_width(360.0);
    let mut changed = false;
    let sample = "Плоскость α ⊥ π₁, угол наклона 30°, цилиндр Ø60.";
    // нейросетевые голоса Piper — в браузере, без сервера
    if let Some(st) = voice::piper_status() {
        ui.label(RichText::new("Нейросетевой голос").strong());
        ui.label(
            RichText::new(
                "Звучит естественнее голосов браузера. Синтез — прямо в браузере, без сервера; \
                 голос скачивается один раз (≈ 63 МБ), дальше — из кэша.",
            )
            .small()
            .weak(),
        );
        for (id, label) in voice::PIPER_VOICES {
            let key = format!("{}{id}", voice::PIPER);
            changed |= ui.radio_value(&mut settings.voice_name, key, label).changed();
        }
        if let Some(id) = settings.voice_name.strip_prefix(voice::PIPER) {
            if st.voice == id {
                match st.state.as_str() {
                    "loading" => {
                        ui.add(egui::ProgressBar::new(st.progress).text(st.message.clone()).desired_width(330.0));
                        ui.label(RichText::new("Пока голос загружается, читает голос браузера.").small().weak());
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                    }
                    "ready" => {
                        ui.label(RichText::new("✔ голос загружен").small());
                    }
                    "error" => {
                        ui.colored_label(Color32::from_rgb(200, 60, 50), format!("Не удалось загрузить голос: {}", st.message));
                        if ui.button("Повторить").clicked() {
                            voice::piper_reload(id);
                        }
                    }
                    _ => {}
                }
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
        ui.separator();
    }
    ui.label(RichText::new("Голос браузера").strong());
    let list = voice::voices();
    if list.is_empty() {
        ui.label(
            RichText::new("В системе нет русских голосов браузера: установите русский язык с голосом в настройках ОС.").small().weak(),
        );
    }
    changed |= ui.radio_value(&mut settings.voice_name, String::new(), "Автоматически (лучший)").changed();
    for name in &list {
        changed |= ui.radio_value(&mut settings.voice_name, name.clone(), name).changed();
    }
    ui.label(
        RichText::new(
            "Лучшие голоса браузера — «Microsoft Svetlana / Dmitry Online (Natural)» в Edge; \
             в Chrome — «Google русский». Системные (Milena, Irina) звучат механически.",
        )
        .small()
        .weak(),
    );
    ui.separator();
    changed |= ui.add(egui::Slider::new(&mut settings.voice_rate, 0.6..=1.6).step_by(0.05).text("Скорость")).changed();
    if ui.button("Проверить").clicked() || changed {
        voice::set_prefs(&settings.voice_name, settings.voice_rate);
        voice::speak(sample);
    }
}

/// URL-кодирование (UTF-8, всё кроме букв, цифр и `-_.~`).
fn pct_encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}
