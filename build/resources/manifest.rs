//! The application manifest: what the program tells Windows about itself
//! before any of its code runs.

/// One identifier stands for both Windows 10 and Windows 11.
pub const WINDOWS_10_AND_11: &str = "{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}";

/// The manifest for version `version` of the app.
///
/// - Common controls version 6, so dialogs and menus get the current look.
/// - Per monitor DPI awareness, version 2, so the panel is sharp on every
///   display and Windows never scales it. `dpiAware` says the same to
///   versions of Windows 10 that do not know `dpiAwareness` yet.
/// - UTF-8 as the code page, for the few calls that take text as bytes.
/// - Runs as the user who starts it. It never asks for more rights.
pub fn text(name: &str, version: [u16; 4]) -> String {
    let [major, minor, patch, build] = version;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="{name}" version="{major}.{minor}.{patch}.{build}"/>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{WINDOWS_10_AND_11}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_names_the_app_and_its_version() {
        let text = text("Notch", [1, 2, 3, 0]);
        assert!(text.contains(r#"name="Notch" version="1.2.3.0""#));
    }

    #[test]
    fn every_tag_that_opens_also_closes() {
        let text = text("Notch", [0, 1, 0, 0]);
        for tag in [
            "assembly",
            "dependency",
            "dependentAssembly",
            "compatibility",
            "application",
            "windowsSettings",
            "dpiAware",
            "dpiAwareness",
            "activeCodePage",
            "trustInfo",
            "security",
            "requestedPrivileges",
        ] {
            let opened = text.matches(&format!("<{tag}>")).count()
                + text.matches(&format!("<{tag} ")).count();
            let closed = text.matches(&format!("</{tag}>")).count();
            assert_eq!(opened, closed, "{tag}");
            assert!(opened > 0, "{tag}");
        }
    }
}
