# Code signing policy

**Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).**

This policy describes who builds, reviews and approves the signed binaries of **orangeWallpaper**, and
what is guaranteed by a valid signature on our releases.

## Scope

Only release artifacts built by our GitHub Actions workflow from this repository are signed:

| Artifact | Path in repo | Signed |
|---|---|---|
| `orangeWallpaper.exe` (portable) | `dist/orangeWallpaper/orangeWallpaper.exe` | Authenticode, SHA-256 + timestamp |
| `orangeWallpaper-<version>-setup.exe` (installer) | `dist/release/...` | Authenticode, SHA-256 + timestamp |
| `orangeWallpaper-<version>-portable.zip` | `dist/release/...` | contains the signed `orangeWallpaper.exe` |

`mpv/mpv.exe` and the DLLs under `mpv/` are unmodified upstream binaries from the [mpv](https://mpv.io/)
and FFmpeg projects. They are redistributed inside our packages and are **not** signed with our certificate.

## Team roles

This is a single-maintainer project. All three roles are held by the repository owner:

- **Authors / committers**: repository owner — every change to this repository is written or merged by the owner.
- **Reviewers**: repository owner — pull requests from outside contributors are reviewed by the owner before merging.
- **Approvers**: repository owner — every signing request is approved manually by the owner in SignPath.io.

All accounts involved use multi-factor authentication.

## What a signature guarantees

- The binary was produced by the automated build in `.github/workflows/release.yml` from the tagged
  commit of this repository — it is not a hand-made or re-packed file.
- The build is reproducible from source: `cargo build --release` + `build.ps1` + `tools/build-release.ps1`,
  with no third-party crates.
- Every release binary carries the same `VERSIONINFO` product name (`orangeWallpaper`) and the version
  matching its release tag.

## Privacy

This program will not transfer any information to other networked systems unless specifically requested
by the user or the person installing or operating it. It has no telemetry, no analytics and no update
check; the binary contains no network API imports.

## Reporting a problem

If you believe a file signed with a *SignPath Foundation* certificate violates the above, report it to
[support@signpath.io](mailto:support@signpath.io) and open an issue in this repository.
