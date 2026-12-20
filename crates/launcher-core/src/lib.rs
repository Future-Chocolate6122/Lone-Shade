//! What the two launchers share: this PC (`sys`), Windows' shell (`shell`), downloads (`net`),
//! NVIDIA's files (`nvidia`), the game's settings file (`settings`), the game's check of itself
//! (`check`) and the shaders prepared ahead (`prepare`). No window in it.

pub mod check;
pub mod net;
pub mod nvidia;
pub mod prepare;
pub mod settings;
pub mod shell;
pub mod sys;
