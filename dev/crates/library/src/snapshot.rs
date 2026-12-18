use crate::db::Db;
use kp_core::model::{Album, Artist, Folder, Playlist, Track};
use std::collections::HashMap;
use std::path::PathBuf;

/// ライブラリ全体のメモリ上のコピー。UI はこれを読むだけで、DB には触れない。
#[derive(Default, Clone)]
pub struct Snapshot {
    pub tracks: Vec<Track>,
    pub index: HashMap<i64, usize>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub folders: Vec<Folder>,
    pub playlists: Vec<Playlist>,
    /// お気に入りの追加日時 (media_id → 時刻)
    pub favorite_at: HashMap<i64, i64>,
    /// 再生位置 (media_id → ミリ秒)。動画の「続きから再生」に使う
    pub positions: HashMap<i64, u64>,
}

impl Snapshot {
    pub fn track(&self, id: i64) -> Option<&Track> {
        self.index.get(&id).and_then(|&i| self.tracks.get(i))
    }

    pub fn album(&self, id: i64) -> Option<&Album> {
        self.albums.iter().find(|a| a.id == id)
    }

    pub fn artist(&self, id: i64) -> Option<&Artist> {
        self.artists.iter().find(|a| a.id == id)
    }

    pub fn tracks_by_ids(&self, ids: &[i64]) -> Vec<Track> {
        ids.iter().filter_map(|id| self.track(*id).cloned()).collect()
    }

    pub fn artist_tracks(&self, artist_id: i64) -> Vec<&Track> {
        self.tracks.iter().filter(|t| t.artist_ids.contains(&artist_id)).collect()
    }

    pub fn artist_albums(&self, artist_id: i64) -> Vec<&Album> {
        self.albums
            .iter()
            .filter(|a| a.track_ids.iter().filter_map(|id| self.track(*id)).any(|t| t.artist_ids.contains(&artist_id)))
            .collect()
    }

    pub fn set_favorite(&mut self, id: i64, on: bool) {
        if let Some(&i) = self.index.get(&id) {
            self.tracks[i].favorite = on;
        }
        if on {
            self.favorite_at.insert(id, crate::db::now());
        } else {
            self.favorite_at.remove(&id);
        }
    }

    fn reindex(&mut self) {
        self.index = self.tracks.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
    }
}

