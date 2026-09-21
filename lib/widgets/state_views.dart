import 'package:flutter/material.dart';

import '../theme/app_theme.dart';

/// 通用加载 / 空态 / 加载更多视图。

/// 居中加载指示器（主题强调色）。
class LoadingView extends StatelessWidget {
  /// 进度圈粗细；为空时使用默认值。
  final double? strokeWidth;

  const LoadingView({super.key, this.strokeWidth});

  @override
  Widget build(BuildContext context) {
    return Center(
      child: CircularProgressIndicator(
          color: AppTheme.accentOrange, strokeWidth: strokeWidth),
    );
  }
}

/// 空状态视图：大图标 + 提示文案。
class EmptyView extends StatelessWidget {
  final String message;
  final IconData icon;

  /// 图标与文案的间距。
  final double spacing;

  const EmptyView({
    super.key,
    required this.message,
    required this.icon,
    this.spacing = 12,
  });

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 48, color: AppTheme.textSecondary),
          SizedBox(height: spacing),
          Text(message, style: TextStyle(color: AppTheme.textSecondary)),
        ],
      ),
    );
  }
}

/// 加载更多按钮：已全部加载时渲染空占位，加载中显示进度圈。
class LoadMoreButton extends StatelessWidget {
  /// 是否还有更多（false 时渲染空占位）。
  final bool hasMore;
  final bool isLoading;
  final String label;
  final VoidCallback onTap;

  const LoadMoreButton({
    super.key,
    required this.hasMore,
    required this.isLoading,
    required this.label,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    if (!hasMore) return const SizedBox.shrink();
    if (isLoading) {
      return Center(
        child: CircularProgressIndicator(color: AppTheme.accentOrange),
      );
    }
    return Center(
      child: TextButton.icon(
        onPressed: onTap,
        icon: const Icon(Icons.add_rounded),
        label: Text(label),
      ),
    );
  }
}
