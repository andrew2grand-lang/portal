# "Send with Ithmo" in Windows 11's short right-click menu

Mission 08 §7.4: investigate and record; don't build it now.

## Where it is today

Ithmo's installer registers a classic shell verb (`HKCU\Software\Classes\*\shell\Ithmo`
and `…\Directory\shell\Ithmo`, decision 399). Windows 10 shows it in the right-click
menu. Windows 11 shows it only under **Show more options** (or Shift+F10),
because the short menu lists only:

- the system's own commands, and
- commands from apps that have a **package identity** and implement the
  **`IExplorerCommand`** COM interface, declared in their package manifest
  (`desktop4:FileExplorerContextMenus`, with `desktop5:ItemType` per file type
  and a `com:` class registration).

A registry verb can't get there, whatever it does.

## What it takes

1. **A package identity**, one of:
   - **Full MSIX packaging** of the app. Tauri builds NSIS and MSI, not MSIX, so
     this means a second packaging step (`makeappx`, or the MSIX Packaging Tool)
     and a different update path (the Tauri updater installs NSIS packages).
   - **A sparse package** ("packaging with external location", Windows 10 2004
     and later): a tiny MSIX that holds only the manifest, registered by our
     NSIS installer with `PackageManager.AddPackageByUriAsync(…, ExternalLocationUri = the install folder)`.
     The app's own files and its updater stay as they are; `Ithmo.exe` gets an
     application manifest naming the package (`<msix packageName=… publisher=…>`).
     **This is the one that fits Ithmo.**
2. **An `IExplorerCommand` handler:** a small COM DLL (Rust with the `windows`
   crate's `#[implement(IExplorerCommand)]`, about 150 lines) that gives the
   title "Send with Ithmo", the icon, and on Invoke starts `Ithmo.exe` with the
   selected paths (the same `--send` hand-over the classic verb uses, decision 399). The
   sparse manifest registers it for `*` and `Directory`.
3. **Signing.** Windows installs an MSIX, sparse or not, only if it is signed
   by a certificate the computer trusts, and the publisher in the manifest must
   match the certificate's subject exactly. In practice that means the Windows
   code-signing certificate from `docs/SIGNING.md` (for example Azure Trusted
   Signing, a monthly cost) or an EV/OV certificate. A self-signed certificate
   works only on a computer where it was added to the trusted store by hand:
   fine for a test on the owner's PC, not for anyone else.
4. **Uninstall:** the NSIS uninstaller removes the sparse package
   (`PackageManager.RemovePackageAsync`), and the classic verb stays as the
   fallback for Windows 10.

## Effort and order

About **two days** once a signing certificate exists: one for the handler DLL
and the manifests, one for the installer steps and testing install, update and
uninstall on Windows 10 and 11. Without the certificate it can be built and
tried only with a self-signed test certificate.

So it belongs **after Windows code signing** (which also removes "Windows
protected your PC" at install). Until then, "Send with Ithmo" stays under
Show more options, as Help says.

## Sources

Microsoft Learn: "Integrate packaged desktop apps with File Explorer"
(context-menu handlers and `IExplorerCommand`); "Grant package identity by
packaging with external location"; the `IExplorerCommand` interface reference;
"Sign an app package using SignTool" (publisher must match the certificate).
