//! Storage analysis: walks a drive once (in a thread), keeps the size of every folder, the
//! largest files and the duplicate files (same size → same first/last 64 KB → same SHA-256).
//! Deleting = moving to the Recycle Bin (recoverable). Caches can be emptied (permanent, they rebuild).
//! System folders are never offered for deletion.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BinaryHeap, HashMap};
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const TOP_FILES: usize = 300;
const DUP_MIN: u64 = 1024 * 1024;

#[derive(Serialize, Clone, Default)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub modified: i64,
    pub protected: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct DupGroup {
    pub size: u64,
    pub paths: Vec<String>,
    /// a copy sits next to programs (.exe / .dll): it may be needed there, never pre-selected
    pub risky: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct TypeStat {
    pub kind: String,
    pub bytes: u64,
    pub count: u64,
}

#[derive(Serialize, Clone, Default)]
pub struct Progress {
    pub running: bool,
    pub phase: String,
    pub root: String,
    pub files: u64,
    pub bytes: u64,
    pub current: String,
}

#[derive(Serialize, Clone, Default)]
pub struct Summary {
    pub root: String,
    pub ts: i64,
    pub elapsed_ms: i64,
    pub files: u64,
    pub dirs: u64,
    pub bytes: u64,
    pub denied: u64,
    pub top_files: Vec<Entry>,
    pub top_dirs: Vec<Entry>,
    pub duplicates: Vec<DupGroup>,
    pub dup_waste: u64,
    pub types: Vec<TypeStat>,
}

struct State {
    progress: Progress,
    summary: Option<Summary>,
    dir_sizes: HashMap<PathBuf, u64>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
static CANCEL: AtomicBool = AtomicBool::new(false);

fn state() -> &'static Mutex<State> {
    STATE.get_or_init(|| Mutex::new(State { progress: Progress::default(), summary: None, dir_sizes: HashMap::new() }))
}

/// Folders that must never be deleted from here (Windows, programs, system data).
pub fn is_protected(p: &Path) -> bool {
    let s = p.to_string_lossy().to_lowercase().replace('/', "\\");
    let parts: Vec<&str> = s.trim_end_matches('\\').split('\\').collect();
    if parts.len() <= 1 {
        return true; // drive root
    }
    let top = parts[1];
    if ["windows", "program files", "program files (x86)", "programdata", "system volume information", "$recycle.bin", "recovery", "boot", "pagefile.sys", "hiberfil.sys", "swapfile.sys", "dumpstack.log.tmp"].contains(&top) {
        return true;
    }
    if top == "users" && parts.len() <= 3 {
        return true; // C:\Users and C:\Users\<name>
    }
    if top == "users" && parts.len() == 4 && parts[3] == "appdata" {
        return true;
    }
    false
}

/// Files whose duplicates are normal (games, programs, system): skipped for the duplicate search.
/// Duplicates only look at personal files (videos, images, music, archives, documents) outside
/// any program, launcher, game or driver folder: two identical files used by two different
/// programs (a DLL or data file shipped by two launchers) must never be offered for deletion.
fn skip_for_dups(p: &str) -> bool {
    let l = p.to_lowercase();
    let name = l.rsplit('\\').next().unwrap_or("");
    if !matches!(kind_of(name), "Vidéos" | "Images" | "Musique" | "Archives et images disque" | "Documents") {
        return true;
    }
    is_protected(Path::new(p))
        || [
            "\\saved games\\", "\\games\\", "\\launcher", "\\.gradle\\", "\\.minecraft\\", "\\lunarclient\\", "\\.vscode\\", "\\.codex\\",
            "\\ldplayer", "\\amd\\", "\\nvidia", "\\drivers\\", "\\steam\\", "\\site-packages\\", "\\venv\\", "\\.venv\\",
        ]
        .iter()
        .any(|x| l.contains(x))
        || ["\\windows\\", "\\program files", "\\programdata\\", "\\appdata\\", "\\steamapps\\", "\\epic games\\", "\\xboxgames\\", "\\riot games\\", "\\steamlibrary\\", "\\$recycle.bin\\", "\\.git\\", "\\node_modules\\", "\\target\\", "\\.cache\\", "\\.cargo\\", "\\.rustup\\"]
            .iter()
            .any(|x| l.contains(x))
}

/// True when the file's folder also holds programs or libraries (.exe, .dll): probably an
/// application's own folder.
fn next_to_programs(p: &str) -> bool {
    let Some(dir) = Path::new(p).parent() else { return false };
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten().take(500).any(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                n.ends_with(".exe") || n.ends_with(".dll")
            })
        })
        .unwrap_or(false)
}

