//! The control key as the signer and verifier of topology records (P8-005 D3, P9-004 T2).
//!
//! A record is signed with the same ECDSA P-256 key whose SubjectPublicKeyInfo digest peers pin
//! for TLS, so a record verifies only against the pin already held for its origin. Records are
//! not on the control wire yet (stage T5); this is the cryptography they will use.
use blueroute_protocol::peer_pin::SpkiSha256;
use blueroute_protocol::topology_record::{RecordError, RecordSigner, RecordVerifier};
use rustls::SignatureScheme;
use rustls::pki_types::alg_id;
use sha2::{Digest, Sha256};
use x509_parser::oid_registry::{OID_EC_P256, OID_KEY_TYPE_EC_PUBLIC_KEY};
use x509_parser::prelude::FromDer;
use x509_parser::x509::SubjectPublicKeyInfo;

use super::ControlTlsError;
use super::certificate::certificate_subject_public_key_info;
use super::identity::LocalControlTlsIdentity;

/// Signs records with the local control identity.
pub struct ControlRecordSigner<'a> {
    identity: &'a LocalControlTlsIdentity,
    key: Vec<u8>,
}

impl<'a> ControlRecordSigner<'a> {
    pub fn new(identity: &'a LocalControlTlsIdentity) -> Result<Self, ControlTlsError> {
        let key = certificate_subject_public_key_info(identity.certificate())?;
        Ok(Self { identity, key })
    }
}

impl RecordSigner for ControlRecordSigner<'_> {
    fn signer_key(&self) -> Vec<u8> {
        self.key.clone()
    }

    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, RecordError> {
        self.identity
            .sign_record_message(message)
            .map_err(|_| RecordError::Signing)
    }
}

/// Verifies record signatures from P-256 control keys, with the TLS stack's own algorithms.
pub struct ControlRecordVerifier;

/// The raw public key of a complete P-256 SubjectPublicKeyInfo, or `None` for anything else.
fn p256_public_key(signer_key: &[u8]) -> Option<Vec<u8>> {
    let (remaining, spki) = SubjectPublicKeyInfo::from_der(signer_key).ok()?;
    let curve = spki.algorithm.parameters.as_ref()?.as_oid().ok()?;
    (remaining.is_empty()
        && spki.algorithm.algorithm == OID_KEY_TYPE_EC_PUBLIC_KEY
        && curve == OID_EC_P256)
        .then(|| spki.subject_public_key.data.to_vec())
}

impl RecordVerifier for ControlRecordVerifier {
    fn key_digest(&self, signer_key: &[u8]) -> Option<SpkiSha256> {
        p256_public_key(signer_key)?;
        SpkiSha256::from_verified_certificate_digest(Sha256::digest(signer_key).into()).ok()
    }

    fn verify(&self, signer_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
        let Some(public_key) = p256_public_key(signer_key) else {
            return false;
        };
        let provider = rustls::crypto::ring::default_provider();
        provider
            .signature_verification_algorithms
            .mapping
            .iter()
            .filter(|(scheme, _)| *scheme == SignatureScheme::ECDSA_NISTP256_SHA256)
            .flat_map(|(_, algorithms)| algorithms.iter())
            .filter(|algorithm| algorithm.public_key_alg_id() == alg_id::ECDSA_P256)
            .any(|algorithm| {
                algorithm
                    .verify_signature(&public_key, message, signature)
                    .is_ok()
            })
    }
}

#[cfg(test)]
mod tests {
    use blueroute_core::{LinkHealth, NetworkId, NodeId, SegmentId};
    use blueroute_protocol::topology_record::{
        LinkStateBody, RecordCapabilities, RecordLink, decode_record, encode_record, sign_record,
        verify_record,
    };

    use super::*;

    fn body(origin: NodeId) -> LinkStateBody {
        LinkStateBody {
            network: NetworkId::from_bytes([0x42; 16]),
            origin,
            sequence: 1,
            expires_in_seconds: 60,
            capabilities: RecordCapabilities::default(),
            hosted_segment: None,
            uplink: None,
            links: vec![RecordLink {
                peer: NodeId::from_bytes([2; 16]),
                segment: SegmentId::from_bytes([9; 16]),
                health: LinkHealth::Healthy,
            }],
            candidates: Vec::new(),
            radio_address: None,
        }
    }

    /// A record signed with a node's control key verifies against that node's TLS pin and no
    /// other, and survives encoding; a changed byte of body or signature does not verify.
    #[test]
    fn records_signed_with_the_control_key_verify_against_its_tls_pin() {
        let alice = LocalControlTlsIdentity::generate(NodeId::from_bytes([1; 16])).unwrap();
        let bob = LocalControlTlsIdentity::generate(NodeId::from_bytes([3; 16])).unwrap();
        let signer = ControlRecordSigner::new(&alice).unwrap();
        let record = sign_record(body(alice.node()), &signer).unwrap();
        let record = decode_record::<LinkStateBody>(&encode_record(&record).unwrap()).unwrap();
        let network = record.body.network;
        // The digest of the signer key is exactly the TLS pin.
        let key = signer.signer_key();
        assert_eq!(
            ControlRecordVerifier.key_digest(&key),
            Some(alice.fingerprint())
        );
        assert!(
            verify_record(
                &record,
                network,
                alice.fingerprint(),
                &ControlRecordVerifier
            )
            .is_ok()
        );
        assert_eq!(
            verify_record(&record, network, bob.fingerprint(), &ControlRecordVerifier),
            Err(RecordError::UnknownSigner)
        );
        let mut altered = record.clone();
        altered.body.sequence = 2;
        assert_eq!(
            verify_record(
                &altered,
                network,
                alice.fingerprint(),
                &ControlRecordVerifier
            ),
            Err(RecordError::BadSignature)
        );
        let mut bad_signature = record;
        let last = bad_signature.signature.pop().unwrap();
        bad_signature
            .signature
            .push(if last == '0' { '1' } else { '0' });
        assert!(
            verify_record(
                &bad_signature,
                network,
                alice.fingerprint(),
                &ControlRecordVerifier
            )
            .is_err()
        );
    }

    #[test]
    fn keys_that_are_not_complete_p256_spki_are_refused() {
        let alice = LocalControlTlsIdentity::generate(NodeId::from_bytes([1; 16])).unwrap();
        let key = ControlRecordSigner::new(&alice).unwrap().signer_key();
        let mut trailing = key.clone();
        trailing.push(0);
        for bad in [&b""[..], &key[..key.len() - 1], &trailing, &[0x30, 0x00]] {
            assert_eq!(ControlRecordVerifier.key_digest(bad), None);
            assert!(!ControlRecordVerifier.verify(bad, b"message", b"signature"));
        }
    }
}
