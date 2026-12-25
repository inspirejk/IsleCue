# Security

IsleCue 0.1.0 is the first distribution version. It is unsigned and has not been independently audited or certified for Windows.

## Security boundaries

- The executable requests elevation. Do not enable elevated autostart from Downloads, a network share, Temp, or another location an unprivileged process can modify. Use an administrator-controlled directory and verify ACLs. Existing autostart entries from earlier development builds should be disabled and re-created only after moving to a protected directory. Existing tasks are not automatically modified.
- System utilities use the Windows system directory; curl does not read user configuration files. Dynamic DLL lookup excludes the current working directory and PATH after application initialization. This does not protect the initially loaded DLLs or files in a writable application directory.
- The bundled PresentMon executable is checked before launch and trace cleanup, and the two ONNX Runtime DLLs before initializing inference. Packaged model files are checked against a pinned catalog before the first load in a process. These checks detect unexpected content, not publisher identity or a local file replacement race. Do not load models from untrusted sources. A complete trust chain and revocation check must also be verified on Windows.
- The app does not modify antivirus settings, install exclusions, bypass Smart App Control, install kernel drivers, or disable UAC.
- The Windows release benefits from runtime testing of the FPS, HID/BLE devices, auto-start, translation, UI and media paths. The Rust dependency audit covers the lockfile, not native Windows DLLs or every possible runtime issue.

## Vulnerability reporting

Enable private vulnerability reporting in the GitHub repository's Security settings before publication. Use that private channel for suspected vulnerabilities rather than posting proof-of-concept exploits publicly. Include the version, symptom and reproduction steps; do not include tokens, private messages, serial numbers or unnecessary personal files.

## References

- [Microsoft code signing for Smart App Control](https://learn.microsoft.com/en-us/windows/apps/develop/smart-app-control/code-signing-for-smart-app-control)
- [Microsoft file analysis / false positive submission](https://www.microsoft.com/en-us/wdsi/filesubmission)
- [RustSec Advisory Database](https://github.com/RustSec/advisory-db)
- [ONNX Runtime security policy](https://github.com/microsoft/onnxruntime/security)
- [PresentMon security policy](https://github.com/GameTechDev/PresentMon/security)
