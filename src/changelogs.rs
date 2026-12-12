use crate::{MonoRelease, ProjectId, waves::Wave};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changelog(String);

impl MonoRelease {
    pub fn generate_changelog(&self, project_id: &ProjectId, from: Wave, to: Wave) -> Changelog {
        todo!()
    }
}
