use core::time::Duration;
use std::env;
use std::io::Read as _;
use std::error::Error as StdError;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use env_logger;
use tokio::{self, fs, net::UdpSocket};
use rumqttc::{Transport, v5::MqttOptions};
use serde_json;
use serde::{Deserialize, Serialize};
use flate2::read::GzDecoder;
use zika::server::Server;
use zika::config::ServerConfig as ZikaServerConfig;

use rice_access::VERSION;

#[derive(Deserialize, Clone, Debug)]
struct PlatformBundle {
    pub id: String,
    pub ca: String,
    pub cert: String,
    pub key: String,
    pub hosts: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[allow(non_snake_case)]
struct StatusFile {
    pub version: String,
    pub connected: bool,
    pub lastUpdate: u128,
}

async fn recv_credential(socket: &UdpSocket, buf: &mut Vec<u8>) {
    loop {
        match socket.recv_buf(buf).await {
            Ok(n) if n > 4 && buf[1] == 0x01 => {
                break;
            }
            Ok(n) => {
                log::warn!("get_credential: invalid packet ({} B)", n);
                log::warn!("{:02X?}", buf);
                buf.clear();
                continue;
            }
            Err(e) => {
                log::warn!("get_credential: recv failed: {:?}", e);
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        }
    }
}

async fn get_credential() -> Result<PlatformBundle, Box<dyn StdError>> {
    let socket = UdpSocket::bind("10.240.0.1:2001").await?;
    
    let req: [u8; 4] = [0xFF, 0x00, 0x00, 0x00];
    let mut pkt_buf = Vec::with_capacity(4096);
    loop {
        if let Err(e) = socket.send_to(&req, "10.240.0.2:2000") .await {
            log::warn!("get_credential: send failed: {:?}", e);
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        }

        tokio::select! {
            _ = recv_credential(&socket, &mut pkt_buf) => {}
            _ = tokio::time::sleep(Duration::from_secs(3)) => {
                log::debug!("get_credential: recv timeout");
                continue; // Timeout waiting for packet, retry.
            }
        };

        break;
    }
    log::info!("Received bundle ({} B)", pkt_buf.len() - 4);

    let mut gz_dec = GzDecoder::new(&pkt_buf[4..]);
    let mut payload = String::with_capacity(4096);
    gz_dec.read_to_string(&mut payload)?;
    log::info!("Bundle decompressed ({} B)", payload.len());

    let mut bundle: PlatformBundle = serde_json::from_str(payload.as_str())?;
    log::info!("Entity ID: {}", bundle.id);

    if let Ok(core0_override) = env::var("RICE_CORE0_HOST") {
        bundle.hosts = vec![core0_override.clone()];
        log::info!("Core0 override: {}", core0_override);
        if let Ok(core1_override) = env::var("RICE_CORE1_HOST") {
            bundle.hosts.push(core1_override.clone());
            log::info!("Core1 override: {}", core1_override);
        }
    }

    if let Ok(extra_ca) = env::var("RICE_MQTT_EXTRA_CA") {
        bundle.ca += &("\n".to_owned() + &extra_ca);
        log::info!("Extra CA appended",);
    }

    Ok(bundle)
}

#[tokio::main]
async fn main() {
    env_logger::Builder::new()
        .format_timestamp(None)
        .filter_level(log::LevelFilter::Info)
        .parse_env("RUST_LOG")
        .init();
    log::info!("RiceAccess Server {}", VERSION);

    let bundle = get_credential().await.unwrap_or_else(|err| {
        panic!("Get credentials failed: {:?}", err);
    });
    let ca_store = rice_access::tls::read_ca_str(bundle.ca).unwrap_or_else(|err| {
        panic!("Invalid CA cert: {:?}", err);
    });
    let tls_cfg = rice_access::tls::build_tls_config(ca_store, bundle.cert, bundle.key).unwrap_or_else(|err| {
        panic!("Invalid client cert/key: {:?}", err);
    });
    
    let client_id = format!("access-{}", bundle.id);
    let mqtt_opts: Vec<MqttOptions> = bundle.hosts.iter().map(|host| {
        let mut opts = MqttOptions::new(client_id.clone(), host, 8883);
        opts.set_topic_alias_max(Some(255));
        opts.set_transport(Transport::tls_with_config(tls_cfg.clone()));
        opts.clone()
    }).collect();

    let server = Server::new(mqtt_opts, ZikaServerConfig {
        id_length: 16,
        topic: format!("rice/{}/tunnel", bundle.id),
        bind_cidr: "10.240.1.0/24".to_string(),
    });

    loop {
        if let Ok(status_file) = env::var("RICE_ACCESS_STATUS_FILE") {
            let connected = {
                server.remote.lock().await.online.load(Ordering::Relaxed)
            };
            let status_content = serde_json::to_string(&StatusFile {
                version: VERSION.to_string(),
                connected,
                lastUpdate: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis(),
            }).unwrap();
            fs::write(status_file, status_content).await.unwrap_or_else(|err| {
                log::warn!("Write status file failed: {:?}", err);
            });
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
