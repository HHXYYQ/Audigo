import 'package:flutter/material.dart';

import '../models/song.dart';
import '../theme/app_theme.dart';
import 'cover_image.dart';

/// 歌曲行样式。
enum SongRowVariant {
  /// 卡片行：Material + ListTile（搜索页样式）。
  tile,

  /// 表格行：# / 标题 / 专辑 / 时长 / 操作（专辑、歌手、收藏页样式）。
  table,
}

/// 歌曲行组件 —— 统一搜索页与专辑/歌手/收藏页的歌曲行视觉与交互：
/// [SongRowVariant.tile] 为 Material+ListTile 卡片行，
/// [SongRowVariant.table] 为“# / 标题 / 专辑 / 时长 / 操作”表格行。
/// 播放/收藏/下载等动作均通过回调交给调用方处理，组件自身不依赖 Provider。
class SongRow extends StatelessWidget {
  final Song song;
  final SongRowVariant variant;

  /// 行号（table 模式展示为补零序号）。
  final int? number;

  /// 是否为最后一行（table 模式用于决定底边框）。
  final bool isLast;

  /// 当前是否已收藏（配合 [onToggleFavorite] 控制收藏按钮状态）。
  final bool isFavorite;

  /// 当前是否下载中（控制下载按钮的进度圈状态）。
  final bool isDownloading;

  /// 整行点击回调（tile 模式的 ListTile.onTap）。
  final VoidCallback? onTap;

  /// 播放回调（table 模式的标题区点击与播放按钮共用）。
  final VoidCallback? onPlay;

  /// 收藏切换回调；为空时 table 模式不显示收藏按钮。
  final VoidCallback? onToggleFavorite;

  /// 下载回调；为空时不显示下载按钮。
  final VoidCallback? onDownload;

  /// 是否显示“歌手 · 专辑”副标题（tile 模式）。
  final bool showAlbumSubtitle;

  const SongRow({
    super.key,
    required this.song,
    required this.variant,
    this.number,
    this.isLast = false,
    this.isFavorite = false,
    this.isDownloading = false,
    this.onTap,
    this.onPlay,
    this.onToggleFavorite,
    this.onDownload,
    this.showAlbumSubtitle = true,
  });

  @override
  Widget build(BuildContext context) {
    return switch (variant) {
      SongRowVariant.tile => _buildTileRow(),
      SongRowVariant.table => _buildTableRow(),
    };
  }

  // ==================== 卡片行（搜索页） ====================

  Widget _buildTileRow() {
    return Material(
      color: Colors.transparent,
      child: ListTile(
        tileColor: AppTheme.surfaceWhite,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(8),
          side: BorderSide(color: AppTheme.borderWarm),
        ),
        leading: CoverImage(
          url: song.coverUrl ?? '',
          icon: Icons.music_note_rounded,
          width: 44,
          height: 44,
        ),
        title: Text(song.songName,
            maxLines: 1, overflow: TextOverflow.ellipsis),
        subtitle: Text(
            showAlbumSubtitle
                ? '${song.authorName} · ${song.albumName ?? '未知专辑'}'
                : song.authorName,
            maxLines: 1, overflow: TextOverflow.ellipsis),
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (onDownload != null)
              IconButton(
                tooltip: '下载',
                onPressed: onDownload,
                icon: isDownloading
                    ? const SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(strokeWidth: 2))
                    : const Icon(Icons.download_rounded),
              ),
            Icon(Icons.play_circle_outline_rounded,
                color: AppTheme.accentOrange),
          ],
        ),
        onTap: onTap,
      ),
    );
  }

  // ==================== 表格行（专辑/歌手/收藏页） ====================

  Widget _buildTableRow() {
    final albumName = song.albumName?.isNotEmpty == true
        ? song.albumName!
        : '未知专辑';
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
      decoration: BoxDecoration(
        color: AppTheme.surfaceWhite,
        border: Border(
          left: BorderSide(color: AppTheme.borderWarm),
          right: BorderSide(color: AppTheme.borderWarm),
          bottom: isLast
              ? BorderSide(color: AppTheme.borderWarm)
              : BorderSide.none,
        ),
      ),
      child: Row(
        children: [
          SizedBox(
            width: 24,
            child: Text(
              '${number ?? 0}'.padLeft(2, '0'),
              style: TextStyle(
                  fontSize: 13,
                  color: AppTheme.textSecondary,
                  fontWeight: FontWeight.w500),
            ),
          ),
          Expanded(
            flex: 5,
            child: Row(
              children: [
                InkWell(
                  onTap: onPlay,
                  borderRadius: BorderRadius.circular(6),
                  child: CoverImage(
                    url: song.coverUrl ?? '',
                    icon: Icons.music_note,
                    width: 40,
                    height: 40,
                    iconSize: 18,
                    borderRadius: BorderRadius.circular(6),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: InkWell(
                    onTap: onPlay,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          song.songName,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: 13,
                            fontWeight: FontWeight.w600,
                            color: AppTheme.textPrimary,
                          ),
                        ),
                        const SizedBox(height: 2),
                        Text(
                          song.authorName,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                              fontSize: 11,
                              color: AppTheme.textSecondary),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
          Expanded(
            flex: 3,
            child: Text(
              albumName,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                  fontSize: 12, color: AppTheme.textSecondary),
            ),
          ),
          Expanded(
            flex: 2,
            child: Text(
              _formatDuration(song.timeLength),
              style: TextStyle(
                  fontSize: 12, color: AppTheme.textSecondary),
            ),
          ),
          SizedBox(
            width: 150,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                // 操作列顺序：播放 / 收藏 / 下载（播放在前）
                IconButton(
                  tooltip: '播放',
                  visualDensity: VisualDensity.compact,
                  icon: Icon(Icons.play_circle_outline_rounded,
                      color: AppTheme.accentOrange, size: 22),
                  onPressed: onPlay,
                ),
                if (onToggleFavorite != null)
                  IconButton(
                    tooltip: isFavorite ? '取消收藏' : '收藏',
                    visualDensity: VisualDensity.compact,
                    icon: Icon(
                      isFavorite
                          ? Icons.favorite
                          : Icons.favorite_border,
                      color: isFavorite
                          ? AppTheme.accentOrange
                          : AppTheme.textSecondary,
                      size: 18,
                    ),
                    onPressed: onToggleFavorite,
                  ),
                IconButton(
                  tooltip: '下载',
                  visualDensity: VisualDensity.compact,
                  icon: isDownloading
                      ? SizedBox(
                          width: 18,
                          height: 18,
                          child: CircularProgressIndicator(
                              strokeWidth: 2,
                              color: AppTheme.accentOrange),
                        )
                      : Icon(Icons.download_rounded,
                          color: AppTheme.textSecondary,
                          size: 20),
                  onPressed: onDownload,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  String _formatDuration(int seconds) {
    if (seconds <= 0) return '--:--';
    final m = (seconds ~/ 60).toString().padLeft(2, '0');
    final s = (seconds % 60).toString().padLeft(2, '0');
    return '$m:$s';
  }
}
