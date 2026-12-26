//! Rules for updates from GitHub releases. Downloading and installing is the
//! job of the daemon, deciding what may be installed happens here.

use std::fmt::Write;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// The only place updates come from. Deliberately not configurable, because
/// the package is installed as root. The second one is its name until 1.9,
/// GitHub answers for both. Nobody else can take it as long as the account
/// belongs to the same person.
pub const REPOSITORIES: [&str; 2] = ["Screase3D/Pi-Deck-Companion", "Screase3D/Pi-Deck"];
pub const PACKAGE: &str = "pideck";
pub const CHECKSUM_FILE: &str = "SHA256SUMS";
/// Larger packages are refused.
pub const MAX_PACKAGE_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Stable,
    /// Also offers pre-releases.
    Beta,
}

impl Channel {
    pub fn name(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
        }
    }

    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "stable" => Ok(Self::Stable),
            "beta" => Ok(Self::Beta),
            _ => Err(Error::invalid(format!("unknown channel: {name}"))),
        }
    }
}

/// The part of GitHub's answer that is needed.
#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    /// API address, works for private repositories too.
    pub url: String,
    #[serde(default)]
    pub size: u64,
}

/// A release that fits this machine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub version: String,
    pub notes: String,
    pub published: Option<String>,
    pub size: u64,
    pub file: String,
    pub package_url: String,
    pub checksums_url: String,
}

/// Debian sorts `~` before everything, which matches pre-releases.
pub fn debian_version(version: &Version) -> String {
    version.to_string().replace('-', "~")
}

pub fn package_file(version: &Version, architecture: &str) -> String {
    // GitHub replaces `~` in file names by a dot, so pre-releases keep the dash.
    format!("{PACKAGE}_{version}_{architecture}.deb")
}

fn candidate(release: &Release, architecture: &str) -> Option<(Version, Candidate)> {
    let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
    let file = package_file(&version, architecture);
    let find = |name: &str| release.assets.iter().find(|a| a.name == name);
    let package = find(&file)?;
    let checksums = find(CHECKSUM_FILE)?;
    if package.size > MAX_PACKAGE_BYTES {
        return None;
    }
    let candidate = Candidate {
        version: version.to_string(),
        notes: release.body.clone().unwrap_or_default(),
        published: release.published_at.clone(),
        size: package.size,
        file,
        package_url: package.url.clone(),
        checksums_url: checksums.url.clone(),
    };
    Some((version, candidate))
}

/// Newest complete release of a channel.
pub fn newest(releases: &[Release], channel: Channel, architecture: &str) -> Option<Candidate> {
    releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| candidate(r, architecture).map(|(v, c)| (r, v, c)))
        .filter(|(r, v, _)| channel == Channel::Beta || (!r.prerelease && v.pre.is_empty()))
        .max_by(|a, b| a.1.cmp(&b.1))
        .map(|(_, _, c)| c)
}

/// One particular release, for going back.
pub fn exact(releases: &[Release], version: &str, architecture: &str) -> Option<Candidate> {
    releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| candidate(r, architecture))
        .find(|(_, c)| c.version == version)
        .map(|(_, c)| c)
}

pub fn is_newer(offered: &str, installed: &str) -> bool {
    match (Version::parse(offered), Version::parse(installed)) {
        (Ok(offered), Ok(installed)) => offered > installed,
        _ => false,
    }
}

/// Finds the checksum of one file in the output of `sha256sum`.
pub fn find_checksum(list: &str, file: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let (sum, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim_start().trim_start_matches('*');
        let valid = sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit());
        (valid && name == file).then(|| sum.to_ascii_lowercase())
    })
}

