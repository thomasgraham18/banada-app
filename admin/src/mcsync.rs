//! Does the Minecraft pack suit the server: the same Minecraft version and the
//! same mod loader?

use banada_core::minecraft::MinecraftInfo;

use crate::mcserver::ServerInfo;

/// Minecraft and loader differences between the pack and the server.
pub fn version_mismatches(pack: &MinecraftInfo, server: &ServerInfo) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(mc) = &server.minecraft_version {
        if !mc.eq_ignore_ascii_case(&pack.minecraft_version) {
            out.push(format!("The pack is for Minecraft {}, the server runs {mc}.", pack.minecraft_version));
        }
    }
    let server_loader = server.loader.label();
    match &pack.loader {
        Some(l) if server.loader.uses_mods() && !l.eq_ignore_ascii_case(server_loader) => {
            out.push(format!("The pack uses {l}, the server {server_loader}."));
        }
        Some(l) if !server.loader.uses_mods() => {
            out.push(format!("The pack uses {l}, but the server ({server_loader}) doesn't load mods."));
        }
        Some(l) => {
            if let (Some(a), Some(b)) = (&pack.loader_version, &server.loader_version) {
                if a != b {
                    out.push(format!("The pack has {l} {a}, the server {b}."));
                }
            }
        }
        None if server.loader.uses_mods() => out.push(format!("The pack is plain Minecraft, the server runs {server_loader}.")),
        None => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcserver::{Eula, Loader};
    use std::path::PathBuf;

    #[test]
    fn spots_version_mismatches() {
        let pack = MinecraftInfo {
            minecraft_version: "1.21.1".into(),
            loader: Some("Fabric".into()),
            loader_version: Some("0.16.5".into()),
            ..Default::default()
        };
        let mut server = ServerInfo {
            folder: PathBuf::new(),
            loader: Loader::Fabric,
            loader_version: Some("0.16.5".into()),
            minecraft_version: Some("1.21.1".into()),
            launch: None,
            jars: Vec::new(),
            scripts: Vec::new(),
            eula: Eula::Accepted,
            properties: None,
            has_mods_folder: true,
            notes: Vec::new(),
        };
        assert!(version_mismatches(&pack, &server).is_empty());
        server.loader_version = Some("0.16.9".into());
        server.minecraft_version = Some("1.21.4".into());
        assert_eq!(version_mismatches(&pack, &server).len(), 2);
        server.loader = Loader::NeoForge;
        assert!(version_mismatches(&pack, &server).iter().any(|t| t.contains("NeoForge")));
    }
}
