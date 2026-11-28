// src/storage.rs
//! Persistencia segura en `.json`.
//!
//! Garantías:
//! * Escritura atómica: se escribe `data.json.tmp`, se fuerza a disco (`sync_all`)
//!   y recién entonces se renombra sobre `data.json`. Un corte de luz deja intacto
//!   el archivo anterior o el nuevo, nunca uno a medias.
//! * Antes de reemplazar, la versión vigente se copia a `data.json.bak`.
//! * Respaldos rotativos con fecha en `backups/` (se conservan los últimos 10).
//! * Si el JSON está dañado se conserva una copia `corrupt_*.json` y se intenta
//!   recuperar desde `.bak` y los respaldos, del más nuevo al más viejo.
//! * Las fotos de carátula se importan a `images/` (copia reducida a PNG, escritura
//!   atómica): el `.json` sólo guarda el nombre del archivo, nunca una ruta externa.

use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::domain::{AppData, SCHEMA_VERSION};

pub const APP_DIR_NAME: &str = "StockMain";
const DATA_FILE: &str = "data.json";
const TMP_FILE: &str = "data.json.tmp";
const BAK_FILE: &str = "data.json.bak";
const BACKUPS_DIR: &str = "backups";
const IMAGES_DIR: &str = "images";
const BACKUP_PREFIX: &str = "data_";
const CORRUPT_PREFIX: &str = "corrupt_";
pub const MAX_BACKUPS: usize = 10;
const ROTATING_INTERVAL: Duration = Duration::from_secs(30 * 60);
const MAX_CORRUPT_COPIES: usize = 10;
/// Lado máximo (px) de las fotos importadas: cuida memoria y tamaño en disco.
pub const IMAGE_MAX_SIDE: u32 = 512;
const IMAGE_MAX_BYTES: u64 = 25 * 1024 * 1024;
const IMAGE_MAX_DIMENSION: u32 = 16_000;
const IMAGE_MAX_ALLOC: u64 = 512 * 1024 * 1024;
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

/// Extensiones aceptadas al elegir una foto (para el diálogo de archivos).
pub fn image_extensions() -> &'static [&'static str] {
    &IMAGE_EXTENSIONS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// Extensión no admitida.
    Unsupported,
    /// El archivo (o sus dimensiones) superan los límites.
    TooLarge,
    /// No es una imagen válida.
    Decode(String),
    /// No se pudo leer o escribir.
    Io(String),
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(f, "unsupported"),
            Self::TooLarge => write!(f, "too large"),
            Self::Decode(e) | Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ImageError {}

fn img_io(e: std::io::Error) -> ImageError {
    ImageError::Io(e.to_string())
}

fn decode_limited(path: &Path) -> Result<image::DynamicImage, ImageError> {
    let len = fs::metadata(path).map_err(img_io)?.len();
    if len > IMAGE_MAX_BYTES {
        return Err(ImageError::TooLarge);
    }
    let mut reader = image::ImageReader::open(path)
        .map_err(img_io)?
        .with_guessed_format()
        .map_err(img_io)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(IMAGE_MAX_DIMENSION);
    limits.max_image_height = Some(IMAGE_MAX_DIMENSION);
    limits.max_alloc = Some(IMAGE_MAX_ALLOC);
    reader.limits(limits);
    reader.decode().map_err(|e| match e {
        image::ImageError::Limits(_) => ImageError::TooLarge,
        other => ImageError::Decode(other.to_string()),
    })
}

/// Importa una foto elegida por el usuario a `images_dir`: la decodifica (valida que sea
/// una imagen real), la reduce a `IMAGE_MAX_SIDE` px y la guarda como PNG con escritura
/// atómica. Devuelve el nombre de archivo a guardar en el `.json`.
pub fn import_image(images_dir: &Path, src: &Path) -> Result<String, ImageError> {
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        return Err(ImageError::Unsupported);
    }
    let mut img = decode_limited(src)?;
    if img.width() > IMAGE_MAX_SIDE || img.height() > IMAGE_MAX_SIDE {
        img = img.thumbnail(IMAGE_MAX_SIDE, IMAGE_MAX_SIDE);
    }
    let img = image::DynamicImage::ImageRgba8(img.to_rgba8());

    fs::create_dir_all(images_dir).map_err(img_io)?;
    let dest = unique_path(images_dir.join(format!("img_{}.png", timestamp())));
    let tmp = images_dir.join("import.tmp");
    let result = img
        .save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(|e| ImageError::Io(e.to_string()))
        .and_then(|()| fs::rename(&tmp, &dest).map_err(img_io));
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// Lee una imagen ya importada como RGBA: `(ancho, alto, bytes)`.
pub fn read_image_rgba(path: &Path) -> Result<(usize, usize, Vec<u8>), ImageError> {
    let rgba = decode_limited(path)?.to_rgba8();
    Ok((
        rgba.width() as usize,
        rgba.height() as usize,
        rgba.into_raw(),
    ))
}

#[derive(Debug)]
pub enum StorageError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse(String),
    TooNew(u32),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {}", path.display(), source),
            Self::Parse(e) => write!(f, "JSON: {e}"),
            Self::TooNew(v) => write!(f, "schema v{v} > v{SCHEMA_VERSION}"),
        }
    }
}

