//! Certificate authorities that HTTPS sites are checked against.

use std::sync::Arc;

use rustls::RootCertStore;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

#[derive(Debug, Clone, Default)]
pub enum TrustedRoots {
    /// Mozilla's list, compiled into the program.
    #[default]
    BuiltIn,
    Custom(Arc<Vec<CertificateDer<'static>>>),
}

impl TrustedRoots {
    pub fn from_pem(pem: &[u8]) -> Result<Self, &'static str> {
        let certificates: Result<Vec<_>, _> = CertificateDer::pem_slice_iter(pem).collect();
        let roots = Self::Custom(Arc::new(certificates.map_err(|_| "is not a valid PEM file")?));
        if roots.to_root_store().is_empty() {
            return Err("contains no usable certificate");
        }
        Ok(roots)
    }

    pub fn to_root_store(&self) -> RootCertStore {
        match self {
            Self::BuiltIn => webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect(),
            Self::Custom(certificates) => {
                let mut store = RootCertStore::empty();
                store.add_parsable_certificates(certificates.iter().cloned());
                store
            }
        }
    }

    pub fn to_http_config(&self) -> TlsConfig {
        let root_certs = match self {
            Self::BuiltIn => RootCerts::WebPki,
            Self::Custom(certificates) => {
                certificates.iter().map(|certificate| Certificate::from_der(certificate).to_owned()).into()
            }
        };
        TlsConfig::builder().root_certs(root_certs).build()
    }
}
