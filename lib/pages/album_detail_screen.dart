import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../models/song.dart';
import '../services/audio_player_manager.dart';
import '../services/music_api_service.dart';
import '../theme/app_theme.dart';
import '../widgets/app_toast.dart';
import '../widgets/cover_image.dart';
import '../widgets/song_row.dart';
import '../widgets/state_views.dart';

class AlbumDetailDestination {
  final String id;
  final String title;
  final String? coverUrl;
  final String? artist;
  final String type;

  AlbumDetailDestination({
    required this.id,
    required this.title,
    this.coverUrl,
    this.artist,
    this.type = 'album',
  });
}

/// 专辑/歌单详情页 —— 与“我喜欢的”页面同款操作布局：
/// 大封面 + 类型徽标 + 标题 + 创建者 + 歌曲数 + 操作按钮（播放全部/批量下载/刷新），
/// 下方为表格型歌曲列表（# / 标题 / 专辑 / 时长 / 操作）。
class AlbumDetailScreen extends StatefulWidget {
  final AlbumDetailDestination destination;
  final VoidCallback onBack;

  const AlbumDetailScreen({
    super.key,
    required this.destination,
    required this.onBack,
  });

  @override
  State<AlbumDetailScreen> createState() => _AlbumDetailScreenState();
}

class _AlbumDetailScreenState extends State<AlbumDetailScreen> {
  List<Song> _songs = [];
  bool _isLoading = true;
  bool _isRefreshing = false;
  final Set<String> _downloadingHashes = {};
  bool _isBatchDownloading = false;
  int _totalCount = 0;

  Future<void> _downloadSong(Song song) async {
    if (_downloadingHashes.contains(song.hash)) return;
    setState(() => _downloadingHashes.add(song.hash));
    final path = await MusicApiService.downloadSong(song);
    if (!mounted) return;
    setState(() => _downloadingHashes.remove(song.hash));
    AppToast.show(
      context,
      path == null ? '下载失败或已取消' : '已下载到 $path',
      isError: path == null,
    );
  }

  Future<void> _downloadAll() async {
    if (_songs.isEmpty || _isBatchDownloading) return;
    setState(() => _isBatchDownloading = true);
    var success = 0;
    var failed = 0;
    for (final song in _songs) {
      final path = await MusicApiService.downloadSong(song);
      if (path != null) {
        success++;
      } else {
        failed++;
      }
    }
    if (!mounted) return;
    setState(() => _isBatchDownloading = false);
    AppToast.show(
      context,
      failed == 0
          ? '批量下载完成：共 $success 首'
          : '批量下载完成：成功 $success 首，失败 $failed 首',
      isError: failed > 0,
    );
  }

  @override
  void initState() {
    super.initState();
    _loadAlbumSongs();
  }

  Future<void> _loadAlbumSongs() async {
    setState(() {
      _isLoading = true;
      _isRefreshing = true;
    });
    final songs = switch (widget.destination.type) {
      'album' => await MusicApiService.getAlbumSongs(widget.destination.id),
      'accountPlaylist' =>
        await MusicApiService.getAccountPlaylistSongs(widget.destination.id),
      _ => await MusicApiService.getPlaylistSongs(widget.destination.id),
    };
    if (!mounted) return;
    setState(() {
      _songs = songs;
      _totalCount = songs.length;
      _isLoading = false;
      _isRefreshing = false;
    });
  }

