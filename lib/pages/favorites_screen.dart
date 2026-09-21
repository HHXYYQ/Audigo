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

/// “我喜欢的”页面：
/// 大封面 + 类型徽章 + 歌单标题 + 创建者 + 歌曲数 + 简介 + 操作按钮，
/// 下方为表格型歌曲列表（# / 标题 / 专辑 / 时长 / 操作）。
class FavoritesScreen extends StatefulWidget {
  const FavoritesScreen({Key? key}) : super(key: key);

  @override
  State<FavoritesScreen> createState() => _FavoritesScreenState();
}

class _FavoritesScreenState extends State<FavoritesScreen> {
  List<Song> _favorites = [];
  bool _isLoading = true;
  bool _isRefreshing = false;

  // 歌单头部信息（封面 / 简介 / 创建者 / 歌曲数）
  String _coverUrl = '';
  String _intro = '';
  String _creator = '';
  int _totalCount = 0;

  // 下载状态
  final Set<String> _downloadingHashes = {};
  bool _isBatchDownloading = false;

  @override
  void initState() {
    super.initState();
    _loadFavorites();
  }

  Future<void> _loadFavorites() async {
    setState(() {
      _isLoading = true;
      _isRefreshing = true;
    });

    // 1. 读取“我喜欢的”歌单头部信息（listid=2）
    try {
      final playlists = await MusicApiService.getUserPlaylists();
      final favorite = playlists.where((p) => p.listId == 2).firstOrNull;
      if (favorite != null) {
        _coverUrl = favorite.coverUrl;
        _intro = favorite.intro;
        _creator = favorite.creatorName;
        _totalCount = favorite.count;
      }
    } catch (_) {}

    // 2. 加载歌曲列表
    final favorites = await MusicApiService.getFavorites();
    if (!mounted) return;
    setState(() {
      _favorites = favorites;
      if (_totalCount == 0) _totalCount = favorites.length;
      _isLoading = false;
      _isRefreshing = false;
    });
  }

  Future<void> _refresh() async {
    await _loadFavorites();
  }

  /// 下载单首歌曲。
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

  /// 批量下载全部收藏歌曲。
  Future<void> _downloadAll() async {
    if (_favorites.isEmpty || _isBatchDownloading) return;
    setState(() => _isBatchDownloading = true);
    var success = 0;
    var failed = 0;
    for (final song in _favorites) {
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

  String? get _safeCoverUrl {
    final url = _coverUrl;
    if (url.isEmpty) return null;
    return url.replaceAll('{size}', '400');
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
                  // 头部详情卡片（大封面 + 信息）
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
                          url: _safeCoverUrl ?? '',
                          icon: Icons.favorite,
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
                                  '歌单',
                                  style: TextStyle(
                                      color: AppTheme.accentOrange,
                                      fontSize: 11,
                                      fontWeight: FontWeight.bold),
                                ),
                              ),
                              const SizedBox(height: 8),
                              Text(
                                '我喜欢的音乐',
                                style: TextStyle(
                                    fontSize: 22,
                                    fontWeight: FontWeight.bold,
                                    color: AppTheme.textPrimary),
                              ),
                              const SizedBox(height: 6),
                              Row(
                                children: [
                                  if (_creator.isNotEmpty) ...[
                                    Text(
                                      _creator,
                                      style: TextStyle(
                                          fontSize: 14,
                                          color: AppTheme.textSecondary),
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
                              if (_intro.isNotEmpty) ...[
                                const SizedBox(height: 12),
                                Text(
                                  _intro,
                                  maxLines: 2,
                                  overflow: TextOverflow.ellipsis,
                                  style: TextStyle(
                                      fontSize: 13,
                                      color: AppTheme.textSecondary),
                                ),
                              ],
                              const SizedBox(height: 16),
                              Row(
                                children: [
                                  ElevatedButton.icon(
                                    icon: const Icon(
                                        Icons.play_arrow_rounded,
                                        color: Colors.white,
                                        size: 18),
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
                                    onPressed: _favorites.isNotEmpty
                                        ? () => context
                                            .read<AudioPlayerManager>()
                                            .playAll(_favorites)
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
                                    onPressed: _favorites.isNotEmpty
                                        ? _downloadAll
                                        : null,
                                  ),
                                  const SizedBox(width: 8),
                                  IconButton(
                                    tooltip: '刷新歌单',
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

                  // 歌曲列表表头
                  Container(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
                    decoration: BoxDecoration(
                      color: AppTheme.surfaceWarm,
                      borderRadius:
                          const BorderRadius.vertical(top: Radius.circular(12)),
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
          else if (_favorites.isEmpty)
            const SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.symmetric(vertical: 60),
                child: EmptyView(
                  message: '暂无收藏歌曲，快去探索吧',
                  icon: Icons.favorite_border_rounded,
                ),
              ),
            )
          else
            SliverPadding(
              padding: const EdgeInsets.fromLTRB(32, 0, 32, 24),
              sliver: SliverList.separated(
                itemCount: _favorites.length,
                separatorBuilder: (_, __) =>
                    Divider(height: 1, color: AppTheme.borderWarm),
                itemBuilder: (context, idx) {
                  final song = _favorites[idx];
                  return Selector<AudioPlayerManager, bool>(
                    selector: (_, player) => player.isFavorite(song.hash),
                    builder: (context, isFav, _) => SongRow(
                      song: song,
                      variant: SongRowVariant.table,
                      number: idx + 1,
                      isLast: idx == _favorites.length - 1,
                      isFavorite: isFav,
                      isDownloading: _downloadingHashes.contains(song.hash),
                      onPlay: () => context
                          .read<AudioPlayerManager>()
                          .playSong(song, newPlaylist: _favorites),
                      onToggleFavorite: () => context
                          .read<AudioPlayerManager>()
                          .toggleFavorite(song.hash, song: song)
                          .then((_) {
                        if (mounted) {
                          setState(() {
                            _favorites.removeWhere(
                                (item) => item.hash == song.hash);
                            _totalCount = _favorites.length;
                          });
                        }
                      }),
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

extension _FirstOrNull<T> on Iterable<T> {
  T? get firstOrNull {
    final iterator = this.iterator;
    return iterator.moveNext() ? iterator.current : null;
  }
}
