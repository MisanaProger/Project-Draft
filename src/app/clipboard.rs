//! Копирование и вставка объектов (Ctrl+C / Ctrl+V) через системный буфер обмена.
//!
//! В буфер кладётся JSON с выделенными объектами и всем, от чего они зависят. При вставке
//! объекты получают новые номера, ссылки между ними переписываются, свободные точки
//! сдвигаются, если такие же уже есть на эпюре, а совпадающие дополнительные плоскости
//! проекций берутся существующие.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::geom::V3;
use crate::scene::{Def, Id, Kind, Object, Scene};

impl super::DgApp {
    /// Скопировать выделенные объекты в буфер обмена.
    pub(super) fn copy_sel(&mut self, ctx: &egui::Context) {
        let ids: Vec<Id> = self.sel.iter().map(|s| s.0).collect();
        if let Some(t) = copy(&self.scene, &ids) {
            ctx.copy_text(t.clone());
            self.clip = Some(t);
            self.form.message = Some((true, format!("Скопировано объектов: {} (Ctrl+V — вставить)", ids.len())));
        }
    }
    /// Вставить из буфера обмена: объекты Project Draft — в сцену; решение нейросети
    /// (ссылка, запись построения, JSON сцены или заданий) — открыть (Ctrl+Z — вернуть).
    pub(super) fn paste_text(&mut self, ctx: &egui::Context, t: &str) {
        let is_clip = t.contains(TAG);
        match paste(&mut self.scene, t) {
            Ok(roots) => {
                self.form.message = Some((true, format!("Вставлено объектов: {}", roots.len())));
                self.sel = roots.into_iter().map(|id| (id, None)).collect();
                self.dirty = true;
            }
            Err(e) if is_clip => self.form.message = Some((false, e)),
            Err(_) => {
                self.open_solution(ctx, t, "буфера обмена");
            }
        }
    }

    /// Открыть решение из текста (буфер обмена, окно «Вставить решение»).
    pub(super) fn open_solution(&mut self, ctx: &egui::Context, t: &str, from: &str) -> bool {
        match super::link::detect(t) {
            Some(super::link::Link::Scene(s, play, _)) => {
                self.open_link(ctx, super::link::Link::Scene(s, play, format!("решение из {from} (Ctrl+Z — вернуть прежнее)")));
                true
            }
            Some(super::link::Link::Bad(e)) => {
                self.form.message = Some((false, format!("Решение из {from} не открыто: {e}")));
                false
            }
            Some(l) => {
                self.open_link(ctx, l);
                true
            }
            None => {
                self.form.message =
                    Some((false, format!("В {from} нет объектов Project Draft или решения (ссылки, записи построения, JSON)")));
                false
            }
        }
    }
}

const TAG: &str = "project_draft/clipboard";

#[derive(Serialize, Deserialize)]
struct Clip {
    format: String,
    objects: Vec<Object>,
    roots: Vec<Id>,
}

/// Текст для буфера обмена: объекты `ids` и их зависимости в порядке сцены.
pub(super) fn copy(scene: &Scene, ids: &[Id]) -> Option<String> {
    let mut need: HashSet<Id> = HashSet::new();
    let mut stack: Vec<Id> = ids.to_vec();
    while let Some(id) = stack.pop() {
        if need.insert(id) {
            stack.extend(scene.get(id)?.def.deps());
        }
    }
    let objects: Vec<Object> = scene.objects.iter().filter(|o| need.contains(&o.id)).cloned().collect();
    if objects.is_empty() {
        return None;
    }
    let roots = ids.iter().copied().filter(|id| need.contains(id)).collect();
    serde_json::to_string(&Clip { format: TAG.into(), objects, roots }).ok()
}

/// Число, которого точно нет среди номеров объектов.
const PROBE: u64 = 9_007_199_254_740_000;

/// Заменить в определении номера объектов по `map`. Поля-ссылки находятся пробой:
/// целое число в JSON считается ссылкой, если при его замене меняются `deps()`.
fn remap(def: &Def, map: &HashMap<Id, Id>) -> Option<Def> {
    let deps: HashSet<Id> = def.deps().into_iter().collect();
    if deps.is_empty() {
        return Some(def.clone());
    }
    let v = serde_json::to_value(def).ok()?;
    let mut leaves = Vec::new();
    collect(&v, String::new(), &deps, &mut leaves);
    let mut out = v.clone();
    for (path, old) in leaves {
        let mut probe = v.clone();
        *probe.pointer_mut(&path)? = Value::from(PROBE);
        let is_ref = serde_json::from_value::<Def>(probe).is_ok_and(|d| d.deps().contains(&PROBE));
        if is_ref {
            *out.pointer_mut(&path)? = Value::from(*map.get(&old)?);
        }
    }
    let d: Def = serde_json::from_value(out).ok()?;
    let want: Vec<Id> = def.deps().iter().map(|i| map.get(i).copied()).collect::<Option<_>>()?;
    (d.deps() == want).then_some(d)
}

