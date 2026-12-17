import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router'

const routes: RouteRecordRaw[] = [
  { path: '/', name: 'home', component: () => import('@/views/HomeView.vue') },
  {
    path: '/discover',
    name: 'discover',
    component: () => import('@/views/DiscoverPlaylistsView.vue'),
  },
  { path: '/daily', name: 'daily', component: () => import('@/views/DailyView.vue') },
  { path: '/rank/:id', name: 'rank', component: () => import('@/views/RankView.vue') },
  { path: '/album/:id', name: 'album', component: () => import('@/views/AlbumView.vue') },
  { path: '/artist/:id', name: 'artist', component: () => import('@/views/ArtistView.vue') },
  {
    path: '/playlist/:gid',
    name: 'playlist',
    component: () => import('@/views/PlaylistView.vue'),
  },
  { path: '/mv/:hash', name: 'mv', component: () => import('@/views/MvView.vue') },
  {
    path: '/library/:preset?',
    name: 'library',
    component: () => import('@/views/LibraryView.vue'),
  },
  { path: '/search', name: 'search', component: () => import('@/views/SearchView.vue') },
  { path: '/account', name: 'account', component: () => import('@/views/AccountView.vue') },
  { path: '/player', name: 'player', component: () => import('@/views/PlayerView.vue') },
  {
    path: '/settings',
    name: 'settings',
    component: () => import('@/views/SettingsView.vue'),
  },
  {
    path: '/about',
    name: 'about',
    component: () => import('@/views/AboutView.vue'),
  },
  {
    path: '/games',
    name: 'games',
    component: () => import('@/views/GameView.vue'),
  },
  {
    path: '/overlay',
    name: 'overlay',
    component: () => import('@/views/LyricsOverlay.vue'),
  },
  {
    path: '/taskbar',
    name: 'taskbar',
    component: () => import('@/views/LyricsOverlay.vue'),
  },
]

export default createRouter({
  history: createWebHashHistory(),
  routes,
})
