//! The product (plan, section 8.1): project model, flow driver, view-models, commands. No toolkit type ever enters this
//! crate, so every rule of section 3 and every state of section 7 is tested headless.

pub mod activity;
pub mod acts;
pub mod code;
pub mod diag;
pub mod flow;
pub mod goto;
pub mod hand;
pub mod inbox;
pub mod ir;
pub mod login;
pub mod model;
pub mod project;
pub mod session;
pub mod settings;
pub mod storyboard;
pub mod theme;
pub mod tree;
pub mod yaml;

pub use project::{Project, SigningState};
pub use session::{Connected, Connection, Session, SessionOptions, Snapshot};
pub use settings::Settings;
pub use sherpa_client::Discovery;
