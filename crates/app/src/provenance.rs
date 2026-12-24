//! Was this update of Crumpet Market built by Crumpet Market's own release workflow?
//!
//! Every release file carries a build attestation: a statement, signed through
//! Sigstore with a certificate that names the workflow that ran, that this file (by
//! its SHA-256) came out of it, written to Sigstore's public transparency log. An
//! update is installed only where such a statement holds for its checksum: then
//! whoever could swap the file on GitHub, or upload one by hand with a stolen key,
//! still could not make Crumpet Market take it. The download itself is checked against the
//! same checksum as it arrives. And the statement must be about the version offered,
//! which the signed name of the file says: an earlier release, genuine as it is, put up
//! again under a newer number is not taken either.
//!
//! [Run for real against the attestations of v0.2.1. Built for Linux only, where
//! Crumpet Market updates itself.]

use crumpet_fetch::error::{Error, Result};
use crumpet_fetch::http::Http;
use sigstore_verify::trust_root::{TrustedRoot, SIGSTORE_PRODUCTION_TRUSTED_ROOT};
use sigstore_verify::types::{Artifact, Bundle, Sha256Hash, SignatureContent};
use sigstore_verify::{verify, VerificationPolicy};

/// Who may have built it: this workflow, in the store's own repository, run from
/// `main` or from a version's tag (`refs/heads/main`, `refs/tags/v0.6.0`). Only where
/// the repository is now: a repository someone made under Crumpet Market's old name could not
/// pass for it. And where it is to be: the repository is to be renamed Crumpet-Market,
/// and a release built there names that repository in its signature. GitHub sends a
/// request for the old name on to the new one, but the name signed into a release is
/// the name it was built under, so without this a copy from before the rename would
/// refuse every release after it.
const WORKFLOWS: [&str; 2] = [
    "https://github.com/OnCrumpet/Crumpet-Store/.github/workflows/release.yml@refs/", // (not shown)
    "https://github.com/OnCrumpet/Crumpet-Market/.github/workflows/release.yml@refs/", // (not shown)
];

/// The service that vouches for which workflow ran: GitHub Actions' own.
const ISSUER: &str = "https://token.actions.githubusercontent.com"; // (not shown)

/// Is `identity` (the signing certificate's) Crumpet Market's release workflow?
fn ours(identity: &str) -> bool {
    WORKFLOWS.iter().filter_map(|workflow| identity.strip_prefix(workflow)).any(|reference| {
        reference == "heads/main" || reference.strip_prefix("tags/v").is_some_and(|version| !version.is_empty())
    })
}

/// Check that the file with this SHA-256 was built by Crumpet Market's release workflow, as
/// `version`, from what GitHub keeps for the repository `owner/repo`. `Ok` only where a
/// statement for it verifies in full and names that workflow and that version.
pub fn check(http: &dyn Http, repository: &str, sha256: Option<&str>, version: &str) -> Result<()> {
    check_built_by(http, repository, sha256, version, ours)
}

/// Does what was signed call the file with this SHA-256 by a name of `version`? The
/// release workflow names each for its version and what it is for:
/// `crumpet-market-v0.10.4-x86_64.AppImage`.
fn is_of_version(statement: &[u8], hex: &str, version: &str) -> bool {
    let statement: serde_json::Value = serde_json::from_slice(statement).unwrap_or_default();
    let version = format!("-v{}-", version.trim().trim_start_matches(['v', 'V'])); // (not shown)
    let files = statement["subject"].as_array().map(Vec::as_slice).unwrap_or_default();
    files
        .iter()
        .filter(|file| file["digest"]["sha256"].as_str().is_some_and(|digest| digest.eq_ignore_ascii_case(hex)))
        .filter_map(|file| file["name"].as_str()?.split_once(&version))
        // (What follows is the processor: `-v0.11.0-` is also in `…-v0.11.0-beta.1-x86_64…`.)
        .any(|(_, rest)| ["x86_64", "aarch64"].iter().any(|processor| rest.starts_with(processor)))
    // (not shown)
}

/// The same, with who may have built it said by `built_by`.
fn check_built_by(
    http: &dyn Http,
    repository: &str,
    sha256: Option<&str>,
    version: &str,
    built_by: fn(&str) -> bool,
) -> Result<()> {
    let refused = |why: &str| {
        Error::Unsupported(format!(
            "This update of Crumpet Market was not installed: it could not be shown to come from Crumpet Market's own release process. {why}"
        ))
    };
    let hex = sha256.ok_or_else(|| refused("GitHub gave no checksum for it."))?;
    let digest = Sha256Hash::from_hex(hex).map_err(|_| refused("Its checksum could not be read."))?;
    let answer = http
        .get(&format!("{}/repos/{repository}/attestations/sha256:{hex}", crumpet_fetch::http::GITHUB_API))
        .map_err(|e| match e {
            Error::NotFound(_) => refused("GitHub has no build record for it."),
            other => other,
        })?;
    let answer: serde_json::Value =
        serde_json::from_str(&answer).map_err(|_| refused("GitHub's answer could not be read."))?;
    let root = TrustedRoot::from_json(SIGSTORE_PRODUCTION_TRUSTED_ROOT)
        .map_err(|_| refused("Sigstore's keys could not be read."))?;
    let policy = VerificationPolicy::any_identity().require_issuer(ISSUER);
    let bundles = answer["attestations"].as_array().map(Vec::as_slice).unwrap_or_default();
    let about_it = |bundle: &Bundle| match &bundle.content {
        SignatureContent::DsseEnvelope(signed) => is_of_version(signed.payload.as_bytes(), hex, version),
        _ => false,
    };
    let holds = bundles.iter().filter_map(|one| Bundle::from_json(&one["bundle"].to_string()).ok()).any(|bundle| {
        verify(Artifact::from_digest(digest), &bundle, &policy, &root).is_ok_and(|verified| {
            verified.tlog_verified()
                && verified.certificate_verified()
                && verified.identity().is_some_and(|identity| built_by(identity.as_str()))
        }) && about_it(&bundle)
    });
    match holds {
        true => Ok(()),
        false => Err(refused("None of its build records holds.")),
    }
}

#[cfg(test)]
mod tests;
