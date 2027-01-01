use serde::Serialize;
use windows::core::HSTRING;
use windows::Management::Deployment::PackageManager;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StoreApp {
    pub name: String,
    pub package_name: String,
    pub full_name: String,
    pub publisher: String,
    pub version: String,
    pub protected: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BloatwareEntry {
    pub package_name: String,
    pub display_name: String,
    pub description: String,
    pub category: String,
    pub installed: bool,
    pub full_name: Option<String>,
}

pub struct CatalogItem {
    pub package_name: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
}

// Curated allowlist only. Never includes Start, Search, Photos, Store, Defender, runtime/framework
// packages or other OS-critical components. Removal is per-user and reinstallable from the Store.
pub const BLOATWARE: [CatalogItem; 16] = [
    CatalogItem { package_name: "Microsoft.3DBuilder", display_name: "3D Viewer", description: "Legacy 3D model viewer, rarely used on low-end PCs.", category: "Media" },
    CatalogItem { package_name: "Microsoft.BingWeather", display_name: "Weather", description: "MSN Weather app; web weather works without it.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.BingNews", display_name: "News", description: "MSN News feed app.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.MicrosoftSolitaireCollection", display_name: "Solitaire Collection", description: "Preinstalled card games with ads.", category: "Games" },
    CatalogItem { package_name: "Microsoft.GetHelp", display_name: "Get Help", description: "Support app; updates and websites work without it.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.Getstarted", display_name: "Tips", description: "Introductory Tips app.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.WindowsFeedbackHub", display_name: "Feedback Hub", description: "Optional feedback reporting app.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.MixedReality.Portal", display_name: "Mixed Reality Portal", description: "VR/AR headset portal, unused on most PCs.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.SkypeApp", display_name: "Skype", description: "Legacy preinstalled Skype app; can be reinstalled from Store.", category: "Communication" },
    CatalogItem { package_name: "Microsoft.People", display_name: "People", description: "Contacts app; contacts still available in other apps.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.WindowsMaps", display_name: "Maps", description: "Offline-capable maps app, unused on desktop PCs.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.MicrosoftOfficeHub", display_name: "Microsoft 365 Hub", description: "Promotional Office hub app; not required for Office.", category: "Inbox apps" },
    CatalogItem { package_name: "Microsoft.ZuneMusic", display_name: "Media Player (legacy)", description: "Legacy Groove/Zune music app.", category: "Media" },
    CatalogItem { package_name: "Microsoft.ZuneVideo", display_name: "Movies & TV", description: "Preinstalled video store app.", category: "Media" },
    CatalogItem { package_name: "Clipchamp.Clipchamp", display_name: "Clipchamp", description: "Preinstalled web video editor; can be reinstalled.", category: "Media" },
    CatalogItem { package_name: "Microsoft.YourPhone", display_name: "Phone Link", description: "Phone Link app, optional if you do not connect a phone.", category: "Communication" },
];

fn init_com() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    // Required for WinRT activation on worker threads; safe if already initialized.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn read_package(package: &windows::ApplicationModel::Package) -> Option<StoreApp> {
    let is_framework = package.IsFramework().unwrap_or(false);
    if is_framework {
        return None;
    }
    if package.IsResourcePackage().unwrap_or(false) {
        return None;
    }
    let id = package.Id().ok()?;
    let package_name = id.Name().ok()?.to_string();
    let full_name = id.FullName().ok()?.to_string();
    let version = id
        .Version()
        .map(|v| format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision))
        .unwrap_or_default();
    let name = package.DisplayName().map(|s| s.to_string()).unwrap_or_default();
    let publisher = package
        .PublisherDisplayName()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let protected = is_protected_package_name(&package_name);
    Some(StoreApp {
        name: if name.is_empty() { package_name.clone() } else { name },
        package_name,
        full_name,
        publisher,
        version,
        protected,
    })
}

/// Package names that are part of the Windows shell/runtime/OEM update stack.
/// They stay listed but are never removable from Revive PC Cleaner.
pub fn is_protected_package_name(package_name: &str) -> bool {
    let lower = package_name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "microsoft.windows.shellexperiencehost"
            | "microsoft.windows.startmenuexperiencehost"
            | "microsoft.windows.search"
            | "microsoft.windows.cortana"
            | "microsoft.windowsstore"
            | "microsoft.storepurchaseapp"
            | "microsoft.desktopappinstaller"
            | "microsoft.windows.sechealthui"
            | "microsoft.windowsdefender"
            | "microsoft.windowsappruntime"
            | "microsoft.lockapp"
            | "microsoft.accountscontrol"
            | "microsoft.aad.brokerplugin"
            | "microsoft.credentialdialoghost"
            | "microsoft.ecapp"
            | "microsoft.ppiprojection"
            | "microsoft.ui.xaml"
            | "microsoft.winget.source"
            | "microsoft.services.store.engagement"
            | "microsoft.windows.cbs"
            | "windows.immersivecontrolpanel"
            | "microsoft.windows.camera"
            | "microsoft.windows.photos"
            | "microsoft.windows.terminal"
    ) || lower.starts_with("microsoft.vclibs")
        || lower.starts_with("microsoft.net.native")
        || lower.starts_with("microsoft.ui.xaml")
        || lower.starts_with("microsoft.services.store")
        || lower.starts_with("microsoft.windowsappruntime")
        || lower.starts_with("microsoft.winget")
        || lower.contains("appruntime")
        || lower.contains(".framework")
}