impl Db {
    pub fn load_snapshot(&self) -> rusqlite::Result<Snapshot> {
        let c = &self.conn;
        let mut snap = Snapshot { folders: self.folders()?, playlists: self.playlists()?, ..Default::default() };

        let artist_names: HashMap<i64, (String, String)> = {
            let mut st = c.prepare("SELECT id, name, sort_name FROM artists")?;
            let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?))))?;
            rows.collect::<Result<_, _>>()?
        };
        let mut media_artists: HashMap<i64, Vec<i64>> = HashMap::new();
        {
            let mut st = c.prepare("SELECT media_id, artist_id FROM media_artists ORDER BY media_id, position")?;
            for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
                let (m, a) = r?;
                media_artists.entry(m).or_default().push(a);
            }
        }
        snap.favorite_at = self.favorite_times()?.into_iter().collect();
        {
            let mut st = c.prepare("SELECT media_id, position_ms FROM playback_state WHERE position_ms > 0")?;
            for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
                let (id, ms) = r?;
                snap.positions.insert(id, ms.max(0) as u64);
            }
        }

        let mut st = c.prepare(
            "SELECT m.id, m.path, m.title, m.album_id, COALESCE(a.title,''), m.track_no, m.disc_no,
                    m.duration_ms, m.added_at, m.missing, m.kind
             FROM media m
             JOIN folders f ON f.id = m.folder_id AND f.enabled = 1
             LEFT JOIN albums a ON a.id = m.album_id
             ORDER BY m.id",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
                r.get::<_, i64>(9)?,
                r.get::<_, String>(10)?,
            ))
        })?;
        for row in rows {
            let (id, path, title, album_id, album, track_no, disc_no, dur, added, missing, kind) = row?;
            let artist_ids = media_artists.remove(&id).unwrap_or_default();
            let artist = artist_ids.iter().filter_map(|a| artist_names.get(a).map(|n| n.0.as_str())).collect::<Vec<_>>().join(", ");
            let path = PathBuf::from(path);
            snap.tracks.push(Track {
                id,
                search_key: Track::build_search_key(&title, &artist, &album, &path),
                path,
                title,
                artist,
                artist_ids,
                album,
                album_id,
                track_no: track_no.max(0) as u32,
                disc_no: disc_no.max(0) as u32,
                duration_ms: dur.max(0) as u64,
                added_at: added,
                favorite: snap.favorite_at.contains_key(&id),
                missing: missing != 0,
                kind: kp_core::model::MediaKind::parse(&kind),
                artwork: None,
            });
        }
        snap.reindex();

        // アルバム
        let art_dir = kp_core::paths::cache_dir().join("art");
        let mut by_album: HashMap<i64, Vec<usize>> = HashMap::new();
        for (i, t) in snap.tracks.iter().enumerate() {
            if let Some(a) = t.album_id {
                by_album.entry(a).or_default().push(i);
            }
        }
        let mut st = c.prepare("SELECT id, title, album_artist_id, year, artwork_key FROM albums")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, Option<String>>(4)?)))?;
        for row in rows {
            let (id, title, aa, year, key) = row?;
            let Some(mut idxs) = by_album.remove(&id) else { continue };
            idxs.sort_by(|&a, &b| {
                let (ta, tb) = (&snap.tracks[a], &snap.tracks[b]);
                (ta.disc_no, ta.track_no, &ta.title).cmp(&(tb.disc_no, tb.track_no, &tb.title))
            });
            let artist = match artist_names.get(&aa) {
                Some(n) => n.0.clone(),
                // アルバムアーティストのタグが無い場合: 全曲が同じアーティストならそれ、違えば Various Artists
                None => {
                    let mut names = idxs.iter().map(|&i| snap.tracks[i].artist.as_str()).filter(|s| !s.is_empty());
                    match names.next() {
                        Some(first) if names.all(|n| n == first) => first.to_string(),
                        Some(_) => "Various Artists".to_string(),
                        None => String::new(),
                    }
                }
            };
            snap.albums.push(Album {
                id,
                title,
                artist,
                year: year.map(|y| y as i32),
                artwork: key.map(|k| art_dir.join(k)).filter(|p| p.exists()),
                added_at: idxs.iter().map(|&i| snap.tracks[i].added_at).min().unwrap_or(0),
                duration_ms: idxs.iter().map(|&i| snap.tracks[i].duration_ms).sum(),
                track_ids: idxs.iter().map(|&i| snap.tracks[i].id).collect(),
            });
        }
        snap.albums.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));

        let mut artists: Vec<Artist> = artist_names.into_iter().map(|(id, (name, sort_name))| Artist { id, name, sort_name }).collect();
        // トラックにもアルバムアーティストにも使われていないものは除外
        let used: std::collections::HashSet<i64> = snap.tracks.iter().flat_map(|t| t.artist_ids.iter().copied()).collect();
        artists.retain(|a| used.contains(&a.id));
        artists.sort_by(|a, b| a.sort_name.cmp(&b.sort_name));
        snap.artists = artists;
        Ok(snap)
    }
}

/// 部分一致検索 (空白区切りの全語が、タイトル・アーティスト・アルバム・ファイル名のどこかに含まれる)。
pub fn search(tracks: &[Track], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..tracks.len()).collect();
    }
    let terms: Vec<&str> = q.split_whitespace().collect();
    tracks.iter().enumerate().filter(|(_, t)| terms.iter().all(|w| t.search_key.contains(w))).map(|(i, _)| i).collect()
}
