import 'dart:async';

import 'package:flutter/material.dart';
import 'package:open_file/open_file.dart';
import 'package:provider/provider.dart';

import '../models/song.dart';
import '../services/audio_player_manager.dart';
import '../services/music_api_service.dart';
import '../services/search_history_service.dart';
import '../theme/app_theme.dart';
import '../widgets/app_toast.dart';
import '../widgets/cover_image.dart';
import '../widgets/song_row.dart';
import '../widgets/state_views.dart';
import 'album_detail_screen.dart';

class SearchScreen extends StatefulWidget {
  final String initialQuery;
  final ValueChanged<AlbumDetailDestination> onOpenDetail;

  const SearchScreen({
    super.key,
    this.initialQuery = '',
    required this.onOpenDetail,
  });

  @override
  State<SearchScreen> createState() => _SearchScreenState();
}

class _SearchScreenState extends State<SearchScreen>
    with SingleTickerProviderStateMixin {
  static int _pageSize = 30;
  // Tab 0 为综合页（复用各类型已拉取数据做分区排版），Tab 1-5 对应类型索引 0-4。
  static const _tabs = ['综合', '歌曲', '歌手', '专辑', '歌单', 'MV'];

  final TextEditingController _controller = TextEditingController();
  final Set<String> _downloadingHashes = {};
  late final TabController _tabController;
  Timer? _suggestionTimer;

  List<String> _searchHistory = [];
  List<HotSearchCategory> _hotSearch = [];
  List<SearchSuggestion> _suggestions = [];
  List<Song> _songs = [];
  List<Map<String, dynamic>> _artists = [];
  List<Map<String, dynamic>> _albums = [];
  List<Map<String, dynamic>> _playlists = [];
  List<Map<String, dynamic>> _mvs = [];
  final List<int> _totals = List.filled(5, 0);
  final List<int> _pages = List.filled(5, 1);
  final List<bool> _loadingMore = List.filled(5, false);
  bool _isSearching = false;
  bool _isHotSearchLoading = true;
  int _searchGeneration = 0;
  String _activeQuery = '';

  @override
  void initState() {
    super.initState();
    _tabController = TabController(length: _tabs.length, vsync: this);
    _controller.addListener(_onQueryChanged);
    _loadSearchHistory();
    _loadHotSearch();
    // 带初始关键词进入时，搜索须延迟到首帧后执行：_doSearch 内的
    // FocusScope.of(context) 等祖先查找在 initState 阶段会抛异常，
    // 直接调用会把搜索流程中断（表现为跳转过来但没有任何搜索）。
    if (widget.initialQuery.trim().isNotEmpty) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _applyInitialQuery();
      });
    }
  }

  Future<void> _loadSearchHistory() async {
    final history = await SearchHistoryService.load();
    if (!mounted) return;
    setState(() => _searchHistory = history);
  }

  @override
  void didUpdateWidget(covariant SearchScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.initialQuery != oldWidget.initialQuery) _applyInitialQuery();
  }

  void _applyInitialQuery() {
    final query = widget.initialQuery.trim();
    if (query.isEmpty) return;
    _controller.value = TextEditingValue(
      text: query,
      selection: TextSelection.collapsed(offset: query.length),
    );
    _doSearch(query);
  }

  Future<void> _loadHotSearch() async {
    final categories = await MusicApiService.getHotSearch();
    if (!mounted) return;
    setState(() {
      _hotSearch = categories;
      _isHotSearchLoading = false;
    });
  }

  void _onQueryChanged() {
    _suggestionTimer?.cancel();
    final query = _controller.text.trim();
    if (query.isEmpty) {
      setState(() {
        _suggestions = [];
        _activeQuery = '';
      });
      return;
    }
    setState(() {});
    _suggestionTimer = Timer(const Duration(milliseconds: 300), () async {
      final suggestions = await MusicApiService.getSearchSuggestions(query);
      if (!mounted || _controller.text.trim() != query) return;
      setState(() => _suggestions = suggestions.take(10).toList());
    });
  }

  Future<void> _doSearch(String keyword) async {
    final query = keyword.trim();
    if (query.isEmpty) return;
    _suggestionTimer?.cancel();
    FocusScope.of(context).unfocus();
    // 记录搜索历史
    final history = await SearchHistoryService.add(query);
    if (mounted) setState(() => _searchHistory = history);
    final generation = ++_searchGeneration;
    setState(() {
      _activeQuery = query;
      _suggestions = [];
      _isSearching = true;
      for (var i = 0; i < 5; i++) {
        _pages[i] = 1;
        _totals[i] = 0;
        _loadingMore[i] = false;
      }
    });

    final results = await Future.wait<dynamic>([
      MusicApiService.searchSongPage(query, pageSize: _pageSize),
      MusicApiService.searchArtists(query, pageSize: _pageSize),
      MusicApiService.searchAlbums(query, pageSize: _pageSize),
      MusicApiService.searchPlaylists(query, pageSize: _pageSize),
      MusicApiService.searchMVs(query, pageSize: _pageSize),
    ]);
    if (!mounted || query != _activeQuery || generation != _searchGeneration) {
      return;
    }
    setState(() {
      final songs = results[0] as SearchPage<Song>;
      final artists = results[1] as SearchPage<Map<String, dynamic>>;
      final albums = results[2] as SearchPage<Map<String, dynamic>>;
      final playlists = results[3] as SearchPage<Map<String, dynamic>>;
      final mvs = results[4] as SearchPage<Map<String, dynamic>>;
      _songs = songs.items;
      _artists = artists.items;
      _albums = albums.items;
      _playlists = playlists.items;
      _mvs = mvs.items;
      _totals
        ..[0] = songs.total
        ..[1] = artists.total
        ..[2] = albums.total
        ..[3] = playlists.total
        ..[4] = mvs.total;
      _isSearching = false;
    });
  }

  Future<void> _loadMore(int index) async {
    if (_loadingMore[index] || _itemCount(index) >= _totals[index]) return;
    final query = _activeQuery;
    final generation = _searchGeneration;
    final nextPage = _pages[index] + 1;
    setState(() => _loadingMore[index] = true);
    switch (index) {
      case 0:
        final result = await MusicApiService.searchSongPage(query,
            page: nextPage, pageSize: _pageSize);
        if (mounted &&
            query == _activeQuery &&
            generation == _searchGeneration) {
          _songs.addAll(result.items);
        }
      case 1:
        final result = await MusicApiService.searchArtists(query,
            page: nextPage, pageSize: _pageSize);
        if (mounted &&
            query == _activeQuery &&
            generation == _searchGeneration) {
          _artists.addAll(result.items);
        }
      case 2:
        final result = await MusicApiService.searchAlbums(query,
            page: nextPage, pageSize: _pageSize);
        if (mounted &&
            query == _activeQuery &&
            generation == _searchGeneration) {
          _albums.addAll(result.items);
        }
      case 3:
        final result = await MusicApiService.searchPlaylists(query,
            page: nextPage, pageSize: _pageSize);
        if (mounted &&
            query == _activeQuery &&
            generation == _searchGeneration) {
          _playlists.addAll(result.items);
        }
      case 4:
        final result = await MusicApiService.searchMVs(query,
            page: nextPage, pageSize: _pageSize);
        if (mounted &&
            query == _activeQuery &&
            generation == _searchGeneration) {
          _mvs.addAll(result.items);
        }
    }
    if (!mounted || query != _activeQuery || generation != _searchGeneration) {
      return;
    }
    setState(() {
      _pages[index] = nextPage;
      _loadingMore[index] = false;
    });
  }

  int _itemCount(int index) => switch (index) {
        0 => _songs.length,
        1 => _artists.length,
        2 => _albums.length,
        3 => _playlists.length,
        _ => _mvs.length,
      };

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

  Future<void> _playMv(Map<String, dynamic> item) async {
    final mvHash = item['id']?.toString() ?? '';
    final title = item['title']?.toString() ?? 'MV';
    if (mvHash.isEmpty) {
      AppToast.show(context, 'MV 信息不完整，无法播放', isError: true);
      return;
    }
    AppToast.show(context, '正在获取 MV: $title');
    final url = await MusicApiService.getMvUrl(mvHash);
    if (!mounted) return;
    if (url == null) {
      AppToast.show(context, 'MV 暂无可用播放源（可能需要 VIP 或版权受限）',
          isError: true);
      return;
    }
    // 打开系统默认播放器播流（应用内 libmpv 仅音频模式挂载，无视频管线）。
    final result = await OpenFile.open(url);
    if (!mounted) return;
    if (result.type != ResultType.done) {
      AppToast.show(context, '无法打开 MV: ${result.message}', isError: true);
    }
  }

  @override
  void dispose() {
    _suggestionTimer?.cancel();
    _controller.removeListener(_onQueryChanged);
    _controller.dispose();
    _tabController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppTheme.bgWarm,
      body: SafeArea(
        child: Column(
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 16, 16, 8),
              child: _buildSearchField(),
            ),
            if (_suggestions.isNotEmpty) _buildSuggestions(),
            if (_activeQuery.isNotEmpty) _buildTabs(),
            Expanded(child: _buildBody()),
          ],
        ),
      ),
    );
  }

  Widget _buildSearchField() {
    return Container(
      decoration: BoxDecoration(
        color: AppTheme.surfaceWhite,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: AppTheme.borderWarm),
      ),
      child: TextField(
        controller: _controller,
        textInputAction: TextInputAction.search,
        onSubmitted: _doSearch,
        decoration: InputDecoration(
          hintText: '搜索歌曲、歌手、专辑、歌单和 MV',
          hintStyle: TextStyle(fontSize: 14, color: AppTheme.textSecondary),
          prefixIcon: Icon(Icons.search_rounded, color: AppTheme.accentOrange),
          suffixIcon: _controller.text.isEmpty
              ? null
              : IconButton(
                  tooltip: '清空',
                  icon: const Icon(Icons.clear, size: 18),
                  onPressed: _controller.clear,
                ),
          border: InputBorder.none,
          contentPadding: const EdgeInsets.symmetric(vertical: 14),
        ),
      ),
    );
  }

  Widget _buildSuggestions() {
    return Container(
      constraints: const BoxConstraints(maxHeight: 300),
      margin: const EdgeInsets.fromLTRB(16, 0, 16, 8),
      decoration: BoxDecoration(
        color: AppTheme.surfaceWhite,
        border: Border.all(color: AppTheme.borderWarm),
        borderRadius: BorderRadius.circular(8),
      ),
      // ListTile 的水波纹绘制在最近的 Material 上；外层带背景色的
      // DecoratedBox 会遮挡它。包一层透明 Material 消除断言并恢复涟漪。
      child: Material(
        type: MaterialType.transparency,
        child: ListView.builder(
          shrinkWrap: true,
          itemCount: _suggestions.length,
          itemBuilder: (context, index) {
            final suggestion = _suggestions[index];
            final label = switch (suggestion.type) {
              'album' => '专辑',
              'mv' => 'MV',
              _ => '歌曲',
            };
            return ListTile(
              dense: true,
              leading:
                  Icon(Icons.search, size: 18, color: AppTheme.textSecondary),
              title: Text.rich(
                _highlightMatch(suggestion.keyword, _controller.text.trim()),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
              trailing: Text(label,
                  style:
                      TextStyle(fontSize: 12, color: AppTheme.textSecondary)),
              onTap: () {
                _controller.value = TextEditingValue(
                  text: suggestion.keyword,
                  selection: TextSelection.collapsed(
                      offset: suggestion.keyword.length),
                );
                _doSearch(suggestion.keyword);
              },
            );
          },
        ),
      ),
    );
  }

  // 对关键词里按输入顺序逐字命中的字符高亮（“单字索引”式模糊搜索展示）
  TextSpan _highlightMatch(String keyword, String query) {
    if (query.isEmpty) {
      return TextSpan(
          text: keyword, style: TextStyle(color: AppTheme.textPrimary));
    }
    final spans = <TextSpan>[];
    final queryChars = query.split('');
    var qi = 0;
    var ci = 0;
    for (; ci < keyword.length && qi < queryChars.length; ci++) {
      final ch = keyword[ci];
      if (ch == queryChars[qi]) {
        spans.add(TextSpan(
          text: ch,
          style: TextStyle(
              color: AppTheme.accentOrange, fontWeight: FontWeight.bold),
        ));
        qi++;
      } else {
        spans.add(TextSpan(text: ch, style: TextStyle(color: AppTheme.textPrimary)));
      }
    }
    // 追加关键词剩余未匹配的字符（正常色）；不追加输入多余字符，避免内容串味
    while (ci < keyword.length) {
      spans.add(TextSpan(
          text: keyword[ci], style: TextStyle(color: AppTheme.textPrimary)));
      ci++;
    }
    return TextSpan(
        text: '', style: TextStyle(color: AppTheme.textPrimary), children: spans);
  }

  Widget _buildTabs() {
    return TabBar(
      controller: _tabController,
      isScrollable: true,
      tabAlignment: TabAlignment.start,
      labelColor: AppTheme.accentOrange,
      unselectedLabelColor: AppTheme.textSecondary,
      indicatorColor: AppTheme.accentOrange,
      tabs: List.generate(
        _tabs.length,
        // 综合页不显示计数；其余 Tab 计数取类型索引（tab-1）。
        (index) => Tab(
            text: index == 0
                ? _tabs[0]
                : '${_tabs[index]} ${_totals[index - 1]}'),
      ),
    );
  }

  Widget _buildBody() {
    if (_activeQuery.isEmpty) return _buildStartView();
    if (_isSearching) return const LoadingView();
    return TabBarView(
      controller: _tabController,
      children: [
        _buildMixedView(),
        _buildSongList(),
        _buildContentGrid(_artists, 1, Icons.person_outline_rounded),
        _buildContentGrid(_albums, 2, Icons.album_outlined),
        _buildContentGrid(_playlists, 3, Icons.queue_music_rounded),
        _buildContentGrid(_mvs, 4, Icons.ondemand_video_outlined),
      ],
    );
  }

  // 空查询状态：搜索历史（如有）+ 热搜列表
  Widget _buildStartView() {
    if (_isHotSearchLoading) return const LoadingView();
    return ListView(
      padding: const EdgeInsets.fromLTRB(20, 8, 20, 24),
      children: [
        if (_searchHistory.isNotEmpty) ..._buildHistorySection(),
        if (_hotSearch.isEmpty)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 40),
            child: Center(
              child: Text('暂无热搜',
                  style: TextStyle(color: AppTheme.textSecondary)),
            ),
          )
        else ...[
          Text('热搜',
              style: TextStyle(
                  fontSize: 18,
                  fontWeight: FontWeight.bold,
                  color: AppTheme.textPrimary)),
          const SizedBox(height: 16),
          for (final category in _hotSearch) ...[
            Text(category.name,
                style: TextStyle(
                    fontSize: 14,
                    fontWeight: FontWeight.w600,
                    color: AppTheme.textPrimary)),
            const SizedBox(height: 10),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: category.keywords.asMap().entries.map((entry) {
                final popular = entry.key < 3;
                return ActionChip(
                  avatar: popular
                      ? Icon(Icons.local_fire_department_rounded,
                          size: 16, color: AppTheme.accentOrange)
                      : null,
                  label: Text(entry.value),
                  backgroundColor: AppTheme.surfaceWhite,
                  side: BorderSide(
                      color: popular
                          ? AppTheme.accentOrange.withOpacity(0.45)
                          : AppTheme.borderWarm),
                  onPressed: () {
                    _controller.value = TextEditingValue(
                      text: entry.value,
                      selection:
                          TextSelection.collapsed(offset: entry.value.length),
                    );
                    _doSearch(entry.value);
                  },
                );
              }).toList(),
            ),
            const SizedBox(height: 20),
          ],
        ],
      ],
    );
  }

  List<Widget> _buildHistorySection() {
    return [
      Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text('搜索历史',
              style: TextStyle(
                  fontSize: 18,
                  fontWeight: FontWeight.bold,
                  color: AppTheme.textPrimary)),
          TextButton.icon(
            onPressed: () async {
              await SearchHistoryService.clear();
              if (!mounted) return;
              setState(() => _searchHistory = []);
            },
            icon: const Icon(Icons.delete_sweep_outlined, size: 16),
            label: const Text('清空'),
            style: TextButton.styleFrom(
                foregroundColor: AppTheme.textSecondary,
                visualDensity: VisualDensity.compact),
          ),
        ],
      ),
      const SizedBox(height: 4),
      Wrap(
        spacing: 8,
        runSpacing: 8,
        children: _searchHistory.map((keyword) {
          return ActionChip(
            avatar: Icon(Icons.history, size: 15, color: AppTheme.textSecondary),
            label: Text(keyword),
            backgroundColor: AppTheme.surfaceWhite,
            side: BorderSide(color: AppTheme.borderWarm),
            onPressed: () {
              _controller.value = TextEditingValue(
                text: keyword,
                selection: TextSelection.collapsed(offset: keyword.length),
              );
              _doSearch(keyword);
            },
          );
        }).toList(),
      ),
      const SizedBox(height: 24),
    ];
  }

  Widget _buildSongList() {
    if (_songs.isEmpty) {
      return const EmptyView(
          message: '未找到相关结果',
          icon: Icons.search_off_rounded,
          spacing: 10);
    }
    return ListView.separated(
      padding: const EdgeInsets.all(16),
      itemCount: _songs.length + 1,
      separatorBuilder: (_, __) => const SizedBox(height: 8),
      itemBuilder: (context, index) {
        if (index == _songs.length) {
          return LoadMoreButton(
            hasMore: _songs.length < _totals[0],
            isLoading: _loadingMore[0],
            label: '查看更多 (${_songs.length}/${_totals[0]})',
            onTap: () => _loadMore(0),
          );
        }
        final song = _songs[index];
        return SongRow(
          song: song,
          variant: SongRowVariant.tile,
          isDownloading: _downloadingHashes.contains(song.hash),
          onDownload: () => _downloadSong(song),
          onTap: () => context
              .read<AudioPlayerManager>()
              .playSong(song, newPlaylist: _songs),
        );
      },
    );
  }

  // ==================== 综合结果页 ====================
  //
  // 复用 _doSearch 已并行拉取的 5 类数据，按内容自适应分区：
  // 只有有结果的区块才渲染，各区块"查看全部"跳转对应 Tab。

  Widget _buildMixedView() {
    final hasResults = _songs.isNotEmpty ||
        _artists.isNotEmpty ||
        _albums.isNotEmpty ||
        _playlists.isNotEmpty ||
        _mvs.isNotEmpty;
    if (!hasResults) {
      return const EmptyView(
          message: '未找到相关结果',
          icon: Icons.search_off_rounded,
          spacing: 10);
    }
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        if (_artists.isNotEmpty) _buildMixedArtistSection(),
        if (_songs.isNotEmpty) _buildMixedSongSection(),
        if (_albums.isNotEmpty)
          _buildMixedCardSection(_albums, 2, Icons.album_outlined, '专辑'),
        if (_playlists.isNotEmpty)
          _buildMixedCardSection(
              _playlists, 3, Icons.queue_music_rounded, '歌单'),
        if (_mvs.isNotEmpty)
          _buildMixedCardSection(_mvs, 4, Icons.ondemand_video_outlined, 'MV'),
      ],
    );
  }

  Widget _buildMixedSectionHeader(String title, int total, int tabIndex) {
    return Padding(
      padding: const EdgeInsets.only(top: 8, bottom: 12),
      child: Row(
        children: [
          Text(title,
              style: const TextStyle(
                  fontSize: 16, fontWeight: FontWeight.bold)),
          const SizedBox(width: 8),
          Text('$total 个结果',
              style:
                  TextStyle(fontSize: 12, color: AppTheme.textSecondary)),
          const Spacer(),
          TextButton(
            onPressed: () => _tabController.animateTo(tabIndex),
            child: const Text('查看全部'),
          ),
        ],
      ),
    );
  }

  /// 歌手区：横向头像卡片。
  Widget _buildMixedArtistSection() {
    final artists = _artists.take(10).toList();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _buildMixedSectionHeader('歌手', _totals[1], 2),
        SizedBox(
          height: 116,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            itemCount: artists.length,
            separatorBuilder: (_, __) => const SizedBox(width: 14),
            itemBuilder: (context, index) {
              final artist = artists[index];
              final name = artist['title']?.toString() ?? '';
              return InkWell(
                borderRadius: BorderRadius.circular(58),
                onTap: () => _openContent(artist, 1),
                child: SizedBox(
                  width: 84,
                  child: Column(
                    children: [
                      CoverImage(
                        url: artist['cover']?.toString() ?? '',
                        icon: Icons.person_outline_rounded,
                        width: 76,
                        height: 76,
                      ),
                      const SizedBox(height: 6),
                      Text(name,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: const TextStyle(fontSize: 12)),
                    ],
                  ),
                ),
              );
            },
          ),
        ),
      ],
    );
  }

  /// 歌曲区：前 10 首歌曲行。
  Widget _buildMixedSongSection() {
    final songs = _songs.take(10).toList();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _buildMixedSectionHeader('歌曲', _totals[0], 1),
        ...songs.map(
          (song) => SongRow(
            song: song,
            variant: SongRowVariant.tile,
            isDownloading: _downloadingHashes.contains(song.hash),
            onDownload: () => _downloadSong(song),
            onTap: () => context
                .read<AudioPlayerManager>()
                .playSong(song, newPlaylist: _songs),
          ),
        ),
      ],
    );
  }

  /// 专辑/歌单/MV 区：横向封面卡片。
  Widget _buildMixedCardSection(
      List<Map<String, dynamic>> items, int typeIndex, IconData icon,
      String title) {
    final cards = items.take(10).toList();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _buildMixedSectionHeader(title, _totals[typeIndex], typeIndex + 1),
        SizedBox(
          height: 218,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            itemCount: cards.length,
            separatorBuilder: (_, __) => const SizedBox(width: 12),
            itemBuilder: (context, index) {
              return SizedBox(
                width: 164,
                child: _buildContentCard(cards[index], typeIndex, icon),
              );
            },
          ),
        ),
        const SizedBox(height: 8),
      ],
    );
  }

  Widget _buildContentGrid(
      List<Map<String, dynamic>> items, int index, IconData placeholder) {
    if (items.isEmpty) {
      return const EmptyView(
          message: '未找到相关结果',
          icon: Icons.search_off_rounded,
          spacing: 10);
    }
    return LayoutBuilder(builder: (context, constraints) {
      final columns = constraints.maxWidth >= 1000
          ? 5
          : constraints.maxWidth >= 720
              ? 4
              : constraints.maxWidth >= 480
                  ? 3
                  : 2;
      return GridView.builder(
        padding: const EdgeInsets.all(16),
        gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
          crossAxisCount: columns,
          mainAxisSpacing: 12,
          crossAxisSpacing: 12,
          childAspectRatio: 0.78,
        ),
        itemCount: items.length + 1,
        itemBuilder: (context, itemIndex) {
          if (itemIndex == items.length) {
            return LoadMoreButton(
              hasMore: items.length < _totals[index],
              isLoading: _loadingMore[index],
              label: '查看更多 (${items.length}/${_totals[index]})',
              onTap: () => _loadMore(index),
            );
          }
          final item = items[itemIndex];
          return _buildContentCard(item, index, placeholder);
        },
      );
    });
  }

  Widget _buildContentCard(
      Map<String, dynamic> item, int index, IconData placeholder) {
    final title = item['title']?.toString() ?? '';
    final subtitle = item['subtitle']?.toString() ?? '';
    final count = item['count'] as int? ?? 0;
    final duration = item['duration'] as int? ?? 0;
    return Material(
      color: AppTheme.surfaceWhite,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(8),
        side: BorderSide(color: AppTheme.borderWarm),
      ),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: () => _openContent(item, index),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Stack(
                fit: StackFit.expand,
                children: [
                  CoverImage(url: item['cover']?.toString() ?? '', icon: placeholder),
                  if (duration > 0)
                    Positioned(
                      right: 6,
                      bottom: 6,
                      child: Container(
                        padding: const EdgeInsets.symmetric(
                            horizontal: 6, vertical: 3),
                        color: Colors.black54,
                        child: Text(_formatDuration(duration),
                            style: const TextStyle(
                                color: Colors.white, fontSize: 11)),
                      ),
                    ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(10, 9, 10, 10),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(fontWeight: FontWeight.w600)),
                  const SizedBox(height: 4),
                  Text(count > 0 ? '$subtitle · $count 首' : subtitle,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                          fontSize: 12, color: AppTheme.textSecondary)),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  void _openContent(Map<String, dynamic> item, int index) {
    // 歌手：通过 onOpenDetail 在内容区打开歌手歌曲页（与专辑详情一致，不新开全屏路由）
    if (index == 1) {
      final name = item['title']?.toString() ?? '';
      if (name.isEmpty) return;
      widget.onOpenDetail(
        AlbumDetailDestination(
          id: name,
          title: name,
          coverUrl: item['cover']?.toString(),
          type: 'artist',
        ),
      );
      return;
    }
    // MV：取直链后调系统默认播放器播放（应用内无视频渲染管线，
    // libmpv 只以音频模式挂载；系统播放器可播流式 mp4）。
    if (index == 4) {
      _playMv(item);
      return;
    }
    if (index != 2 && index != 3) return;
    final id = item['id']?.toString() ?? '';
    if (id.isEmpty) return;
    widget.onOpenDetail(
      AlbumDetailDestination(
        id: id,
        title: item['title']?.toString() ?? '',
        coverUrl: item['cover']?.toString(),
        artist: item['subtitle']?.toString(),
        type: index == 2 ? 'album' : 'playlist',
      ),
    );
  }

  String _formatDuration(int seconds) =>
      '${(seconds ~/ 60).toString().padLeft(2, '0')}:${(seconds % 60).toString().padLeft(2, '0')}';
}