fn packages_for_current_user(
    pm: &PackageManager,
) -> Result<Vec<windows::ApplicationModel::Package>, String> {
    // An empty user security id asks PackageManager for the current user's
    // registered packages (matching Windows Settings / Get-AppxPackage).
    let iterable = pm
        .FindPackagesByUserSecurityId(&HSTRING::from(""))
        .or_else(|_| pm.FindPackages())
        .map_err(|e| format!("Could not enumerate installed packages: {e}"))?;
    let iter = iterable
        .First()
        .map_err(|e| format!("Could not enumerate installed packages: {e}"))?;
    let mut out = Vec::new();
    loop {
        if !matches!(iter.HasCurrent(), Ok(true)) {
            break;
        }
        if let Ok(pkg) = iter.Current() {
            out.push(pkg);
        }
        if !matches!(iter.MoveNext(), Ok(true)) {
            break;
        }
    }
    Ok(out)
}

pub fn list_store_apps() -> Vec<StoreApp> {
    init_com();
    let Ok(pm) = PackageManager::new() else {
        return Vec::new();
    };
    let Ok(packages) = packages_for_current_user(&pm) else {
        return Vec::new();
    };
    let mut out: Vec<StoreApp> = packages.iter().filter_map(read_package).collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn list_bloatware() -> Vec<BloatwareEntry> {
    let installed = list_store_apps();
    BLOATWARE
        .iter()
        .map(|item| {
            let matched = installed
                .iter()
                .find(|a| a.package_name.eq_ignore_ascii_case(item.package_name));
            BloatwareEntry {
                package_name: item.package_name.to_string(),
                display_name: item.display_name.to_string(),
                description: item.description.to_string(),
                category: item.category.to_string(),
                installed: matched.is_some(),
                full_name: matched.map(|m| m.full_name.clone()),
            }
        })
        .collect()
}

fn remove_full_names(
    pm: &PackageManager,
    display_name: &str,
    full_names: &[String],
) -> Result<(), String> {
    if full_names.is_empty() {
        return Err(format!("{display_name} is not installed for this user"));
    }
    for full_name in full_names {
        let operation = pm
            .RemovePackageAsync(&HSTRING::from(full_name.as_str()))
            .map_err(|e| format!("Could not start removal of {display_name}: {e}"))?;
        operation.get().map_err(|e| {
            format!(
                "Windows could not remove {display_name}: {e}. If Windows requires elevation, restart Revive PC Cleaner as administrator and try again."
            )
        })?;
    }
    Ok(())
}

fn verify_removed(pm: &PackageManager, full_names: &[String], display_name: &str) -> Result<(), String> {
    let remaining = packages_for_current_user(pm)?;
    let still_present: Vec<String> = remaining
        .iter()
        .filter_map(|pkg| pkg.Id().ok())
        .filter_map(|id| id.FullName().ok().map(|s| s.to_string()))
        .filter(|name| full_names.iter().any(|target| target.eq_ignore_ascii_case(name)))
        .collect();
    if still_present.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{display_name} is still registered for this user after removal. Windows may need administrator rights or a sign-out to complete the removal."
        ))
    }
}

/// Removes a package only if its package name is in the curated allowlist above.
pub fn remove_bloatware(package_name: &str) -> Result<String, String> {
    init_com();
    if package_name.is_empty() || package_name.len() > 200 {
        return Err("Invalid package name".into());
    }
    let Some(catalog) = BLOATWARE
        .iter()
        .find(|entry| entry.package_name.eq_ignore_ascii_case(package_name))
    else {
        return Err("This package is not in the curated bloatware allowlist".into());
    };
    let pm = PackageManager::new().map_err(|e| format!("Could not initialise Windows package manager: {e}"))?;
    let packages = packages_for_current_user(&pm)?;
    let mut full_names: Vec<String> = Vec::new();
    for pkg in packages {
        if pkg.IsFramework().unwrap_or(false) || pkg.IsResourcePackage().unwrap_or(false) {
            continue;
        }
        if let Ok(id) = pkg.Id() {
            if let Ok(name) = id.Name() {
                if name.to_string().eq_ignore_ascii_case(catalog.package_name) {
                    if let Ok(full) = id.FullName() {
                        let full = full.to_string();
                        if !full_names.iter().any(|f| f.eq_ignore_ascii_case(&full)) {
                            full_names.push(full);
                        }
                    }
                }
            }
        }
    }
    remove_full_names(&pm, catalog.display_name, &full_names)?;
    verify_removed(&pm, &full_names, catalog.display_name)?;
    Ok(catalog.display_name.to_string())
}

