//! Сериализация типов egui в простые массивы (для файла проекта).

pub mod col {
    use eframe::egui::Color32;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(c: &Color32, s: S) -> Result<S::Ok, S::Error> {
        [c.r(), c.g(), c.b(), c.a()].serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Color32, D::Error> {
        let a = <[u8; 4]>::deserialize(d)?;
        Ok(Color32::from_rgba_unmultiplied(a[0], a[1], a[2], a[3]))
    }
}

pub mod v2 {
    use eframe::egui::{vec2, Vec2};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Vec2, s: S) -> Result<S::Ok, S::Error> {
        [v.x, v.y].serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec2, D::Error> {
        let a = <[f32; 2]>::deserialize(d)?;
        Ok(vec2(a[0], a[1]))
    }
}

pub mod v2vec {
    use eframe::egui::{vec2, Vec2};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &[Vec2], s: S) -> Result<S::Ok, S::Error> {
        let a: Vec<[f32; 2]> = v.iter().map(|p| [p.x, p.y]).collect();
        a.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec2>, D::Error> {
        let a = Vec::<[f32; 2]>::deserialize(d)?;
        Ok(a.into_iter().map(|p| vec2(p[0], p[1])).collect())
    }
}
