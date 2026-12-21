# DadoPass Companion for Chromium (preview)

This is an experimental, unpacked Manifest V3 extension for Chrome / Edge /
Chromium 106 or newer. It is not in the Chrome Web Store. Autofill works with
DadoPass desktop 0.4.0 or newer; form saving requires DadoPass 0.4.2 or newer
and a build that enables **Review login on this page**. Use fictitious credentials until it has been independently
reviewed and tested on real browsers.

## Installation and pairing

1. Download the matching Chromium ZIP from the DadoPass preview release, and
   extract it. Or obtain this folder from the repository at the corresponding
   release tag.
2. Open the browser's extension management page, enable Developer mode and
   choose **Load unpacked**. Select the extracted folder containing manifest.json.
3. Click **Copy ID** in the extension. In DadoPass 0.6.0 open **Browser**,
   paste the ID and choose **Generate and copy code**. Paste the temporary code
   into the popup and click **Connect**. If the clipboard expires, copy it again.
4. On an HTTPS site, choose **Enable prompts on this site** and accept the
   browser permission for that host. Submit a login or sign-up form and check
   the exact origin in the confirmation. Cancel skips saving without cancelling
   your submission. The prompt runs before the website accepts the credentials.
   A badge indicates success (OK) or an error (!). Hover for details.
5. You can also review a login manually in the popup without enabling prompts.
   Check the address and username, then confirm within 30 seconds. To fill a
   login click its entry. Existing logins are never overwritten.
6. Disable prompts from the popup on the same host, or remove site access
   from the browser. Refresh open tabs after changing browser permissions.

Pairing is revoked at vault lock, profile switch, password change, disconnect,
app exit or after four hours. The popup's token is held in browser session
storage, not persistent local storage. Focus-loss locking is incompatible with
autofill; inactivity locking remains enabled. Disconnect or lock whenever
finished.

## Security and scope

The native bridge is disabled until explicitly enabled. It binds a random
port on 127.0.0.1 only, requires a fresh 256-bit bearer secret and the bound
extension ID, verifies Host and any browser Origin, accepts small JSON POSTs
and sends no-store responses. It provides only HTTPS-origin-matched login
metadata and credentials for the selected entry while the vault is unlocked.
An explicitly confirmed save adds only a new login to that same unlocked vault
using its existing encrypted persistence. Nothing is retained in browser storage
except the ephemeral pairing secret in session storage. During review, credentials
are kept only in the popup's memory until confirmation, cancellation or timeout.
It never exports the vault, unlocks it, lists unrelated domains, or exposes TOTP
seeds, attachments or notes. No remote server, telemetry, content scripts on
every site, or automatic form submission.

Manual actions use activeTab and check the origin and document again at
confirmation. Optional top-frame prompts run only on authorized HTTPS hosts.
The isolated script checks form structure before showing a confirmation on a
user-initiated submit. It reads values only after approval. No keystroke logging,
automatic submission or background synchronization of passwords. Same-origin
POST forms with one password, or two matching new-password fields, are supported.
Password changes, ambiguous fields, GET, cross-origin submissions, child frames
and scripted logins without a submit event may require manual entry.
A website can read credentials entered into its own form; check the origin
before filling. Pair only the extension you have reviewed and installed from
this repository. Do not treat loopback HTTP as protection from malware or a
compromised OS/browser. The extension cannot provide website passkeys.