fn kind_of(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "ts" => "Vidéos",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "raw" | "psd" | "tif" | "tiff" => "Images",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "wma" => "Musique",
        "zip" | "rar" | "7z" | "tar" | "gz" | "iso" | "img" | "xz" => "Archives et images disque",
        "exe" | "msi" | "dll" | "sys" => "Programmes",
        "pak" | "minizip" | "ucas" | "utoc" | "vpk" | "bundle" | "assets" | "bin" | "dat" | "big" | "forge" | "rpf" => "Données de jeux",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "odt" => "Documents",
        "log" | "tmp" | "dmp" | "etl" | "cab" => "Journaux et temporaires",
        _ => "Autres",
    }
}

pub fn progress() -> Progress {
    state().lock().unwrap().progress.clone()
}

pub fn summary() -> Option<Summary> {
    state().lock().unwrap().summary.clone()
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Small(std::cmp::Reverse<u64>, String, i64);

fn modified(md: &std::fs::Metadata) -> i64 {
    md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Start a scan of `root` in a background thread. `emit` receives progress about 4 times per second.
pub fn start(root: String, emit: Arc<dyn Fn(&Progress) + Send + Sync>) -> Result<(), String> {
    {
        let mut s = state().lock().unwrap();
        if s.progress.running {
            return Err("Une analyse est déjà en cours".into());
        }
        s.progress = Progress { running: true, phase: "Lecture des dossiers".into(), root: root.clone(), ..Default::default() };
    }
    CANCEL.store(false, Ordering::SeqCst);
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        let files = Arc::new(AtomicU64::new(0));
        let bytes = Arc::new(AtomicU64::new(0));
        let mut dir_sizes: HashMap<PathBuf, u64> = HashMap::new();
        let mut heap: BinaryHeap<Small> = BinaryHeap::new();
        let mut by_size: HashMap<u64, Vec<String>> = HashMap::new();
        let mut types: HashMap<&'static str, (u64, u64)> = HashMap::new();
        let (mut dirs, mut denied) = (0u64, 0u64);
        let mut last_emit = std::time::Instant::now();
        let root_path = PathBuf::from(&root);
        // iterative DFS; sizes are added to every ancestor once the file is seen
        let mut stack = vec![root_path.clone()];
        while let Some(dir) = stack.pop() {
            if CANCEL.load(Ordering::SeqCst) {
                break;
            }
            dirs += 1;
            let rd = match std::fs::read_dir(&dir) {
                Ok(r) => r,
                Err(_) => {
                    denied += 1;
                    continue;
                }
            };
            let mut local = 0u64;
            for e in rd.flatten() {
                let Ok(md) = e.metadata() else { continue };
                if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    continue; // junctions / symlinks: counted where they really live
                }
                let p = e.path();
                if md.is_dir() {
                    stack.push(p);
                    continue;
                }
                let len = md.len();
                local += len;
                files.fetch_add(1, Ordering::Relaxed);
                bytes.fetch_add(len, Ordering::Relaxed);
                let name = e.file_name().to_string_lossy().to_string();
                let t = types.entry(kind_of(&name)).or_default();
                t.0 += len;
                t.1 += 1;
                let ps = p.to_string_lossy().to_string();
                if heap.len() < TOP_FILES || heap.peek().map(|m| len > m.0 .0).unwrap_or(true) {
                    heap.push(Small(std::cmp::Reverse(len), ps.clone(), modified(&md)));
                    if heap.len() > TOP_FILES {
                        heap.pop();
                    }
                }
                if len >= DUP_MIN && !skip_for_dups(&ps) {
                    by_size.entry(len).or_default().push(ps);
                }
            }
            // add to this folder and all its parents up to the root
            let mut cur: Option<&Path> = Some(dir.as_path());
            while let Some(c) = cur {
                *dir_sizes.entry(c.to_path_buf()).or_default() += local;
                if c == root_path.as_path() {
                    break;
                }
                cur = c.parent();
            }
            if last_emit.elapsed().as_millis() > 250 {
                last_emit = std::time::Instant::now();
                let p = {
                    let mut s = state().lock().unwrap();
                    s.progress.files = files.load(Ordering::Relaxed);
                    s.progress.bytes = bytes.load(Ordering::Relaxed);
                    s.progress.current = dir.to_string_lossy().to_string();
                    s.progress.clone()
                };
                emit(&p);
            }
        }

        // duplicates
        let candidates: Vec<(u64, Vec<String>)> = by_size.into_iter().filter(|(_, v)| v.len() > 1).collect();
        let total_cand = candidates.len();
        let mut dups: Vec<DupGroup> = vec![];
        for (i, (size, paths)) in candidates.into_iter().enumerate() {
            if CANCEL.load(Ordering::SeqCst) {
                break;
            }
            if i % 20 == 0 {
                let p = {
                    let mut s = state().lock().unwrap();
                    s.progress.phase = format!("Recherche des doublons ({i}/{total_cand})");
                    s.progress.clone()
                };
                emit(&p);
            }
            let mut by_partial: HashMap<Vec<u8>, Vec<String>> = HashMap::new();
            for p in paths {
                if let Some(h) = partial_hash(&p, size) {
                    by_partial.entry(h).or_default().push(p);
                }
            }
            for (_, same) in by_partial.into_iter().filter(|(_, v)| v.len() > 1) {
                let mut by_full: HashMap<Vec<u8>, Vec<String>> = HashMap::new();
                for p in same {
                    if let Some(h) = full_hash(&p) {
                        by_full.entry(h).or_default().push(p);
                    }
                }
                for (_, g) in by_full.into_iter().filter(|(_, v)| v.len() > 1) {
                    let risky = g.iter().any(|p| next_to_programs(p));
                    dups.push(DupGroup { size, paths: g, risky });
                }
            }
        }
        dups.sort_by_key(|d| std::cmp::Reverse(d.size * (d.paths.len() as u64 - 1)));
        let dup_waste = dups.iter().map(|d| d.size * (d.paths.len() as u64 - 1)).sum();

        let mut top_files: Vec<Entry> = heap
            .into_iter()
            .map(|Small(std::cmp::Reverse(size), path, m)| Entry {
                name: Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                protected: is_protected(Path::new(&path)),
                path,
                size,
                is_dir: false,
                modified: m,
            })
            .collect();
        top_files.sort_by_key(|e| std::cmp::Reverse(e.size));
        let mut types: Vec<TypeStat> = types.into_iter().map(|(k, (b, c))| TypeStat { kind: k.into(), bytes: b, count: c }).collect();
        types.sort_by_key(|t| std::cmp::Reverse(t.bytes));
        let cancelled = CANCEL.load(Ordering::SeqCst);
        let summary = Summary {
            root: root.clone(),
            ts: crate::util::now_ms(),
            elapsed_ms: t0.elapsed().as_millis() as i64,
            files: files.load(Ordering::Relaxed),
            dirs,
            bytes: bytes.load(Ordering::Relaxed),
            denied,
            top_files,
            top_dirs: vec![],
            duplicates: dups.into_iter().take(500).collect(),
            dup_waste,
            types,
        };
        let p = {
            let mut s = state().lock().unwrap();
            s.dir_sizes = dir_sizes;
            let mut summary = summary;
            summary.top_dirs = children_of(&s.dir_sizes, &root_path);
            s.summary = Some(summary);
            s.progress.running = false;
            s.progress.phase = if cancelled { "Analyse interrompue".into() } else { "Terminé".into() };
            s.progress.clone()
        };
        emit(&p);
    });
    Ok(())
}

