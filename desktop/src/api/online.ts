import type { OnlineSong, Track } from './types'

/**
 * 在线结果 → 统一 Track。
 *
 * 搜索页、榜单页、发现页都走这一份，列表组件就不用知道「在线」这回事。
 */
export function onlineToTrack(song: OnlineSong): Track {
  return {
    id: song.id,
    path: '',
    title: song.title,
    artist: song.artist,
    album: song.album,
    durationMs: song.durationMs,
    format: '在线',
    sampleRate: null,
    bitDepth: null,
    bitrate: null,
    coverHash: null,
    coverUrl: song.coverUrl,
    addedAt: 0,
    playCount: 0,
    source: 'kugou',
    hash: song.hash,
    albumAudioId: song.albumAudioId,
    artistId: song.artistId,
    albumId: song.albumId,
  }
}
