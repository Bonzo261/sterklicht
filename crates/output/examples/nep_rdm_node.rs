//! Nep-Art-Net-node met RDM-lampen, om RDM in Sterklicht te proberen zonder
//! echte lampen.
//!
//! Gebruik (Linux): `cargo run -p sterklicht-output --example nep_rdm_node`
//! en zet in Sterklicht bij Netwerk de Art-Net-bestemming op 127.0.0.2.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};

use socket2::{Domain, Protocol, Socket, Type};
use sterklicht_output::artrdm::FakeNode;
use sterklicht_output::rdm::{FakeDevice, FakeLine, Uid};

fn main() {
    let ip: Ipv4Addr =
        std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(Ipv4Addr::new(127, 0, 0, 2));
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).unwrap();
    s.set_reuse_address(true).unwrap();
    s.bind(&SocketAddr::new(ip.into(), 6454).into()).unwrap();
    let socket: UdpSocket = s.into();

    let spot = |dev: u32, start: u16, label: &str| {
        let mut d = FakeDevice::new(
            Uid::new(0x4d41, dev),
            "NanoSpot 120",
            start,
            &[(11, "11-channel"), (16, "16-channel")],
        );
        d.manufacturer = "Sterklicht Demo".into();
        d.label = label.into();
        d
    };
    let mut par = FakeDevice::new(
        Uid::new(0x0aaa, 0x0000_2201),
        "LED RGBW",
        141,
        &[(4, "4-kanaals"), (8, "8-kanaals")],
    );
    par.manufacturer = "Sterklicht Demo".into();
    let mut haze = FakeDevice::new(Uid::new(0x0bbb, 0x42), "Hazer 1000", 200, &[(2, "2-kanaals")]);
    haze.manufacturer = "Sterklicht Demo".into();
    haze.info.category = 0x0401;

    let mut lines = BTreeMap::new();
    lines.insert(
        1,
        FakeLine {
            devices: vec![
                spot(0x1001, 1, "Spot links"),
                spot(0x1002, 12, ""),
                spot(0x1003, 30, ""),
                par,
            ],
        },
    );
    lines.insert(2, FakeLine { devices: vec![haze] });
    println!("Nep-RDM-node op {ip}:6454 met 4 lampen op universe 1 en 1 op universe 2.");
    let mut node = FakeNode { socket, lines };
    loop {
        node.step();
    }
}