fn partial_hash(p: &str, size: u64) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 65536];
    let n = f.read(&mut buf).ok()?;
    h.update(&buf[..n]);
    if size > 131072 {
        f.seek(SeekFrom::End(-65536)).ok()?;
        let n = f.read(&mut buf).ok()?;
        h.update(&buf[..n]);
    }
    Some(h.finalize().to_vec())
}

fn full_hash(p: &str) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if CANCEL.load(Ordering::SeqCst) {
            return None;
        }
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().to_vec())
}

fn children_of(sizes: &HashMap<PathBuf, u64>, dir: &Path) -> Vec<Entry> {
    let mut v: Vec<Entry> = sizes
        .iter()
        .filter(|(p, _)| p.parent() == Some(dir))
        .map(|(p, s)| Entry {
            path: p.to_string_lossy().to_string(),
            name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            size: *s,
            is_dir: true,
            modified: 0,
            protected: is_protected(p),
        })
        .collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.size));
    v
}

/// Contents of one folder: sub-folders (sizes from the last scan) + its own files.
pub fn children(dir: &str) -> Vec<Entry> {
    let d = PathBuf::from(dir);
    let mut v = {
        let s = state().lock().unwrap();
        children_of(&s.dir_sizes, &d)
    };
    if let Ok(rd) = std::fs::read_dir(&d) {
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            if md.is_file() {
                let p = e.path();
                v.push(Entry {
                    name: e.file_name().to_string_lossy().to_string(),
                    protected: is_protected(&p),
                    path: p.to_string_lossy().to_string(),
                    size: md.len(),
                    is_dir: false,
                    modified: modified(&md),
                });
            }
        }
    }
    v.sort_by_key(|e| std::cmp::Reverse(e.size));
    v.truncate(400);
    v
}

