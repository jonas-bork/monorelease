use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;

use crate::{MonoRelease, ProjectId, config::NEXT_DIR_PATH};
use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    name: String,
    message: String,
    projects: Vec<ProjectChange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectChange {
    pub project_id: ProjectId,
    pub version_bump: String,
}

impl Change {
    pub fn new(
        mut name: String,
        mut message: String,
        projects: Vec<ProjectChange>,
    ) -> Result<Self> {
        name = name.trim().to_string();
        message = message.trim().to_string();

        if name.is_empty() {
            bail!("change name '{name}' is not allowed to be empty");
        }
        if message.is_empty() {
            bail!("change message '{message}' is not allowed to be empty");
        }
        if projects.is_empty() {
            bail!("a change must affect at least one project");
        }

        Ok(Self {
            name,
            message,
            projects,
        })
    }

    pub fn try_parse(name: String, s: &str) -> Result<Self> {
        let after_opening = s
            .strip_prefix("---")
            .context("change file is missing its YAML frontmatter")?;
        let (frontmatter, rest) = after_opening
            .split_once("\n---")
            .context("change file frontmatter is not terminated with '---'")?;
        let projects = parse_project_changes(frontmatter)?;

        Ok(Self {
            name,
            message: rest.trim().to_string(),
            projects,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn projects(&self) -> impl Iterator<Item = &ProjectChange> {
        self.projects.iter()
    }

    pub fn affects_project(&self, project_id: ProjectId) -> bool {
        self.projects
            .iter()
            .any(|project_change| project_change.project_id == project_id)
    }
}

fn parse_project_changes(s: &str) -> Result<Vec<ProjectChange>> {
    let projects = serde_yaml::from_str::<HashMap<ProjectId, String>>(s)
        .context("failed to parse project YAML frontmatter")?;

    Ok(projects
        .into_iter()
        .map(|(project_id, version_bump)| ProjectChange {
            project_id,
            version_bump,
        })
        .collect())
}

impl MonoRelease {
    pub fn add_change(&self, change: &Change) -> Result<()> {
        let dir_path = self.releases_dir.join(NEXT_DIR_PATH);
        fs::create_dir_all(&dir_path)?;

        let file_path = dir_path.join(format!("{}.md", &change.name));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file_path)
            .with_context(|| format!("Change file {}.md already exists", &change.name))?;

        let frontmatter = project_frontmatter(&change.projects);
        writeln!(file, "{frontmatter}\n{}", &change.message)?;
        Ok(())
    }
}

fn project_frontmatter(projects: &[ProjectChange]) -> String {
    let mut frontmatter = "---\n".to_string();
    for project_str in projects
        .iter()
        .map(|project| format!("{}: {}", project.project_id, project.version_bump))
    {
        frontmatter += &project_str;
        frontmatter += "\n";
    }
    frontmatter += "---";
    frontmatter
}

#[cfg(test)]
mod tests {
    use crate::testing::{default_monorelease_env, my_test};

    use super::*;
    use anyhow::Result;
    use std::fs;

    my_test! {
        fn test_add_creates_change_file_with_correct_content() -> Result<()> {
            let monorelease = default_monorelease_env()?;

            let projects = vec![
                ProjectChange {
                    project_id: ProjectId::new("frontend")?,
                    version_bump: "minor".to_string(),
                },
                ProjectChange {
                    project_id: ProjectId::new("backend")?,
                    version_bump: "patch".to_string(),
                },
            ];

            let change = Change::new(
                "my-feature".to_string(),
                "Added new feature functionality".to_string(),
                projects,
            )?;

            monorelease.add_change(&change)?;

            let file_path = monorelease.root_dir
                .join(&monorelease.config.releases_dir)
                .join(crate::config::NEXT_DIR_PATH)
                .join("my-feature.md");

            assert!(file_path.exists());

            let content = fs::read_to_string(&file_path)?;
            let expected_content = "---\nfrontend: minor\nbackend: patch\n---\nAdded new feature functionality\n";

            assert_eq!(content, expected_content);

            Ok(())
        }
    }

    my_test! {
        fn test_two_changes_with_same_name() -> Result<()> {
            let monorelease = default_monorelease_env()?;

            let projects = vec![
                ProjectChange {
                    project_id: ProjectId::new("frontend")?,
                    version_bump: "minor".to_string(),
                },
                ProjectChange {
                    project_id: ProjectId::new("backend")?,
                    version_bump: "patch".to_string(),
                },
            ];

            let file_path = monorelease.root_dir
                .join(&monorelease.config.releases_dir)
                .join(crate::config::NEXT_DIR_PATH)
                .join(format!("{NAME}.md"));

            const NAME: &str = "my-feature";
            let change = Change::new(
                NAME.to_string(),
                "Added new feature functionality".to_string(),
                projects.clone(),
            )?;
            monorelease.add_change(&change)?;
            assert!(file_path.exists());
            let duplicate_change = Change::new(
                NAME.to_string(),
                "Added new feature".to_string(),
                projects,
            )?;
            let err = monorelease.add_change(&duplicate_change).unwrap_err();
            assert_eq!(err.to_string(), format!("Change file {NAME}.md already exists"));


            assert!(file_path.exists());

            // It should have the first ones content because the second one should not have gone through
            let content = fs::read_to_string(&file_path)?;
            let expected_content = "---\nfrontend: minor\nbackend: patch\n---\nAdded new feature functionality\n";

            assert_eq!(content, expected_content);

            Ok(())
        }
    }

    my_test! {
        fn test_project_frontmatter_formatting() -> Result<()> {
            let projects = vec![
                ProjectChange {
                    project_id: ProjectId::new("api_client")?,
                    version_bump: "major".to_string(),
                }
            ];

            let result = project_frontmatter(&projects);
            let expected = "---\napi_client: major\n---";

            assert_eq!(result, expected);

            Ok(())
        }
    }

    my_test! {
        fn test_project_frontmatter_empty() -> Result<()> {
            let projects: Vec<ProjectChange> = vec![];

            let result = project_frontmatter(&projects);
            let expected = "---\n---";

            assert_eq!(result, expected);

            Ok(())
        }
    }
}
