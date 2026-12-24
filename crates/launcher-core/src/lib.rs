//! What the two launchers share: this PC (`sys`), Windows' shell (`shell`), downloads (`net`),
//! NVIDIA's files (`nvidia`), the game's settings file (`settings`), the game's check of itself
//! (`check`), its screens and sound outputs (`devices`), the shaders prepared ahead (`prepare`)
//! and the player's other programs (`programs`). No window in it.

pub mod check;
pub mod devices;
pub mod net;
pub mod nvidia;
pub mod prepare;
pub mod programs;
pub mod settings;
pub mod shell;
pub mod sys;
