//! История операций: снимки сцены после каждого завершённого изменения,
//! отмена и повтор (undo/redo), переход к любому шагу.

use crate::constraints;
use crate::scene::{Id, Scene};

/// Сколько шагов хранить.
const LIMIT: usize = 200;

pub struct History {
    /// (описание операции, состояние после неё); первый элемент — исходное состояние.
    states: Vec<(String, Scene)>,
    pos: usize,
    /// Время, когда сцена впервые отличилась от текущего снимка.
    changed_at: Option<f64>,
}

impl History {
    pub fn new(scene: &Scene) -> Self {
        Self { states: vec![("Начало".into(), scene.clone())], pos: 0, changed_at: None }
    }

    pub fn entries(&self) -> impl Iterator<Item = (usize, &str)> {
        self.states.iter().enumerate().map(|(i, s)| (i, s.0.as_str()))
    }
    pub fn len(&self) -> usize {
        self.states.len()
    }
    pub fn pos(&self) -> usize {
        self.pos
    }
    pub fn can_undo(&self) -> bool {
        self.pos > 0
    }
    pub fn can_redo(&self) -> bool {
        self.pos + 1 < self.states.len()
    }
    pub fn undo_label(&self) -> Option<&str> {
        self.can_undo().then(|| self.states[self.pos].0.as_str())
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.can_redo().then(|| self.states[self.pos + 1].0.as_str())
    }

    /// Запомнить сцену, если она изменилась. `settled` — изменение завершено
    /// (кнопка мыши отпущена, ввод не идёт); иначе снимок делается, когда
    /// сцена не меняется дольше секунды. Возвращает `true`, если нужно
    /// перерисовать позже (ожидается отложенный снимок).
    pub fn track(&mut self, scene: &Scene, now: f64, settled: bool, busy: bool) -> bool {
        if *scene == self.states[self.pos].1 {
            self.changed_at = None;
            return false;
        }
        let since = *self.changed_at.get_or_insert(now);
        if busy || (!settled && now - since < 1.0) {
            return true;
        }
        let label = describe(&self.states[self.pos].1, scene);
        self.states.truncate(self.pos + 1);
        self.states.push((label, scene.clone()));
        if self.states.len() > LIMIT {
            self.states.remove(0);
            self.states[0].0 = "Начало".into();
        }
        self.pos = self.states.len() - 1;
        self.changed_at = None;
        false
    }

    pub fn undo(&mut self) -> Option<Scene> {
        self.goto(self.pos.checked_sub(1)?)
    }
    pub fn redo(&mut self) -> Option<Scene> {
        self.goto(self.pos + 1)
    }
    pub fn goto(&mut self, i: usize) -> Option<Scene> {
        if i >= self.states.len() || i == self.pos {
            return None;
        }
        self.pos = i;
        self.changed_at = None;
        Some(self.states[i].1.clone())
    }
}

/// Описание изменения сцены `a` → `b`.
fn describe(a: &Scene, b: &Scene) -> String {
    let ids = |s: &Scene| s.objects.iter().map(|o| o.id).collect::<Vec<Id>>();
    let (ia, ib) = (ids(a), ids(b));
    let names = |s: &Scene, v: &[Id]| {
        let mut n: Vec<String> = v.iter().filter_map(|id| s.get(*id).map(|o| o.name.clone())).collect();
        if n.len() > 4 {
            n.truncate(4);
            n.push("…".into());
        }
        n.join(", ")
    };
    let added: Vec<Id> = ib.iter().copied().filter(|id| !ia.contains(id)).collect();
    let removed: Vec<Id> = ia.iter().copied().filter(|id| !ib.contains(id)).collect();
    if added.len() > 3 && removed.len() > 3 {
        return "Загружена сцена".into();
    }
    let mut parts = Vec::new();
    if !added.is_empty() {
        parts.push(format!("Создано: {}", names(b, &added)));
    }
    if !removed.is_empty() {
        parts.push(format!("Удалено: {}", names(a, &removed)));
    }
    let cids = |s: &Scene| s.constraints.iter().map(|c| c.id).collect::<Vec<Id>>();
    let (ca, cb) = (cids(a), cids(b));
    for c in b.constraints.iter().filter(|c| !ca.contains(&c.id)) {
        parts.push(format!("Ограничение {}", constraints::describe(c, b)));
    }
    let gone = ca.iter().filter(|id| !cb.contains(id)).count();
    if gone > 0 && removed.is_empty() {
        parts.push(format!("Снято ограничений: {gone}"));
    }
    if parts.is_empty() {
        let changed_c: Vec<&constraints::Constraint> =
            b.constraints.iter().filter(|c| a.constraints.iter().any(|x| x.id == c.id && x != *c)).collect();
        if let Some(c) = changed_c.first() {
            return format!("Изменено: {}", constraints::describe(c, b));
        }
        let changed: Vec<Id> = b
            .objects
            .iter()
            .filter(|o| a.get(o.id).is_some_and(|x| x != *o))
            .map(|o| o.id)
            .collect();
        if !changed.is_empty() {
            return format!("Изменено: {}", names(b, &changed));
        }
        return "Порядок построений".into();
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::V3;
    use crate::scene::Def;

    #[test]
    fn undo_redo() {
        let mut s = Scene::default();
        let mut h = History::new(&s);
        s.add("A".into(), Def::Point { p: V3::new(1.0, 2.0, 3.0) });
        // во время перетаскивания снимок не делается
        assert!(h.track(&s, 0.0, true, true));
        assert!(!h.can_undo());
        h.track(&s, 0.1, true, false);
        assert_eq!(h.undo_label(), Some("Создано: A"));
        let b = s.add("B".into(), Def::Point { p: V3::new(0.0, 0.0, 0.0) });
        h.track(&s, 0.2, true, false);
        if let Some(o) = s.get_mut(b) {
            o.name = "C".into();
        }
        // ввод текста: снимок — после секунды покоя
        assert!(h.track(&s, 0.3, false, false));
        assert!(!h.track(&s, 1.5, false, false));
        assert_eq!(h.len(), 4);
        let u = h.undo().unwrap();
        assert_eq!(u.get(b).unwrap().name, "B");
        let u = h.undo().unwrap();
        assert!(u.get(b).is_none());
        assert_eq!(h.redo().unwrap().objects.len(), 2);
        // новое изменение отбрасывает отменённые шаги
        let mut t = h.goto(1).unwrap();
        t.add("D".into(), Def::Point { p: V3::new(5.0, 0.0, 0.0) });
        h.track(&t, 2.0, true, false);
        assert!(!h.can_redo());
        assert_eq!(h.len(), 3);
    }
}
