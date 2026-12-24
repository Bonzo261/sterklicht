//! Netwerkkaarten opzoeken en de uitgangen opbouwen uit de instellingen.

use std::net::Ipv4Addr;
use sterklicht_lang::tr;

use serde::Serialize;
use sterklicht_core::DmxOutput;
use sterklicht_output::{ArtNetOutput, SacnOutput, UsbDmxOutput};

use crate::settings::{ArtNetNode, NetworkSettings, UsbDmx};

/// Een netwerkkaart met een IPv4-adres.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Interface {
    pub name: String,
    pub ip: Ipv4Addr,
    pub broadcast: Option<Ipv4Addr>,
}

/// Alle netwerkkaarten met een IPv4-adres, zonder de interne (loopback).
pub fn list_interfaces() -> Vec<Interface> {
    let mut list: Vec<Interface> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(v4) => Some(Interface {
                name: i.name.clone(),
                ip: v4.ip,
                broadcast: v4.broadcast.or_else(|| Some(directed_broadcast(v4.ip, v4.netmask))),
            }),
            _ => None,
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name).then(a.ip.cmp(&b.ip)));
    list
}

/// Broadcast-adres van een subnet, bijv. 2.0.0.1/255.0.0.0 wordt 2.255.255.255.
pub fn directed_broadcast(ip: Ipv4Addr, netmask: Ipv4Addr) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(ip) | !u32::from(netmask))
}

/// Wat er werkelijk gebeurt met de gekozen instellingen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Netwerkkaart om vanaf te versturen; `None` = het besturingssysteem kiest.
    pub bind: Option<Ipv4Addr>,
    /// Art-Net-bestemmingen: de gekozen nodes of één broadcast-adres. Leeg als
    /// Art-Net uit staat.
    pub artnet: Vec<ArtNetNode>,
    /// sACN: `None` = uit, `Some(None)` = multicast, `Some(Some(ip))` = naar één node.
    pub sacn: Option<Option<Ipv4Addr>>,
    /// USB-DMX-adapters.
    pub usb: Vec<UsbDmx>,
    /// Meldingen voor op het scherm.
    pub warnings: Vec<String>,
}

/// Vertaalt instellingen naar concrete adressen. Een netwerkkaart die er niet
/// (meer) is, valt terug op automatisch, zodat er altijd licht blijft.
pub fn plan(settings: &NetworkSettings, interfaces: &[Interface]) -> Plan {
    let mut warnings = Vec::new();
    let chosen = settings.interface.and_then(|ip| {
        let found = interfaces.iter().find(|i| i.ip == ip).cloned();
        if found.is_none() {
            warnings.push(tr!(
                "Netwerkkaart {ip} niet gevonden (kabel los?). Er is automatisch een kaart gekozen." => "Network card {ip} not found (cable unplugged?). A card was chosen automatically."
            ));
        }
        found
    });

    let mut artnet: Vec<ArtNetNode> = Vec::new();
    if settings.artnet {
        for n in &settings.artnet_nodes {
            if artnet.iter().any(|o| o.ip == n.ip) {
                warnings.push(tr!(
                    "Art-Net-node {} staat er twee keer in; de tweede is genegeerd." => "Art-Net node {} is listed twice; the second one is ignored.",
                    n.ip
                ));
                continue;
            }
            artnet.push(n.clone());
        }
        if artnet.is_empty() {
            let all = chosen.as_ref().and_then(|i| i.broadcast).unwrap_or(Ipv4Addr::BROADCAST);
            artnet.push(all.into());
        }
    }
    let sacn = settings.sacn.then_some(settings.sacn_target);
    let mut usb: Vec<UsbDmx> = Vec::new();
    for u in &settings.usb {
        if u.universe == 0 {
            continue;
        }
        if usb.iter().any(|o| o.port == u.port) {
            warnings.push(tr!(
                "USB-DMX-adapter {} staat er twee keer in; de tweede is genegeerd." => "USB DMX adapter {} is listed twice; the second one is ignored.",
                u.port
            ));
            continue;
        }
        usb.push(u.clone());
    }
    if artnet.is_empty() && sacn.is_none() && usb.is_empty() {
        warnings.push(
            tr(
                "Art-Net, sACN en USB-DMX staan allemaal uit: er gaat geen DMX naar buiten.",
                "Art-Net, sACN and USB DMX are all off: no DMX is being sent.",
            )
            .into(),
        );
    }
    Plan { bind: chosen.map(|i| i.ip), artnet, sacn, usb, warnings }
}

