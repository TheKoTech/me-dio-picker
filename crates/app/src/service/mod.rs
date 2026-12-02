//! The resident mdp process (docs/spec/integrations.md, design: docs/background-service/DESIGN.md).
//! For now only the requests every source (command line, `mdp://` links, the local endpoint)
//! sends to the app, and the replies; `App::handle` answers them.

use crate::Launch;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    /// A command-line launch or `mdp://open`. `token`: the launcher's `XDG_ACTIVATION_TOKEN`.
    Launch {
        gallery: Option<String>,
        launch: Launch,
        token: Option<String>,
    },
    /// Which items in the gallery have exactly this link. Never touches the window.
    Has {
        url: String,
        gallery: Option<String>,
    },
    /// Open the editor for the item with this link, or download it as a new item.
    Save {
        url: String,
        media: Option<String>,
        name: Option<String>,
        tags: Option<Vec<String>>,
        folder: Option<String>,
        gallery: Option<String>,
    },
    Quit,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Reply {
    Ok,
    Opened,
    Busy,
    Found { items: Vec<Found> },
    NotFound,
    Error { message: String },
}

/// An item a `Has` found.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub name: String,
    pub folder: String,
    pub tags: Vec<String>,
    pub gallery: String,
}
