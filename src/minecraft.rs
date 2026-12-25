//! Minecraft Java's status handshake and optional LAN announcements.
use serde_json::Value;
use std::{
    io::{self, ErrorKind::InvalidData},
    net::Ipv4Addr,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    time::timeout,
};

pub const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;

async fn varint(input: &mut (impl AsyncRead + Unpin)) -> io::Result<usize> {
    let mut value = 0;
    for shift in (0..35).step_by(7) {
        let byte = input.read_u8().await?;
        if shift == 28 && byte > 15 {
            return Err(InvalidData.into());
        }
        value |= ((byte & 127) as usize) << shift;
        if byte < 128 {
            return Ok(value);
        }
    }
    Err(InvalidData.into())
}

pub async fn probe(port: u16) -> io::Result<String> {
    timeout(Duration::from_secs(4), async {
        let mut game = TcpStream::connect((LOCAL, port)).await?;
        // Handshake packet, protocol 763, address "localhost", status, then status request.
        let [hi, lo] = port.to_be_bytes();
        let mut request = b"\x10\x00\xfb\x05\x09localhost".to_vec();
        request.extend([hi, lo, 1, 1, 0]);
        game.write_all(&request).await?;
        let size = varint(&mut game).await?;
        if !(3..=128 * 1024).contains(&size) {
            return Err(io::Error::from(InvalidData));
        }
        let mut packet = vec![0; size];
        game.read_exact(&mut packet).await?;
        let mut data = packet.as_slice();
        if varint(&mut data).await? != 0 || varint(&mut data).await? != data.len() {
            return Err(InvalidData.into());
        }
        let status: Value = serde_json::from_slice(data)?;
        let version = &status["version"];
        if !version["protocol"].is_number() {
            return Err(InvalidData.into());
        }
        Ok(version["name"]
            .as_str()
            .unwrap_or("Java")
            .chars()
            .take(48)
            .collect())
    })
    .await?
}

fn announced_port(message: &[u8]) -> Option<u16> {
    let text = std::str::from_utf8(message).ok()?;
    let (_, port) = text.rsplit_once("[AD]")?;
    port.strip_suffix("[/AD]")?
        .parse()
        .ok()
        .filter(|n| *n >= 1024)
}

pub async fn discover() -> Option<u16> {
    timeout(Duration::from_secs(6), async {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 4445)).await.ok()?;
        socket
            .join_multicast_v4(Ipv4Addr::new(224, 0, 2, 60), Ipv4Addr::UNSPECIFIED)
            .ok()?;
        let mut buf = [0; 2048];
        loop {
            let (n, from) = socket.recv_from(&mut buf).await.ok()?;
            // Only consider announcements originating on this machine.
            if let Some(port) = announced_port(&buf[..n])
                && let std::net::IpAddr::V4(ip) = from.ip()
                && UdpSocket::bind((ip, 0)).await.is_ok()
                && probe(port).await.is_ok()
            {
                return Some(port);
            }
        }
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_valid_ports() {
        assert_eq!(
            announced_port(b"[MOTD]World[/MOTD][AD]53718[/AD]"),
            Some(53718)
        );
        for s in ["[AD]80[/AD]", "[AD]65536[/AD]", "[AD]5555", ""] {
            assert!(announced_port(s.as_bytes()).is_none());
        }
    }
    #[tokio::test]
    async fn bounded_varints() {
        assert_eq!(varint(&mut &b"\xfb\x05"[..]).await.unwrap(), 763);
        assert!(varint(&mut &[255u8; 8][..]).await.is_err());
        assert!(varint(&mut &[128u8][..]).await.is_err());
    }
}