  Future<void> _refresh() async {
    if (_isRefreshing) return;
    await _loadAlbumSongs();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppTheme.bgWarm,
      body: CustomScrollView(
        slivers: [
          SliverPadding(
            padding: const EdgeInsets.fromLTRB(32, 24, 32, 0),
            sliver: SliverToBoxAdapter(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  // 返回按钮
                  IconButton(
                    icon: Icon(Icons.arrow_back_rounded,
                        color: AppTheme.textPrimary),
                    onPressed: widget.onBack,
                  ),
                  const SizedBox(height: 12),

                  // 头部详情卡片
                  Container(
                    padding: const EdgeInsets.all(24),
                    decoration: BoxDecoration(
                      color: AppTheme.surfaceWhite,
                      borderRadius: BorderRadius.circular(16),
                      border: Border.all(color: AppTheme.borderWarm),
                    ),
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        CoverImage(
                          url: widget.destination.coverUrl ?? '',
                          icon: Icons.album,
                          width: 140,
                          height: 140,
                          iconSize: 64,
                          borderRadius: BorderRadius.circular(12),
                        ),
                        const SizedBox(width: 24),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Container(
                                padding: const EdgeInsets.symmetric(
                                    horizontal: 8, vertical: 4),
                                decoration: BoxDecoration(
                                  color:
                                      AppTheme.accentOrange.withOpacity(0.1),
                                  borderRadius: BorderRadius.circular(4),
                                ),
                                child: Text(
                                  widget.destination.type == 'album'
                                      ? '专辑'
                                      : '歌单',
                                  style: TextStyle(
                                      color: AppTheme.accentOrange,
                                      fontSize: 11,
                                      fontWeight: FontWeight.bold),
                                ),
                              ),
                              const SizedBox(height: 8),
                              Text(
                                widget.destination.title,
                                style: TextStyle(
                                    fontSize: 22,
                                    fontWeight: FontWeight.bold,
                                    color: AppTheme.textPrimary),
                              ),
                              const SizedBox(height: 6),
                              Row(
                                children: [
                                  if (widget.destination.artist != null) ...[
                                    Flexible(
                                      child: Text(
                                        widget.destination.artist!,
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: TextStyle(
                                            fontSize: 14,
                                            color: AppTheme.textSecondary),
                                      ),
                                    ),
                                    const SizedBox(width: 6),
                                    Text('·',
                                        style: TextStyle(
                                            color: AppTheme.textSecondary)),
                                    const SizedBox(width: 6),
                                  ],
                                  Text(
                                    '$_totalCount首歌曲',
                                    style: TextStyle(
                                        fontSize: 14,
                                        color: AppTheme.textSecondary),
                                  ),
                                ],
                              ),
                              const SizedBox(height: 16),
                              Row(
                                children: [
                                  ElevatedButton.icon(
                                    icon: const Icon(Icons.play_arrow_rounded,
                                        color: Colors.white, size: 18),
                                    label: const Text('播放全部',
                                        style: TextStyle(
                                            color: Colors.white,
                                            fontSize: 13)),
                                    style: ElevatedButton.styleFrom(
                                      backgroundColor: AppTheme.accentOrange,
                                      padding: const EdgeInsets.symmetric(
                                          horizontal: 20, vertical: 10),
                                      shape: RoundedRectangleBorder(
                                          borderRadius:
                                              BorderRadius.circular(20)),
                                      elevation: 0,
                                    ),
                                    onPressed: _songs.isNotEmpty
                                        ? () => context
                                            .read<AudioPlayerManager>()
                                            .playAll(_songs)
                                        : null,
                                  ),
                                  const SizedBox(width: 8),
                                  OutlinedButton.icon(
                                    icon: _isBatchDownloading
                                        ? SizedBox(
                                            width: 14,
                                            height: 14,
                                            child: CircularProgressIndicator(
                                                strokeWidth: 2,
                                                color:
                                                    AppTheme.accentOrange),
                                          )
                                        : Icon(Icons.download_rounded,
                                            size: 16,
                                            color: AppTheme.accentOrange),
                                    label: Text(
                                      _isBatchDownloading
                                          ? '下载中...'
                                          : '批量下载',
                                      style: TextStyle(
                                          fontSize: 13,
                                          color: AppTheme.accentOrange),
                                    ),
                                    style: OutlinedButton.styleFrom(
                                      padding: const EdgeInsets.symmetric(
                                          horizontal: 16, vertical: 10),
                                      shape: RoundedRectangleBorder(
                                          borderRadius:
                                              BorderRadius.circular(20)),
                                      side: BorderSide(
                                          color: AppTheme.accentOrange
                                              .withOpacity(0.6)),
                                    ),
                                    onPressed: _songs.isNotEmpty
                                        ? _downloadAll
                                        : null,
                                  ),
                                  const SizedBox(width: 8),
                                  IconButton(
                                    tooltip: '刷新',
                                    icon: _isRefreshing
                                        ? SizedBox(
                                            width: 18,
                                            height: 18,
                                            child: CircularProgressIndicator(
                                                strokeWidth: 2,
                                                color: AppTheme.accentOrange),
                                          )
                                        : Icon(Icons.sync_rounded,
                                            color: AppTheme.textSecondary),
                                    onPressed: _isRefreshing ? null : _refresh,
                                  ),
                                ],
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 24),

                  // 歌曲列表表头（与“我喜欢的”页面一致）
                  if (_songs.isNotEmpty)
                    Container(
                      padding: const EdgeInsets.symmetric(
                          horizontal: 16, vertical: 12),
                      decoration: BoxDecoration(
                        color: AppTheme.surfaceWarm,
                        borderRadius: const BorderRadius.vertical(
                            top: Radius.circular(12)),
                        border: Border.all(color: AppTheme.borderWarm),
                      ),
                      child: Row(
                        children: [
                          SizedBox(width: 24, child: Text('#',
                              style: TextStyle(
                                  fontWeight: FontWeight.bold,
                                  fontSize: 12,
                                  color: AppTheme.textSecondary))),
                          Expanded(
                              flex: 5,
                              child: Text('标题',
                                  style: TextStyle(
                                      fontWeight: FontWeight.bold,
                                      fontSize: 12,
                                      color: AppTheme.textSecondary))),
                          Expanded(
                              flex: 3,
                              child: Text('专辑',
                                  style: TextStyle(
                                      fontWeight: FontWeight.bold,
                                      fontSize: 12,
                                      color: AppTheme.textSecondary))),
                          Expanded(
                              flex: 2,
                              child: Text('时长',
                                  style: TextStyle(
                                      fontWeight: FontWeight.bold,
                                      fontSize: 12,
                                      color: AppTheme.textSecondary))),
                          SizedBox(width: 150, child: Text('操作',
                            textAlign: TextAlign.center,
                            style: TextStyle(
                                fontWeight: FontWeight.bold,
                                fontSize: 12,
                                color: AppTheme.textSecondary))),
                        ],
                      ),
                    ),
                ],
              ),
            ),
          ),

          // 歌曲列表
          if (_isLoading)
            const SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.symmetric(vertical: 60),
                child: LoadingView(),
              ),
            )
          else if (_songs.isEmpty)
            const SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.symmetric(vertical: 60),
                child: EmptyView(message: '暂无歌曲', icon: Icons.music_off_rounded),
              ),
            )
          else
            SliverPadding(
              padding: const EdgeInsets.fromLTRB(32, 0, 32, 24),
              sliver: SliverList.separated(
                itemCount: _songs.length,
                separatorBuilder: (_, __) =>
                    Divider(height: 1, color: AppTheme.borderWarm),
                itemBuilder: (context, idx) {
                  final song = _songs[idx];
                  return Selector<AudioPlayerManager, bool>(
                    selector: (_, player) => player.isFavorite(song.hash),
                    builder: (context, isFav, _) => SongRow(
                      song: song,
                      variant: SongRowVariant.table,
                      number: idx + 1,
                      isLast: idx == _songs.length - 1,
                      isFavorite: isFav,
                      isDownloading: _downloadingHashes.contains(song.hash),
                      onPlay: () => context
                          .read<AudioPlayerManager>()
                          .playSong(song, newPlaylist: _songs),
                      onToggleFavorite: () => context
                          .read<AudioPlayerManager>()
                          .toggleFavorite(song.hash, song: song),
                      onDownload: () => _downloadSong(song),
                    ),
                  );
                },
              ),
            ),
        ],
      ),
    );
  }
}