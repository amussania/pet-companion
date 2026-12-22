//! Owner photos (F-03): upload, view through a signed link, delete.
//!
//! Photos are precious. They are checked from their bytes, stored privately under the owner's
//! account prefix with a random name, reached only through short-lived signed links, and never
//! logged (no bytes, no keys, no links). The owner can delete any photo at any time.

use crate::error::StudioError;
use crate::images::{self, ImageRejection};
use crate::{Studio, keys};
use time::OffsetDateTime;
use uuid::Uuid;

/// A stored photo.
#[derive(Debug, Clone)]
pub struct UploadedPhoto {
    /// Photo id.
    pub photo_id: Uuid,
    /// Its MIME type, read from the bytes.
    pub content_type: &'static str,
    /// Its size in bytes.
    pub byte_size: usize,
}

/// A photo as its owner sees it.
#[derive(Debug, Clone)]
pub struct PhotoView {
    /// Photo id.
    pub photo_id: Uuid,
    /// The pet it belongs to.
    pub pet_id: Uuid,
    /// MIME type.
    pub content_type: String,
    /// Size in bytes.
    pub byte_size: i32,
    /// When it was uploaded (UTC).
    pub uploaded_at: OffsetDateTime,
    /// A signed link that expires after the configured lifetime.
    pub url: String,
}

impl Studio {
    /// Stores a photo of `pet_id` for `account_id`.
    ///
    /// Refuses anything empty, over `max_photo_bytes`, not a JPEG, PNG or WebP by its magic
    /// bytes, or whose bytes disagree with the declared `Content-Type`. The row and the object
    /// are written together: the row first (inside a transaction that holds the account against
    /// deletion), then the object, then the commit; if the commit fails the object is removed.
    pub async fn upload_photo(
        &self,
        account_id: Uuid,
        pet_id: Uuid,
        declared_type: Option<&str>,
        bytes: Vec<u8>,
    ) -> Result<UploadedPhoto, StudioError> {
        let kind = images::check(&bytes, declared_type, self.config.max_photo_bytes).map_err(
            |r| match r {
                ImageRejection::Size => StudioError::PhotoTooLarge,
                ImageRejection::Type => StudioError::UnsupportedImage,
            },
        )?;
        let byte_size = bytes.len();
        let size_column = i32::try_from(byte_size).map_err(|_| StudioError::PhotoTooLarge)?;
        let photo_id = Uuid::new_v4();
        let key = keys::photo(account_id);

        let mut tx = self.pool.begin().await?;
        Self::lock_account(&mut tx, account_id).await?;
        let n = sqlx::query_file!("queries/count_pet_photos.sql", account_id, pet_id)
            .fetch_one(&mut *tx)
            .await?
            .n;
        if n >= self.config.max_photos_per_pet {
            return Err(StudioError::TooManyPhotos);
        }
        sqlx::query_file!(
            "queries/insert_photo.sql",
            photo_id,
            account_id,
            pet_id,
            key,
            kind.mime(),
            size_column,
            self.clock.now()
        )
        .execute(&mut *tx)
        .await?;
        self.ports
            .media
            .put(&key, bytes, kind.mime())
            .await
            .map_err(|e| StudioError::port("media store", e))?;
        if let Err(e) = tx.commit().await {
            if let Err(cleanup) = self.ports.media.delete(&key).await {
                tracing::warn!(error = ?cleanup, "photo object left after a failed commit");
            }
            return Err(e.into());
        }
        Ok(UploadedPhoto {
            photo_id,
            content_type: kind.mime(),
            byte_size,
        })
    }

    /// The owner's photo with a fresh signed link.
    pub async fn photo(&self, account_id: Uuid, photo_id: Uuid) -> Result<PhotoView, StudioError> {
        let row = sqlx::query_file!("queries/get_photo.sql", photo_id, account_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(StudioError::NotFound)?;
        Ok(PhotoView {
            photo_id: row.id,
            pet_id: row.pet_id,
            content_type: row.content_type,
            byte_size: row.byte_size,
            uploaded_at: row.uploaded_at,
            url: self.link(&row.object_key)?,
        })
    }

    /// Deletes the owner's photo: the object first, inside the transaction that deletes the row,
    /// so a storage failure leaves both in place and the owner can simply try again. Paintings
    /// made from it are kept (the owner deletes those separately if they wish).
    pub async fn delete_photo(&self, account_id: Uuid, photo_id: Uuid) -> Result<(), StudioError> {
        let mut tx = self.pool.begin().await?;
        let key = sqlx::query_file!("queries/delete_photo.sql", photo_id, account_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StudioError::NotFound)?
            .object_key;
        self.ports
            .media
            .delete(&key)
            .await
            .map_err(|e| StudioError::port("media store", e))?;
        tx.commit().await?;
        Ok(())
    }
}
