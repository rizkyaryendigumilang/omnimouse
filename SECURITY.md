# Security Policy

## Supported Versions

Only the latest release on `main` receives security updates and patches.

## Scope & Threat Model

OmniMouse Studio operates with two security-sensitive mechanisms:

1. **Local Network KVM (TCP `15100` / UDP `15101`):**
   - When **3-Device Screen Switcher (KVM)** is enabled, OmniMouse binds TCP port `15100` (or Target 1's configured port) on `0.0.0.0` to receive pointer/click/scroll frames from paired PCs, and UDP `15101` for LAN/Bluetooth PAN peer discovery.
   - **Access Control:** Incoming KVM connections are restricted via either a shared **KVM Pairing Key** or the Target IP allow-list in `OmniMouse.json`. Keep your Windows network profile set to **Private** (never exposed on untrusted public networks without a pairing key).
2. **Windows Input Hook (`WH_MOUSE_LL`):**
   - Runs purely in user mode via `SetWindowsHookExW` and `SendInput` (no kernel driver, no global keyboard hook `WH_KEYBOARD_LL`).
   - Elevated (Administrator) windows are isolated by Windows UIPI unless the user explicitly runs `OmniMouse.exe` as Administrator.

## Reporting a Vulnerability

Please report security issues privately via GitHub Security Advisories or open a confidential report by contacting the maintainer directly instead of posting exploits in public issues.
