//! ECS-типы и системы гибридной 3D-презентации (low-poly меши + билборды).

pub mod characters;
pub mod effects;
pub mod flowers;
pub mod mesh_builder;
pub mod types;
pub mod world;

pub use characters::*;
pub use effects::*;
pub use flowers::*;
pub use types::*;
pub use world::*;
