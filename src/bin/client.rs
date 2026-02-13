use core::time::Duration;
use std::env;
use std::fs;
use std::process::Command;

use env_logger;
use ipnetwork::Ipv4Network;
use rand::{thread_rng, distributions::Alphanumeric, Rng as _};
use toml;
use serde::{Serialize, Deserialize};
use clap::Parser;
use rumqttc::{Transport, v5::MqttOptions};
use tokio;

use zika::client::Client as ZikaClient;
use zika::ip_iter::SizedIpv4NetworkIterator;
use zika::config::{
    ClientConfig as ZikaClientConfig,
    ClientTunnel as ZikaClientTunnel
};

use rice_access;

#[derive(Parser)]
struct CliArgs {
    #[arg(short = 'c', default_value = "config.toml")]
    config_file: String,
    entities: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
struct ClientConfigAuth {
    pub endpoint: String,
    pub username: String,
    pub password: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
struct ClientConfigMqtt {
    pub ca_file: String,
    pub brokers: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
struct ClientConfig {
    pub auth: ClientConfigAuth,
    pub mqtt: ClientConfigMqtt,
}

#[derive(Serialize, Clone, Debug)]
#[allow(non_snake_case)]
struct AuthReq {
    pub email: String,
    pub password: String,
    pub requestCert: bool,
}
#[derive(Deserialize, Clone, Debug)]
struct AuthRespCert {
    pub cert: String,
    pub key: String,
}
#[derive(Deserialize, Clone, Debug)]
#[allow(non_snake_case)]
struct AuthResp {
    pub accessCert: AuthRespCert,
}

#[tokio::main]
async fn main() {
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Info)
        .parse_env("RUST_LOG")
        .init();
    log::info!("RiceAccess Client {}", rice_access::VERSION);

    // Parse args/conf file ===================================================
    let args = CliArgs::parse();

    if args.entities.len() < 1 {
        panic!("Specify atleast 1 entity ID");
    }
    let conf_str = fs::read_to_string(args.config_file.clone()).unwrap_or_else(|err| {
        panic!("Failed to read config file '{}': {:?}", args.config_file, err);
    });
    let conf: ClientConfig = toml::from_str(conf_str.as_str()).unwrap_or_else(|err| {
        panic!("Invalid config file '{}': {:?}", args.config_file, err);
    });
    if conf.mqtt.brokers.len() < 1 {
        panic!("No MQTT brokers provided");
    }
    let auth_password = match conf.auth.password {
        Some(p) => p,
        None => match env::var("RICECORE_PASSWORD") {
            Ok(p) => p,
            Err(_) => {
                panic!("RiceCore password not provided in either config or env var");
            }
        }
    };
    let ca_store = rice_access::tls::read_ca_file(conf.mqtt.ca_file.clone()).unwrap_or_else(|err| {
        panic!("Invalid CA certificate '{}': {:?}", conf.mqtt.ca_file, err);
    });

    // Authenticate ===================================================
    log::info!("Authenticating as {} (via {})", conf.auth.username, conf.auth.endpoint);
    let http = reqwest::Client::new();
    let auth_resp = http.post(conf.auth.endpoint)
        .header("Content-Type", "application/json")
        .json(&AuthReq { email: conf.auth.username.clone(), password: auth_password, requestCert: true })
        .send().await.unwrap_or_else(|err| panic!("Authentication failed {:?}", err))
        .json::<AuthResp>().await.unwrap_or_else(|err| panic!("Invalid auth response {:?}", err));
    log::info!("Authentication success");

    let client_auth = auth_resp.accessCert;
    let tls_cfg = rice_access::tls::build_tls_config(ca_store, client_auth.cert, client_auth.key).unwrap_or_else(|err| {
        panic!("Failed to read client certificate {:?}", err);
    });

    // Configure Client ===================================================
    let mut rng = thread_rng();
    let random_id: String = (0..7).map(|_| rng.sample(Alphanumeric) as char).collect();
    let client_id = format!("access-{random_id}");
    let mqtt_opts: Vec<MqttOptions> = conf.mqtt.brokers.iter().map(|host| {
        log::info!("Connect to broker: {} (ID {})", host, client_id);
        let mut opts = MqttOptions::new(client_id.clone(), host, 8883);
        opts.set_topic_alias_max(Some(255));
        opts.set_transport(Transport::tls_with_config(tls_cfg.clone()));
        opts.clone()
    }).collect();
    
    let ip_net_str = "172.20.0.0/24";
    let ip_net: Ipv4Network = ip_net_str.parse().unwrap();
    let mut ip_iter = SizedIpv4NetworkIterator::new(ip_net);
    let _ = ip_iter.next(); // Drop reserved first addr
    let client_conf = ZikaClientConfig {
        bind_cidr: ip_net_str.to_string(),
        tunnels: args.entities.iter().map(|entity| ZikaClientTunnel {
            id_length: 16,
            topic: format!("rice/{entity}/tunnel"),
            bind_addr: ip_iter.next().unwrap_or_else(|| {
                panic!("Too many tunnels, out of avaliable IPs");
            }),
        }).collect()
    };
    let client = ZikaClient::new(mqtt_opts, client_conf).await;

    if cfg!(target_os = "macos") {
        if let Err(err) = Command::new("route").args(["-n", "add", "-net", ip_net_str, "172.20.0.1"]).status() {
            panic!("Failed to set static route for {}: {:?}", ip_net_str, err);
        }
    }
    if cfg!(target_os = "windows") {
        if let Err(err) = Command::new("route").args(["delete", "0.0.0.0", "mask", "0.0.0.0", "172.20.0.1"]).status() {
            panic!("Failed to delete wintun default route: {:?}", err);
        }
    }

    // Query Secret ===================================================
    for entity in args.entities.iter() {
        match rice_access::rpc::get_secret(&mut rng, client.clone(), &entity.as_str()).await {
            Ok(secret) => log::info!("{} secret: {}", entity, secret),
            Err(err) => log::warn!("Failed to get secret for {}: {:?}", entity, err),
        }
    }

    loop { tokio::time::sleep(Duration::from_secs(1)).await; }
}