/// Move files/folders to the Recycle Bin (the user can restore them from there).
pub fn recycle(paths: &[String]) -> Result<u64, String> {
    use windows::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW};
    let mut freed = 0u64;
    let mut list: Vec<u16> = vec![];
    for p in paths {
        let pb = PathBuf::from(p);
        if is_protected(&pb) {
            return Err(format!("{p} est un dossier système : suppression refusée"));
        }
        if !pb.exists() {
            continue;
        }
        freed += size_of_path(&pb);
        list.extend(p.encode_utf16());
        list.push(0);
    }
    if list.is_empty() {
        return Ok(0);
    }
    list.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(list.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 {
        return Err(format!("Windows a refusé la mise à la corbeille (code {r}) : fichier ouvert ou droits insuffisants"));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return Err("Opération interrompue".into());
    }
    // keep the scan result coherent
    {
        let mut s = state().lock().unwrap();
        if let Some(sum) = s.summary.as_mut() {
            sum.top_files.retain(|e| !paths.contains(&e.path));
            for g in sum.duplicates.iter_mut() {
                g.paths.retain(|x| !paths.contains(x));
            }
            sum.duplicates.retain(|g| g.paths.len() > 1);
            sum.dup_waste = sum.duplicates.iter().map(|d| d.size * (d.paths.len() as u64 - 1)).sum();
        }
        for p in paths {
            let pb = PathBuf::from(p);
            let sz = s.dir_sizes.remove(&pb);
            let removed = sz.unwrap_or_else(|| std::fs::metadata(&pb).map(|m| m.len()).unwrap_or(0));
            let mut cur = pb.parent().map(|x| x.to_path_buf());
            while let Some(c) = cur {
                if let Some(v) = s.dir_sizes.get_mut(&c) {
                    *v = v.saturating_sub(removed);
                }
                cur = c.parent().map(|x| x.to_path_buf());
            }
        }
    }
    Ok(freed)
}

pub fn size_of_path(p: &Path) -> u64 {
    let Ok(md) = std::fs::symlink_metadata(p) else { return 0 };
    if md.is_file() {
        return md.len();
    }
    let mut total = 0;
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                continue;
            }
            if md.is_dir() {
                stack.push(e.path());
            } else {
                total += md.len();
            }
        }
    }
    total
}

#[derive(Serialize, Clone, Default)]
pub struct CleanTarget {
    pub id: String,
    pub label: String,
    pub why: String,
    pub paths: Vec<String>,
    pub size: u64,
}

