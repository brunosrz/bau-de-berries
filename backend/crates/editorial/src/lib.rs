//! Tipos compartilhados do Compilado e podcast; sem funcionalidades editoriais.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct EditionId(Uuid);

impl EditionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for EditionId {
    fn default() -> Self {
        Self::new()
    }
}
