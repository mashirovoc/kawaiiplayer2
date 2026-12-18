use kp_core::model::{Folder, Playlist};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

const SCHEMA_VERSION: i32 = 2;

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub struct Db {
    pub(crate) conn: Connection,
    pub(crate) path: PathBuf,
}

pub(crate) fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    Ok(())
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Db> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let conn = Connection::open(path)?;
        configure(&conn)?;
        let db = Db { conn, path: path.to_path_buf() };
        db.migrate()?;
        Ok(db)
    }

    /// 別スレッド (スキャン等) 用に同じDBへ新しい接続を開く。
    pub fn reopen(&self) -> rusqlite::Result<Db> {
        let conn = Connection::open(&self.path)?;
        configure(&conn)?;
        Ok(Db { conn, path: self.path.clone() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn migrate(&self) -> rusqlite::Result<()> {
        let v: i32 = self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if v < 1 {
            self.conn.execute_batch(
                "BEGIN;
                CREATE TABLE folders(
                    id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE,
                    enabled INTEGER NOT NULL DEFAULT 1, last_scanned_at INTEGER);
                CREATE TABLE artists(
                    id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, sort_name TEXT NOT NULL);
                CREATE TABLE albums(
                    id INTEGER PRIMARY KEY, title TEXT NOT NULL,
                    album_artist_id INTEGER NOT NULL DEFAULT 0, year INTEGER, artwork_key TEXT,
                    UNIQUE(title, album_artist_id));
                CREATE TABLE media(
                    id INTEGER PRIMARY KEY, folder_id INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
                    path TEXT NOT NULL UNIQUE, kind TEXT NOT NULL DEFAULT 'audio', title TEXT NOT NULL,
                    album_id INTEGER REFERENCES albums(id) ON DELETE SET NULL,
                    track_no INTEGER NOT NULL DEFAULT 0, disc_no INTEGER NOT NULL DEFAULT 0,
                    duration_ms INTEGER NOT NULL DEFAULT 0, size INTEGER NOT NULL DEFAULT 0,
                    mtime INTEGER NOT NULL DEFAULT 0, added_at INTEGER NOT NULL, missing INTEGER NOT NULL DEFAULT 0);
                CREATE INDEX media_folder ON media(folder_id);
                CREATE INDEX media_album ON media(album_id);
                CREATE TABLE media_artists(
                    media_id INTEGER NOT NULL REFERENCES media(id) ON DELETE CASCADE,
                    artist_id INTEGER NOT NULL REFERENCES artists(id) ON DELETE CASCADE,
                    position INTEGER NOT NULL, PRIMARY KEY(media_id, artist_id));
                CREATE TABLE favorites(
                    media_id INTEGER PRIMARY KEY REFERENCES media(id) ON DELETE CASCADE, added_at INTEGER NOT NULL);
                CREATE TABLE playlists(
                    id INTEGER PRIMARY KEY, name TEXT NOT NULL, position INTEGER NOT NULL,
                    created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
                CREATE TABLE playlist_items(
                    id INTEGER PRIMARY KEY, playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                    media_id INTEGER NOT NULL REFERENCES media(id) ON DELETE CASCADE, position INTEGER NOT NULL);
                CREATE INDEX playlist_items_pl ON playlist_items(playlist_id, position);
                CREATE TABLE queue_items(
                    position INTEGER PRIMARY KEY, media_id INTEGER NOT NULL REFERENCES media(id) ON DELETE CASCADE,
                    original_position INTEGER);
                CREATE TABLE playback_state(
                    media_id INTEGER PRIMARY KEY REFERENCES media(id) ON DELETE CASCADE,
                    position_ms INTEGER NOT NULL DEFAULT 0, played_at INTEGER, play_count INTEGER NOT NULL DEFAULT 0);
                CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
                COMMIT;",
            )?;
        }
        if v < 2 {
            // アルバムの集約キーを (タイトル, アルバムアーティスト, フォルダ) に変更。
            // アルバムアーティストのタグが無い曲は、同じフォルダ内の同名アルバムをまとめる。
            // 全曲を再解析させるため mtime を 0 に戻す。
            self.conn.execute_batch(
                "BEGIN;
                UPDATE media SET album_id=NULL, mtime=0;
                DROP TABLE albums;
                CREATE TABLE albums(
                    id INTEGER PRIMARY KEY, title TEXT NOT NULL,
                    album_artist_id INTEGER NOT NULL DEFAULT 0, dir TEXT NOT NULL DEFAULT '',
                    year INTEGER, artwork_key TEXT,
                    UNIQUE(title, album_artist_id, dir));
                COMMIT;",
            )?;
        }
        self.conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(())
    }

    // ---- フォルダ ----

    pub fn folders(&self) -> rusqlite::Result<Vec<Folder>> {
        let mut st = self.conn.prepare("SELECT id, path, enabled, last_scanned_at FROM folders ORDER BY id")?;
        let rows = st.query_map([], |r| {
            Ok(Folder { id: r.get(0)?, path: PathBuf::from(r.get::<_, String>(1)?), enabled: r.get::<_, i64>(2)? != 0, last_scanned_at: r.get(3)? })
        })?;
        rows.collect()
    }

    pub fn add_folder(&self, path: &Path) -> rusqlite::Result<i64> {
        let p = path.to_string_lossy();
        self.conn.execute("INSERT OR IGNORE INTO folders(path) VALUES(?1)", params![p])?;
        self.conn.query_row("SELECT id FROM folders WHERE path=?1", params![p], |r| r.get(0))
    }

    /// ライブラリから除外するだけ。ファイルは削除しない。
    pub fn remove_folder(&self, id: i64) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM folders WHERE id=?1", params![id])?;
        self.cleanup_orphans()
    }

    pub fn set_folder_enabled(&self, id: i64, enabled: bool) -> rusqlite::Result<()> {
        self.conn.execute("UPDATE folders SET enabled=?2 WHERE id=?1", params![id, enabled as i64])?;
        Ok(())
    }

    pub(crate) fn cleanup_orphans(&self) -> rusqlite::Result<()> {
        self.conn.execute_batch(
            "DELETE FROM albums WHERE id NOT IN (SELECT DISTINCT album_id FROM media WHERE album_id IS NOT NULL);
             DELETE FROM artists WHERE id NOT IN (SELECT artist_id FROM media_artists)
                AND id NOT IN (SELECT album_artist_id FROM albums);",
        )
    }

    // ---- お気に入り ----

    pub fn set_favorite(&self, media_id: i64, on: bool) -> rusqlite::Result<()> {
        if on {
            self.conn.execute("INSERT OR IGNORE INTO favorites(media_id, added_at) VALUES(?1, ?2)", params![media_id, now()])?;
        } else {
            self.conn.execute("DELETE FROM favorites WHERE media_id=?1", params![media_id])?;
        }
        Ok(())
    }

    /// お気に入りの追加日 (media_id, added_at)
    pub fn favorite_times(&self) -> rusqlite::Result<Vec<(i64, i64)>> {
        let mut st = self.conn.prepare("SELECT media_id, added_at FROM favorites")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect()
    }

    // ---- プレイリスト ----

    pub fn playlists(&self) -> rusqlite::Result<Vec<Playlist>> {
        let mut st = self.conn.prepare("SELECT id, name, position FROM playlists ORDER BY position, id")?;
        let mut v: Vec<Playlist> =
            st.query_map([], |r| Ok(Playlist { id: r.get(0)?, name: r.get(1)?, position: r.get(2)?, track_ids: vec![] }))?.collect::<Result<_, _>>()?;
        let mut st = self.conn.prepare("SELECT playlist_id, media_id FROM playlist_items ORDER BY playlist_id, position")?;
        let items = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for it in items {
            let (pid, mid) = it?;
            if let Some(p) = v.iter_mut().find(|p| p.id == pid) {
                p.track_ids.push(mid);
            }
        }
        Ok(v)
    }

    pub fn create_playlist(&self, name: &str) -> rusqlite::Result<i64> {
        let pos: i64 = self.conn.query_row("SELECT COALESCE(MAX(position)+1, 0) FROM playlists", [], |r| r.get(0))?;
        let t = now();
        self.conn.execute("INSERT INTO playlists(name, position, created_at, updated_at) VALUES(?1,?2,?3,?3)", params![name, pos, t])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> rusqlite::Result<()> {
        self.conn.execute("UPDATE playlists SET name=?2, updated_at=?3 WHERE id=?1", params![id, name, now()])?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM playlists WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn duplicate_playlist(&self, id: i64, new_name: &str) -> rusqlite::Result<i64> {
        let new_id = self.create_playlist(new_name)?;
        self.conn.execute(
            "INSERT INTO playlist_items(playlist_id, media_id, position)
             SELECT ?2, media_id, position FROM playlist_items WHERE playlist_id=?1",
            params![id, new_id],
        )?;
        Ok(new_id)
    }

    /// プレイリストの並び順 (id の並び) を保存する。
    pub fn reorder_playlists(&self, ids: &[i64]) -> rusqlite::Result<()> {
        for (i, id) in ids.iter().enumerate() {
            self.conn.execute("UPDATE playlists SET position=?2 WHERE id=?1", params![id, i as i64])?;
        }
        Ok(())
    }

    /// 項目を丸ごと保存し直す (追加・削除・並べ替え共通)。
    pub fn set_playlist_items(&self, id: i64, media_ids: &[i64]) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM playlist_items WHERE playlist_id=?1", params![id])?;
        {
            let mut st = tx.prepare("INSERT INTO playlist_items(playlist_id, media_id, position) VALUES(?1,?2,?3)")?;
            for (i, m) in media_ids.iter().enumerate() {
                st.execute(params![id, m, i as i64])?;
            }
        }
        tx.execute("UPDATE playlists SET updated_at=?2 WHERE id=?1", params![id, now()])?;
        tx.commit()
    }

    // ---- キュー・再生状態 ----

    pub fn save_queue(&self, ids: &[i64], original: Option<&[i64]>, current: Option<usize>) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM queue_items", [])?;
        {
            let mut st = tx.prepare("INSERT INTO queue_items(position, media_id, original_position) VALUES(?1,?2,?3)")?;
            for (i, m) in ids.iter().enumerate() {
                let op = original.and_then(|o| o.iter().position(|x| x == m)).map(|p| p as i64);
                st.execute(params![i as i64, m, op])?;
            }
        }
        tx.execute("INSERT OR REPLACE INTO meta(key, value) VALUES('queue_current', ?1)", params![current.map(|c| c as i64).unwrap_or(-1).to_string()])?;
        tx.execute("INSERT OR REPLACE INTO meta(key, value) VALUES('queue_shuffled', ?1)", params![(original.is_some() as i32).to_string()])?;
        tx.commit()
    }

    /// (media_id 列, 現在位置, 元の並び順 (シャッフル中のみ))
    pub fn load_queue(&self) -> rusqlite::Result<(Vec<i64>, Option<usize>, Option<Vec<i64>>)> {
        let mut st = self.conn.prepare("SELECT media_id, original_position FROM queue_items ORDER BY position")?;
        let rows: Vec<(i64, Option<i64>)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let cur = self.meta("queue_current")?.and_then(|s| s.parse::<i64>().ok()).filter(|&c| c >= 0).map(|c| c as usize);
        let shuffled = self.meta("queue_shuffled")?.as_deref() == Some("1");
        let original = if shuffled {
            let mut o: Vec<(i64, i64)> = rows.iter().filter_map(|(m, p)| p.map(|p| (p, *m))).collect();
            o.sort();
            Some(o.into_iter().map(|(_, m)| m).collect())
        } else {
            None
        };
        Ok((rows.into_iter().map(|(m, _)| m).collect(), cur, original))
    }

    pub fn save_position(&self, media_id: i64, position_ms: u64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO playback_state(media_id, position_ms, played_at) VALUES(?1,?2,?3)
             ON CONFLICT(media_id) DO UPDATE SET position_ms=?2, played_at=?3",
            params![media_id, position_ms as i64, now()],
        )?;
        Ok(())
    }

    pub fn record_play(&self, media_id: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO playback_state(media_id, position_ms, played_at, play_count) VALUES(?1,0,?2,1)
             ON CONFLICT(media_id) DO UPDATE SET played_at=?2, play_count=play_count+1",
            params![media_id, now()],
        )?;
        Ok(())
    }

    pub fn position_of(&self, media_id: i64) -> rusqlite::Result<u64> {
        Ok(self
            .conn
            .query_row("SELECT position_ms FROM playback_state WHERE media_id=?1", params![media_id], |r| r.get::<_, i64>(0))
            .optional()?
            .unwrap_or(0)
            .max(0) as u64)
    }

    pub fn meta(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.conn.query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0)).optional()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO meta(key, value) VALUES(?1, ?2)", params![key, value])?;
        Ok(())
    }
}

impl Db {
    /// 再生して分かった長さを保存する (動画はスキャン時に長さが取れないことがある)。
    pub fn set_duration(&self, media_id: i64, duration_ms: u64) -> rusqlite::Result<()> {
        self.conn.execute("UPDATE media SET duration_ms=?2 WHERE id=?1 AND duration_ms=0", params![media_id, duration_ms as i64])?;
        Ok(())
    }
}
