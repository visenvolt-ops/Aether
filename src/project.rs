//! Сохранение и загрузка проекта (JSON).
use crate::model::Scene;
use std::path::Path;

pub fn save(scene: &Scene, path: &Path) -> Result<(), String> {
    let j = serde_json::to_string_pretty(scene).map_err(|e| e.to_string())?;
    std::fs::write(path, j).map_err(|e| e.to_string())
}

pub fn load(path: &Path) -> Result<Scene, String> {
    let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut sc: Scene = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    // Пересобрать геометрию (не сериализуется).
    for l in sc.layers.iter_mut() { l.rebuild_geo(); }
    Ok(sc)
}