/// Removes a non-protected Store/MSIX package for the current user.
pub fn remove_store_app(full_name: &str) -> Result<String, String> {
    init_com();
    if full_name.is_empty() || full_name.len() > 300 {
        return Err("Invalid package full name".into());
    }
    let pm = PackageManager::new().map_err(|e| format!("Could not initialise Windows package manager: {e}"))?;
    let packages = packages_for_current_user(&pm)?;
    let mut target: Option<(String, String)> = None;
    for pkg in &packages {
        if pkg.IsFramework().unwrap_or(false) || pkg.IsResourcePackage().unwrap_or(false) {
            continue;
        }
        let Ok(id) = pkg.Id() else { continue };
        let Ok(id_full) = id.FullName() else { continue };
        if !id_full.to_string().eq_ignore_ascii_case(full_name) {
            continue;
        }
        let package_name = id.Name().map(|s| s.to_string()).unwrap_or_default();
        if package_name.is_empty() || is_protected_package_name(&package_name) {
            return Err("This package is protected because Windows or the built-in Store/update stack needs it.".into());
        }
        let display = pkg
            .DisplayName()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let display = if display.trim().is_empty() { package_name } else { display };
        target = Some((id_full.to_string(), display));
        break;
    }
    let Some((target_full, display)) = target else {
        return Err("That Store package is no longer installed for this user".into());
    };
    // Remove any duplicate full-name variants for the same app.
    let mut full_names = vec![target_full];
    if let Some(id_name_target) = full_name.split('_').next() {
        for pkg in &packages {
            let Ok(id) = pkg.Id() else { continue };
            let Ok(name) = id.Name() else { continue };
            if !name.to_string().eq_ignore_ascii_case(id_name_target) {
                continue;
            }
            if pkg.IsFramework().unwrap_or(false) || pkg.IsResourcePackage().unwrap_or(false) {
                continue;
            }
            if let Ok(full) = id.FullName() {
                let full = full.to_string();
                if !full_names.iter().any(|f| f.eq_ignore_ascii_case(&full)) {
                    full_names.push(full);
                }
            }
        }
    }
    remove_full_names(&pm, &display, &full_names)?;
    verify_removed(&pm, &full_names, &display)?;
    Ok(display)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloatware_catalog_is_curated_and_unique() {
        let mut names: Vec<String> = BLOATWARE
            .iter()
            .map(|i| i.package_name.to_lowercase())
            .collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), BLOATWARE.len());
        for forbidden in [
            "microsoft.windows.start",
            "microsoft.windows.search",
            "microsoft.windows.photos",
            "microsoft.windowsstore",
            "microsoft.windowsdefender",
        ] {
            assert!(BLOATWARE
                .iter()
                .all(|i| i.package_name.to_lowercase() != forbidden));
        }
    }

    #[test]
    fn rejects_packages_outside_allowlist() {
        assert!(remove_bloatware("Microsoft.Windows.ShellExperienceHost").is_err());
        assert!(remove_bloatware("").is_err());
    }

    #[test]
    fn lists_installed_store_packages_for_current_user() {
        let apps = list_store_apps();
        assert!(
            !apps.is_empty(),
            "current user should have at least one registered Store/MSIX package"
        );
        assert!(apps.iter().any(|a| !a.name.is_empty()));
    }

    #[test]
    fn protected_system_packages_are_not_removable() {
        for name in [
            "Microsoft.Windows.ShellExperienceHost",
            "Microsoft.Windows.StartMenuExperienceHost",
            "Microsoft.Windows.Search",
            "Microsoft.WindowsStore",
            "Microsoft.DesktopAppInstaller",
            "Microsoft.WindowsAppRuntime.1.5",
            "Microsoft.VCLibs.140.00",
            "Microsoft.UI.Xaml.2.8",
        ] {
            assert!(is_protected_package_name(name), "{name} should be protected");
        }
        for name in ["Microsoft.BingWeather", "SpotifyAB.SpotifyMusic", "Microsoft.WindowsMaps"] {
            assert!(!is_protected_package_name(name), "{name} should be removable");
        }
    }
}
