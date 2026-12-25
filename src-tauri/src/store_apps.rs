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
    Some(StoreApp {
        name: if name.is_empty() { package_name.clone() } else { name },
        package_name,
        full_name,
        publisher,
        version,
    })
}

pub fn list_store_apps() -> Vec<StoreApp> {
    init_com();
    let mut out = Vec::new();
    let Ok(pm) = PackageManager::new() else {
        return out;
    };
    let Ok(packages) = pm.FindPackages() else {
        return out;
    };
    let Ok(iter) = packages.First() else {
        return out;
    };
    loop {
        if !matches!(iter.HasCurrent(), Ok(true)) {
            break;
        }
        if let Ok(pkg) = iter.Current() {
            if let Some(app) = read_package(&pkg) {
                out.push(app);
            }
        }
        if !matches!(iter.MoveNext(), Ok(true)) {
            break;
        }
    }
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
    let packages = pm
        .FindPackages()
        .map_err(|e| format!("Could not enumerate installed packages: {e}"))?;
    let iter = packages
        .First()
        .map_err(|e| format!("Could not enumerate installed packages: {e}"))?;
    let mut full_name: Option<String> = None;
    loop {
        if !matches!(iter.HasCurrent(), Ok(true)) {
            break;
        }
        if let Ok(pkg) = iter.Current() {
            if let Ok(id) = pkg.Id() {
                if let Ok(name) = id.Name() {
                    if name.to_string().eq_ignore_ascii_case(catalog.package_name) {
                        if let Ok(full) = id.FullName() {
                            full_name = Some(full.to_string());
                            break;
                        }
                    }
                }
            }
        }
        if !matches!(iter.MoveNext(), Ok(true)) {
            break;
        }
    }
    let Some(full_name) = full_name else {
        return Err(format!("{} is not installed for this user", catalog.display_name));
    };
    let operation = pm
        .RemovePackageAsync(&HSTRING::from(full_name))
        .map_err(|e| format!("Could not start removal: {e}"))?;
    operation
        .get()
        .map_err(|e| format!("Windows could not remove {}: {e}", catalog.display_name))?;
    Ok(catalog.display_name.to_string())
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
}
