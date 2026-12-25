use crate::minecraft::{self, LOCAL};
use iroh::{
    Endpoint, EndpointAddr, RelayMode, RelayUrl,
    endpoint::{Connection, presets},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io,
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::{interval, timeout},
};

type Result<T> = std::result::Result<T, &'static str>;
const ALPN: &[u8] = b"simlecraft/1";
const INVALID: &str =
    "Код не подходит. Скопируйте приглашение целиком и проверьте настройки ретранслятора.";
const OFFLINE: &str = "Нет связи с ретранслятором. Проверьте интернет или настройте свой сервер.";
const LOST: &str = "Соединение с миром закрыто. Запросите актуальный код у хозяина.";
const BUSY: &str = "Не удалось подключиться. Проверьте код и убедитесь, что мир ещё открыт.";
const GUESTS: usize = 8;
const STREAMS: usize = 4;
const WAIT: Duration = Duration::from_secs(15);

#[derive(Default)]
pub struct Report {
    pub screen: Value,
    peers: BTreeMap<u64, Connection>,
}
pub type Shared = Arc<Mutex<Report>>;

impl Report {
    pub fn snapshot(&self) -> Value {
        let mut screen = self.screen.clone();
        let routes: Vec<_> = self
            .peers
            .values()
            .map(|conn| {
                let paths = conn.paths();
                paths
                    .iter()
                    .find(|p| p.is_selected())
                    .map(|p| json!({"direct":p.is_ip(),"ms":p.rtt().as_millis()}))
            })
            .collect();
        screen["routes"] = json!(routes);
        screen
    }
}

struct Peer(Shared, u64);
impl Peer {
    fn add(report: Shared, id: u64, conn: Connection) -> Self {
        report.lock().unwrap().peers.insert(id, conn);
        Self(report, id)
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        if let Some(conn) = self.0.lock().unwrap().peers.remove(&self.1) {
            conn.close(0u32.into(), b"session ended");
        }
    }
}

// Keep the socket alive while iroh sends QUIC close frames, even if the
// controller cancels the session task during a transfer.
struct Shutdown(Endpoint);
impl Drop for Shutdown {
    fn drop(&mut self) {
        let ep = self.0.clone();
        tokio::spawn(async move { ep.close().await });
    }
}

fn relay_mode() -> Result<RelayMode> {
    match std::env::var("SIMLECRAFT_RELAY") {
        Ok(url) if !url.is_empty() => {
            let relay: RelayUrl = url.parse().map_err(|_| INVALID)?;
            if relay.scheme() != "https"
                || !relay.username().is_empty()
                || relay.password().is_some()
                || relay.query().is_some()
                || relay.fragment().is_some()
            {
                return Err("Для ретранслятора требуется HTTPS.");
            }
            Ok(RelayMode::custom([relay]))
        }
        _ => Ok(RelayMode::Default),
    }
}

