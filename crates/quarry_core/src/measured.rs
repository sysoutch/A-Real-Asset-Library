//! What only shows once a model is open, such as the size of an FBX.

use rusqlite::{params, Connection};
use serde::Deserialize;

use crate::assets::Source;
use crate::Result;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Measured {
    pub triangles: Option<i64>,
    pub vertices: Option<i64>,
    pub meshes: Option<i64>,
    pub materials: Option<i64>,
    pub animations: Option<i64>,
    pub bones: Option<i64>,
    pub size: Option<[f64; 3]>,
    pub in_meters: bool,
}

/// Remembers it, and uses it where the file does not say anything.
pub fn store(db: &Connection, source: &Source, found: &Measured) -> Result<()> {
    let side = |axis: usize| found.size.map(|size| size[axis]);
    db.prepare_cached(
        "INSERT OR REPLACE INTO measured (file_id, modified, triangles, vertices, meshes, materials,
             animations, bones, size_x, size_y, size_z, in_meters)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?
    .execute(params![
        source.file_id,
        source.modified,
        found.triangles,
        found.vertices,
        found.meshes,
        found.materials,
        found.animations,
        found.bones,
        side(0),
        side(1),
        side(2),
        found.in_meters,
    ])?;
    fill(db, source.file_id)
}

/// Fills the gaps of what was read from a file. What was measured on an older
/// version of the file does not count.
pub fn fill(db: &Connection, file_id: i64) -> Result<()> {
    const OF_NOW: &str = "FROM measured m JOIN files f ON f.id = m.file_id AND f.modified = m.modified
        WHERE m.file_id = ?1";
    db.prepare_cached(&format!("INSERT OR IGNORE INTO models (file_id) SELECT m.file_id {OF_NOW}"))?
        .execute([file_id])?;
    db.prepare_cached(&format!(
        "UPDATE models SET
             triangles = COALESCE(models.triangles, x.triangles),
             vertices = COALESCE(models.vertices, x.vertices),
             meshes = COALESCE(models.meshes, x.meshes),
             materials = COALESCE(models.materials, x.materials),
             animations = COALESCE(models.animations, x.animations),
             bones = COALESCE(models.bones, x.bones),
             in_meters = CASE WHEN models.size_x IS NULL THEN x.in_meters ELSE models.in_meters END,
             size_x = COALESCE(models.size_x, x.size_x),
             size_y = COALESCE(models.size_y, x.size_y),
             size_z = COALESCE(models.size_z, x.size_z)
         FROM (SELECT m.* {OF_NOW}) x WHERE models.file_id = x.file_id"
    ))?
    .execute([file_id])?;
    Ok(())
}
