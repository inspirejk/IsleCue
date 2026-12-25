# Release process

1. Keep the source repository separate from the distributable folder. Commit the Rust source, Cargo.lock, assets, documentation, notices and license text. Do not commit user settings, notes, diagnostics, signing credentials or built executables. Runtime assets belong in verified release bundles, not Git history. The public Windows ZIP downloads the optional model files directly from pinned upstream sources using Install-TranslationModels.cmd.
2. Run `rustfmt --check --edition 2021 --config skip_children=true src/*.rs build.rs` on first-party Rust files, `cargo test --locked` and `cargo audit`. Build on Windows from the locked dependencies. The included CI runs read-only checks and builds; it does not publish or sign.
3. Verify all runtime files against their known hashes. Use the original signed vendor binaries unchanged. Test on a clean Windows 11 system with Defender and Smart App Control enabled: launch, docking, translation both ways, media, connected peripherals, game FPS, notification permission and autostart. Test the archive downloaded from the actual release page.
4. The current releases are unsigned. If a trusted signature is added to a future release, obtain an Authenticode code-signing certificate or eligible managed signing service issued to the real publisher. Do not use a fake publisher name or install a self-signed root for end users. In a Windows SDK developer prompt, sign only the IsleCue executable using the certificate in the secure provider/store, including a trusted RFC 3161 timestamp:

   ```powershell
   signtool sign /fd SHA256 /td SHA256 /tr <your-provider-rfc3161-url> /sha1 <your-certificate-thumbprint> IsleCue.exe
   signtool verify /pa /all /v IsleCue.exe
   ```

   Do not modify signed third-party files; check them with `signtool verify /pa /all /v` or `Get-AuthenticodeSignature`. Verify all signatures and revocation with current Windows trust information. Recompute SHA256SUMS **after** signing. A hash alone is not a publisher signature.
5. Scan the final release locally with current Microsoft Defender security intelligence; `scripts/verify-release.ps1 -Directory <release> -Scan` performs checks without changing protection settings. A trusted signature and a clean scan cannot guarantee future SmartScreen/Smart App Control results. If incorrectly blocked, submit the final file for review at [Microsoft Security Intelligence](https://www.microsoft.com/en-us/wdsi/filesubmission) after the owner authorizes that upload.
6. Publish the corresponding source matching the binary and its required license/attribution notices, including the GPL-based BatteryHub modifications. Before distributing model assets, confirm their applicable upstream and conversion licenses, and include the model-specific license texts. Disclose unsigned status and the scope of testing; never claim a Defender result that has not actually been run.
