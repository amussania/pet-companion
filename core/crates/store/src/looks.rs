//! How a pet is drawn, its favourite spot (F-06) and whether the first meeting has been played
//! (F-01).

use crate::error::StoreError;
use crate::store::Store;
use pet_model::{PetId, ScreenSpot, Species, TemplateId};
use rusqlite::{OptionalExtension, params};

/// A pet's look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// The species the person chose.
    pub species: Species,
    /// The body template to draw.
    pub template: TemplateId,
    /// The painting job on the backend, once one was started.
    pub painting_job_id: Option<String>,
    /// The painting's file name in the app's private art folder, once it has arrived.
    pub art_file: Option<String>,
    /// The favourite spot.
    pub spot: ScreenSpot,
    /// Whether the first meeting has been played.
    pub met: bool,
}

impl Store {
    /// Saves a pet's look, replacing the earlier one.
    pub fn save_look(&self, pet: &PetId, look: &Look) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO looks (pet_id, species, template_id, painting_job_id, art_file, spot_x, \
             spot_y, met) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             ON CONFLICT (pet_id) DO UPDATE SET species = excluded.species, \
             template_id = excluded.template_id, painting_job_id = excluded.painting_job_id, \
             art_file = excluded.art_file, spot_x = excluded.spot_x, spot_y = excluded.spot_y, \
             met = excluded.met",
            params![
                pet.as_str(),
                look.species.code(),
                look.template.as_str(),
                look.painting_job_id,
                look.art_file,
                look.spot.x(),
                look.spot.y(),
                look.met,
            ],
        )?;
        Ok(())
    }

    /// Loads a pet's look, or `None` if it was never saved.
    pub fn look(&self, pet: &PetId) -> Result<Option<Look>, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT species, template_id, painting_job_id, art_file, spot_x, spot_y, met \
                 FROM looks WHERE pet_id = ?1",
                params![pet.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, u16>(4)?,
                        r.get::<_, u16>(5)?,
                        r.get::<_, bool>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((species, template, painting_job_id, art_file, x, y, met)) = row else {
            return Ok(None);
        };
        Ok(Some(Look {
            species: Species::from_code(&species)?,
            template: TemplateId::new(template)?,
            painting_job_id,
            art_file,
            spot: ScreenSpot::new(x, y),
            met,
        }))
    }
}
