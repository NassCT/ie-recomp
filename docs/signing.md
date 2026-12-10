# Code signing and VirusTotal

Windows warns that the launcher is « potentially dangerous » because it is not signed. Two things
answer that (decision 0008, roadmap 2.7), both in the release workflow
[`.github/workflows/version.yml`](../.github/workflows/version.yml) and both **off until the owner
adds the keys below**: without them a release is published exactly as before.

| What | Where in the workflow | Needs |
| --- | --- | --- |
| Each published file is sent to VirusTotal; a « VirusTotal » section with each file's report link is added at the end of the release notes | job `virustotal`, script [`.github/scripts/virustotal.sh`](../.github/scripts/virustotal.sh) | secret `VIRUSTOTAL_API_KEY` |
| The Windows launcher (`ie2-launcher.exe`, which becomes the `-Portable.exe` and the `IE-Recomp.exe` of the zip) and its installer (`-Setup.exe`) are signed by SignPath Foundation before the release is made from them | job `windows`, steps « The files to sign » to « Put the signed files in place » | variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_POLICY_SLUG`, secret `SIGNPATH_API_TOKEN` |

Secrets and variables are added in the repository on GitHub: **Settings › Secrets and variables ›
Actions**, tab **Secrets** (hidden values) or **Variables** (visible values), **New repository
secret / variable**.

## VirusTotal (5 minutes)

1. Create a free account at <https://www.virustotal.com/gui/join-us> and confirm the e-mail.
2. Open your profile menu (top right) › **API key** and copy the key.
3. In the launcher repository: **Settings › Secrets and variables › Actions › New repository
   secret**, name `VIRUSTOTAL_API_KEY`, value: the key.

That is all: the next release runs the `virustotal` job after the Windows, Linux and macOS jobs.
It downloads the release's files (not the checksums), sends each one (up to 32 MB directly, larger
ones through a one-time upload URL, up to 650 MB), waits up to 20 minutes for the analyses, then
appends or replaces the section that starts with `<!-- virustotal -->` in the release notes. The
step that rewrites release notes from `src/i18n/notes/` keeps that section.

- **Free key limits:** 4 requests a minute, 500 a day (and a monthly quota). The script waits 16
  seconds between two requests (`VT_INTERVAL`) and a minute after a « 429 too many requests »; a
  release with 6 files uses about 10 to 80 requests. The free key is for non-commercial use, which
  this project is.
- **Never blocks a release:** the job runs after the release is published, has
  `continue-on-error`, a 45-minute limit, and the script exits 0 on every VirusTotal error (the
  file is then listed « not checked », still with its report link by SHA-256).
- **By hand, without a key:** `.github/scripts/virustotal.sh --dry-run out.md <files>` writes the
  section with the links only, nothing is sent. With `VIRUSTOTAL_API_KEY` set, the same command
  without `--dry-run` really sends the files.
- A few engines flagging a new unsigned program is common (« false positives »); signing and time
  reduce them. A file can be submitted as a false positive to each engine's vendor from its report.

## SignPath Foundation (free code signing for open source)

SignPath Foundation gives open-source projects a code signing certificate and the SignPath.io
service for free. Their conditions (<https://signpath.org/terms>, read in December 2026):

- OSI-approved licence for all components (MIT here), no proprietary code, no malware or
  unwanted software; the project is maintained and already released in the form to be signed.
- A **« Code signing policy »** on the project home page and on the download / release pages,
  with the line « Free code signing provided by SignPath.io, certificate by SignPath Foundation »,
  the team roles (authors / committers, reviewers, approvers) and a privacy statement. Done: the
  [README's « Code signing policy »](../README.md#code-signing-policy) (summaries in the
  `docs/lang/` READMEs), linked from « Downloads » and from the VirusTotal section of each release.
- Binaries built from source automatically (GitHub Actions, GitHub-hosted runners: SignPath checks
  that every job leading to the signing request ran on them) and **each release approved by hand**
  by an approver in SignPath.
- File metadata: the product name must match the project name and the product version must be
  consistent. Tauri writes `productName` (« Inazuma Eleven Recomp ») and `version` from
  `src-tauri/tauri.conf.json` and `Cargo.toml` into the `.exe`: name the SignPath project the same
  way, or tell them in the application.
- Multi-factor authentication on GitHub and on SignPath for everyone in the team.
- Points to check before applying: the launcher ships the fire and ice backgrounds of
  `src/assets/backgrounds/` (LEVEL-5's characters and logo, not under the MIT licence, see the
  README's « License »), and the game kit is downloaded, not built into the signed files. SignPath
  may ask about the first one: say so in the application, or be ready to remove them from the
  signed build.

### Steps for the owner

1. **Apply** at <https://signpath.org/apply> (the form is filled in on their site; the fields below
   are what it asks for in general, check them there):
   - project name: IE Recomp (Inazuma Eleven Recomp launcher);
   - repository / project URL: <https://github.com/NassCT/ie-recomp>;
   - home page and download page: the same repository and
     <https://github.com/NassCT/ie-recomp/releases>;
   - licence: MIT;
   - short description: an open-source launcher for a PC recompilation of the Nintendo DS game
     Inazuma Eleven; the player provides their own cartridge, the project ships no game data;
   - build system: GitHub Actions on GitHub-hosted runners, workflow `.github/workflows/version.yml`;
   - files to sign: Windows PE files (`.exe`: the launcher and its NSIS installer);
   - code signing policy URL: <https://github.com/NassCT/ie-recomp#code-signing-policy>;
   - maintainer and contact: NassCT, an e-mail address you read.
2. **Wait for their answer.** Once accepted, SignPath creates the organization and the project;
   in SignPath:
   - add the predefined **GitHub.com trusted build system** to the organization and link it to
     the project;
   - the signing policy (usually `release-signing`): add yourself as **approver** (manual
     approval);
   - the **artifact configuration** (the default one of the project): the signing request
     receives a zip of two files, `ie2-launcher.exe` and `Inazuma Eleven Recomp_<version>_x64-setup.exe`.
     For example:

     ```xml
     <?xml version="1.0" encoding="utf-8"?>
     <artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
       <zip-file>
         <pe-file path="ie2-launcher.exe">
           <authenticode-sign/>
         </pe-file>
         <pe-file path="*-setup.exe">
           <authenticode-sign/>
         </pe-file>
       </zip-file>
     </artifact-configuration>
     ```
   - create an **API token** for a CI user (submitter role on the project).
3. **In the GitHub repository** (Settings › Secrets and variables › Actions):
   - secret `SIGNPATH_API_TOKEN`: the API token;
   - variables `SIGNPATH_ORGANIZATION_ID` (the organization ID shown in SignPath),
     `SIGNPATH_PROJECT_SLUG` (the project slug, e.g. `ie-recomp`), `SIGNPATH_POLICY_SLUG` (e.g.
     `release-signing`).
   - Turn on multi-factor authentication on GitHub and SignPath if it is not already.
4. **Next release:** the Windows job stops at « Sign them with SignPath » and waits (up to an hour)
   until you approve the request in SignPath (you get an e-mail); the signed files then go into the
   installer, the portable file, the zip and the checksums. Signing only runs for a release, never on
   other pushes, and the variable `SIGNPATH_ORGANIZATION_ID` alone turns it on: delete it to turn
   signing off again.

### Limits of this first version

- The NSIS installer is signed, and the program it installs is the same `ie2-launcher.exe` as the
  portable file, but the copy **inside** the installer is the one built before signing (Tauri packs
  it before the signing step). Signing it too needs Tauri's `bundle.windows.signCommand` or a
  second signing round before the installer is built; to do once SignPath is set up.
- The SignPath action is pinned to the commit of its release v3.2
  (`a2c5b60d9c75f073142b653c354b632eedce097b`); update the SHA by hand for a newer release.
- Untested until SignPath accepts the project: the request, its artifact configuration and the file
  names of the signed zip.
