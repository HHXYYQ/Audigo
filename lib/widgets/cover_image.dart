import 'package:cached_network_image/cached_network_image.dart';
import 'package:flutter/material.dart';

import '../theme/app_theme.dart';

/// 网络封面图（带占位）：URL 为空或加载失败时显示主题色底 + 占位图标，
/// 可选 [borderRadius] 对图片与占位统一圆角裁剪。
class CoverImage extends StatelessWidget {
  final String url;
  final IconData icon;
  final double? width;
  final double? height;

  /// 占位图标尺寸；为空时使用 Icon 默认大小。
  final double? iconSize;
  final BorderRadius? borderRadius;

  const CoverImage({
    super.key,
    required this.url,
    required this.icon,
    this.width,
    this.height,
    this.iconSize,
    this.borderRadius,
  });

  @override
  Widget build(BuildContext context) {
    final double? w = width;
    final fallback = Container(
      width: w,
      height: height,
      color: AppTheme.surfaceWarm,
      alignment: Alignment.center,
      child: Icon(icon, size: iconSize, color: AppTheme.textSecondary),
    );
    Widget child = url.isEmpty
        ? fallback
        : CachedNetworkImage(
            imageUrl: url,
            width: w,
            height: height,
            fit: BoxFit.cover,
            memCacheWidth: w != null ? (w * 2).round() : null,
            errorWidget: (_, __, ___) => fallback,
          );
    if (borderRadius != null) {
      child = ClipRRect(borderRadius: borderRadius!, child: child);
    }
    return child;
  }
}
