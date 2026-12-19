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
3. Open the DadoPass extension popup and copy its extension ID. In the unlocked
   desktop app choose Settings → Browser autofill. Paste the ID and start
   pairing. Copy the pairing code and paste it into the extension. DadoPass
   automatically clears a copied code when its clipboard lease expires.
4. Visit an HTTPS login page, open the popup and click a matching entry. Check
   what was filled before submitting the form yourself.
5. To save an unsaved login, enter it on that page, then click **Review login on
   this page** in the popup. Review the exact site and username and confirm **Save
   to DadoPass** within 30 seconds. The password stays masked and existing logins
   are not overwritten. If you need to update an existing login, edit it in the
   desktop app. The extension does not capture credentials when you submit a form.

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

The extension uses activeTab and runs a one-shot script in the top frame only
after the user clicks a login or explicitly starts a save. Saving and filling are
bound to the actual tab and Chrome document ID. A change to the credentials
between review and saving cancels the operation. The extension rejects ambiguous
fields, new-password fields, missing forms, cross-origin actions, unsafe submit
button overrides and GET forms. Some complex,
iframe-based and single-page sign-in flows may require manual copying.
A website can read credentials entered into its own form; check the origin
before filling. Pair only the extension you have reviewed and installed from
this repository. Do not treat loopback HTTP as protection from malware or a
compromised OS/browser. The extension cannot provide website passkeys.