/// Bouwt de uitgangen volgens een plan. Fouten komen bij de meldingen.
/// `priority`: prioriteit op sACN.
pub fn build_outputs(plan: &mut Plan, priority: u8) -> Vec<Box<dyn DmxOutput>> {
    let mut outputs: Vec<Box<dyn DmxOutput>> = Vec::new();
    for node in &plan.artnet {
        match ArtNetOutput::new(node.ip, plan.bind) {
            Ok(o) => outputs.push(Box::new(o.with_universes(node.universes.clone()))),
            Err(e) => plan
                .warnings
                .push(tr!("Art-Net kan niet starten: {e}" => "Art-Net cannot start: {e}")),
        }
    }
    if let Some(unicast) = plan.sacn {
        match SacnOutput::new(unicast, plan.bind, priority) {
            Ok(o) => outputs.push(Box::new(o)),
            Err(e) => {
                plan.warnings.push(tr!("sACN kan niet starten: {e}" => "sACN cannot start: {e}"))
            }
        }
    }
    for u in &plan.usb {
        match UsbDmxOutput::new(&u.port, u.kind, u.universe) {
            Ok(o) => outputs.push(Box::new(o)),
            Err(e) => plan.warnings.push(tr!("USB-DMX op {} kan niet starten: {e}" => "USB DMX on {} cannot start: {e}", u.port)),
        }
    }
    for w in &plan.warnings {
        log::warn!("{w}");
    }
    outputs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ifaces() -> Vec<Interface> {
        vec![
            Interface {
                name: "Ethernet".into(),
                ip: Ipv4Addr::new(2, 0, 0, 1),
                broadcast: Some(Ipv4Addr::new(2, 255, 255, 255)),
            },
            Interface {
                name: "Wi-Fi".into(),
                ip: Ipv4Addr::new(192, 168, 1, 20),
                broadcast: Some(Ipv4Addr::new(192, 168, 1, 255)),
            },
        ]
    }

    #[test]
    fn broadcast_adres_uit_netmasker() {
        let b = directed_broadcast(Ipv4Addr::new(2, 0, 0, 1), Ipv4Addr::new(255, 0, 0, 0));
        assert_eq!(b, Ipv4Addr::new(2, 255, 255, 255));
        let b = directed_broadcast(Ipv4Addr::new(10, 1, 2, 3), Ipv4Addr::new(255, 255, 255, 0));
        assert_eq!(b, Ipv4Addr::new(10, 1, 2, 255));
    }

    #[test]
    fn standaard_is_artnet_broadcast_automatisch() {
        let p = plan(&NetworkSettings::default(), &ifaces());
        assert_eq!(p.bind, None);
        assert_eq!(p.artnet, [Ipv4Addr::BROADCAST.into()]);
        assert_eq!(p.sacn, None);
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn gekozen_kaart_geeft_broadcast_op_die_kaart() {
        let s =
            NetworkSettings { interface: Some(Ipv4Addr::new(2, 0, 0, 1)), ..Default::default() };
        let p = plan(&s, &ifaces());
        assert_eq!(p.bind, Some(Ipv4Addr::new(2, 0, 0, 1)));
        assert_eq!(p.artnet, [Ipv4Addr::new(2, 255, 255, 255).into()]);
    }

    #[test]
    fn vaste_node_gaat_voor_broadcast() {
        let s = NetworkSettings {
            interface: Some(Ipv4Addr::new(2, 0, 0, 1)),
            artnet_nodes: vec![Ipv4Addr::new(2, 0, 0, 10).into()],
            sacn: true,
            ..Default::default()
        };
        let p = plan(&s, &ifaces());
        assert_eq!(p.artnet, [Ipv4Addr::new(2, 0, 0, 10).into()]);
        assert_eq!(p.sacn, Some(None), "sACN via multicast");
    }

    #[test]
    fn elke_node_krijgt_een_eigen_uitgang() {
        let node = |last, universes| ArtNetNode { ip: Ipv4Addr::new(127, 0, 0, last), universes };
        let s = NetworkSettings {
            artnet_nodes: vec![node(2, vec![]), node(3, vec![2]), node(2, vec![4])],
            ..Default::default()
        };
        let mut p = plan(&s, &ifaces());
        assert_eq!(p.artnet, [node(2, vec![]), node(3, vec![2])]);
        assert_eq!(p.warnings.len(), 1, "dubbele node wordt gemeld");
        let names: Vec<String> = build_outputs(&mut p, 100).iter().map(|o| o.name()).collect();
        assert_eq!(names, ["Art-Net naar 127.0.0.2", "Art-Net naar 127.0.0.3"]);
    }

    #[test]
    fn verdwenen_kaart_valt_terug_op_automatisch() {
        let s =
            NetworkSettings { interface: Some(Ipv4Addr::new(10, 0, 0, 5)), ..Default::default() };
        let p = plan(&s, &ifaces());
        assert_eq!(p.bind, None);
        assert_eq!(p.artnet, [Ipv4Addr::BROADCAST.into()]);
        assert_eq!(p.warnings.len(), 1);
        assert!(p.warnings[0].contains("10.0.0.5"));
    }

    #[test]
    fn alles_uit_geeft_een_waarschuwing() {
        let s = NetworkSettings { artnet: false, ..Default::default() };
        let p = plan(&s, &ifaces());
        assert_eq!(p.artnet, []);
        assert_eq!(p.sacn, None);
        assert_eq!(p.warnings.len(), 1);
    }

    #[test]
    fn alleen_usb_is_genoeg() {
        let usb = |port: &str| UsbDmx {
            port: port.into(),
            kind: sterklicht_output::UsbKind::Udmx,
            universe: 1,
        };
        let s = NetworkSettings {
            artnet: false,
            usb: vec![usb("udmx"), usb("udmx")],
            ..Default::default()
        };
        let p = plan(&s, &ifaces());
        assert_eq!(p.usb.len(), 1, "dubbele adapter wordt maar één keer gebruikt");
        assert_eq!(p.warnings.len(), 1);
        assert!(p.warnings[0].contains("twee keer"));
    }

    #[test]
    fn netwerkkaarten_opzoeken_werkt() {
        // Op elke machine moet dit zonder fout lukken; loopback zit er nooit in.
        let list = list_interfaces();
        assert!(list.iter().all(|i| !i.ip.is_loopback()));
    }
}