pub fn sha256_of(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(|e| Error::io(path, e))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|e| Error::io(path, e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let mut text = String::with_capacity(64);
    for byte in hasher.finalize() {
        // Writing to a string cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    Ok(text)
}

/// Checks what `dpkg-deb --field` says about a downloaded package.
pub fn check_control(control: &str, version: &str, architecture: &str) -> Result<()> {
    let field = |name: &str| {
        control
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))
            .map(str::trim)
            .unwrap_or_default()
    };
    let wanted = Version::parse(version)
        .map(|v| debian_version(&v))
        .map_err(|_| Error::invalid(format!("not a version: {version}")))?;
    for (name, wanted) in [
        ("Package", PACKAGE),
        ("Version", wanted.as_str()),
        ("Architecture", architecture),
    ] {
        let found = field(name);
        if found != wanted {
            return Err(Error::Failed(format!(
                "the package does not fit: {name} is {found:?} instead of {wanted:?}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool, files: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            body: Some(format!("Notes for {tag}")),
            draft: false,
            prerelease,
            published_at: None,
            assets: files
                .iter()
                .map(|f| Asset {
                    name: (*f).into(),
                    url: format!("https://api.github.com/{f}"),
                    size: 10,
                })
                .collect(),
        }
    }

    fn sample() -> Vec<Release> {
        vec![
            release("v0.2.0", false, &["pideck_0.2.0_arm64.deb", CHECKSUM_FILE]),
            release(
                "v0.3.0-beta.1",
                true,
                &["pideck_0.3.0-beta.1_arm64.deb", CHECKSUM_FILE],
            ),
            release("v0.10.0", false, &["pideck_0.10.0_arm64.deb"]),
            release("v0.1.0", false, &["pideck_0.1.0_arm64.deb", CHECKSUM_FILE]),
            release("nightly", false, &["pideck_9.9.9_arm64.deb", CHECKSUM_FILE]),
        ]
    }

    #[test]
    fn picks_the_newest_complete_release() {
        // 0.10.0 has no checksums and must not be offered.
        let best = newest(&sample(), Channel::Stable, "arm64").unwrap();
        assert_eq!(best.version, "0.2.0");
        let best = newest(&sample(), Channel::Beta, "arm64").unwrap();
        assert_eq!(best.version, "0.3.0-beta.1");
        assert_eq!(newest(&sample(), Channel::Stable, "riscv64"), None);
    }

    #[test]
    fn ignores_drafts() {
        let mut releases = sample();
        releases[0].draft = true;
        let best = newest(&releases, Channel::Stable, "arm64").unwrap();
        assert_eq!(best.version, "0.1.0");
    }

    #[test]
    fn finds_an_older_release() {
        assert!(exact(&sample(), "0.1.0", "arm64").is_some());
        assert!(exact(&sample(), "0.1.1", "arm64").is_none());
    }

    #[test]
    fn compares_versions_by_number() {
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("0.2.0", "0.2.0-beta.3"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("garbage", "0.2.0"));
    }

    #[test]
    fn reads_checksums() {
        let sum = "a".repeat(64);
        let list = format!(
            "{}  other.deb\n{sum} *pideck.deb\nshort  bad.deb\n",
            "b".repeat(64)
        );
        assert_eq!(find_checksum(&list, "pideck.deb"), Some(sum));
        assert_eq!(find_checksum(&list, "bad.deb"), None);
        assert_eq!(find_checksum(&list, "missing.deb"), None);
    }

    #[test]
    fn hashes_files() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "abc").unwrap();
        assert_eq!(
            sha256_of(file.path()).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn refuses_foreign_packages() {
        let control = "Package: pideck\nVersion: 0.3.0~beta.1\nArchitecture: arm64\n";
        assert!(check_control(control, "0.3.0-beta.1", "arm64").is_ok());
        assert!(check_control(control, "0.3.0", "arm64").is_err());
        assert!(check_control(control, "0.3.0-beta.1", "amd64").is_err());
        assert!(
            check_control(&control.replace("pideck", "evil"), "0.3.0-beta.1", "arm64").is_err()
        );
    }
}
