//! Ядро Project Draft — всё, что не зависит от интерфейса:
//! модель сцены и вычисление объектов, поверхности, сечения и пересечения,
//! способы посредников, развёртки, ограничения, анализ 3D, учебные задания
//! и их проверка. Используется приложением (egui) и утилитой проверки `pd-check`.

pub mod constraints;
pub mod expr;
pub mod geom;
pub mod homework;
pub mod measure;
pub mod mediators;
pub mod names;
pub mod scene;
pub mod sections;
pub mod sheet;
pub mod surfaces;
pub mod tasks;
pub mod unfold;
