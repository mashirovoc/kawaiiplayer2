use crate::db::{now, Db};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, ItemKey, Tag};
use rusqlite::params;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use walkdir::WalkDir;

pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "m4a", "aac", "flac", "wav", "aif", "aiff", "ogg", "oga", "opus", "wma", "alac"];
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "ts", "m2ts", "mts", "mpg", "mpeg"];

#[derive(Debug, Clone, Default)]
pub struct ScanProgress {
    pub scanned: usize,
    pub total: usize,
    pub added_or_updated: usize,
    pub missing: usize,
    pub finished: bool,
    pub cancelled: bool,
}

fn is_media(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| { let e = e.to_ascii_lowercase(); AUDIO_EXTENSIONS.contains(&e.as_str()) || VIDEO_EXTENSIONS.contains(&e.as_str()) }).unwrap_or(false)
}

pub fn is_video_path(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| VIDEO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false)
}

struct Existing {
    id: i64,
    size: i64,
    mtime: i64,
    missing: bool,
}

struct Parsed {
    title: String,
    artists: Vec<String>,
    album: String,
    album_artist: String,
    year: Option<i32>,
    track_no: u32,
    disc_no: u32,
    duration_ms: u64,
    picture: Option<Vec<u8>>,
}

fn parse_file(path: &Path) -> Parsed {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = Parsed {
        title: stem,
        artists: vec![],
        album: String::new(),
        album_artist: String::new(),
        year: None,
        track_no: 0,
        disc_no: 0,
        duration_ms: 0,
        picture: None,
    };
    let tagged = match lofty::read_from_path(path) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("タグ解析に失敗 {}: {e}", path.display());
            return out;
        }
    };
    out.duration_ms = tagged.properties().duration().as_millis() as u64;
    let tag: Option<&Tag> = tagged.primary_tag().or_else(|| tagged.first_tag());
    if let Some(t) = tag {
        if let Some(v) = t.title().filter(|s| !s.trim().is_empty()) {
            out.title = v.trim().to_string();
        }
        if let Some(v) = t.artist() {
            // 区切りは誤分割を避けるため `;` のみ
            out.artists = v.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        }
        out.album = t.album().map(|s| s.trim().to_string()).unwrap_or_default();
        out.album_artist = t.get_string(&ItemKey::AlbumArtist).map(|s| s.trim().to_string()).unwrap_or_default();
        out.year = t.year().map(|y| y as i32);
        out.track_no = t.track().unwrap_or(0);
        out.disc_no = t.disk().unwrap_or(0);
        out.picture = t
            .pictures()
            .iter()
            .find(|p| p.pic_type() == lofty::picture::PictureType::CoverFront)
            .or_else(|| t.pictures().first())
            .map(|p| p.data().to_vec());
    }
    out
}

