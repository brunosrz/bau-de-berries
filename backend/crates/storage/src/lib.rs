//! Fronteira de armazenamento isolada do fornecedor R2.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

pub const MAX_OBJECT_BYTES: usize = 25 * 1024 * 1024;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ObjectKey(String);

impl ObjectKey {
    /// Cria uma chave opaca no servidor; nunca aceita caminho fornecido pelo cliente.
    pub fn generate() -> Self {
        Self(format!("objects/{}", Uuid::new_v4()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectVisibility {
    Private,
    PublicAfterReview,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObjectMetadata {
    pub owner_id: String,
    pub content_type: String,
    pub size_bytes: usize,
    pub sha256_hex: String,
    pub visibility: ObjectVisibility,
}

impl ObjectMetadata {
    pub fn validate(&self, bytes: &[u8]) -> Result<(), StorageError> {
        if self.owner_id.trim().is_empty() || self.owner_id.len() > 128 {
            return Err(StorageError::InvalidMetadata);
        }
        if bytes.is_empty() || bytes.len() > MAX_OBJECT_BYTES || bytes.len() != self.size_bytes {
            return Err(StorageError::InvalidSize);
        }
        if !allowed_content_type(&self.content_type) {
            return Err(StorageError::InvalidContentType);
        }
        if !content_signature_matches(&self.content_type, bytes) {
            return Err(StorageError::InvalidContentSignature);
        }
        if self.sha256_hex.len() != 64
            || !self.sha256_hex.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(StorageError::InvalidChecksum);
        }
        let actual_checksum = Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        if !actual_checksum.eq_ignore_ascii_case(&self.sha256_hex) {
            return Err(StorageError::ChecksumMismatch);
        }
        Ok(())
    }
}

fn allowed_content_type(content_type: &str) -> bool {
    matches!(
        content_type,
        "application/zip" | "image/jpeg" | "image/png" | "image/webp"
    )
}

fn content_signature_matches(content_type: &str, bytes: &[u8]) -> bool {
    match content_type {
        "application/zip" => bytes.starts_with(b"PK\x03\x04"),
        "image/jpeg" => bytes.starts_with(b"\xff\xd8\xff"),
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/webp" => bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP",
        _ => false,
    }
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum StorageError {
    #[error("metadados de objeto inválidos")]
    InvalidMetadata,
    #[error("tamanho de objeto inválido")]
    InvalidSize,
    #[error("tipo de arquivo não permitido")]
    InvalidContentType,
    #[error("assinatura do arquivo não corresponde ao tipo declarado")]
    InvalidContentSignature,
    #[error("checksum SHA-256 inválido")]
    InvalidChecksum,
    #[error("checksum do objeto não confere")]
    ChecksumMismatch,
    #[error("objeto não encontrado")]
    NotFound,
    #[error("acesso negado ao objeto")]
    Forbidden,
    #[error("objeto já existe")]
    AlreadyExists,
    #[error("falha no armazenamento")]
    Provider,
}

#[async_trait(?Send)]
pub trait ObjectStore {
    async fn put(
        &self,
        key: &ObjectKey,
        bytes: Vec<u8>,
        metadata: ObjectMetadata,
    ) -> Result<(), StorageError>;

    async fn get(&self, key: &ObjectKey, requester_id: &str) -> Result<Vec<u8>, StorageError>;

    async fn delete(&self, key: &ObjectKey, requester_id: &str) -> Result<(), StorageError>;
}

/// Armazenamento fake para testes de contrato; R2 deve implementar as mesmas regras.
#[cfg(test)]
pub struct MemoryObjectStore(
    std::cell::RefCell<std::collections::HashMap<ObjectKey, (Vec<u8>, ObjectMetadata)>>,
);

#[cfg(test)]
impl MemoryObjectStore {
    pub fn new() -> Self {
        Self(std::cell::RefCell::new(std::collections::HashMap::new()))
    }
}

#[cfg(test)]
impl Default for MemoryObjectStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[async_trait(?Send)]
impl ObjectStore for MemoryObjectStore {
    async fn put(
        &self,
        key: &ObjectKey,
        bytes: Vec<u8>,
        metadata: ObjectMetadata,
    ) -> Result<(), StorageError> {
        metadata.validate(&bytes)?;
        let mut objects = self.0.borrow_mut();
        if objects.contains_key(key) {
            return Err(StorageError::AlreadyExists);
        }
        objects.insert(key.clone(), (bytes, metadata));
        Ok(())
    }
    async fn get(&self, key: &ObjectKey, requester_id: &str) -> Result<Vec<u8>, StorageError> {
        let objects = self.0.borrow();
        let (bytes, metadata) = objects.get(key).ok_or(StorageError::NotFound)?;
        if metadata.visibility == ObjectVisibility::Private && metadata.owner_id != requester_id {
            return Err(StorageError::Forbidden);
        }
        Ok(bytes.clone())
    }
    async fn delete(&self, key: &ObjectKey, requester_id: &str) -> Result<(), StorageError> {
        let mut objects = self.0.borrow_mut();
        let (_, metadata) = objects.get(key).ok_or(StorageError::NotFound)?;
        if metadata.owner_id != requester_id {
            return Err(StorageError::Forbidden);
        }
        objects.remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_OBJECT_BYTES, MemoryObjectStore, ObjectKey, ObjectMetadata, ObjectStore,
        ObjectVisibility, StorageError,
    };
    use sha2::{Digest, Sha256};

    fn metadata(bytes: &[u8]) -> ObjectMetadata {
        ObjectMetadata {
            owner_id: "account-1".to_owned(),
            content_type: "image/png".to_owned(),
            size_bytes: bytes.len(),
            sha256_hex: Sha256::digest(bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            visibility: ObjectVisibility::Private,
        }
    }

    #[test]
    fn object_keys_are_server_generated_and_opaque() {
        let first = ObjectKey::generate();
        let second = ObjectKey::generate();
        assert_ne!(first, second);
        assert!(first.as_str().starts_with("objects/"));
    }

    #[test]
    fn metadata_rejects_client_controlled_content_and_size() {
        let bytes = b"\x89PNG\r\n\x1a\nimage";
        assert_eq!(metadata(bytes).validate(bytes), Ok(()));

        let mut invalid_type = metadata(bytes);
        invalid_type.content_type = "text/html".to_owned();
        assert_eq!(
            invalid_type.validate(bytes),
            Err(StorageError::InvalidContentType)
        );

        let mut invalid_size = metadata(bytes);
        invalid_size.size_bytes = MAX_OBJECT_BYTES + 1;
        assert_eq!(invalid_size.validate(bytes), Err(StorageError::InvalidSize));
    }

    #[test]
    fn metadata_rejects_malformed_checksum_and_missing_owner() {
        let bytes = b"\x89PNG\r\n\x1a\nimage";
        let mut invalid_checksum = metadata(bytes);
        invalid_checksum.sha256_hex = Sha256::digest(b"another image")
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            invalid_checksum.validate(bytes),
            Err(StorageError::ChecksumMismatch)
        );

        let mut malformed_checksum = metadata(bytes);
        malformed_checksum.sha256_hex = "bad".to_owned();
        assert_eq!(
            malformed_checksum.validate(bytes),
            Err(StorageError::InvalidChecksum)
        );

        let mut missing_owner = metadata(bytes);
        missing_owner.owner_id.clear();
        assert_eq!(
            missing_owner.validate(bytes),
            Err(StorageError::InvalidMetadata)
        );
    }

    #[test]
    fn metadata_rejects_bytes_that_differ_from_the_declared_checksum() {
        let bytes = b"\x89PNG\r\n\x1a\nimage";
        let mut mismatch = metadata(bytes);
        mismatch.sha256_hex = Sha256::digest(b"another image")
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            mismatch.validate(bytes),
            Err(StorageError::ChecksumMismatch)
        );
    }
    #[test]
    fn metadata_rejects_a_mismatched_file_signature() {
        let bytes = b"<html>not a png</html>";
        assert_eq!(
            metadata(bytes).validate(bytes),
            Err(StorageError::InvalidContentSignature)
        );
    }

    #[test]
    fn signatures_match_only_the_declared_allowed_format() {
        for (content_type, bytes) in [
            ("application/zip", &b"PK\x03\x04archive"[..]),
            ("image/jpeg", &b"\xff\xd8\xffimage"[..]),
            ("image/png", &b"\x89PNG\r\n\x1a\nimage"[..]),
            ("image/webp", &b"RIFFxxxxWEBPimage"[..]),
        ] {
            let mut object = metadata(bytes);
            object.content_type = content_type.to_owned();
            assert_eq!(object.validate(bytes), Ok(()));
            assert!(!super::content_signature_matches(content_type, b"bad"));
        }
        assert!(!super::content_signature_matches("text/plain", b"text"));
        assert!(!super::content_signature_matches(
            "image/webp",
            b"RIFFxxxxWXYZ"
        ));
    }

    #[tokio::test]
    async fn memory_store_enforces_visibility_and_owner_deletion() {
        let store = MemoryObjectStore::new();
        let key = ObjectKey::generate();
        let bytes = b"\x89PNG\r\n\x1a\nimage".to_vec();
        store
            .put(&key, bytes.clone(), metadata(&bytes))
            .await
            .unwrap();
        assert_eq!(
            store.put(&key, bytes.clone(), metadata(&bytes)).await,
            Err(StorageError::AlreadyExists)
        );
        assert_eq!(
            store.get(&key, "account-2").await,
            Err(StorageError::Forbidden)
        );
        assert_eq!(
            store.delete(&key, "account-2").await,
            Err(StorageError::Forbidden)
        );
        assert_eq!(store.get(&key, "account-1").await, Ok(bytes.clone()));
        store.delete(&key, "account-1").await.unwrap();
        assert_eq!(
            store.get(&key, "account-1").await,
            Err(StorageError::NotFound)
        );
    }

    #[tokio::test]
    async fn memory_store_rejects_invalid_content_before_storing() {
        let store = MemoryObjectStore::default();
        let key = ObjectKey::generate();
        let bytes = b"<html>not a png</html>".to_vec();
        assert_eq!(
            store.put(&key, bytes.clone(), metadata(&bytes)).await,
            Err(StorageError::InvalidContentSignature)
        );
        assert_eq!(
            store.get(&key, "account-1").await,
            Err(StorageError::NotFound)
        );
    }

    #[tokio::test]
    async fn reviewed_public_objects_are_readable_by_other_accounts() {
        let store = MemoryObjectStore::default();
        let key = ObjectKey::generate();
        let bytes = b"\x89PNG\r\n\x1a\nimage".to_vec();
        let mut public_metadata = metadata(&bytes);
        public_metadata.visibility = ObjectVisibility::PublicAfterReview;
        store
            .put(&key, bytes.clone(), public_metadata)
            .await
            .unwrap();
        assert_eq!(store.get(&key, "account-2").await, Ok(bytes));
    }
}
