use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::model::{Page, Track};
use crate::Result;

/// 扫描时写入的一行，比 Track 多出用于增量判断的 mtime / size。
pub struct TrackRow {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub format: Option<String>,
    pub sample_rate: Option<i64>,
    pub bit_depth: Option<i64>,
    pub bitrate: Option<i64>,
    pub cover_hash: Option<String>,
    pub mtime: i64,
    pub size_bytes: i64,
}

/// 一首已下载到本地的在线歌曲。
pub struct DownloadRow {
    pub hash: String,
    pub album_audio_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub cover_url: String,
    pub path: String,
    pub quality: String,
    pub bitrate: i64,
    pub size_bytes: i64,
    pub created_at: i64,
}

/// 一条播放记录。本地曲目存 path + track_id，在线曲目存 hash + album_audio_id，
/// 因为在线 id 每次启动都会重算，不能当身份。
pub struct PlayRow {
    pub key: String,
    pub source: String,
    pub track_id: i64,
    pub path: String,
    pub hash: String,
    pub album_audio_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub format: Option<String>,
    pub bitrate: Option<i64>,
    pub cover_hash: Option<String>,
    pub cover_url: String,
    pub played_at: i64,
    pub play_count: i64,
}

const COLUMNS: &str = "id, path, title, artist, album, duration_ms, format, sample_rate, \
                       bit_depth, bitrate, cover_hash, added_at, play_count";

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS tracks (
               id          INTEGER PRIMARY KEY,
               path        TEXT NOT NULL UNIQUE,
               title       TEXT NOT NULL,
               artist      TEXT NOT NULL DEFAULT '',
               album       TEXT NOT NULL DEFAULT '',
               duration_ms INTEGER NOT NULL DEFAULT 0,
               format      TEXT,
               sample_rate INTEGER,
               bit_depth   INTEGER,
               bitrate     INTEGER,
               cover_hash  TEXT,
               added_at    INTEGER NOT NULL,
               play_count  INTEGER NOT NULL DEFAULT 0,
               mtime       INTEGER NOT NULL DEFAULT 0,
               size_bytes  INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX IF NOT EXISTS idx_tracks_title  ON tracks(title COLLATE NOCASE);
             CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist COLLATE NOCASE);
             CREATE INDEX IF NOT EXISTS idx_tracks_added  ON tracks(added_at DESC);
             CREATE INDEX IF NOT EXISTS idx_tracks_played ON tracks(play_count DESC);
             CREATE TABLE IF NOT EXISTS play_history (
               key            TEXT PRIMARY KEY,
               source         TEXT NOT NULL,
               track_id       INTEGER NOT NULL DEFAULT 0,
               path           TEXT NOT NULL DEFAULT '',
               hash           TEXT NOT NULL DEFAULT '',
               album_audio_id TEXT NOT NULL DEFAULT '',
               title          TEXT NOT NULL,
               artist         TEXT NOT NULL DEFAULT '',
               album          TEXT NOT NULL DEFAULT '',
               duration_ms    INTEGER NOT NULL DEFAULT 0,
               format         TEXT,
               bitrate        INTEGER,
               cover_hash     TEXT,
               cover_url      TEXT NOT NULL DEFAULT '',
               played_at      INTEGER NOT NULL,
               play_count     INTEGER NOT NULL DEFAULT 1
             );
             CREATE INDEX IF NOT EXISTS idx_history_played ON play_history(played_at DESC);
             CREATE TABLE IF NOT EXISTS downloads (
               hash           TEXT PRIMARY KEY,
               album_audio_id TEXT NOT NULL DEFAULT '',
               title          TEXT NOT NULL,
               artist         TEXT NOT NULL DEFAULT '',
               album          TEXT NOT NULL DEFAULT '',
               duration_ms    INTEGER NOT NULL DEFAULT 0,
               cover_url      TEXT NOT NULL DEFAULT '',
               path           TEXT NOT NULL,
               quality        TEXT NOT NULL DEFAULT '',
               bitrate        INTEGER NOT NULL DEFAULT 0,
               size_bytes     INTEGER NOT NULL DEFAULT 0,
               created_at     INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_downloads_created ON downloads(created_at DESC);",
        )?;
        Ok(Self { conn })
    }

    /// path -> (mtime, size)，用于跳过没变过的文件
    pub fn existing(&self) -> Result<HashMap<String, (i64, i64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, mtime, size_bytes FROM tracks")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))?;
        let mut map = HashMap::new();
        for row in rows {
            let (path, meta) = row?;
            map.insert(path, meta);
        }
        Ok(map)
    }

    pub fn upsert(&self, row: &TrackRow) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tracks
               (id, path, title, artist, album, duration_ms, format, sample_rate, bit_depth,
                bitrate, cover_hash, added_at, play_count, mtime, size_bytes)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,0,?13,?14)
             ON CONFLICT(path) DO UPDATE SET
               title = excluded.title,
               artist = excluded.artist,
               album = excluded.album,
               duration_ms = excluded.duration_ms,
               format = excluded.format,
               sample_rate = excluded.sample_rate,
               bit_depth = excluded.bit_depth,
               bitrate = excluded.bitrate,
               mtime = excluded.mtime,
               size_bytes = excluded.size_bytes",
            params![
                row.id,
                row.path,
                row.title,
                row.artist,
                row.album,
                row.duration_ms,
                row.format,
                row.sample_rate,
                row.bit_depth,
                row.bitrate,
                row.cover_hash,
                crate::util::now_ms(),
                row.mtime,
                row.size_bytes,
            ],
        )?;
        Ok(())
    }

    pub fn count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0))?)
    }

    pub fn page(&self, offset: i64, limit: i64, sort: &str) -> Result<Page<Track>> {
        let order = match sort {
            "title" => "title COLLATE NOCASE ASC",
            "artist" => {
                "artist COLLATE NOCASE ASC, album COLLATE NOCASE ASC, title COLLATE NOCASE ASC"
            }
            "played" => "play_count DESC, title COLLATE NOCASE ASC",
            _ => "added_at DESC, id ASC",
        };
        let sql = format!("SELECT {COLUMNS} FROM tracks ORDER BY {order} LIMIT ?1 OFFSET ?2");
        let mut stmt = self.conn.prepare(&sql)?;
        let items = stmt
            .query_map(params![limit, offset], map_track)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Page {
            items,
            total: self.count()?,
            offset,
            limit,
        })
    }

    pub fn search(&self, keyword: &str, limit: i64) -> Result<Vec<Track>> {
        let like = format!("%{}%", keyword.replace(['%', '_'], ""));
        let sql = format!(
            "SELECT {COLUMNS} FROM tracks
             WHERE title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1
             ORDER BY (CASE WHEN title LIKE ?2 THEN 0 ELSE 1 END), title COLLATE NOCASE
             LIMIT ?3"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let items = stmt
            .query_map(params![like, format!("{}%", keyword), limit], map_track)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(items)
    }

    pub fn path_of(&self, id: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT path FROM tracks WHERE id = ?1", params![id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?)
    }

    pub fn duration_of(&self, id: i64) -> Result<i64> {
        let ms: Option<i64> = self
            .conn
            .query_row(
                "SELECT duration_ms FROM tracks WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(ms.unwrap_or(0))
    }

    pub fn mark_played(&self, id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET play_count = play_count + 1, added_at = added_at WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    /// 记一次播放：同一首歌只保留一条，更新时间并累加次数。
    pub fn record_play(&self, row: &PlayRow) -> Result<()> {
        self.conn.execute(
            "INSERT INTO play_history
               (key, source, track_id, path, hash, album_audio_id, title, artist, album,
                duration_ms, format, bitrate, cover_hash, cover_url, played_at, play_count)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,1)
             ON CONFLICT(key) DO UPDATE SET
               played_at      = excluded.played_at,
               play_count     = play_history.play_count + 1,
               title          = excluded.title,
               artist         = excluded.artist,
               album          = excluded.album,
               duration_ms    = excluded.duration_ms,
               format         = excluded.format,
               bitrate        = excluded.bitrate,
               cover_hash     = excluded.cover_hash,
               cover_url      = excluded.cover_url,
               path           = excluded.path,
               album_audio_id = excluded.album_audio_id",
            params![
                row.key,
                row.source,
                row.track_id,
                row.path,
                row.hash,
                row.album_audio_id,
                row.title,
                row.artist,
                row.album,
                row.duration_ms,
                row.format,
                row.bitrate,
                row.cover_hash,
                row.cover_url,
                row.played_at,
            ],
        )?;
        Ok(())
    }

    pub fn recent_plays(&self, limit: i64) -> Result<Vec<PlayRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT source, track_id, path, hash, album_audio_id, title, artist, album,
                    duration_ms, format, bitrate, cover_hash, cover_url, played_at, play_count
             FROM play_history ORDER BY played_at DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit.clamp(1, 500)], |r| {
                Ok(PlayRow {
                    key: String::new(),
                    source: r.get(0)?,
                    track_id: r.get(1)?,
                    path: r.get(2)?,
                    hash: r.get(3)?,
                    album_audio_id: r.get(4)?,
                    title: r.get(5)?,
                    artist: r.get(6)?,
                    album: r.get(7)?,
                    duration_ms: r.get(8)?,
                    format: r.get(9)?,
                    bitrate: r.get(10)?,
                    cover_hash: r.get(11)?,
                    cover_url: r.get(12)?,
                    played_at: r.get(13)?,
                    play_count: r.get(14)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn upsert_download(&self, row: &DownloadRow) -> Result<()> {
        self.conn.execute(
            "INSERT INTO downloads
               (hash, album_audio_id, title, artist, album, duration_ms, cover_url, path,
                quality, bitrate, size_bytes, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
             ON CONFLICT(hash) DO UPDATE SET
               album_audio_id = excluded.album_audio_id,
               title          = excluded.title,
               artist         = excluded.artist,
               album          = excluded.album,
               duration_ms    = excluded.duration_ms,
               cover_url      = excluded.cover_url,
               path           = excluded.path,
               quality        = excluded.quality,
               bitrate        = excluded.bitrate,
               size_bytes     = excluded.size_bytes,
               created_at     = excluded.created_at",
            params![
                row.hash,
                row.album_audio_id,
                row.title,
                row.artist,
                row.album,
                row.duration_ms,
                row.cover_url,
                row.path,
                row.quality,
                row.bitrate,
                row.size_bytes,
                row.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn downloads(&self) -> Result<Vec<DownloadRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT hash, album_audio_id, title, artist, album, duration_ms, cover_url,
                    path, quality, bitrate, size_bytes, created_at
             FROM downloads ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DownloadRow {
                    hash: r.get(0)?,
                    album_audio_id: r.get(1)?,
                    title: r.get(2)?,
                    artist: r.get(3)?,
                    album: r.get(4)?,
                    duration_ms: r.get(5)?,
                    cover_url: r.get(6)?,
                    path: r.get(7)?,
                    quality: r.get(8)?,
                    bitrate: r.get(9)?,
                    size_bytes: r.get(10)?,
                    created_at: r.get(11)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn delete_download(&self, hash: &str) -> Result<Option<String>> {
        let path: Option<String> = self
            .conn
            .query_row("SELECT path FROM downloads WHERE hash = ?1", [hash], |r| {
                r.get(0)
            })
            .ok();
        self.conn
            .execute("DELETE FROM downloads WHERE hash = ?1", [hash])?;
        Ok(path)
    }

    pub fn download_path(&self, hash: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT path FROM downloads WHERE hash = ?1", [hash], |r| {
                r.get(0)
            })
            .ok())
    }

    /// 清空下载记录，返回被移除记录的文件路径，供调用方删文件。
    pub fn clear_downloads(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT path FROM downloads")?;
        let paths = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);
        self.conn.execute("DELETE FROM downloads", [])?;
        Ok(paths)
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn.execute("DELETE FROM play_history", [])?;
        Ok(())
    }

    pub fn clear(&self) -> Result<()> {
        self.conn.execute("DELETE FROM tracks", [])?;
        Ok(())
    }
}

fn map_track(r: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    Ok(Track {
        id: r.get(0)?,
        path: r.get(1)?,
        title: r.get(2)?,
        artist: r.get(3)?,
        album: r.get(4)?,
        duration_ms: r.get(5)?,
        format: r.get(6)?,
        sample_rate: r.get(7)?,
        bit_depth: r.get(8)?,
        bitrate: r.get(9)?,
        cover_hash: r.get(10)?,
        added_at: r.get(11)?,
        play_count: r.get(12)?,
    })
}
