//! Pesquisa leve de apps (Menu Iniciar) e ficheiros (pastas do utilizador).
//! Sem índice nem processo em segundo plano: percorre só quando pesquisas.

use std::{collections::HashSet, fs, path::PathBuf};

pub struct Hit {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub sub: String,
}

fn norm(s: &str) -> String {
    s.to_lowercase()
}

fn kind_of(ext: &str) -> &'static str {
    match ext {
        "mp4" | "mkv" | "avi" | "mov" | "webm" => "Vídeo",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => "Imagem",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => "Áudio",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv" => "Documento",
        "zip" | "rar" | "7z" | "tar" | "gz" => "Arquivo",
        "exe" | "msi" | "lnk" => "Aplicação",
        _ => "Ficheiro",
    }
}

fn walk(root: PathBuf, max_depth: usize, budget: &mut usize, f: &mut dyn FnMut(&PathBuf, bool, &str)) {
    let mut stack = vec![(root, 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.starts_with('$') {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            let p = e.path();
            if ft.is_dir() {
                f(&p, true, &name);
                let low = norm(&name);
                if depth + 1 < max_depth && low != "node_modules" && low != "target" && low != "appdata" {
                    stack.push((p, depth + 1));
                }
            } else {
                f(&p, false, &name);
            }
        }
    }
}

pub fn search(q: &str) -> Vec<Hit> {
    let q = norm(q.trim());
    if q.is_empty() {
        return vec![];
    }
    let toks: Vec<&str> = q.split_whitespace().collect();
    let matches = |n: &str| toks.iter().all(|t| n.contains(t));
    let rank = |n: &str| -> u8 {
        if n.starts_with(&q) { 0 } else if n.contains(&format!(" {}", q)) { 1 } else { 2 }
    };

    let mut apps: Vec<(u8, Hit)> = vec![];
    let mut files: Vec<(u8, Hit)> = vec![];
    let mut seen = HashSet::new();
    let mut budget = 40_000usize;

    // Apps: atalhos do Menu Iniciar
    let mut start_dirs = vec![];
    if let Some(p) = std::env::var_os("PROGRAMDATA") {
        start_dirs.push(PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(p) = std::env::var_os("APPDATA") {
        start_dirs.push(PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    for d in start_dirs {
        walk(d, 3, &mut budget, &mut |p, is_dir, name| {
            if is_dir || !name.to_lowercase().ends_with(".lnk") {
                return;
            }
            let title = name[..name.len() - 4].to_string();
            let low = norm(&title);
            if matches(&low) && seen.insert(low.clone()) {
                apps.push((rank(&low), Hit { name: title, path: p.to_string_lossy().to_string(), kind: "app", sub: "Aplicação".into() }));
            }
        });
    }

    // Ficheiros e pastas
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let home = PathBuf::from(home);
        for sub in ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music"] {
            walk(home.join(sub), 4, &mut budget, &mut |p, is_dir, name| {
                let low = norm(name);
                if !matches(&low) {
                    return;
                }
                let parent = p.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                let (kind, label) = if is_dir {
                    ("folder", "Pasta".to_string())
                } else {
                    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    ("file", kind_of(&ext).to_string())
                };
                files.push((rank(&low), Hit { name: name.to_string(), path: p.to_string_lossy().to_string(), kind, sub: format!("{} · {}", label, parent) }));
            });
        }
    }

    apps.sort_by(|a, b| (a.0, a.1.name.len()).cmp(&(b.0, b.1.name.len())));
    files.sort_by(|a, b| (a.0, a.1.name.len()).cmp(&(b.0, b.1.name.len())));
    let mut out: Vec<Hit> = apps.into_iter().take(3).map(|x| x.1).collect();
    let room = 8 - out.len();
    out.extend(files.into_iter().take(room).map(|x| x.1));
    out
}
