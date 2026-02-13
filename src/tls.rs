use std::fs;
use std::error::Error;
use std::io::{self, BufReader, ErrorKind};

use stringreader::StringReader;
use rustls::{self, RootCertStore, Certificate, PrivateKey};
use rustls_pemfile;
use rumqttc::TlsConfiguration;

pub fn read_ca_file(ca_file: String) -> Result<RootCertStore, Box<dyn Error>> {
    read_ca_str(fs::read_to_string(ca_file)?)
}

pub fn read_ca_str(ca_pem: String) -> Result<RootCertStore, Box<dyn Error>> {
    let mut ca_store = RootCertStore::empty();
    let mut ca_rd = BufReader::new(StringReader::new(&ca_pem));
    for ca in rustls_pemfile::certs(&mut ca_rd) {
        ca_store.add(&Certificate(ca?.to_vec()))?;
    }
    Ok(ca_store)
}

pub fn build_tls_config(
    ca_store: RootCertStore,
    cert_pem: String,
    key_pem: String
) -> Result<TlsConfiguration, Box<dyn Error>> {
    let builder = rustls::ClientConfig::builder()
        .with_safe_defaults()
        .with_root_certificates(ca_store);
    
    let mut cert_rd = BufReader::new(StringReader::new(&cert_pem));
    let mut certs: Vec<Certificate> = Vec::new();
    for der in rustls_pemfile::certs(&mut cert_rd) {
        certs.push(Certificate(der?.to_vec()));
    }
    
    let mut key_rd = BufReader::new(StringReader::new(&key_pem));
    let mut key_result = rustls_pemfile::ec_private_keys(&mut key_rd);
    let key = key_result.next().unwrap_or_else(|| Err(io::Error::new(ErrorKind::NotFound, "No EC key")))?;

    Ok(builder.with_client_auth_cert(certs, PrivateKey(key.secret_sec1_der().to_vec()))?.into())
}