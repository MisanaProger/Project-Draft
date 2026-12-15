//! Язык интерфейса: русский (основной) или английский (перевод частичный — меню,
//! инструменты и основные подписи; непереведённое остаётся по-русски).

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Перевод строки интерфейса на текущий язык.
pub fn tr(s: &'static str) -> &'static str {
    if english() { en(s).unwrap_or(s) } else { s }
}

fn en(s: &str) -> Option<&'static str> {
    Some(match s {
        "Project Draft — начертательная геометрия" => "Project Draft — descriptive geometry",
        "Файл" => "File",
        "Пример: пересечение прямой с плоскостью" => "Example: line–plane intersection",
        "Пример: ограничения на эпюре" => "Example: constraints on the epure",
        "Пример: поверхности" => "Example: surfaces",
        "Пример: перпендикуляр, главные линии плоскости, следы, касательная" => {
            "Example: perpendicular, principal lines of a plane, traces, tangent"
        }
        "Пример: замена плоскостей проекций" => "Example: change of projection planes",
        "Пример: плоскопараллельное перемещение" => "Example: plane-parallel displacement",
        "Пример: дуги, эллипсоид, поверхности по сечениям" => {
            "Example: arcs, ellipsoid, lofted surfaces"
        }
        "Пример: сечения и пересечения поверхностей" => "Example: sections and surface intersections",
        "Пример: посредники — плоскости уровня, концентрические сферы" => {
            "Example: auxiliary surfaces — level planes, concentric spheres"
        }
        "Пример: посредники — проецирующая поверхность, теорема Монжа" => {
            "Example: auxiliary surfaces — projecting surface, Monge's theorem"
        }
        "Пример: посредники — пучок плоскостей, эксцентрические сферы, рёбра" => {
            "Example: auxiliary surfaces — pencil of planes, eccentric spheres, edges"
        }
        "Пример: многогранники и развёртки" => "Example: polyhedra and developments",
        "Учебные примеры: домашнее задание" => "Worked examples: homework",
        "Новый (очистить)" => "New (clear)",
        "Векторный PDF для печати: линии по ГОСТ 2.303, подписи чертёжным шрифтом. Печатайте в масштабе 100 %." => {
            "Vector PDF for printing: GOST 2.303 line types, drafting font. Print at 100 % scale."
        }
        "Векторный рисунок в мм: для печати, Inkscape, отчётов" => {
            "Vector drawing in mm: for printing, Inkscape, reports"
        }
        "Экспорт эпюра в PNG…" => "Export epure to PNG…",
        "Растровый снимок эпюра в том виде, как он на экране (в разрешении экрана)" => {
            "Raster snapshot of the epure as shown on screen (screen resolution)"
        }
        "Экспорт 3D-вида в PNG…" => "Export 3D view to PNG…",
        "Растровый снимок 3D-вида в том виде, как он на экране" => {
            "Raster snapshot of the 3D view as shown on screen"
        }
        "Линии и подписи 3D-вида в векторном виде; 1 единица сцены = 1 мм. Для аксонометрии по ГОСТ 2.317 выберите «Вид → 3D-вид: изометрия / диметрия»." => {
            "3D view lines and labels as vectors; 1 scene unit = 1 mm. For GOST 2.317 axonometry choose “View → 3D view: isometric / dimetric”."
        }
        "Экспорт 3D-вида (аксонометрии) в SVG…" => "Export 3D view (axonometry) to SVG…",
        "Экспорт 3D-вида (аксонометрии) в PDF…" => "Export 3D view (axonometry) to PDF…",
        "Экспорт эпюра в PDF…" => "Export epure to PDF…",
        "Экспорт эпюра в SVG…" => "Export epure to SVG…",
        "Экспорт эпюра в DXF…" => "Export epure to DXF…",
        "Экспорт листа в PDF…" => "Export sheet to PDF…",
        "Экспорт листа в SVG…" => "Export sheet to SVG…",
        "Экспорт листа в DXF…" => "Export sheet to DXF…",
        "Лист и основная надпись…" => "Sheet and title block…",
        "Сохранить сцену в файл…" => "Save scene to file…",
        "Файл .json со всеми объектами, ограничениями и настройками листа" => {
            "A .json file with all objects, constraints and sheet settings"
        }
        "Открыть сцену из файла…" => "Open scene from file…",
        "Экспорт / импорт JSON…" => "Export / import JSON…",
        "Правка" => "Edit",
        "Отменить" => "Undo",
        "Повторить" => "Redo",
        "Копировать" => "Copy",
        "Выделенные объекты вместе со всем, на чём они построены" => {
            "Selected objects together with everything they are built on"
        }
        "Вставить" => "Paste",
        "Вид" => "View",
        "Тёмная тема" => "Dark theme",
        "Все инструменты на панели" => "All tools on the toolbar",
        "Иначе редкие инструменты собраны в группы со списком ▾ — панель короче" => {
            "Otherwise rare tools are grouped under a ▾ list — a shorter toolbar"
        }
        "Режим листа (ГОСТ)" => "Sheet mode (GOST)",
        "Чертёж на формате с рамкой и основной надписью: линии по ГОСТ 2.303, шрифт по ГОСТ 2.304, в масштабе листа" => {
            "Drawing on a sheet with frame and title block: GOST 2.303 lines, GOST 2.304 font, at sheet scale"
        }
        "Профильная плоскость π₃" => "Profile plane π₃",
        "Линии связи" => "Projection connectors",
        "Следы плоскостей" => "Plane traces",
        "Штриховка сечений (ГОСТ 2.306)" => "Section hatching (GOST 2.306)",
        "Фигуры сечения поверхностей плоскостью и их натуральная величина штрихуются тонкими линиями под 45°" => {
            "Plane sections of surfaces and their true shapes are hatched with thin 45° lines"
        }
        "Подписи" => "Labels",
        "Значки ограничений" => "Constraint markers",
        "Сетка на эпюре" => "Grid on the epure",
        "Образующие поверхностей" => "Surface generators",
        "Видимость на эпюре (невидимое — штрихом)" => "Visibility on the epure (hidden lines dashed)",
        "Плоскости, заданные фигурой, и поверхности непрозрачны: закрытые ими участки линий рисуются штриховой линией" => {
            "Planes given by a figure and surfaces are opaque: line parts they hide are drawn dashed"
        }
        "Конкурирующие точки (две выбранные прямые)" => "Competing points (two selected lines)",
        "3D: проекции объектов" => "3D: object projections",
        "3D: невидимые линии пунктиром" => "3D: hidden lines dashed",
        "3D-вид:" => "3D view:",
        "Шаг привязки:" => "Snap step:",
        "Вписать оба вида" => "Fit both views",
        "Обучение" => "Learning",
        "Пошаговый просмотр построения" => "Step-by-step playback",
        "Объекты появляются по одному в порядке построения, с описанием каждого шага" => {
            "Objects appear one by one in construction order, with a description of each step"
        }
        "Задания…" => "Tasks…",
        "Справка" => "Help",
        "О программе и скачивание…" => "About and downloads…",
        "Дерево построений: показать или скрыть" => "Feature tree: show or hide",
        "Эпюр: колесо — масштаб, перетаскивание фона — сдвиг, двойной щелчок — вписать." => {
            "Epure: wheel — zoom, drag the background — pan, double-click — fit."
        }
        "3D: ЛКМ — вращение, ПКМ/Shift — сдвиг, колесо — масштаб." => {
            "3D: left button — rotate, right button/Shift — pan, wheel — zoom."
        }
        "Esc — отмена / выход в режим выбора, Delete — удалить выбранное." => {
            "Esc — cancel / back to selection, Delete — delete the selection."
        }
        "Ctrl+C / Ctrl+V — копировать и вставить выделенные объекты." => {
            "Ctrl+C / Ctrl+V — copy and paste the selected objects."
        }
        "Ограничения действуют в проекции, по которой вы щёлкнули: например, параллельность горизонтальных проекций A′B′ ∥ C′D′." => {
            "Constraints act in the projection you clicked: e.g. parallel horizontal projections A′B′ ∥ C′D′."
        }
        "Ограничения противоречат друг другу или геометрии" => {
            "Constraints contradict each other or the geometry"
        }
        "Язык: English" => "Language: Русский",
        "Плоскость:" => "Plane:",
        "Переименовать" => "Rename",
        "Удалить" => "Delete",
        "Вернуться к этому состоянию" => "Return to this state",
        "Убрать" => "Remove",
        "Щёлкните, чтобы очистить" => "Click to clear",
        "Новая плоскость ⊥" => "New plane ⊥",
        "Одной проекции соответствуют две точки поверхности: ближняя (видимая) и дальняя" => {
            "One projection matches two surface points: the near (visible) one and the far one"
        }
        "Совместить с" => "Align with",
        "Ось" => "Axis",
        "Положение" => "Position",
        "Угол, °" => "Angle, °",
        "∥ оси" => "∥ axis",
        "Сдвиг на эпюре: →" => "Shift on the epure: →",
        "Ось перехода" => "Transition axis",
        "Имя" => "Name",
        "Готовая" => "Preset",
        "t от … до" => "t from … to",
        "Плоскость" => "Plane",
        "r (трубки)" => "r (tube)",
        "Выбор" => "Select",
        "Точка" => "Point",
        "Отрезок" => "Segment",
        "Прямая" => "Line",
        "Плоскость по 3 точкам" => "Plane through 3 points",
        "Окружность" => "Circle",
        "Кривая по точкам" => "Curve through points",
        "Дуга" => "Arc",
        "Поверхность по сечениям" => "Lofted surface",
        "Поверхность по направляющим" => "Swept surface",
        "Призма" => "Prism",
        "Пирамида" => "Pyramid",
        "Развёртка" => "Development",
        "Кривая Безье" => "Bézier curve",
        "Кривая по уравнениям" => "Parametric curve",
        "Линейчатая поверхность" => "Ruled surface",
        "Поверхность вращения / нелинейчатая" => "Surface of revolution / non-ruled",
        "Пересечение прямых" => "Line intersection",
        "Пересечение прямой и плоскости" => "Line–plane intersection",
        "Пересечение плоскостей" => "Plane intersection",
        "Сечение поверхности плоскостью" => "Plane section of a surface",
        "Пересечение прямой с поверхностью" => "Line–surface intersection",
        "Пересечение поверхностей" => "Surface intersection",
        "Точка на поверхности" => "Point on a surface",
        "Перпендикуляр / параллельная" => "Perpendicular / parallel",
        "Линии плоскости: h, f, p, линия ската" => "Lines of a plane: h, f, p, line of steepest slope",
        "Касательная плоскость, нормаль" => "Tangent plane, normal",
        "Размер" => "Dimension",
        "Совпадение / принадлежность" => "Coincidence / incidence",
        "Параллельность" => "Parallel",
        "Перпендикулярность" => "Perpendicular",
        "Горизонтальность" => "Horizontal",
        "Вертикальность" => "Vertical",
        "Равенство" => "Equal",
        "Фиксация" => "Fix",
        "Дополнительная плоскость проекций" => "Auxiliary projection plane",
        "Вращение" => "Rotation",
        "Плоскопараллельное перемещение" => "Plane-parallel displacement",
        "Совмещение" => "Rotation into a level plane",
        "Прямоугольный треугольник" => "Right-triangle method",
        "Линия построения" => "Construction line",
        "Размер, надпись (ГОСТ)" => "Dimension, note (GOST)",
        "по трём точкам" => "through three points",
        "через точку и прямую" => "through a point and a line",
        "через две прямые" => "through two lines",
        "плоскость уровня" => "level plane",
        "проецирующая через прямую" => "projecting, through a line",
        "через точку ⊥ прямой" => "through a point ⊥ a line",
        "через точку ∥ плоскости" => "through a point ∥ a plane",
        "следами (h₀, f₀, точка схода X)" => "by traces (h₀, f₀, vanishing point X)",
        "цилиндрическая (направляющая + образующая)" => "cylindrical (directrix + generator)",
        "цилиндрическая до плоскости" => "cylindrical up to a plane",
        "коническая (направляющая + вершина)" => "conical (directrix + apex)",
        "с двумя направляющими (цилиндроид, косая пл.)" => {
            "two directrices (cylindroid, hyperbolic paraboloid)"
        }
        "вращения (ось + образующая)" => "of revolution (axis + generator)",
        "сфера / шар (центр, R)" => "sphere / ball (center, R)",
        "сфера (центр + точка на ней)" => "sphere (center + a point on it)",
        "эллипсоид (центр, полуоси)" => "ellipsoid (center, semi-axes)",
        "тор" => "torus",
        "перпендикуляр к плоскости (с основанием)" => "perpendicular to a plane (with foot)",
        "перпендикуляр к прямой (с основанием)" => "perpendicular to a line (with foot)",
        "прямая ⊥ плоскости" => "line ⊥ plane",
        "прямая ∥ прямой" => "line ∥ line",
        "размер" => "dimension",
        "надпись" => "note",
        "надпись с выноской" => "note with leader",
        "Создать" => "Create",
        "Отмена" => "Cancel",
        "Готово" => "Done",
        "Свойства" => "Properties",
        "перспектива (вращение)" => "perspective (orbit)",
        "изометрия (ГОСТ 2.317)" => "isometric (GOST 2.317)",
        "диметрия (ГОСТ 2.317)" => "dimetric (GOST 2.317)",
        "Построение" => "Construction",
        "Дерево построений" => "Construction tree",
        "Чертёж в формате DXF (AutoCAD R12), в мм; линии разложены по слоям по типам линий (MAIN, THIN, HIDDEN, CENTER, PHANTOM…). DWG — закрытый формат: откройте DXF в AutoCAD, nanoCAD или КОМПАС и сохраните как DWG." => {
            "DXF drawing (AutoCAD R12) in mm; lines are split into layers by line type (MAIN, THIN, HIDDEN, CENTER, PHANTOM…). DWG is a closed format: open the DXF in AutoCAD, nanoCAD or KOMPAS and save as DWG."
        }
        "Interface language / язык интерфейса (перевод частичный)" => {
            "Interface language / язык интерфейса (partial translation)"
        }
        "3D: ЛКМ — вращение, ПКМ/Shift — сдвиг, колесо — масштаб, двойной щелчок — сброс" => {
            "3D: left button — rotate, right button/Shift — pan, wheel — zoom, double-click — reset"
        }
        "3D: изометрия (ГОСТ 2.317) — ЛКМ/ПКМ — сдвиг, колесо — масштаб" => {
            "3D: isometric (GOST 2.317) — left/right button — pan, wheel — zoom"
        }
        "3D: диметрия (ГОСТ 2.317) — ЛКМ/ПКМ — сдвиг, колесо — масштаб" => {
            "3D: dimetric (GOST 2.317) — left/right button — pan, wheel — zoom"
        }
        "Эпюр (комплексный чертёж)" => "Epure (orthographic drawing)",
        "Ограничения" => "Constraints",
        "Анализ 3D" => "3D analysis",
        "Натуральные величины: инструменты справа на панели. На эпюре не показываются." => {
            "True sizes: tools on the right of the toolbar. Not shown on the epure."
        }
        "Нет ограничений. Инструменты — на панели сверху, справа." => {
            "No constraints. Tools are on the top toolbar, on the right."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn switch() {
        assert_eq!(super::tr("Файл"), "Файл");
        super::set_english(true);
        assert_eq!(super::tr("Файл"), "File");
        assert_eq!(super::tr("нет такой строки"), "нет такой строки");
        super::set_english(false);
    }
}
