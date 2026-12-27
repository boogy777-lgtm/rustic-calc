# Security

Report vulnerabilities privately through GitHub's repository security advisory
facility when enabled. Do not post secrets or working exploit payloads in a
public issue. For ordinary bugs use the issue tracker.

Only the latest published Windows x64 release is maintained. Linux/macOS builds
and native x86/ARM64 artifacts are not currently released or supported.

The app has no telemetry or downloaded calculation resources. The explicitly
invoked Help-menu updater checks only this repository's stable GitHub Releases,
validates the matched asset against the release SHA-256 manifest, and requires
user confirmation before download and launch. It preserves the internet-origin
mark on the verified executable (fails closed if the file system cannot store it)
and uses the normal Windows open operation. It does not silently install,
modify the current executable, disable Windows security checks or run at startup.
Official release artifacts are currently unsigned; SHA-256 checks consistency
with the published manifest, not independently signed publisher identity.
Unsigned does not mean SmartScreen/reputation warnings can be ignored.

Optional CMD integration writes only a reversible current-user AutoRun hook and
user-local files. It must never replace System32 files or change HKLM/persistent
PATH. Registry changes are opt-in; tests must use isolated keys.
