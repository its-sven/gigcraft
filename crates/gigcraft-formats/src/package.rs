//! GigCraft packages (`.gigcraft`): songs with their charts, notes, parts and
//! files, and setlists, in one file that another GigCraft imports in one step.
//!
//! A package is a ZIP file:
//!
//! ```text
//! gigcraft-package.json          what this is, who made it, how many songs
//! songs/<song id>/song.json      the song record (notes, parts, chart notes…)
//! songs/<song id>/chart.cho      the chart as ChordPro
//! songs/<song id>/files/<name>   its attachments (PDFs, images, recordings)
//! setlists/<setlist id>.json     a setlist
//! ```
//!
//! Records keep their ids, so importing the same package twice updates the
//! songs instead of adding them again.

use crate::FormatError;
use craft_zip::{Archive, Compression, Limits, Writer};
use gigcraft_model::{Attachment, Setlist, SetlistId, Song, SongId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Seek, Write};

/// File extension of packages.
pub const PACKAGE_EXTENSION: &str = "gigcraft";
/// Name of the manifest inside a package.
pub const PACKAGE_MANIFEST: &str = "gigcraft-package.json";
/// Largest package read (1 GiB).
pub const MAX_PACKAGE_BYTES: u64 = 1 << 30;
/// Largest file inside a package (500 MiB, the library's attachment limit).
pub const MAX_PACKAGE_FILE_BYTES: u64 = 500 << 20;
const MAX_ENTRIES: u64 = 50_000;
const MAX_RECORD_BYTES: u64 = 4 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Manifest {
    gigcraft_package: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    created_by: String,
    #[serde(default)]
    songs: usize,
    #[serde(default)]
    setlists: usize,
}

fn zip_err(e: craft_zip::Error) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

/// Writes a package, file by file (large attachments are streamed).
pub struct PackageWriter<W: Write + Seek> {
    zip: Writer<W>,
    name: String,
    songs: usize,
    setlists: usize,
}

impl<W: Write + Seek> std::fmt::Debug for PackageWriter<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackageWriter")
            .field("name", &self.name)
            .field("songs", &self.songs)
            .field("setlists", &self.setlists)
            .finish_non_exhaustive()
    }
}

impl<W: Write + Seek> PackageWriter<W> {
    /// A new package called `name` written to `out`.
    pub fn new(out: W, name: &str) -> Self {
        Self {
            zip: Writer::to_writer(out),
            name: name.to_string(),
            songs: 0,
            setlists: 0,
        }
    }

    /// A song record and its chart.
    pub fn add_song(&mut self, song: &Song, chart: &str) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(song).map_err(std::io::Error::other)?;
        let dir = format!("songs/{}", song.id);
        self.zip
            .add(&format!("{dir}/song.json"), &json, Compression::Deflated)
            .map_err(zip_err)?;
        self.zip
            .add(
                &format!("{dir}/chart.cho"),
                chart.as_bytes(),
                Compression::Deflated,
            )
            .map_err(zip_err)?;
        self.songs += 1;
        Ok(())
    }

    /// One attachment of a song, read from `input`.
    pub fn add_file(
        &mut self,
        song: SongId,
        name: &str,
        input: &mut dyn Read,
    ) -> std::io::Result<()> {
        if !Attachment::is_safe_name(name) {
            return Err(std::io::Error::other(format!("unsafe file name {name:?}")));
        }
        let compression = compression_for(name);
        self.zip
            .add_with(&format!("songs/{song}/files/{name}"), compression, |w| {
                std::io::copy(input, w).map(|_| ())
            })
            .map_err(zip_err)
    }

    /// A setlist.
    pub fn add_setlist(&mut self, list: &Setlist) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(list).map_err(std::io::Error::other)?;
        self.zip
            .add(
                &format!("setlists/{}.json", list.id),
                &json,
                Compression::Deflated,
            )
            .map_err(zip_err)?;
        self.setlists += 1;
        Ok(())
    }

    /// Write the manifest and close the package.
    pub fn finish(mut self) -> std::io::Result<W> {
        let manifest = Manifest {
            gigcraft_package: 1,
            name: self.name.clone(),
            created_by: format!("GigCraft {}", env!("CARGO_PKG_VERSION")),
            songs: self.songs,
            setlists: self.setlists,
        };
        let json = serde_json::to_vec_pretty(&manifest).map_err(std::io::Error::other)?;
        self.zip
            .add(PACKAGE_MANIFEST, &json, Compression::Deflated)
            .map_err(zip_err)?;
        self.zip.finish_into().map_err(zip_err)
    }
}

/// Audio, images and PDFs are already compressed.
fn compression_for(name: &str) -> Compression {
    const STORED: [&str; 14] = [
        "mp3", "m4a", "aac", "flac", "ogg", "opus", "pdf", "png", "jpg", "jpeg", "gif", "heic",
        "zip", "mp4",
    ];
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    if ext.is_some_and(|e| STORED.contains(&e.as_str())) {
        Compression::Stored
    } else {
        Compression::Deflated
    }
}

/// A song found in a package.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageSong {
    pub song: Song,
    pub chart: String,
    /// Attachments in the package, by name (read them with [`PackageReader::file`]).
    pub files: Vec<String>,
}

/// An opened package.
pub struct PackageReader<'a> {
    archive: Archive<'a>,
    pub name: String,
    pub created_by: String,
    pub songs: Vec<PackageSong>,
    pub setlists: Vec<Setlist>,
    /// Entries that could not be read.
    pub warnings: Vec<String>,
}