fn mtime_of(md: &std::fs::Metadata) -> i64 {
    md.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn artist_id(db: &Db, cache: &mut HashMap<String, i64>, name: &str) -> rusqlite::Result<i64> {
    if let Some(&id) = cache.get(name) {
        return Ok(id);
    }
    db.conn.execute("INSERT OR IGNORE INTO artists(name, sort_name) VALUES(?1, ?2)", params![name, name.to_lowercase()])?;
    let id: i64 = db.conn.query_row("SELECT id FROM artists WHERE name=?1", params![name], |r| r.get(0))?;
    cache.insert(name.to_string(), id);
    Ok(id)
}

fn find_folder_cover(dir: &Path) -> Option<PathBuf> {
    for stem in ["cover", "folder", "front"] {
        for ext in ["jpg", "jpeg", "png"] {
            for cand in [format!("{stem}.{ext}"), format!("{}.{ext}", stem.to_uppercase()), format!("{}{}.{ext}", &stem[..1].to_uppercase(), &stem[1..])] {
                let p = dir.join(cand);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// アートワークをサムネイル化して cache/art/ に保存し、ファイル名を返す。
fn make_artwork(album_id: i64, picture: Option<&[u8]>, dir: &Path) -> Option<String> {
    let img = picture
        .and_then(|b| image::load_from_memory(b).ok())
        .or_else(|| find_folder_cover(dir).and_then(|p| image::open(p).ok()))?;
    let out_dir = kp_core::paths::cache_dir().join("art");
    std::fs::create_dir_all(&out_dir).ok()?;
    let name = format!("{album_id}.jpg");
    let thumb = img.thumbnail(400, 400).to_rgb8();
    thumb.save(out_dir.join(&name)).ok()?;
    Some(name)
}

/// 1フォルダをスキャンする。`db` はこのスレッド専用の接続 (`Db::reopen`)。
pub fn scan_folder(db: &Db, folder_id: i64, root: &Path, cancel: &AtomicBool, on_progress: &mut dyn FnMut(&ScanProgress)) -> rusqlite::Result<ScanProgress> {
    let mut prog = ScanProgress::default();

    // 1. 列挙
    let mut files: Vec<PathBuf> = Vec::new();
    for e in WalkDir::new(root).follow_links(false).into_iter().filter_map(|e| e.ok()) {
        if cancel.load(Ordering::Relaxed) {
            prog.cancelled = true;
            on_progress(&prog);
            return Ok(prog);
        }
        if e.file_type().is_file() && is_media(e.path()) {
            files.push(e.into_path());
        }
    }
    prog.total = files.len();
    on_progress(&prog);

    // 2. 既存行
    let mut existing: HashMap<String, Existing> = HashMap::new();
    {
        let mut st = db.conn.prepare("SELECT id, path, size, mtime, missing FROM media WHERE folder_id=?1")?;
        for r in st.query_map(params![folder_id], |r| {
            Ok((r.get::<_, String>(1)?, Existing { id: r.get(0)?, size: r.get(2)?, mtime: r.get(3)?, missing: r.get::<_, i64>(4)? != 0 }))
        })? {
            let (p, e) = r?;
            existing.insert(p, e);
        }
    }

    let mut artist_cache: HashMap<String, i64> = HashMap::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut tx = db.conn.unchecked_transaction()?;
    let t_now = now();

    for (n, path) in files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            prog.cancelled = true;
            break;
        }
        let key = path.to_string_lossy().into_owned();
        seen.insert(key.clone());
        prog.scanned = n + 1;
        let md = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let (size, mtime) = (md.len() as i64, mtime_of(&md));
        let ex = existing.get(&key);
        // 更新日時とサイズが変わらないファイルは再解析しない
        if let Some(e) = ex {
            if e.size == size && e.mtime == mtime {
                if e.missing {
                    db.conn.execute("UPDATE media SET missing=0 WHERE id=?1", params![e.id])?;
                }
                if n % 100 == 0 {
                    on_progress(&prog);
                }
                continue;
            }
        }
        let p = parse_file(path);
        // アルバムアーティストのタグがあればそれで集約。無ければ曲ごとのアーティストは使わず、同じフォルダ内の同名アルバムをまとめる。
        let album_artist_name = p.album_artist.clone();
        let album_dir = if album_artist_name.is_empty() { path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default() } else { String::new() };
        let album_id = if p.album.is_empty() {
            None
        } else {
            let aa = if album_artist_name.is_empty() { 0 } else { artist_id(db, &mut artist_cache, &album_artist_name)? };
            db.conn.execute("INSERT OR IGNORE INTO albums(title, album_artist_id, dir, year) VALUES(?1, ?2, ?3, ?4)", params![p.album, aa, album_dir, p.year])?;
            let (id, key): (i64, Option<String>) =
                db.conn.query_row("SELECT id, artwork_key FROM albums WHERE title=?1 AND album_artist_id=?2 AND dir=?3", params![p.album, aa, album_dir], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if p.year.is_some() {
                db.conn.execute("UPDATE albums SET year=COALESCE(year, ?2) WHERE id=?1", params![id, p.year])?;
            }
            if key.is_none() {
                if let Some(name) = make_artwork(id, p.picture.as_deref(), path.parent().unwrap_or(root)) {
                    db.conn.execute("UPDATE albums SET artwork_key=?2 WHERE id=?1", params![id, name])?;
                }
            }
            Some(id)
        };
        let media_id = match ex {
            Some(e) => {
                db.conn.execute(
                    "UPDATE media SET title=?2, album_id=?3, track_no=?4, disc_no=?5, duration_ms=?6, size=?7, mtime=?8, missing=0 WHERE id=?1",
                    params![e.id, p.title, album_id, p.track_no, p.disc_no, p.duration_ms as i64, size, mtime],
                )?;
                db.conn.execute("DELETE FROM media_artists WHERE media_id=?1", params![e.id])?;
                e.id
            }
            None => {
                db.conn.execute(
                    "INSERT INTO media(folder_id, path, kind, title, album_id, track_no, disc_no, duration_ms, size, mtime, added_at)
                     VALUES(?1,?2,?11,?3,?4,?5,?6,?7,?8,?9,?10)",
                    params![folder_id, key, p.title, album_id, p.track_no, p.disc_no, p.duration_ms as i64, size, mtime, t_now, if is_video_path(path) { "video" } else { "audio" }],
                )?;
                db.conn.last_insert_rowid()
            }
        };
        for (pos, name) in p.artists.iter().enumerate() {
            let aid = artist_id(db, &mut artist_cache, name)?;
            db.conn.execute("INSERT OR IGNORE INTO media_artists(media_id, artist_id, position) VALUES(?1,?2,?3)", params![media_id, aid, pos as i64])?;
        }
        prog.added_or_updated += 1;
        if prog.added_or_updated % 200 == 0 {
            tx.commit()?;
            tx = db.conn.unchecked_transaction()?;
        }
        if n % 20 == 0 {
            on_progress(&prog);
        }
    }

    // 3. 見つからないファイルは欠落にする (中断時は判定しない)
    if !prog.cancelled {
        for (path, e) in &existing {
            if !seen.contains(path) && !e.missing {
                db.conn.execute("UPDATE media SET missing=1 WHERE id=?1", params![e.id])?;
                prog.missing += 1;
            }
        }
        db.conn.execute("UPDATE folders SET last_scanned_at=?2 WHERE id=?1", params![folder_id, t_now])?;
    }
    tx.commit()?;
    db.cleanup_orphans()?;
    prog.finished = true;
    on_progress(&prog);
    Ok(prog)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn wav(path: &Path) {
        let (rate, n) = (8000u32, 4000u32);
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n * 2).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(n * 2).to_le_bytes());
        b.extend(std::iter::repeat(0u8).take((n * 2) as usize));
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn scan_rescan_missing_search() {
        let dir = std::env::temp_dir().join(format!("kp_lib_test_{}", std::process::id()));
        let music = dir.join("音楽");
        std::fs::create_dir_all(music.join("sub")).unwrap();
        wav(&music.join("あいうえお.wav"));
        wav(&music.join("sub").join("second.wav"));
        std::fs::write(music.join("note.txt"), "x").unwrap();

        let db = Db::open(&dir.join("t.db")).unwrap();
        let fid = db.add_folder(&music).unwrap();
        let cancel = AtomicBool::new(false);
        let p = scan_folder(&db, fid, &music, &cancel, &mut |_| {}).unwrap();
        assert_eq!((p.total, p.added_or_updated), (2, 2));

        // 変更なし → 再解析しない
        let p = scan_folder(&db, fid, &music, &cancel, &mut |_| {}).unwrap();
        assert_eq!(p.added_or_updated, 0);

        let snap = db.load_snapshot().unwrap();
        assert_eq!(snap.tracks.len(), 2);
        let hits = crate::search(&snap.tracks, "あいう");
        assert_eq!(hits.len(), 1);
        assert_eq!(snap.tracks[hits[0]].title, "あいうえお");
        assert!((snap.tracks[0].duration_ms as i64 - 500).abs() < 50);

        // お気に入りを付けた状態でファイル削除 → 欠落として保持
        let id = snap.tracks[hits[0]].id;
        db.set_favorite(id, true).unwrap();
        std::fs::remove_file(music.join("あいうえお.wav")).unwrap();
        let p = scan_folder(&db, fid, &music, &cancel, &mut |_| {}).unwrap();
        assert_eq!(p.missing, 1);
        let snap = db.load_snapshot().unwrap();
        let t = snap.track(id).unwrap();
        assert!(t.missing && t.favorite);

        // プレイリスト・キュー
        let pl = db.create_playlist("作業用").unwrap();
        db.set_playlist_items(pl, &[id]).unwrap();
        db.save_queue(&[id], None, Some(0)).unwrap();
        let snap = db.load_snapshot().unwrap();
        assert_eq!(snap.playlists[0].track_ids, vec![id]);
        assert_eq!(db.load_queue().unwrap().0, vec![id]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod album_tests {
    use super::*;
    use lofty::config::WriteOptions;
    use lofty::prelude::*;
    use lofty::tag::{Tag, TagType};
    use std::sync::atomic::AtomicBool;

    fn tagged_wav(path: &Path, artist: &str, album: &str) {
        let mut b = Vec::new();
        let n = 400u32;
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n * 2).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        for v in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 8000u32.to_le_bytes().to_vec(), 16000u32.to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec(), 16u16.to_le_bytes().to_vec()] {
            b.extend(v);
        }
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(n * 2).to_le_bytes());
        b.extend(std::iter::repeat(0u8).take((n * 2) as usize));
        std::fs::write(path, b).unwrap();
        let mut tag = Tag::new(TagType::Id3v2);
        tag.set_artist(artist.to_string());
        tag.set_album(album.to_string());
        tag.set_title("t".to_string());
        tag.save_to_path(path, WriteOptions::default()).unwrap();
    }

    #[test]
    fn same_folder_album_is_not_split_by_artist() {
        let dir = std::env::temp_dir().join(format!("kp_alb_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("m").join("comp")).unwrap();
        std::fs::create_dir_all(dir.join("m").join("other")).unwrap();
        tagged_wav(&dir.join("m/comp/1.wav"), "A", "Comp");
        tagged_wav(&dir.join("m/comp/2.wav"), "B", "Comp");
        tagged_wav(&dir.join("m/other/1.wav"), "C", "Comp"); // 別フォルダの同名アルバムは別物
        let db = Db::open(&dir.join("t.db")).unwrap();
        let fid = db.add_folder(&dir.join("m")).unwrap();
        scan_folder(&db, fid, &dir.join("m"), &AtomicBool::new(false), &mut |_| {}).unwrap();
        let snap = db.load_snapshot().unwrap();
        assert_eq!(snap.albums.len(), 2, "{:?}", snap.albums.iter().map(|a| (&a.title, &a.artist, a.track_ids.len())).collect::<Vec<_>>());
        let comp = snap.albums.iter().find(|a| a.track_ids.len() == 2).expect("2曲のアルバム");
        assert_eq!(comp.artist, "Various Artists");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// ライブラリに登録しないファイル (ドロップ・コマンドライン) のタグ情報。
#[derive(Debug, Clone, Default)]
pub struct Probed {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    /// 埋め込み画像またはフォルダの cover.jpg などから作ったサムネイル
    pub artwork: Option<PathBuf>,
}

/// タグ・長さ・アートワークを読む。アートワークは `art_dir` にサムネイル (JPEG) として保存する。
pub fn probe_file(path: &Path, art_dir: &Path) -> Probed {
    let p = parse_file(path);
    let mut artwork = None;
    if p.picture.is_some() || find_folder_cover(path.parent().unwrap_or(Path::new("."))).is_some() {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        path.hash(&mut h);
        let name = format!("ext_{:016x}.jpg", h.finish());
        let out = art_dir.join(&name);
        if out.exists() {
            artwork = Some(out);
        } else {
            let img = p
                .picture
                .as_deref()
                .and_then(|b| image::load_from_memory(b).ok())
                .or_else(|| find_folder_cover(path.parent().unwrap_or(Path::new("."))).and_then(|c| image::open(c).ok()));
            if let Some(img) = img {
                let _ = std::fs::create_dir_all(art_dir);
                if img.thumbnail(400, 400).to_rgb8().save(&out).is_ok() {
                    artwork = Some(out);
                }
            }
        }
    }
    Probed { title: p.title, artist: p.artists.join(", "), album: p.album, duration_ms: p.duration_ms, artwork }
}
