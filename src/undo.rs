//! Стек отмены/повтора (полные снимки сцены).
//! Прост и надёжен: каждая операция клонирует Scene (~JSON-clone).

use crate::model::Scene;

const LIMIT: usize = 128;

pub struct History {
    past: Vec<Scene>,
    future: Vec<Scene>,
}

impl History {
    pub fn new() -> Self { History { past: Vec::new(), future: Vec::new() } }

    /// Вызывать ДО изменения.
    pub fn push(&mut self, s: &Scene) {
        self.future.clear();
        if self.past.len() >= LIMIT { self.past.remove(0); }
        self.past.push(s.clone());
    }

    /// Ctrl+Z → возвращает состояние, которое нужно восстановить.
    pub fn undo(&mut self, current: &Scene) -> Option<Scene> {
        let prev = self.past.pop()?;
        self.future.push(current.clone());
        Some(prev)
    }

    /// Ctrl+Y / Ctrl+Shift+Z.
    pub fn redo(&mut self, current: &Scene) -> Option<Scene> {
        let next = self.future.pop()?;
        self.past.push(current.clone());
        Some(next)
    }

    pub fn can_undo(&self) -> bool { !self.past.is_empty() }
    pub fn can_redo(&self) -> bool { !self.future.is_empty() }
}
