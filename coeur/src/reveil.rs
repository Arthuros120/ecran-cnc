//! Le seul lien du cœur vers l'interface : lui demander de se redessiner.

use std::sync::Arc;
use std::time::Duration;

/// Demande à l'interface de se redessiner, tout de suite ou dans un délai.
/// Le cœur ne connaît pas l'interface : elle lui donne cette fonction à l'ouverture.
#[derive(Clone)]
pub struct Reveil(Arc<dyn Fn(Duration) + Send + Sync>);

impl Reveil {
    /// `f` reçoit le délai avant la prochaine image ; zéro veut dire « tout de suite ».
    pub fn new(f: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        Reveil(Arc::new(f))
    }
    /// Pour les essais et les outils sans écran.
    pub fn aucun() -> Self {
        Reveil::new(|_| {})
    }
    pub fn maintenant(&self) {
        (self.0)(Duration::ZERO)
    }
    pub fn dans(&self, delai: Duration) {
        (self.0)(delai)
    }
}
