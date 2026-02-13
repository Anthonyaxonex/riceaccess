use std::sync::Arc;
use std::error::Error;

use hex;
use rumqttc::v5::mqttbytes::v5::{Packet, Publish};
use serde::Deserialize;
use base64::{engine::general_purpose, Engine as _};
use rand::{rngs::ThreadRng, distributions::Standard, Rng as _};
use tokio::{self, task};
use zika::client::Client as ZikaClient;

#[derive(Deserialize, Clone, Debug)]
struct RpcRespSecret {
    pub secret: String
}

#[derive(Deserialize, Clone, Debug)]
struct RpcResp {
    pub result: Option<RpcRespSecret>,
    pub error: Option<String>
}

pub async fn get_secret(rng: &mut ThreadRng, client: Arc<ZikaClient>, entity: &str) -> Result<String, Box<dyn Error + Send + Sync>> {
    let req_id: Vec<u8> = (0..16).map(|_| rng.sample(Standard)).collect();
    let req_topic = format!("rice/{entity}/entity-secret");

    let mut channel = {
        let remote = client.remote.lock().await;
        remote.on_event.resubscribe()
    };
    let b64_id = general_purpose::URL_SAFE_NO_PAD.encode(&req_id);
    let resp_topic = format!("{req_topic}/{b64_id}");
    let resp_topic2 = resp_topic.clone();
    let recv_task = task::spawn(async move {
        loop {
            if let Ok((_, Packet::Publish(Publish { topic, payload, .. }))) = channel.recv().await {
                if topic != resp_topic2 { continue; }
                let RpcResp { result, error } =  rmp_serde::from_slice(&payload)?;
                match error { None => Ok(()), Some(err) => Err(err) }?;
                let RpcRespSecret { secret } = result.ok_or("invalid response".to_owned())?;
                return Ok(secret) as Result<String, Box<dyn Error + Send + Sync>>;
            }
        }
    });
    
    {
        // Hard-coded msgpack payload: { id: bin[16], params: {} }
        let mut req = hex::decode("82a26964c41000000000000000000000000000000000a6706172616d7380").unwrap();
        for i in 6..22 { req[i] = req_id[i-6]; }
        let mut remote = client.remote.lock().await;
        remote.subscribe_ephemeral(resp_topic.clone()).await?;
        remote.publish(&req_topic, req).await?;
    }

    let result = recv_task.await;

    {
        let remote = client.remote.lock().await;
        let _ = remote.unsubscribe(resp_topic).await;
    }

    Ok(result.unwrap()?)
}