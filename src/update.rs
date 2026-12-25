use std::time::Duration;

use anyhow::Context;
use serde::Deserialize;
use tokio::time::sleep;

const RELEASES_LATEST_URL: &str = "https://api.github.com/repos/the-marenga/sf-scrapbook-helper/releases/latest";
const TAGS_URL: &str = "https://api.github.com/repos/the-marenga/sf-scrapbook-helper/tags?per_page=100";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
}

fn latest_tag_version(
    tags: impl IntoIterator<Item = String>,
) -> Option<semver::Version> {
    tags.into_iter()
        .filter_map(|name| {
            semver::Version::parse(name.trim_start_matches('v')).ok()
        })
        .max()
}

async fn github_get(
    client: &reqwest::Client,
    url: &str,
) -> anyhow::Result<reqwest::Response> {
    Ok(client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await?)
}

async fn fetch_latest_version(
    client: &reqwest::Client,
) -> anyhow::Result<semver::Version> {
    let resp = github_get(client, RELEASES_LATEST_URL).await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        let resp = github_get(client, TAGS_URL).await?.error_for_status()?;
        let tags: Vec<Tag> = resp
            .json()
            .await
            .context("parse GitHub tags response")?;
        return latest_tag_version(tags.into_iter().map(|tag| tag.name))
            .context("GitHub returned no valid release tags");
    }
    let release: Release = resp
        .error_for_status()?
        .json()
        .await
        .context("parse GitHub release response")?;
    let tag = release.tag_name;
    semver::Version::parse(tag.trim_start_matches('v'))
        .with_context(|| format!("invalid release tag '{tag}'"))
}

pub(crate) async fn check_update() -> anyhow::Result<bool> {
    sleep(Duration::from_millis(fastrand::u64(500..=5000))).await;
    let client = reqwest::ClientBuilder::new()
        .user_agent("sf-scrapbook-helper")
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(5))
        .build()?;
    let latest = fetch_latest_version(&client).await?;
    let own_version = semver::Version::parse(env!("CARGO_PKG_VERSION"))?;
    Ok(own_version < latest)
}

#[cfg(test)]
mod tests {
    use super::latest_tag_version;
    use semver::Version;

    #[test]
    fn latest_tag_version_picks_highest_semver() {
        let tags = ["v0.2.9", "v0.2.10", "not-semver", "v0.2.2"];
        assert_eq!(
            latest_tag_version(tags.into_iter().map(str::to_string)),
            Some(Version::new(0, 2, 10))
        );
        assert_eq!(latest_tag_version(Vec::<String>::new()), None);
    }
}