fn collect(v: &Value, path: String, deps: &HashSet<Id>, out: &mut Vec<(String, Id)>) {
    match v {
        Value::Number(n) => {
            if let Some(i) = n.as_u64().filter(|i| deps.contains(i)) {
                out.push((path, i));
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                collect(x, format!("{path}/{i}"), deps, out);
            }
        }
        Value::Object(m) => {
            for (k, x) in m {
                let k = k.replace('~', "~0").replace('/', "~1");
                collect(x, format!("{path}/{k}"), deps, out);
            }
        }
        _ => {}
    }
}

/// Вставить объекты из буфера. Возвращает номера вставленных «корней» (их выделяют).
pub(super) fn paste(scene: &mut Scene, text: &str) -> Result<Vec<Id>, String> {
    let clip: Clip = serde_json::from_str(text.trim()).map_err(|_| "в буфере обмена нет объектов Project Draft")?;
    if clip.format != TAG {
        return Err("в буфере обмена нет объектов Project Draft".into());
    }
    // сдвиг свободных точек, чтобы копия не легла на оригинал
    let free: Vec<V3> = clip.objects.iter().filter_map(|o| if let Def::Point { p } = o.def { Some(p) } else { None }).collect();
    let taken = |d: f64| {
        free.iter().any(|p| {
            scene.objects.iter().any(|o| {
                matches!(o.def, Def::Point { p: q } if (q.x - p.x - d).abs() < 1e-6 && (q.y - p.y).abs() < 1e-6 && (q.z - p.z).abs() < 1e-6)
            })
        })
    };
    let shift = (0..40).map(|k| k as f64 * 15.0).find(|&d| !taken(d)).unwrap_or(0.0);

    let mut map: HashMap<Id, Id> = HashMap::new();
    let mut added = Vec::new();
    for o in &clip.objects {
        let mut def = remap(&o.def, &map).ok_or_else(|| format!("не удалось вставить {}", o.name))?;
        if let Def::Point { p } = &mut def {
            p.x += shift;
        }
        if def.kind() == Kind::Aux
            && let Some(e) = scene.objects.iter().find(|e| e.def == def)
        {
            map.insert(o.id, e.id);
            continue;
        }
        let name = if scene.objects.iter().any(|e| e.name == o.name) { scene.suggest_name(def.kind()) } else { o.name.clone() };
        let id = scene.add(name, def);
        if let Some(n) = scene.objects.iter_mut().find(|n| n.id == id) {
            n.color = o.color;
            n.visible = o.visible;
            n.hide3d = o.hide3d;
            n.note = o.note.clone();
        }
        map.insert(o.id, id);
        added.push(id);
    }
    let roots: Vec<Id> = clip.roots.iter().filter_map(|r| map.get(r).copied()).collect();
    Ok(if roots.is_empty() { added } else { roots })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_paste_with_deps() {
        let mut s = Scene::demo_move();
        let n0 = s.objects.len();
        let geo0 = s.evaluate();
        // все объекты, кроме точек: берём последний (надпись) и одно преобразование
        let ids: Vec<Id> = s.objects.iter().filter(|o| matches!(o.def, Def::PointMove { .. })).map(|o| o.id).take(2).collect();
        assert!(!ids.is_empty());
        let txt = copy(&s, &ids).unwrap();
        let roots = paste(&mut s, &txt).unwrap();
        assert_eq!(roots.len(), ids.len());
        let geo = s.evaluate();
        assert!(s.objects.len() > n0);
        for o in &s.objects[n0..] {
            assert!(geo.get(&o.id).is_some_and(|g| !matches!(g, crate::scene::Geo::Invalid(_))), "{}", o.name);
            for d in o.def.deps() {
                assert!(d < o.id, "ссылка вперёд");
            }
        }
        // имена не повторяются
        let names: HashSet<&str> = s.objects.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names.len(), s.objects.len());
        // оригинал не тронут
        for (id, g) in geo0.iter() {
            assert_eq!(format!("{g:?}"), format!("{:?}", geo[id]));
        }
        // вставка в пустую сцену — без сдвига и с прежними именами
        let mut e = Scene::default();
        paste(&mut e, &txt).unwrap();
        assert!(e.objects.iter().any(|o| o.name == "A"));
        assert!(paste(&mut e, "hello").is_err());
    }
}