impl std::error::Error for StorageError {}

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> StorageError + '_ {
    move |source| StorageError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Resultado de la carga inicial.
#[derive(Debug, Clone, PartialEq)]
pub enum LoadStatus {
    /// No había datos: primer inicio.
    Fresh,
    /// Carga normal.
    Loaded,
    /// Se recuperó desde `source`. `corrupt_copy` es la copia del archivo dañado, si existía.
    Recovered {
        source: PathBuf,
        corrupt_copy: Option<PathBuf>,
    },
    /// El archivo estaba dañado y no había respaldo válido.
    Unrecoverable { corrupt_copy: Option<PathBuf> },
}

pub struct LoadOutcome {
    pub data: AppData,
    pub status: LoadStatus,
}

#[derive(Debug, Clone)]
pub struct BackupInfo {
    pub path: PathBuf,
    pub file_name: String,
}

pub struct Storage {
    dir: PathBuf,
    last_rotating: Option<Instant>,
}

fn parse(bytes: &[u8]) -> Result<AppData, StorageError> {
    let mut data: AppData =
        serde_json::from_slice(bytes).map_err(|e| StorageError::Parse(e.to_string()))?;
    if data.schema_version > SCHEMA_VERSION {
        return Err(StorageError::TooNew(data.schema_version));
    }
    data.schema_version = SCHEMA_VERSION;
    data.sanitize();
    Ok(data)
}

fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d_%H%M%S").to_string()
}

