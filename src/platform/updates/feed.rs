//! Strict release tag, asset and manifest parsing. No platform dependencies.

use std::collections::BTreeSet;
use std::fmt;

pub(crate) const HOST: &str = "github.com";
pub(crate) const REPOSITORY: &str = "/boogy777-lgtm/rustic-calc";
pub(crate) const LATEST_PATH: &str = "/boogy777-lgtm/rustic-calc/releases/latest";
pub(crate) const MANIFEST: &str = "SHA256SUMS-Editions.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    Win32,
    Slint,
    Gpui,
    Rune,
}

impl Edition {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Win32 => "Win32",
            Self::Slint => "Slint",
            Self::Gpui => "GPUI",
            Self::Rune => "Rune",
        }
    }

    pub(crate) fn filename(self, installed: bool) -> &'static str {
        match (self, installed) {
            (Self::Win32, false) => "RusticCalc.exe",
            (Self::Win32, true) => "RusticCalc-Setup.exe",
            (Self::Slint, false) => "RusticCalc-Slint.exe",
            (Self::Slint, true) => "RusticCalc-Slint-Setup.exe",
            (Self::Gpui, false) => "RusticCalc-GPUI.exe",
            (Self::Gpui, true) => "RusticCalc-GPUI-Setup.exe",
            (Self::Rune, false) => "RusticCalc-Rune.exe",
            (Self::Rune, true) => "RusticCalc-Rune-Setup.exe",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Version([u64; 3]);

impl Version {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        // Only canonical stable versions can become a URL/path component.
        let mut parts = text.split('.');
        let mut numbers = [0; 3];
        for number in &mut numbers {
            let part = parts.next()?;
            if part.is_empty()
                || !part.bytes().all(|b| b.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
            {
                return None;
            }
            *number = part.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        Some(Self(numbers))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}.{}.{}", self.0[0], self.0[1], self.0[2])
    }
}

/// github.com/releases/latest responds with a Location into this repository's
/// latest public, non-prerelease release. Accept only its exact canonical tag.
pub(crate) fn latest_version(location: &str) -> Option<Version> {
    let path = location
        .strip_prefix("https://github.com")
        .unwrap_or(location);
    let version = path
        .strip_prefix(REPOSITORY)?
        .strip_prefix("/releases/tag/v")?;
    Version::parse(version)
}

pub(crate) fn download_path(version: Version, filename: &str) -> String {
    format!("{REPOSITORY}/releases/download/v{version}/{filename}")
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AssetUrl<'a> {
    pub(crate) host: &'a str,
    pub(crate) path: &'a str,
}

/// Follow only absolute HTTPS redirects to GitHub's known asset endpoints.
/// On github.com the exact original path must be preserved. In particular,
/// never send a request to a remote host supplied by a malicious location
/// header, and do not accept userinfo, ports, fragments or backslashes.
pub(crate) fn asset_redirect<'a>(location: &'a str, original_path: &str) -> Option<AssetUrl<'a>> {
    if location.len() > 16 * 1024
        || !location
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'\\' && b != b'#')
    {
        return None;
    }
    let rest = location.strip_prefix("https://")?;
    let (host, _) = rest.split_once('/')?;
    let path = rest.get(host.len()..)?;
    match host {
        HOST if path == original_path => {}
        "release-assets.githubusercontent.com"
        | "objects.githubusercontent.com"
        | "github-releases.githubusercontent.com" => {}
        _ => return None,
    }
    if path == "/" || path.starts_with("//") {
        return None;
    }
    Some(AssetUrl { host, path })
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ManifestError {
    Malformed,
    Missing,
}

fn hex_byte(pair: &[u8]) -> Option<u8> {
    fn digit(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    Some(digit(*pair.first()?)? * 16 + digit(*pair.get(1)?)?)
}

pub(crate) fn decode_sha256(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut digest = [0; 32];
    for (out, pair) in digest.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        *out = hex_byte(pair)?;
    }
    Some(digest)
}

