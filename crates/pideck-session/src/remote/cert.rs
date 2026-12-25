//! The certificate of the deck. No authority vouches for it, so a browser
//! warns once. It stays the same, otherwise it would warn again.

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::ring;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};

/// Apple accepts nothing longer.
const DAYS: u64 = 820;
/// Early enough that nobody ever sees one that is over.
const RENEW: Duration = Duration::from_secs((DAYS - 60) * 24 * 3600);

fn write_secret(path: &Path, text: &str) -> Result<()> {
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&new, path)?;
    Ok(())
}

fn make(name: &str) -> Result<(String, String)> {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-.".contains(c));
    let name = if plain { name } else { "pi-deck" };
    let mut params =
        CertificateParams::new(vec![name.to_owned(), format!("{name}.local")]).context("names")?;
    let mut who = DistinguishedName::new();
    who.push(DnType::CommonName, format!("Pi-Deck {name}"));
    params.distinguished_name = who;
    let now = SystemTime::now();
    // A deck without a battery may have a clock that is behind.
    params.not_before = (now - Duration::from_secs(24 * 3600)).into();
    params.not_after = (now + Duration::from_secs((DAYS - 1) * 24 * 3600)).into();
    let key = KeyPair::generate()?;
    let certificate = params.self_signed(&key)?;
    Ok((certificate.pem(), key.serialize_pem()))
}

fn load(certificate: &Path, key: &Path) -> Result<ServerConfig> {
    let chain: Vec<CertificateDer<'static>> =
        CertificateDer::pem_file_iter(certificate)?.collect::<Result<_, _>>()?;
    let key = PrivateKeyDer::from_pem_file(key)?;
    // Only marked as old because it cannot keep secrets from computers of the
    // far future. The other one needs a second compiler for C.
    #[allow(deprecated)]
    let provider = ring::default_provider();
    let mut config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(chain, key)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(config)
}

pub fn acceptor(place: &Path, name: &str) -> Result<TlsAcceptor> {
    let (certificate, key) = (place.join("certificate.pem"), place.join("key.pem"));
    let fresh = fs::metadata(&certificate)
        .and_then(|m| m.modified())
        .is_ok_and(|then| then.elapsed().is_ok_and(|age| age < RENEW));
    let stored = fresh.then(|| load(&certificate, &key).ok()).flatten();
    let config = match stored {
        Some(config) => config,
        None => {
            let (public, secret) = make(name)?;
            write_secret(&key, &secret)?;
            write_secret(&certificate, &public)?;
            load(&certificate, &key)?
        }
    };
    Ok(TlsAcceptor::from(Arc::new(config)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn keeps_its_certificate() {
        let dir = tempfile::tempdir().unwrap();
        acceptor(dir.path(), "deck").unwrap();
        let read = || fs::read(dir.path().join("certificate.pem")).unwrap();
        let first = read();
        let mode = fs::metadata(dir.path().join("key.pem"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        acceptor(dir.path(), "another name").unwrap();
        assert_eq!(first, read());
        // Something else in the file does not keep the page away.
        fs::write(dir.path().join("key.pem"), "nonsense").unwrap();
        acceptor(dir.path(), "not a name!").unwrap();
        assert_ne!(first, read());
    }
}