impl Storage {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            last_rotating: None,
        }
    }

    /// `%APPDATA%\StockMain` en Windows. Se puede forzar con `STOCKMAIN_DATA_DIR`.
    pub fn default_location() -> Self {
        let dir = std::env::var_os("STOCKMAIN_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| dirs::data_dir().map(|d| d.join(APP_DIR_NAME)))
            .unwrap_or_else(|| PathBuf::from(APP_DIR_NAME));
        Self::new(dir)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
    pub fn data_path(&self) -> PathBuf {
        self.dir.join(DATA_FILE)
    }
    pub fn backups_dir(&self) -> PathBuf {
        self.dir.join(BACKUPS_DIR)
    }
    /// Carpeta de las fotos de carátula.
    pub fn images_dir(&self) -> PathBuf {
        self.dir.join(IMAGES_DIR)
    }
    fn tmp_path(&self) -> PathBuf {
        self.dir.join(TMP_FILE)
    }
    fn bak_path(&self) -> PathBuf {
        self.dir.join(BAK_FILE)
    }

    /// Respaldos rotativos, del más nuevo al más viejo.
    pub fn list_backups(&self) -> Vec<BackupInfo> {
        let mut out: Vec<BackupInfo> = fs::read_dir(self.backups_dir())
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .filter_map(|e| {
                        let name = e.file_name().to_string_lossy().into_owned();
                        (name.starts_with(BACKUP_PREFIX) && name.ends_with(".json")).then(|| {
                            BackupInfo {
                                path: e.path(),
                                file_name: name,
                            }
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by(|a, b| b.file_name.cmp(&a.file_name));
        out
    }

    // ---------------------------------------------------------------- carga

    pub fn load(&mut self) -> LoadOutcome {
        let _ = fs::remove_file(self.tmp_path()); // resto de un guardado interrumpido
        let path = self.data_path();

        match fs::read(&path) {
            Ok(bytes) => match parse(&bytes) {
                Ok(data) => LoadOutcome {
                    data,
                    status: LoadStatus::Loaded,
                },
                Err(_) => {
                    let copy = self.preserve_corrupt(&path);
                    self.recover(copy)
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if self.bak_path().exists() || !self.list_backups().is_empty() {
                    self.recover(None)
                } else {
                    LoadOutcome {
                        data: AppData::default(),
                        status: LoadStatus::Fresh,
                    }
                }
            }
            // Error de lectura (permisos, etc.): no se toca el archivo.
            Err(_) => LoadOutcome {
                data: AppData::default(),
                status: LoadStatus::Unrecoverable { corrupt_copy: None },
            },
        }
    }

    /// Mueve el archivo dañado a `backups/corrupt_*.json` para no perderlo.
    fn preserve_corrupt(&self, path: &Path) -> Option<PathBuf> {
        let dir = self.backups_dir();
        fs::create_dir_all(&dir).ok()?;
        let dest = dir.join(format!("{CORRUPT_PREFIX}{}.json", timestamp()));
        let dest = unique_path(dest);
        fs::rename(path, &dest).ok().or_else(|| {
            fs::copy(path, &dest).ok()?;
            let _ = fs::remove_file(path);
            Some(())
        })?;
        self.prune_corrupt();
        Some(dest)
    }

    fn prune_corrupt(&self) {
        let mut files: Vec<PathBuf> = fs::read_dir(self.backups_dir())
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .filter(|e| e.file_name().to_string_lossy().starts_with(CORRUPT_PREFIX))
                    .map(|e| e.path())
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        while files.len() > MAX_CORRUPT_COPIES {
            let _ = fs::remove_file(files.remove(0));
        }
    }

    fn recover(&mut self, corrupt_copy: Option<PathBuf>) -> LoadOutcome {
        let mut candidates = vec![self.bak_path()];
        candidates.extend(self.list_backups().into_iter().map(|b| b.path));

        for cand in candidates {
            if let Ok(bytes) = fs::read(&cand)
                && let Ok(data) = parse(&bytes)
            {
                // Deja `data.json` válido de inmediato.
                if let Ok(bytes) = bytes_of(&data) {
                    let _ = self.write_atomic(&bytes);
                }
                return LoadOutcome {
                    data,
                    status: LoadStatus::Recovered {
                        source: cand,
                        corrupt_copy,
                    },
                };
            }
        }
        LoadOutcome {
            data: AppData::default(),
            status: LoadStatus::Unrecoverable { corrupt_copy },
        }
    }

    // -------------------------------------------------------------- guardado

    /// Guarda de forma segura (ver documentación del módulo).
    pub fn save(&mut self, data: &AppData) -> Result<(), StorageError> {
        // Primero se serializa: si falla, no se toca ningún archivo.
        let bytes = bytes_of(data)?;
        fs::create_dir_all(&self.dir).map_err(io_err(&self.dir))?;
        let main = self.data_path();

        if main.exists() {
            self.copy_to_bak(&main)?;
            let due = self
                .last_rotating
                .is_none_or(|t| t.elapsed() >= ROTATING_INTERVAL);
            if due {
                self.rotating_backup(&main)?;
            }
        }
        self.write_atomic(&bytes)
    }

    /// Crea un respaldo rotativo ahora (botón manual). Devuelve su ruta.
    pub fn backup_now(&mut self, data: &AppData) -> Result<PathBuf, StorageError> {
        // Asegura que el archivo vigente refleje el estado actual.
        self.save(data)?;
        self.rotating_backup(&self.data_path())
    }

    /// Lee un respaldo y valida que sea utilizable.
    pub fn read_backup(&self, path: &Path) -> Result<AppData, StorageError> {
        let bytes = fs::read(path).map_err(io_err(path))?;
        parse(&bytes)
    }

    fn write_atomic(&self, bytes: &[u8]) -> Result<(), StorageError> {
        fs::create_dir_all(&self.dir).map_err(io_err(&self.dir))?;
        let tmp = self.tmp_path();
        let main = self.data_path();
        let result = (|| {
            let mut f = File::create(&tmp).map_err(io_err(&tmp))?;
            f.write_all(bytes).map_err(io_err(&tmp))?;
            f.sync_all().map_err(io_err(&tmp))?;
            drop(f);
            fs::rename(&tmp, &main).map_err(io_err(&main))
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        } else {
            sync_dir(&self.dir);
        }
        result
    }

    fn copy_to_bak(&self, main: &Path) -> Result<(), StorageError> {
        let bak = self.bak_path();
        let bak_tmp = self.dir.join("data.json.bak.tmp");
        fs::copy(main, &bak_tmp).map_err(io_err(&bak_tmp))?;
        fs::rename(&bak_tmp, &bak).map_err(io_err(&bak))
    }

    fn rotating_backup(&mut self, main: &Path) -> Result<PathBuf, StorageError> {
        let dir = self.backups_dir();
        fs::create_dir_all(&dir).map_err(io_err(&dir))?;
        let dest = unique_path(dir.join(format!("{BACKUP_PREFIX}{}.json", timestamp())));
        fs::copy(main, &dest).map_err(io_err(&dest))?;
        self.last_rotating = Some(Instant::now());
        let backups = self.list_backups();
        for old in backups.into_iter().skip(MAX_BACKUPS) {
            let _ = fs::remove_file(old.path);
        }
        Ok(dest)
    }
}

/// Serializa los datos y verifica que el resultado se pueda volver a leer.
/// `serde_json` escribe `null` para NaN/infinito: sin esta verificación se guardaría un
/// archivo ilegible. Si falla, se devuelve error y NO se toca el disco.
fn bytes_of(data: &AppData) -> Result<Vec<u8>, StorageError> {
    let bytes = serde_json::to_vec_pretty(data).map_err(|e| StorageError::Parse(e.to_string()))?;
    serde_json::from_slice::<AppData>(&bytes).map_err(|e| StorageError::Parse(e.to_string()))?;
    Ok(bytes)
}

/// Si `path` existe, agrega `_1`, `_2`... antes de la extensión.
fn unique_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    (1..)
        .map(|n| path.with_file_name(format!("{stem}_{n}.{ext}")))
        .find(|p| !p.exists())
        .unwrap_or(path)
}

#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
}
#[cfg(not(unix))]
fn sync_dir(_dir: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::Theme;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "stockmain_test_{}_{}_{}",
            tag,
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn sample() -> AppData {
        let mut d = AppData::default();
        d.settings.currency.symbol = "Ñ$".into();
        d.stock.push(crate::domain::StockItem {
            number: 7,
            name: "Azúcar".into(),
            description: "Bolsa 1 kg".into(),
            quantity: 12.5,
            unit_price: 1890.55,
            min_stock: 3.0,
            image: "img_20260101_120000.png".into(),
        });
        d.products.push(crate::domain::Product {
            number: 3,
            name: "Pan".into(),
            description: "Pan lactal".into(),
            supplies: vec![crate::domain::products::SupplyUse {
                item_number: 7,
                quantity: 0.5,
            }],
            sale_price: 2500.0,
            image: String::new(),
            discounts: vec![crate::domain::products::QtyDiscount {
                min_quantity: 10.0,
                percent: 5.0,
            }],
        });
        d.view_modes.products = crate::domain::ViewMode::Tiles;
        d.view_modes.orders = crate::domain::ViewMode::Tiles;
        d.order_layout
            .custom
            .push(crate::domain::orders::CustomColumn {
                id: 1,
                name: "Entrega".into(),
                kind: crate::domain::orders::ColumnKind::Text,
            });
        let mut o = crate::domain::Order::blank(2);
        o.customer = "Ana".into();
        o.date = "2026-11-20".into();
        o.status = crate::domain::orders::OrderStatus::Deposit;
        o.deposit = 1000.0;
        o.adjustment = -50.0;
        o.lines.push(crate::domain::orders::OrderLine {
            product_number: 3,
            name: "Pan".into(),
            quantity: 2.0,
            unit_price: 2500.0,
            final_price: 4750.0,
            final_manual: false,
            discounts: vec![crate::domain::products::QtyDiscount {
                min_quantity: 2.0,
                percent: 5.0,
            }],
        });
        o.consumed.insert(1, 1.5);
        o.extras.insert(1, "Sábado".into());
        d.orders.push(o);
        d.suppliers.push(crate::domain::Supplier {
            id: 1,
            name: "Distribuidora Sur".into(),
            url: "sur.com.ar".into(),
            description: "Harinas".into(),
            contact: "11 5555-1234".into(),
        });
        d.scenarios.push(crate::domain::Scenario {
            id: 1,
            name: "Torta".into(),
            units: 8.0,
            lines: vec![crate::domain::calculator::CostLine {
                label: "Harina".into(),
                quantity: 2.0,
                unit_cost: 300.5,
            }],
            extras: vec![crate::domain::calculator::Extra {
                label: "Comisión".into(),
                kind: crate::domain::calculator::ExtraKind::PercentOfPrice,
                value: 5.0,
            }],
            mode: crate::domain::calculator::PricingMode::TargetMarkup,
            value: 40.0,
        });
        d.finance.push(crate::domain::FinanceEntry {
            id: 1,
            date: "2026-11-21".into(),
            category: crate::domain::finance::Category::StockPurchase,
            description: "Harina".into(),
            amount: 3500.5,
        });
        d.settings.theme = Theme::Dark;
        d
    }

    #[test]
    fn fresh_then_roundtrip() {
        let dir = temp_dir("rt");
        let mut st = Storage::new(dir.clone());
        let out = st.load();
        assert_eq!(out.status, LoadStatus::Fresh);
        st.save(&sample()).unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert_eq!(out.data, sample());
        assert!(!st.tmp_path().exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn second_save_creates_bak_and_one_rotating_backup() {
        let dir = temp_dir("bak");
        let mut st = Storage::new(dir.clone());
        st.save(&AppData::default()).unwrap();
        st.save(&sample()).unwrap();
        st.save(&sample()).unwrap();
        assert!(st.bak_path().exists());
        assert_eq!(st.list_backups().len(), 1); // limitado por intervalo
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_recovers_from_bak_and_keeps_copy() {
        let dir = temp_dir("corrupt");
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        st.save(&sample()).unwrap(); // genera .bak válido
        fs::write(st.data_path(), b"{ esto no es json").unwrap();
        let out = Storage::new(dir.clone()).load();
        match out.status {
            LoadStatus::Recovered {
                corrupt_copy: Some(c),
                ..
            } => assert!(c.exists()),
            other => panic!("estado inesperado: {other:?}"),
        }
        assert_eq!(out.data, sample());
        // data.json quedó válido
        assert_eq!(Storage::new(dir.clone()).load().status, LoadStatus::Loaded);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_without_backups_is_unrecoverable_but_preserved() {
        let dir = temp_dir("nobak");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(DATA_FILE), b"\x00\x01garbage").unwrap();
        let out = Storage::new(dir.clone()).load();
        match out.status {
            LoadStatus::Unrecoverable {
                corrupt_copy: Some(c),
            } => assert!(c.exists()),
            other => panic!("estado inesperado: {other:?}"),
        }
        assert_eq!(out.data, AppData::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn leftover_tmp_is_ignored_and_removed() {
        let dir = temp_dir("tmp");
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        fs::write(st.tmp_path(), b"{ parcial").unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert!(!st.tmp_path().exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_main_recovers_from_backup() {
        let dir = temp_dir("missing");
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        st.save(&sample()).unwrap();
        fs::remove_file(st.data_path()).unwrap();
        let out = Storage::new(dir.clone()).load();
        assert!(matches!(
            out.status,
            LoadStatus::Recovered {
                corrupt_copy: None,
                ..
            }
        ));
        assert_eq!(out.data, sample());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rotation_keeps_only_max_backups() {
        let dir = temp_dir("rot");
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        for _ in 0..(MAX_BACKUPS + 4) {
            st.backup_now(&sample()).unwrap();
        }
        assert_eq!(st.list_backups().len(), MAX_BACKUPS);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn newer_schema_is_not_overwritten_silently() {
        let dir = temp_dir("future");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(DATA_FILE), br#"{"schema_version": 999}"#).unwrap();
        let out = Storage::new(dir.clone()).load();
        match out.status {
            LoadStatus::Unrecoverable {
                corrupt_copy: Some(c),
            } => assert!(c.exists()),
            other => panic!("estado inesperado: {other:?}"),
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn read_backup_validates() {
        let dir = temp_dir("rb");
        let st = Storage::new(dir.clone());
        fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("x.json");
        fs::write(&bad, b"nope").unwrap();
        assert!(st.read_backup(&bad).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unserializable_data_never_touches_disk() {
        let dir = temp_dir("nan");
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        let before = fs::read(st.data_path()).unwrap();
        let mut bad = sample();
        bad.stock[0].quantity = f64::NAN;
        assert!(st.save(&bad).is_err());
        assert_eq!(fs::read(st.data_path()).unwrap(), before);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn v2_file_is_upgraded_and_keeps_stock() {
        let dir = temp_dir("v2");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(DATA_FILE),
            br#"{"schema_version":2,"stock":[{"number":4,"name":"Sal","unit_price":10}]}"#,
        )
        .unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert_eq!(out.data.schema_version, SCHEMA_VERSION);
        assert_eq!(out.data.stock[0].name, "Sal");
        assert!(out.data.products.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn product_with_nan_price_never_touches_disk() {
        let dir = temp_dir("nanprod");
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        let before = fs::read(st.data_path()).unwrap();
        let mut bad = sample();
        bad.products[0].sale_price = f64::NAN;
        assert!(st.save(&bad).is_err());
        assert_eq!(fs::read(st.data_path()).unwrap(), before);
        let _ = fs::remove_dir_all(dir);
    }

    fn write_png(path: &Path, w: u32, h: u32) {
        image::RgbaImage::from_pixel(w, h, image::Rgba([120, 120, 120, 255]))
            .save(path)
            .unwrap();
    }

    #[test]
    fn import_resizes_and_stores_png() {
        let dir = temp_dir("img");
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("foto.PNG");
        write_png(&src, 1200, 600);
        let images = dir.join("images");
        let name = import_image(&images, &src).unwrap();
        assert!(name.starts_with("img_") && name.ends_with(".png"));
        let (w, h, bytes) = read_image_rgba(&images.join(&name)).unwrap();
        assert_eq!((w, h), (512, 256));
        assert_eq!(bytes.len(), w * h * 4);
        assert!(!images.join("import.tmp").exists());
        // Dos importaciones seguidas no se pisan.
        let name2 = import_image(&images, &src).unwrap();
        assert_ne!(name, name2);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn small_images_are_not_upscaled() {
        let dir = temp_dir("imgsmall");
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("a.png");
        write_png(&src, 40, 30);
        let name = import_image(&dir.join("images"), &src).unwrap();
        let (w, h, _) = read_image_rgba(&dir.join("images").join(name)).unwrap();
        assert_eq!((w, h), (40, 30));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn import_rejects_bad_files() {
        let dir = temp_dir("imgbad");
        fs::create_dir_all(&dir).unwrap();
        let txt = dir.join("a.txt");
        fs::write(&txt, b"hola").unwrap();
        assert_eq!(
            import_image(&dir.join("images"), &txt),
            Err(ImageError::Unsupported)
        );
        let fake = dir.join("b.png");
        fs::write(&fake, b"esto no es un png").unwrap();
        assert!(matches!(
            import_image(&dir.join("images"), &fake),
            Err(ImageError::Decode(_))
        ));
        assert!(import_image(&dir.join("images"), &dir.join("no_existe.png")).is_err());
        assert!(read_image_rgba(&dir.join("no_existe.png")).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn v3_file_loads_with_default_views_and_no_images() {
        let dir = temp_dir("v3");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(DATA_FILE),
            br#"{"schema_version":3,"stock":[{"number":1,"name":"Sal","image":"../../x.png"}]}"#,
        )
        .unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert_eq!(out.data.view_modes, crate::domain::ViewModes::default());
        assert!(
            out.data.stock[0].image.is_empty(),
            "ruta insegura descartada"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn v4_file_loads_without_orders_and_orders_roundtrip() {
        let dir = temp_dir("v4");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(DATA_FILE), br#"{"schema_version":4,"stock":[]}"#).unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert!(out.data.orders.is_empty());
        assert_eq!(out.data.schema_version, SCHEMA_VERSION);
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        let back = Storage::new(dir.clone()).load().data;
        assert_eq!(back.orders, sample().orders);
        assert_eq!(back.order_layout, sample().order_layout);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn order_with_nan_never_touches_disk() {
        let dir = temp_dir("nanord");
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        let before = fs::read(st.data_path()).unwrap();
        let mut bad = sample();
        bad.orders[0].adjustment = f64::NAN;
        assert!(st.save(&bad).is_err());
        assert_eq!(fs::read(st.data_path()).unwrap(), before);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn v5_single_product_orders_are_migrated_to_lines() {
        let dir = temp_dir("v5");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(DATA_FILE),
            br#"{"schema_version":5,"orders":[{"number":1,"customer":"Luis","item":"Pan lactal","quantity":3,"unit_price":2500,"final_price":7000,"final_manual":true,"status":"delivered"}]}"#,
        )
        .unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        let o = &out.data.orders[0];
        assert_eq!(o.lines.len(), 1);
        assert_eq!(o.lines[0].name, "Pan lactal");
        assert_eq!(o.total(), 7000.0);
        assert_eq!(o.status, crate::domain::orders::OrderStatus::Completed);
        assert_eq!(out.data.view_modes.orders, crate::domain::ViewMode::Detail);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn v6_file_loads_and_finance_roundtrips_and_nan_is_rejected() {
        let dir = temp_dir("v6");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(DATA_FILE), br#"{"schema_version":6,"orders":[]}"#).unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert!(out.data.finance.is_empty());
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        assert_eq!(
            Storage::new(dir.clone()).load().data.finance,
            sample().finance
        );
        let before = fs::read(st.data_path()).unwrap();
        let mut bad = sample();
        bad.finance[0].amount = f64::NAN;
        assert!(st.save(&bad).is_err());
        assert_eq!(fs::read(st.data_path()).unwrap(), before);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn v7_file_loads_and_suppliers_scenarios_roundtrip() {
        let dir = temp_dir("v7");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(DATA_FILE), br#"{"schema_version":7,"finance":[]}"#).unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert!(out.data.suppliers.is_empty() && out.data.scenarios.is_empty());
        let mut st = Storage::new(dir.clone());
        st.save(&sample()).unwrap();
        let back = Storage::new(dir.clone()).load().data;
        assert_eq!(back.suppliers, sample().suppliers);
        assert_eq!(back.scenarios, sample().scenarios);
        let before = fs::read(st.data_path()).unwrap();
        let mut bad = sample();
        bad.scenarios[0].value = f64::NAN;
        assert!(st.save(&bad).is_err());
        assert_eq!(fs::read(st.data_path()).unwrap(), before);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn v8_file_loads_without_discounts_or_consumption() {
        let dir = temp_dir("v8");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(DATA_FILE),
            br#"{"schema_version":8,"products":[{"number":1,"name":"Torta","sale_price":100}],"orders":[{"number":1,"customer":"Ana","date":"2026-11-01","status":"cancelled","lines":[{"product_number":1,"name":"Torta","quantity":2,"unit_price":100,"final_price":200}]}]}"#,
        )
        .unwrap();
        let out = Storage::new(dir.clone()).load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert_eq!(out.data.schema_version, SCHEMA_VERSION);
        assert!(out.data.products[0].discounts.is_empty());
        let o = &out.data.orders[0];
        assert!(o.consumed.is_empty());
        assert_eq!(o.cancel_recovered, None);
        assert_eq!(o.total(), 200.0);
        let _ = fs::remove_dir_all(dir);
    }
}
