# Microsoft Store / MSIX

The Windows build publishes a separate GitHub Actions artifact called `Store-MSIX-DadoPass-native-x64`. It includes an **unsigned** MSIX, manifest and SHA-256 checksum. The native portable ZIP is separate; legacy MSI remains available through the manual Tauri workflow. MSIX is the recommended Store path; Microsoft signs approved Store packages without a separately purchased code signing certificate.

## Configure the app's production identity

Reserve DadoPass in Microsoft Partner Center. In its Product identity page copy the exact values into the repository's Settings → Secrets and variables → Actions → Variables:

- `STORE_PACKAGE_NAME` — Package/Identity/Name
- `STORE_PUBLISHER` — Package/Identity/Publisher (including the full CN=... distinguished name)
- `STORE_PUBLISHER_DISPLAY_NAME` — Properties/PublisherDisplayName
- optional `STORE_PACKAGE_VERSION` — four numeric fields, first nonzero and last zero; monotonically increase this value

Run the Build workflow on main. Without those three identity variables the package filename contains TEST-IDENTITY and cannot be submitted to Partner Center. The default MSIX version increments the app's major version by one (e.g. 0.6.2 becomes 1.6.2.0) because Store versions cannot start at zero. Override if you have an existing published version. Check the exact identity/version in AppxManifest.xml.

## Test and submit

Packages use x64 Windows 11 (build 22000 or newer) without the system WebView2 runtime. The legacy MSI is available through the manual legacy workflow. The MSIX contains the actual native desktop application, not an installer stub. Full trust is required for the local desktop features. The packaged app delegates updates to the Store. Verify actual tray, keyboard shortcut, local files, browser pairing and credentials before submission; packaged and unpackaged app data paths may differ. Back up user data before testing migration. The package script checks MakeAppx pack/unpack, manifest identity and executable hash; it does not certify or sign the package.

For local testing only, create a test code-signing certificate whose subject exactly matches the package publisher on a disposable Windows VM, sign a copy using SignTool /fd SHA256 and trust that test certificate on that VM. Do not distribute that self-signed package to users. For public MSIX distribution outside the Store a trusted signature is required. Submit the production unsigned MSIX through Partner Center and complete the certification and privacy disclosures, including voluntary support and network connections.

Official docs: https://learn.microsoft.com/windows/apps/publish/store-readiness-checklist and https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options