fn env(k: &str) -> String {
    std::env::var(k).unwrap_or_default()
}

/// Caches and temporary files that Windows / the apps rebuild by themselves.
pub fn clean_targets() -> Vec<CleanTarget> {
    let la = env("LOCALAPPDATA");
    let windir = env("WINDIR");
    let defs: Vec<(&str, &str, &str, Vec<String>)> = vec![
        ("temp", "Fichiers temporaires", "Laissés par les installations et les programmes. Ceux encore utilisés sont ignorés.", vec![env("TEMP"), format!(r"{windir}\Temp")]),
        ("dx", "Cache de shaders DirectX", "Reconstruit automatiquement au prochain lancement des jeux.", vec![format!(r"{la}\D3DSCache")]),
        ("amd", "Cache de shaders AMD", "Reconstruit par le pilote ; le premier chargement des jeux sera un peu plus long.", vec![format!(r"{la}\AMD\DxCache"), format!(r"{la}\AMD\DxcCache"), format!(r"{la}\AMD\VkCache"), format!(r"{la}\AMD\GLCache")]),
        ("wer", "Rapports de plantage Windows", "Copies des rapports d'erreur déjà traités.", vec![format!(r"{la}\CrashDumps"), r"C:\ProgramData\Microsoft\Windows\WER\ReportArchive".into(), format!(r"{la}\Microsoft\Windows\WER\ReportArchive")]),
        ("wu", "Téléchargements de Windows Update", "Fichiers d'installation des mises à jour déjà installées.", vec![format!(r"{windir}\SoftwareDistribution\Download")]),
        ("thumbs", "Miniatures de l'explorateur", "Aperçus des images, recréés quand vous ouvrez les dossiers.", vec![format!(r"{la}\Microsoft\Windows\Explorer")]),
    ];
    defs.into_iter()
        .map(|(id, label, why, paths)| {
            let paths: Vec<String> = paths.into_iter().filter(|p| !p.is_empty() && Path::new(p).exists()).collect();
            let size = paths.iter().map(|p| size_of_path(Path::new(p))).sum();
            CleanTarget { id: id.into(), label: label.into(), why: why.into(), paths, size }
        })
        .filter(|t| !t.paths.is_empty())
        .collect()
}

/// Empty a cache folder (contents only; files in use are skipped). Returns bytes freed.
pub fn clean(id: &str) -> Result<u64, String> {
    let t = clean_targets().into_iter().find(|t| t.id == id).ok_or("Emplacement inconnu")?;
    let mut freed = 0u64;
    for root in &t.paths {
        let Ok(rd) = std::fs::read_dir(root) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if id == "thumbs" && !e.file_name().to_string_lossy().to_lowercase().starts_with("thumbcache_") {
                continue;
            }
            let sz = size_of_path(&p);
            let ok = if p.is_dir() { std::fs::remove_dir_all(&p).is_ok() } else { std::fs::remove_file(&p).is_ok() };
            if ok {
                freed += sz;
            }
        }
    }
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protection() {
        assert!(is_protected(Path::new(r"C:\")));
        assert!(is_protected(Path::new(r"C:\Windows\System32")));
        assert!(is_protected(Path::new(r"C:\Program Files\Steam")));
        assert!(is_protected(Path::new(r"C:\Users\User")));
        assert!(is_protected(Path::new(r"C:\Users\User\AppData")));
        assert!(!is_protected(Path::new(r"C:\Users\User\Downloads\big.iso")));
        assert!(!is_protected(Path::new(r"D:\Films")));
        assert!(skip_for_dups(r"D:\SteamLibrary\steamapps\common\x.pak"));
        // programs' own files and launcher folders are never duplicate candidates
        assert!(skip_for_dups(r"D:\Outils\app\libfoo.dll"));
        assert!(skip_for_dups(r"D:\Riot\launcher\data\intro.mp4"));
        assert!(skip_for_dups(r"D:\Sauvegardes\replay.rpy"));
        assert!(!skip_for_dups(r"D:\Photos\vacances.jpg"));
        assert_eq!(kind_of("a.MKV"), "Vidéos");
    }
}
