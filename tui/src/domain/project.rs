/// A repo with whackagent tasks or Claude sessions, shown as one tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    name: String,
}

impl Project {
    /// A project named `name`, as its tab reads.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    /// The name its tab shows.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}