impl std::fmt::Debug for PackageReader<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackageReader")
            .field("name", &self.name)
            .field("songs", &self.songs.len())
            .field("setlists", &self.setlists.len())
            .finish_non_exhaustive()
    }
}

/// Does `bytes` look like a GigCraft package?
#[must_use]
pub fn is_package(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
        && Archive::open(bytes, limits()).is_ok_and(|a| a.contains(PACKAGE_MANIFEST))
}

fn limits() -> Limits {
    Limits {
        max_entries: MAX_ENTRIES,
        max_total_bytes: 2 * MAX_PACKAGE_BYTES,
    }
}

impl<'a> PackageReader<'a> {
    /// Open a package and read its records (files are read on demand).
    pub fn open(bytes: &'a [u8]) -> Result<Self, FormatError> {
        if bytes.len() as u64 > MAX_PACKAGE_BYTES {
            return Err(FormatError::TooLarge {
                size: bytes.len(),
                limit: MAX_PACKAGE_BYTES as usize,
            });
        }
        let invalid =
            |e: craft_zip::Error| FormatError::Invalid(format!("not a GigCraft package: {e}"));
        let mut archive = Archive::open(bytes, limits()).map_err(invalid)?;
        let manifest = archive
            .read(PACKAGE_MANIFEST, MAX_RECORD_BYTES)
            .map_err(invalid)?
            .ok_or_else(|| FormatError::Invalid("not a GigCraft package (no manifest)".into()))?;
        let manifest: Manifest = serde_json::from_slice(&manifest)
            .map_err(|e| FormatError::Invalid(format!("damaged package manifest: {e}")))?;
        if manifest.gigcraft_package > 1 {
            return Err(FormatError::Invalid(format!(
                "this package was made by a newer GigCraft ({}); please update",
                manifest.created_by
            )));
        }
        let names: Vec<String> = archive.names().map(|n| n.into_owned()).collect();
        let mut warnings = Vec::new();
        let mut songs: BTreeMap<SongId, PackageSong> = BTreeMap::new();
        let mut files: BTreeMap<SongId, Vec<String>> = BTreeMap::new();
        let mut setlists = Vec::new();
        for name in &names {
            let parts: Vec<&str> = name.split('/').collect();
            match parts.as_slice() {
                ["songs", id, "song.json"] => {
                    let Ok(id) = id.parse::<SongId>() else {
                        warnings.push(format!("{name}: not a song id"));
                        continue;
                    };
                    let record = archive.read(name, MAX_RECORD_BYTES).ok().flatten();
                    let song = record.and_then(|r| serde_json::from_slice::<Song>(&r).ok());
                    match song {
                        Some(song) if song.id == id => {
                            let chart_name = format!("songs/{id}/chart.cho");
                            let chart = archive
                                .read(&chart_name, crate::MAX_CHART_BYTES as u64)
                                .ok()
                                .flatten()
                                .map(|b| String::from_utf8_lossy(&b).into_owned())
                                .unwrap_or_default();
                            songs.insert(
                                id,
                                PackageSong {
                                    song,
                                    chart,
                                    files: Vec::new(),
                                },
                            );
                        }
                        _ => warnings.push(format!("{name}: could not be read")),
                    }
                }
                ["songs", id, "files", file] => {
                    if let Ok(id) = id.parse::<SongId>()
                        && Attachment::is_safe_name(file)
                    {
                        files.entry(id).or_default().push((*file).to_string());
                    } else {
                        warnings.push(format!("{name}: skipped"));
                    }
                }
                ["setlists", file] if file.ends_with(".json") => {
                    let record = archive.read(name, MAX_RECORD_BYTES).ok().flatten();
                    match record.and_then(|r| serde_json::from_slice::<Setlist>(&r).ok()) {
                        Some(list) => setlists.push(list),
                        None => warnings.push(format!("{name}: could not be read")),
                    }
                }
                _ => {}
            }
        }
        for (id, list) in files {
            if let Some(s) = songs.get_mut(&id) {
                s.files = list;
            }
        }
        // Keep the order the songs appear in the package's setlists, then the rest.
        let mut ordered = Vec::new();
        for list in &setlists {
            let ids = list
                .sets
                .iter()
                .flat_map(|s| &s.entries)
                .filter_map(|e| match e {
                    gigcraft_model::Entry::Song(e) => Some(e.song),
                    gigcraft_model::Entry::Break { .. } => None,
                });
            for id in ids {
                if let Some(s) = songs.remove(&id) {
                    ordered.push(s);
                }
            }
        }
        ordered.extend(songs.into_values());
        Ok(Self {
            archive,
            name: manifest.name,
            created_by: manifest.created_by,
            songs: ordered,
            setlists,
            warnings,
        })
    }

    /// The bytes of a song's attachment.
    pub fn file(&mut self, song: SongId, name: &str) -> Result<Vec<u8>, FormatError> {
        self.archive
            .read(
                &format!("songs/{song}/files/{name}"),
                MAX_PACKAGE_FILE_BYTES,
            )
            .map_err(|e| FormatError::Invalid(format!("{name}: {e}")))?
            .ok_or_else(|| FormatError::Invalid(format!("{name}: not in the package")))
    }

    /// Ids of the setlists in the package.
    #[must_use]
    pub fn setlist_ids(&self) -> Vec<SetlistId> {
        self.setlists.iter().map(|l| l.id).collect()
    }
}