// Only accept relays configured locally. An untrusted invite must never
// direct an HTTP client to an arbitrary host on the guest's network.
fn parse_invite(code: &str, mode: &RelayMode) -> Result<(EndpointAddr, [u8; 16])> {
    let mut fields = code.trim().splitn(4, '|');
    if fields.next() != Some("SC1") {
        return Err(INVALID);
    }
    let id = fields.next().ok_or(INVALID)?.parse().map_err(|_| INVALID)?;
    let secret = fields
        .next()
        .filter(|s| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or(INVALID)?;
    let token = u128::from_str_radix(secret, 16)
        .map_err(|_| INVALID)?
        .to_be_bytes();
    let raw = fields.next().ok_or(INVALID)?;
    let relay = mode
        .relay_map()
        .urls::<Vec<_>>()
        .into_iter()
        .find(|url| url.as_str() == raw)
        .ok_or(INVALID)?;
    Ok((EndpointAddr::new(id).with_relay_url(relay), token))
}

async fn endpoint(mode: RelayMode, hosting: bool) -> Result<Endpoint> {
    // No public key publication or DNS discovery. The invite contains a relay hint.
    let mut builder = Endpoint::builder(presets::Minimal).relay_mode(mode);
    if hosting {
        builder = builder.alpns(vec![ALPN.to_vec()]);
    }
    builder.bind().await.map_err(|_| OFFLINE)
}

pub async fn host(report: Shared, port: u16) -> Result<()> {
    let version = minecraft::probe(port).await.map_err(|_| "Minecraft Java не отвечает на этом порту. Откройте мир для сети и проверьте номер в чате.")?;
    let ep = endpoint(relay_mode()?, true).await?;
    let _shutdown = Shutdown(ep.clone());
    timeout(WAIT, ep.online()).await.map_err(|_| OFFLINE)?;
    let token = rand::random::<u128>();
    let mut guests = JoinSet::new();
    let mut id = 0;
    let mut tick = interval(Duration::from_secs(12));
    let mut failures = 0;
    tick.tick().await;
    let mut relay = ep.addr().relay_urls().next().cloned().ok_or(OFFLINE)?;
    loop {
        // A temporary relay outage should not interrupt existing direct paths.
        if let Some(current) = ep.addr().relay_urls().next() {
            relay = current.clone();
        }
        let invite = format!("SC1|{}|{token:032x}|{}", ep.id(), relay);
        report.lock().unwrap().screen =
            json!({"state":"host","invite":invite,"port":port,"version":version});
        tokio::select! {
            incoming = ep.accept() => {
                let incoming = incoming.ok_or(OFFLINE)?;
                if guests.len() >= GUESTS { incoming.refuse(); continue; }
                id += 1;
                guests.spawn(serve_guest(incoming,token.to_be_bytes(),port,report.clone(),id));
            }
            Some(_) = guests.join_next() => {}
            _ = tick.tick() => {
                if minecraft::probe(port).await.is_err() {
                    failures += 1;
                    if failures >= 2 { return Err("Мир перестал отвечать. Доступ закрыт."); }
                } else { failures = 0; }
            }
        }
    }
}

async fn serve_guest(
    incoming: iroh::endpoint::Incoming,
    token: [u8; 16],
    port: u16,
    report: Shared,
    id: u64,
) -> Result<()> {
    let (conn, mut tx, mut rx) = timeout(WAIT, async {
        let conn = incoming.await.map_err(|_| BUSY)?;
        let (mut tx, mut rx) = conn.accept_bi().await.map_err(|_| BUSY)?;
        let mut presented = [0; 16];
        rx.read_exact(&mut presented).await.map_err(|_| BUSY)?;
        if token != presented {
            return Err(INVALID);
        }
        tx.write_all(&[1]).await.map_err(|_| BUSY)?;
        Ok((conn, tx, rx))
    })
    .await
    .map_err(|_| BUSY)??;
    let _peer = Peer::add(report, id, conn.clone());
    let mut streams = JoinSet::new();
    let heartbeat = async {
        loop {
            let mut ping = [0; 1];
            timeout(WAIT, rx.read_exact(&mut ping))
                .await
                .map_err(|_| LOST)?
                .map_err(|_| LOST)?;
            tx.write_all(&ping).await.map_err(|_| LOST)?;
        }
    };
    tokio::pin!(heartbeat);
    loop {
        tokio::select! {
            end = &mut heartbeat => return end,
            stream = conn.accept_bi(), if streams.len() < STREAMS => {
                let (send,recv) = stream.map_err(|_| LOST)?;
                streams.spawn(async move {
                    if let Ok(Ok(game)) = timeout(Duration::from_secs(3),TcpStream::connect((LOCAL,port))).await {
                        let _ = pipe(game,send,recv).await;
                    }
                });
            }
            Some(_) = streams.join_next() => {}
        }
    }
}

pub async fn join(report: Shared, code: String) -> Result<()> {
    let mode = relay_mode()?;
    let (addr, token) = parse_invite(&code, &mode)?;
    let ep = endpoint(mode, false).await?;
    let _shutdown = Shutdown(ep.clone());
    connect(&ep, addr, token, report).await
}

async fn connect(ep: &Endpoint, addr: EndpointAddr, token: [u8; 16], report: Shared) -> Result<()> {
    let (conn, mut tx, mut rx) = timeout(WAIT, async {
        let conn = ep.connect(addr, ALPN).await.map_err(|_| BUSY)?;
        let (mut tx, mut rx) = conn.open_bi().await.map_err(|_| BUSY)?;
        tx.write_all(&token).await.map_err(|_| BUSY)?;
        let mut ack = [0; 1];
        rx.read_exact(&mut ack).await.map_err(|_| BUSY)?;
        if ack != [1] {
            return Err(INVALID);
        }
        Ok((conn, tx, rx))
    })
    .await
    .map_err(|_| BUSY)??;
    let local = TcpListener::bind((LOCAL, 0))
        .await
        .map_err(|_| "Не удалось открыть локальный порт.")?;
    let address = local.local_addr().map_err(|_| LOST)?.to_string();
    let _peer = Peer::add(report.clone(), 0, conn.clone());
    report.lock().unwrap().screen = json!({"state":"join","address":address});
    let mut streams = JoinSet::new();
    let mut tick = interval(Duration::from_secs(4));
    let heartbeat = async {
        loop {
            tick.tick().await;
            tx.write_all(&[1]).await.map_err(|_| LOST)?;
            let mut pong = [0; 1];
            timeout(WAIT, rx.read_exact(&mut pong))
                .await
                .map_err(|_| LOST)?
                .map_err(|_| LOST)?;
        }
    };
    tokio::pin!(heartbeat);
    loop {
        tokio::select! {
            _ = conn.closed() => return Err(LOST),
            end = &mut heartbeat => return end,
            client = local.accept(), if streams.len() < STREAMS => {
                let (game,_) = client.map_err(|_|LOST)?;
                let link = conn.clone();
                streams.spawn(async move {
                    if let Ok((send,recv)) = link.open_bi().await {
                        let _ = pipe(game,send,recv).await;
                    }
                });
            }
            Some(_) = streams.join_next() => {}
        }
    }
}

async fn pipe(
    mut game: TcpStream,
    mut send: iroh::endpoint::SendStream,
    mut recv: iroh::endpoint::RecvStream,
) -> io::Result<()> {
    game.set_nodelay(true)?;
    let (read, write) = game.split();
    let mut quic = io::join(&mut recv, &mut send);
    let mut tcp = io::join(read, write);
    io::copy_bidirectional_with_sizes(&mut tcp, &mut quic, 32768, 32768).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn rejects_external_relays_and_bad_tokens() {
        let ep = endpoint(RelayMode::Disabled, true).await.unwrap();
        let mode = RelayMode::Default;
        let relay = mode.relay_map().urls::<Vec<_>>().pop().unwrap();
        let code = format!("SC1|{}|{:032x}|{relay}", ep.id(), 1);
        assert!(parse_invite(&code, &mode).is_ok());
        assert!(parse_invite(&code.replace(relay.as_str(), "http://127.0.0.1/"), &mode).is_err());
        assert!(parse_invite(&code.replace("|00", "|"), &mode).is_err());
    }

    async fn round_trip(external: bool, valid: bool) {
        let mode = if external {
            relay_mode().unwrap()
        } else {
            RelayMode::Disabled
        };
        let host = endpoint(mode.clone(), true).await.unwrap();
        let guest = endpoint(mode.clone(), false).await.unwrap();
        let secret = [23; 16];
        let dest = if external {
            timeout(WAIT, host.online()).await.expect("host relay");
            let relay = host.addr().relay_urls().next().unwrap().clone();
            let code = format!(
                "SC1|{}|{:032x}|{relay}",
                host.id(),
                u128::from_be_bytes(secret)
            );
            parse_invite(&code, &mode).unwrap().0
        } else {
            let addr = host
                .bound_sockets()
                .into_iter()
                .find(|a| a.is_ipv4())
                .unwrap();
            EndpointAddr::new(host.id()).with_ip_addr((LOCAL, addr.port()).into())
        };
        let mock = TcpListener::bind((LOCAL, 0)).await.unwrap();
        let port = mock.local_addr().unwrap().port();
        let status = Shared::default();
        let view = status.clone();
        let mut jobs = JoinSet::new();
        jobs.spawn(async move {
            let incoming = host.accept().await.unwrap();
            let result = serve_guest(incoming, secret, port, Shared::default(), 1).await;
            drop(host);
            result
        });
        jobs.spawn(async move {
            connect(&guest, dest, if valid { secret } else { [0; 16] }, status).await
        });
        if !valid {
            assert!(jobs.join_next().await.unwrap().unwrap().is_err());
            assert!(
                timeout(Duration::from_millis(100), mock.accept())
                    .await
                    .is_err()
            );
            return;
        }
        let address = loop {
            let value = view.lock().unwrap().screen["address"].clone();
            if let Some(address) = value.as_str() {
                break address.to_owned();
            }
            assert!(jobs.try_join_next().is_none(), "unexpected disconnect");
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        for size in [8, 262144] {
            let mut client = TcpStream::connect(&address).await.unwrap();
            let bytes = vec![42; size];
            client.write_all(&bytes).await.unwrap();
            let (mut game, _) = mock.accept().await.unwrap();
            let mut payload = vec![0; size];
            game.read_exact(&mut payload).await.unwrap();
            assert!(payload == bytes);
            game.write_all(b"pong").await.unwrap();
            let mut reply = [0; 4];
            client.read_exact(&mut reply).await.unwrap();
            assert_eq!(reply, *b"pong");
        }
        assert_eq!(
            view.lock().unwrap().snapshot()["routes"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        jobs.shutdown().await;
        assert!(TcpStream::connect(address).await.is_err());
    }

    #[tokio::test]
    async fn local_tunnel_and_shutdown() {
        timeout(WAIT, round_trip(false, true)).await.unwrap();
    }

    #[tokio::test]
    async fn wrong_secret_never_reaches_game() {
        timeout(WAIT, round_trip(false, false)).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "requires internet access and an iroh relay"]
    async fn online_invite() {
        timeout(WAIT * 3, round_trip(true, true)).await.unwrap();
    }
}