/// Parse the actual Build-Release.ps1 SHA256SUMS format: hex, two spaces,
/// a basename, with LF or CRLF. A duplicate target is ambiguous, not an update.
pub(crate) fn manifest_digest(manifest: &[u8], filename: &str) -> Result<[u8; 32], ManifestError> {
    let text = std::str::from_utf8(manifest).map_err(|_| ManifestError::Malformed)?;
    let mut found = None;
    let mut names = BTreeSet::new();
    for line in text.lines() {
        let (hash, name) = line.split_once("  ").ok_or(ManifestError::Malformed)?;
        let digest = decode_sha256(hash).ok_or(ManifestError::Malformed)?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            || name == "."
            || name == ".."
            || !names.insert(name)
        {
            return Err(ManifestError::Malformed);
        }
        // All generated filenames are unique and canonical.
        if name == filename {
            found = Some(digest);
        }
    }
    found.ok_or(ManifestError::Missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn exact_asset_names_match_all_four_release_editions() {
        let expected = [
            (Edition::Win32, "RusticCalc.exe", "RusticCalc-Setup.exe"),
            (
                Edition::Slint,
                "RusticCalc-Slint.exe",
                "RusticCalc-Slint-Setup.exe",
            ),
            (
                Edition::Gpui,
                "RusticCalc-GPUI.exe",
                "RusticCalc-GPUI-Setup.exe",
            ),
            (
                Edition::Rune,
                "RusticCalc-Rune.exe",
                "RusticCalc-Rune-Setup.exe",
            ),
        ];
        for (edition, portable, setup) in expected {
            assert_eq!(edition.filename(false), portable);
            assert_eq!(edition.filename(true), setup);
            assert_eq!(
                download_path(Version::parse("1.2.3").unwrap(), setup),
                format!("{REPOSITORY}/releases/download/v1.2.3/{setup}")
            );
        }
    }

    #[test]
    fn stable_versions_compare_numerically_and_reject_noncanonical_tags() {
        let a = Version::parse("1.2.9").unwrap();
        let b = Version::parse("1.2.10").unwrap();
        assert!(b > a);
        assert!(Version::parse("0.10.0") > Version::parse("0.9.9"));
        for malformed in [
            "",
            "v1.2.3",
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.02.3",
            "1.2.3-pre",
            "1.2.3+build",
            "1.2.3/../../",
            "+1.2.3",
            "18446744073709551616.0.0",
        ] {
            assert_eq!(Version::parse(malformed), None, "{malformed}");
        }
        assert_eq!(
            latest_version("https://github.com/boogy777-lgtm/rustic-calc/releases/tag/v1.2.3"),
            Version::parse("1.2.3")
        );
        assert_eq!(
            latest_version("/boogy777-lgtm/rustic-calc/releases/tag/v1.2.3"),
            Version::parse("1.2.3")
        );
        for malformed in [
            "https://github.com.evil.test/boogy777-lgtm/rustic-calc/releases/tag/v1.2.3",
            "http://github.com/boogy777-lgtm/rustic-calc/releases/tag/v1.2.3",
            "https://github.com/fork/rustic-calc/releases/tag/v1.2.3",
            "/boogy777-lgtm/rustic-calc/releases/tag/v1.2.3?query",
        ] {
            assert_eq!(latest_version(malformed), None);
        }
    }

    #[test]
    fn redirects_allow_only_exact_https_hosts_and_safe_paths() {
        let path = "/boogy777-lgtm/rustic-calc/releases/download/v1.2.3/RusticCalc-Rune.exe";
        assert!(asset_redirect(&format!("https://github.com{path}"), path).is_some());
        assert_eq!(
            asset_redirect(
                "https://release-assets.githubusercontent.com/signed?id=1%2F3",
                path
            ),
            Some(AssetUrl {
                host: "release-assets.githubusercontent.com",
                path: "/signed?id=1%2F3"
            })
        );
        for malformed in [
            "https://github.com/fork/releases/download/v1.2.3/RusticCalc.exe",
            "http://release-assets.githubusercontent.com/payload",
            "https://release-assets.githubusercontent.com.evil.test/payload",
            "https://release-assets.githubusercontent.com@evil.test/payload",
            "https://release-assets.githubusercontent.com:443/payload",
            "https://release-assets.githubusercontent.com//payload",
            "https://release-assets.githubusercontent.com/payload#fragment",
            "https://release-assets.githubusercontent.com/payload\n",
            "https://release-assets.githubusercontent.com/payload\\other",
        ] {
            assert!(asset_redirect(malformed, path).is_none());
        }
    }

    #[test]
    fn manifest_requires_exact_filename_and_valid_unique_sha256_entries() {
        let manifest = format!("{HASH}  RusticCalc.exe\r\n{HASH}  RusticCalc-GPUI-Setup.exe\r\n");
        assert_eq!(
            manifest_digest(manifest.as_bytes(), "RusticCalc-GPUI-Setup.exe"),
            Ok(decode_sha256(HASH).unwrap())
        );
        assert_eq!(
            manifest_digest(manifest.as_bytes(), "RusticCalc-Rune.exe"),
            Err(ManifestError::Missing)
        );
        for malformed in [
            format!("{HASH} RusticCalc.exe"),
            format!("junk  RusticCalc.exe"),
            format!("{HASH}  ../RusticCalc.exe"),
            format!("{HASH}  RusticCalc.exe\n{HASH}  RusticCalc.exe"),
            format!("{HASH}  RusticCalc.exe\n"),
            format!("{HASH}  RusticCalc.exe "),
        ] {
            // A single final LF is legitimate sha256sum format.
            if malformed == format!("{HASH}  RusticCalc.exe\n") {
                assert!(manifest_digest(malformed.as_bytes(), "RusticCalc.exe").is_ok());
            } else {
                assert_eq!(
                    manifest_digest(malformed.as_bytes(), "RusticCalc.exe"),
                    Err(ManifestError::Malformed)
                );
            }
        }
        assert_eq!(
            manifest_digest(&[0xFF, 0xFE], "RusticCalc.exe"),
            Err(ManifestError::Malformed)
        );
        assert_eq!(decode_sha256(&"g".repeat(64)), None);
    }
}
