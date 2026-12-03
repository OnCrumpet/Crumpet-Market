# Code signing policy

Bilby's Windows programs (`bilby.exe` and `bilby-cli.exe`) are signed, so that Windows
can tell whose they are.

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by
[SignPath Foundation](https://signpath.org/).

## What is signed

Only what Bilby's own release workflow (`.github/workflows/release.yml`) builds on
GitHub's machines from a tagged version of this repository. Nothing built anywhere
else is signed, and every release also carries GitHub's signed record of where each
file was built (`gh attestation verify`).

## Who does what

- **Committers and reviewers:** the people with write access to this repository, who
  change and review its code. See the repository's contributors.
- **Approvers:** the maintainer, [AndrewGBest](https://github.com/AndrewGBest), who
  starts each release and approves each signing request.

Everyone with write access signs in to GitHub with two-factor authentication.

## Privacy

Bilby sends nothing to its makers. It talks to the stores and sites apps come from,
when the person asks it to, and to nothing else: [PRIVACY.md](../PRIVACY.md) and the
README's [privacy section](../README.md#your-privacy) say what goes where.
