#![forbid(unsafe_code)]

use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Locale {
    #[default]
    ZhHansCn,
    EnUs,
}

impl Locale {
    pub const ALL: [Self; 2] = [Self::ZhHansCn, Self::EnUs];

    pub const fn tag(self) -> &'static str {
        match self {
            Self::ZhHansCn => "zh-Hans-CN",
            Self::EnUs => "en-US",
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::ZhHansCn => "简体中文",
            Self::EnUs => "English",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::ZhHansCn => Self::EnUs,
            Self::EnUs => Self::ZhHansCn,
        }
    }

    pub fn from_tag(tag: &str) -> Option<Self> {
        let normalized = tag.trim().replace('_', "-").to_ascii_lowercase();
        let mut parts = normalized.split('-');
        match parts.next()? {
            "en" => Some(Self::EnUs),
            "zh" => {
                let script = parts.next();
                let region = parts.next();
                let is_traditional = matches!(script, Some("hant")) || matches!(region, Some("tw" | "hk" | "mo"));
                if is_traditional {
                    None
                } else {
                    Some(Self::ZhHansCn)
                }
            }
            _ => None,
        }
    }

    pub fn from_system_tag(tag: Option<&str>) -> Self {
        tag.and_then(Self::from_tag).unwrap_or(Self::EnUs)
    }

    pub fn detect_system() -> Self {
        let tag = sys_locale::get_locale();
        Self::from_system_tag(tag.as_deref())
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tag())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Region {
    #[default]
    ZhCn,
    EnUs,
    EnGb,
}

impl Region {
    pub const ALL: [Self; 3] = [Self::ZhCn, Self::EnUs, Self::EnGb];

    pub const fn tag(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
            Self::EnGb => "en-GB",
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::ZhCn => "中国大陆",
            Self::EnUs => "United States",
            Self::EnGb => "United Kingdom",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::ZhCn => Self::EnUs,
            Self::EnUs => Self::EnGb,
            Self::EnGb => Self::ZhCn,
        }
    }

    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag.to_ascii_lowercase().as_str() {
            "zh-cn" | "zh-hans-cn" => Some(Self::ZhCn),
            "en-us" => Some(Self::EnUs),
            "en-gb" => Some(Self::EnGb),
            _ => None,
        }
    }
}

macro_rules! message_keys {
    ($( $variant:ident => $key:literal ),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum MessageKey {
            $( $variant ),*
        }

        impl MessageKey {
            pub const ALL: &'static [Self] = &[ $( Self::$variant ),* ];

            pub const fn key(self) -> &'static str {
                match self {
                    $( Self::$variant => $key ),*
                }
            }
        }
    };
}

message_keys! {
    NavDiscover => "nav.discover",
    NavSearch => "nav.search",
    NavLibrary => "nav.library",
    NavRecent => "nav.recent",
    NavFavorites => "nav.favorites",
    NavLocal => "nav.local",
    NavSettings => "nav.settings",
    TitleSearchPlaceholder => "titlebar.search_placeholder",
    TitleBack => "titlebar.back",
    TitleForward => "titlebar.forward",
    TitleTheme => "titlebar.theme",
    TitleWindowMinimize => "titlebar.window_minimize",
    TitleWindowMaximize => "titlebar.window_maximize",
    TitleWindowClose => "titlebar.window_close",
    SidebarPlaylists => "sidebar.playlists",
    SidebarCreatePlaylist => "sidebar.create_playlist",
    SidebarCreatePlaylistHint => "sidebar.create_playlist_hint",
    SidebarViewAllPlaylists => "sidebar.view_all_playlists",
    PlaylistsSubtitle => "playlists.subtitle",
    SidebarLocalLibrary => "sidebar.local_library",
    SidebarSynced => "sidebar.synced",
    SidebarUsedOf => "sidebar.used_of",
    SidebarPlaylistPlaying => "sidebar.playlist_playing",
    DiscoverNowPlaying => "discover.now_playing",
    DiscoverFromPlaylist => "discover.from_playlist",
    DiscoverPlay => "discover.play",
    DiscoverPause => "discover.pause",
    DiscoverLike => "discover.like",
    DiscoverUnlike => "discover.unlike",
    DiscoverAddToPlaylist => "discover.add_to_playlist",
    AddOnlineToPlaylistAria => "search.add_online_to_playlist_aria",
    AddPlaylistEmptyTitle => "add_playlist.empty_title",
    AddPlaylistEmptyBody => "add_playlist.empty_body",
    AddPlaylistCreateLabel => "add_playlist.create_label",
    AddPlaylistCreatePlaceholder => "add_playlist.create_placeholder",
    AddPlaylistCreateSubmit => "add_playlist.create_submit",
    DiscoverMore => "discover.more",
    DiscoverLyrics => "discover.lyrics",
    DiscoverTrackInfo => "discover.track_info",
    DiscoverSimilar => "discover.similar",
    DiscoverImmersive => "discover.immersive",
    DiscoverLyricsSource => "discover.lyrics_source",
    DiscoverLyricsOffset => "discover.lyrics_offset",
    DiscoverLyricsTranslation => "discover.lyrics_translation",
    DiscoverTranslationOn => "discover.translation_on",
    DiscoverQualities => "discover.qualities",
    PlayerShuffle => "player.shuffle",
    PlayerPrevious => "player.previous",
    PlayerPlay => "player.play",
    PlayerPause => "player.pause",
    PlayerNext => "player.next",
    PlayerRepeatOff => "player.repeat_off",
    PlayerRepeatAll => "player.repeat_all",
    PlayerRepeatOne => "player.repeat_one",
    PlayerSeek => "player.seek",
    PlayerVolume => "player.volume",
    PlayerMute => "player.mute",
    PlayerQueue => "player.queue",
    QueueEmptyTitle => "queue.empty_title",
    QueueEmptyBody => "queue.empty_body",
    QueueRemove => "queue.remove",
    QueueClear => "queue.clear",
    A11yRemoveFromQueue => "a11y.remove_from_queue",
    PlayerLyrics => "player.lyrics",
    PlayerNowPlaying => "player.now_playing",
    PlayerFollowLyrics => "player.follow_lyrics",
    PlayerQuality => "player.quality",
    NowPlayingEyebrow => "now_playing.eyebrow",
    LyricsTitle => "lyrics.title",
    LyricsFooterHint => "lyrics.footer_hint",
    TrackInfoArtist => "track_info.artist",
    TrackInfoAlbum => "track_info.album",
    TrackInfoRelease => "track_info.release",
    TrackInfoDuration => "track_info.duration",
    UpdateReadyTitle => "update.ready_title",
    UpdateReadyBody => "update.ready_body",
    UpdateRestartNow => "update.restart_now",
    UpdateSkipVersion => "update.skip_version",
    UpdateRestartFailed => "update.restart_failed",
    UpdateSkipFailed => "update.skip_failed",
    SearchTitle => "search.title",
    SearchTitleEmpty => "search.title_empty",
    SearchSummary => "search.summary",
    SearchSummaryEmpty => "search.summary_empty",
    SearchFilterAll => "search.filter_all",
    SearchFilterPlaylists => "search.filter_playlists",
    SearchFilterTracks => "search.filter_tracks",
    SearchFilterAlbums => "search.filter_albums",
    SearchFilterArtists => "search.filter_artists",
    SearchMatchedPlaylists => "search.matched_playlists",
    SearchMatchedPlaylistsHint => "search.matched_playlists_hint",
    SearchMatchedTracks => "search.matched_tracks",
    SearchResultCount => "search.result_count",
    SearchCreatePlaylist => "search.create_playlist",
    SearchNoResultsTitle => "search.no_results_title",
    SearchNoResultsBody => "search.no_results_body",
    SearchClearQuery => "search.clear_query",
    SearchSortRelevance => "search.sort_relevance",
    SearchOnlineSection => "search.online_section",
    SearchOnlineSummary => "search.online_summary",
    SearchLocalSection => "search.local_section",
    SearchLocalSummary => "search.local_summary",
    SearchLocalEmpty => "search.local_empty",
    SearchSourceLocal => "search.source_local",
    SearchSourceOnline => "search.source_online",
    SearchOnlineHint => "search.online_hint",
    SearchOnlineLoading => "search.online_loading",
    SearchOnlineEmpty => "search.online_empty",
    SearchOnlineFailed => "search.online_failed",
    SearchOnlineDisabled => "search.online_disabled",
    SearchOnlineRetry => "search.online_retry",
    SearchOnlinePlay => "search.online_play",
    SearchOnlineLoadMore => "search.online_load_more",
    SearchOnlineLoadingMore => "search.online_loading_more",
    DiscoverEmptyTitle => "discover.empty_title",
    DiscoverEmptyBody => "discover.empty_body",
    PlaylistEditorialPick => "playlist.editorial_pick",
    PlaylistCuratedBy => "playlist.curated_by",
    PlaylistCreatedBy => "playlist.created_by",
    PlaylistMyPlaylist => "playlist.my_playlist",
    PlaylistPlay => "playlist.play",
    PlaylistMore => "playlist.more",
    PlaylistUpdatedToday => "playlist.updated_today",
    PlaylistUpdatedDays => "playlist.updated_days",
    PlaylistUpdatedWeek => "playlist.updated_week",
    PlaylistUpdatedWeeks => "playlist.updated_weeks",
    PlaylistUpdatedPrefix => "playlist.updated_prefix",
    PlaylistDescriptionFallback => "playlist.description_fallback",
    PlaylistMissingTitle => "playlist.missing_title",
    PlaylistMissingBody => "playlist.missing_body",
    PlaylistEmptyTitle => "playlist.empty_title",
    PlaylistEmptyBody => "playlist.empty_body",
    LibraryTitle => "library.title",
    LibrarySubtitle => "library.subtitle",
    LibraryImportFolder => "library.import_folder",
    LibraryAllTracks => "library.all_tracks",
    LibraryLocalReady => "library.local_ready",
    LibraryEmptyBadge => "library.empty_badge",
    LibraryFilterAll => "library.filter_all",
    LibraryFilterDownloaded => "library.filter_downloaded",
    LibraryFilterHiRes => "library.filter_hires",
    LibraryBrowseSongs => "library.browse_songs",
    LibraryBrowseArtists => "library.browse_artists",
    LibraryBrowseAlbums => "library.browse_albums",
    LibraryBackArtists => "library.back_artists",
    LibraryBackAlbums => "library.back_albums",
    LibraryUnknownArtist => "library.unknown_artist",
    LibraryUnknownAlbum => "library.unknown_album",
    RecentTitle => "recent.title",
    RecentSubtitle => "recent.subtitle",
    FavoritesTitle => "favorites.title",
    FavoritesSubtitle => "favorites.subtitle",
    LocalTitle => "local.title",
    LocalSubtitle => "local.subtitle",
    LocalScanFolder => "local.scan_folder",
    LocalSyncedBadge => "local.synced_badge",
    LocalStorage => "local.storage",
    LocalScanning => "local.scanning",
    LocalScanCancel => "local.scan_cancel",
    LocalScanCancelling => "local.scan_cancelling",
    LocalScanProgress => "local.scan_progress",
    LocalRescan => "local.rescan",
    LocalMissingCount => "local.missing_count",
    LocalMissingHint => "local.missing_hint",
    LocalTrackMissingTooltip => "local.track_missing_tooltip",
    AudioOutputUnavailable => "audio.output_unavailable",
    AudioOutputDescription => "audio.output_description",
    AudioRetry => "audio.retry",
    AudioUnavailableTooltip => "audio.unavailable_tooltip",
    PlayerMissingFile => "player.missing_file",
    SettingsTitle => "settings.title",
    SettingsSubtitle => "settings.subtitle",
    SettingsAppearance => "settings.appearance",
    SettingsAppearanceDescription => "settings.appearance_description",
    SettingsTheme => "settings.theme",
    SettingsLanguage => "settings.language",
    SettingsInterfaceLanguage => "settings.interface_language",
    ClockAm => "clock.am",
    ClockPm => "clock.pm",
    Clock12HourFormat => "clock.12_hour_format",
    SettingsPlayback => "settings.playback",
    SettingsPlaybackDescription => "settings.playback_description",
    SettingsCacheSection => "settings.cache_section",
    SettingsCacheSectionDescription => "settings.cache_section_description",
    SettingsAbout => "settings.about",
    SettingsAboutDescription => "settings.about_description",
    SettingsAboutDataPath => "settings.about_data_path",
    SettingsAboutProject => "settings.about_project",
    SettingsAboutFeedbackHint => "settings.about_feedback_hint",
    SettingsAboutGithub => "settings.about_github",
    SettingsAboutIssues => "settings.about_issues",
    SettingsAboutStar => "settings.about_star",
    ToastOpenLinkFailed => "toast.open_link_failed",
    SettingsOnlineSearchToggle => "settings.online_search_toggle",
    SettingsOnlineSearchToggleDescription => "settings.online_search_toggle_description",
    SettingsCrossfade => "settings.crossfade",
    SettingsCrossfadeDescription => "settings.crossfade_description",
    SettingsCrossfadeOff => "settings.crossfade_off",
    SettingsReduceMotion => "settings.reduce_motion",
    SettingsReduceMotionDescription => "settings.reduce_motion_description",
    SettingsInstantLanguageNote => "settings.instant_language_note",
    SettingsContentIndependentNote => "settings.content_independent_note",
    SettingsFollowSystem => "settings.follow_system",
    SettingsOnlineCache => "settings.online_cache",
    SettingsOnlineCacheDescription => "settings.online_cache_description",
    SettingsCacheUsage => "settings.cache_usage",
    SettingsCachePath => "settings.cache_path",
    SettingsCacheDefault => "settings.cache_default",
    SettingsCacheChange => "settings.cache_change",
    SettingsCacheReset => "settings.cache_reset",
    SettingsCacheClear => "settings.cache_clear",
    SettingsCacheClearConfirm => "settings.cache_clear_confirm",
    SettingsCacheClearCancel => "settings.cache_clear_cancel",
    SettingsCacheClearHint => "settings.cache_clear_hint",
    ToastOnlineCacheDirChanged => "toast.online_cache_dir_changed",
    ToastOnlineCacheDirFailed => "toast.online_cache_dir_failed",
    ToastOnlineCachePickerFailed => "toast.online_cache_picker_failed",
    ToastOnlineCacheClearFailed => "toast.online_cache_clear_failed",
    ToastOnlineCacheCleared => "toast.online_cache_cleared",
    ToastOnlineCacheClearPartial => "toast.online_cache_clear_partial",
    SettingsProviders => "settings.providers",
    SettingsProvidersDescription => "settings.providers_description",
    SettingsProvidersEmpty => "settings.providers_empty",
    SettingsProvidersEmptyBody => "settings.providers_empty_body",
    SettingsProvidersPrivacy => "settings.providers_privacy",
    ToastOnlineServicesEnabled => "toast.online_services_enabled",
    ToastOnlineServicesDisabled => "toast.online_services_disabled",
    ProviderErrorNetwork => "provider.error_network",
    ProviderErrorRateLimited => "provider.error_rate_limited",
    ProviderErrorTimeout => "provider.error_timeout",
    ProviderErrorNotFound => "provider.error_not_found",
    ProviderErrorUnavailable => "provider.error_unavailable",
    ProviderErrorInvalidResponse => "provider.error_invalid_response",
    ProviderErrorOther => "provider.error_other",
    ProviderCapabilitySearch => "provider.capability_search",
    ProviderCapabilityStream => "provider.capability_stream",
    ProviderCapabilityDownload => "provider.capability_download",
    ProviderCapabilityLyrics => "provider.capability_lyrics",
    ProviderCapabilityRecommendations => "provider.capability_recommendations",
    ProviderCapabilityLibrarySync => "provider.capability_library_sync",
    ProviderCapabilityCollaboration => "provider.capability_collaboration",
    ProviderCapabilityDrm => "provider.capability_drm",
    ProviderCapabilityOfflineLicense => "provider.capability_offline_license",
    TrayPlay => "tray.play",
    TrayPause => "tray.pause",
    TrayPrevious => "tray.previous",
    TrayNext => "tray.next",
    TrayShuffleOn => "tray.shuffle_on",
    TrayShuffleOff => "tray.shuffle_off",
    TrayShow => "tray.show",
    TrayQuit => "tray.quit",
    TrayTooltip => "tray.tooltip",
    TrayNowPlaying => "tray.now_playing",
    ThemeAurora => "theme.aurora",
    ThemeNeon => "theme.neon",
    ThemeVinyl => "theme.vinyl",
    ThemeEditorial => "theme.editorial",
    CreateEyebrow => "create.eyebrow",
    CreateTitle => "create.title",
    CreateSubtitle => "create.subtitle",
    CreateNameLabel => "create.name_label",
    CreateNamePlaceholder => "create.name_placeholder",
    CreateDescriptionLabel => "create.description_label",
    CreateDescriptionPlaceholder => "create.description_placeholder",
    CreateSelectTracks => "create.select_tracks",
    CreateSearchTracksPlaceholder => "create.search_tracks_placeholder",
    CreateSelectedCount => "create.selected_count",
    CreateSelectedOrderHint => "create.selected_order_hint",
    CreateEmptySelection => "create.empty_selection",
    CreateCandidatesEmptyTitle => "create.candidates_empty_title",
    CreateCandidatesEmptyBody => "create.candidates_empty_body",
    CreateCancel => "create.cancel",
    CreateSubmit => "create.submit",
    CreateSubmitHint => "create.submit_hint",
    CreateNameRequired => "create.name_required",
    CreateNameTooLong => "create.name_too_long",
    CreateDescriptionTooLong => "create.description_too_long",
    CreateRemoveTrack => "create.remove_track",
    ToastPlaylistCreated => "toast.playlist_created",
    ToastPlaylistCreatedWithTrack => "toast.playlist_created_with_track",
    ToastAddedToPlaylist => "toast.added_to_playlist",
    ToastAlreadyInPlaylist => "toast.already_in_playlist",
    ToastLiked => "toast.liked",
    ToastUnliked => "toast.unliked",
    ToastLanguageChanged => "toast.language_changed",
    ToastThemeChanged => "toast.theme_changed",
    ToastStateReset => "toast.state_reset",
    ToastStateUnreadable => "toast.state_unreadable",
    ToastStateUnsupported => "toast.state_unsupported",
    ToastAutosaveFailed => "toast.autosave_failed",
    ToastScanStarted => "toast.scan_started",
    ToastScanComplete => "toast.scan_complete",
    ToastScanPickerFailed => "toast.scan_picker_failed",
    ToastScanCancelling => "toast.scan_cancelling",
    ToastScanCancelled => "toast.scan_cancelled",
    ToastPlaybackError => "toast.playback_error",
    ToastPlaybackMissingFile => "toast.playback_missing_file",
    ToastPlaybackNoSource => "toast.playback_no_source",
    ToastAudioUnavailable => "toast.audio_unavailable",
    ToastAudioReady => "toast.audio_ready",
    ToastProviderEnabled => "toast.provider_enabled",
    ToastProviderDisabled => "toast.provider_disabled",
    ToastScanFailed => "toast.scan_failed",
    ToastOnlinePlaybackFailed => "toast.online_playback_failed",
    PlayerOnlinePreparing => "player.online_preparing",
    OperationFavorite => "operation.favorite",
    OperationPlaylistUpdate => "operation.playlist_update",
    CountTrackOne => "count.track_one",
    CountTrackOther => "count.track_other",
    CountPlaylistOne => "count.playlist_one",
    CountPlaylistOther => "count.playlist_other",
    CountResultOne => "count.result_one",
    CountResultOther => "count.result_other",
    UnitHours => "unit.hours",
    UnitMinutes => "unit.minutes",
    UnitTracks => "unit.tracks",
    UnitPlaylists => "unit.playlists",
    CommonYou => "common.you",
    CommonCurated => "common.curated",
    CommonOriginal => "common.original",
    CommonTranslation => "common.translation",
    CommonViewAll => "common.view_all",
    CommonClose => "common.close",
    CommonEdit => "common.edit",
    CommonSave => "common.save",
    CommonCancel => "common.cancel",
    CommonDelete => "common.delete",
    CommonRemove => "common.remove",
    CommonSelected => "common.selected",
    A11yPlayTrack => "a11y.play_track",
    A11yPauseTrack => "a11y.pause_track",
    A11yLikeTrack => "a11y.like_track",
    A11yUnlikeTrack => "a11y.unlike_track",
    A11yAddTrackToPlaylist => "a11y.add_track_to_playlist",
    A11yOpenPlaylist => "a11y.open_playlist",
    A11yPlayPlaylist => "a11y.play_playlist",
    A11ySelectTrack => "a11y.select_track",
    A11yDeselectTrack => "a11y.deselect_track",
    A11yRemoveTrack => "a11y.remove_track",
    A11ySeekPosition => "a11y.seek_position",
    A11yLyricLine => "a11y.lyric_line",
    A11yFilterGroup => "a11y.filter_group",
    A11yCurrentTheme => "a11y.current_theme",
    A11yCurrentLanguage => "a11y.current_language",
    PlayerNowPlayingTrack => "player.now_playing_track",
    A11yDismissToast => "a11y.dismiss_toast",
    A11yScrollbar => "a11y.scrollbar",
    AddPlaylistAlreadyIncluded => "add_playlist.already_included",
    A11yResultsUpdated => "a11y.results_updated",
    A11yCrossfadePreset => "a11y.crossfade_preset",
    UnitMilliseconds => "unit.milliseconds",
    UnitKilohertz => "unit.kilohertz",
    UnitBytes => "unit.bytes",
    UnitKilobytes => "unit.kilobytes",
    UnitMegabytes => "unit.megabytes",
    UnitGigabytes => "unit.gigabytes",
    UnitTerabytes => "unit.terabytes",
    LyricsAudioDepth => "lyrics.audio_depth",
    LyricsEmptyTitle => "lyrics.empty_title",
    LyricsEmptyBody => "lyrics.empty_body",
    A11yCloseQueue => "a11y.close_queue",
    A11yCloseLyrics => "a11y.close_lyrics",
    A11yCloseCreatePlaylist => "a11y.close_create_playlist",
    A11yCloseAddToPlaylist => "a11y.close_add_to_playlist",
    CombinedPlaylistsTracks => "format.combined_playlists_tracks",
    CombinedArtistAlbum => "format.combined_artist_album",
    CombinedQualitiesTracks => "format.combined_qualities_tracks",
    AudioQualityRate => "format.audio_quality_rate",
    SelectionCount => "selection.count",
    SelectionPlay => "selection.play",
    SelectionLike => "selection.like",
    SelectionAddToPlaylist => "selection.add_to_playlist",
    SelectionRemoveFromPlaylist => "selection.remove_from_playlist",
    SelectionClear => "selection.clear",
    SelectionDelete => "selection.delete",
    ContextPlay => "context.play",
    ContextLike => "context.like",
    ContextUnlike => "context.unlike",
    ContextAddToPlaylist => "context.add_to_playlist",
    ContextRemoveFromLibrary => "context.remove_from_library",
    ToastRemovedFromLibrary => "toast.removed_from_library",
    ContextRemoveFromPlaylist => "context.remove_from_playlist",
    ContextClearSelection => "context.clear_selection",
    ToastAddedTracksToPlaylist => "toast.added_tracks_to_playlist",
    ToastRemovedTracks => "toast.removed_tracks",
    ToastPlaylistCreatedWithTracks => "toast.playlist_created_with_tracks",
    ContextDeleteLocalFile => "context.delete_local_file",
    ContextDeleteLocalConfirm => "context.delete_local_confirm",
    ContextDeleteLocalHint => "context.delete_local_hint",
    PlaylistDelete => "playlist.delete",
    PlaylistDeleteConfirm => "playlist.delete_confirm",
    PlaylistDeleteHint => "playlist.delete_hint",
    ToastPlaylistDeleted => "toast.playlist_deleted",
    ToastNoPlayableTrack => "toast.no_playable_track",
    ToastLocalFileDeleted => "toast.local_file_deleted",
    ToastLocalFilesDeleted => "toast.local_files_deleted",
    ToastCueRemovedFromLibrary => "toast.cue_removed_from_library",
    ToastLocalFileDeleteFailed => "toast.local_file_delete_failed",
    ConfirmDeleteLocalTitle => "confirm.delete_local_title",
    ConfirmDeleteLocalSingle => "confirm.delete_local_single",
    ConfirmDeleteLocalMultiple => "confirm.delete_local_multiple",
    ConfirmDeleteMixedBody => "confirm.delete_mixed_body",
    ConfirmRemoveCueTitle => "confirm.remove_cue_title",
    ConfirmRemoveCueSingle => "confirm.remove_cue_single",
    ConfirmRemoveCueMultiple => "confirm.remove_cue_multiple",
    ConfirmDeletePlaylistTitle => "confirm.delete_playlist_title",
    ConfirmDeletePlaylistBody => "confirm.delete_playlist_body",
    ConfirmClearCacheTitle => "confirm.clear_cache_title",
    ConfirmClearCacheBody => "confirm.clear_cache_body",
}

impl MessageKey {
    pub const fn text(self, locale: Locale) -> &'static str {
        let (zh, en) = match self {
            Self::NavDiscover => ("发现", "Discover"),
            Self::NavSearch => ("搜索", "Search"),
            Self::NavLibrary => ("音乐库", "Library"),
            Self::NavRecent => ("最近播放", "Recently played"),
            Self::NavFavorites => ("已收藏", "Favorites"),
            Self::NavLocal => ("本地音乐", "Local files"),
            Self::NavSettings => ("设置", "Settings"),
            Self::TitleSearchPlaceholder => ("搜索歌曲、歌手、歌单", "Search songs, artists, playlists"),
            Self::TitleBack => ("后退", "Go back"),
            Self::TitleForward => ("前进", "Go forward"),
            Self::TitleTheme => ("切换主题", "Switch theme"),
            Self::TitleWindowMinimize => ("最小化", "Minimize"),
            Self::TitleWindowMaximize => ("最大化或还原", "Maximize or restore"),
            Self::TitleWindowClose => ("关闭", "Close"),
            Self::SidebarPlaylists => ("歌单库", "Playlists"),
            Self::SidebarCreatePlaylist => ("新建歌单", "New playlist"),
            Self::SidebarCreatePlaylistHint => ("从歌曲或空白开始", "Start from songs or a blank page"),
            Self::SidebarViewAllPlaylists => ("查看全部歌单", "View all playlists"),
            Self::PlaylistsSubtitle => (
                "打开任意歌单，或创建一个新的收藏合集。",
                "Open any playlist, or start a new collection.",
            ),
            Self::SidebarLocalLibrary => ("本地音乐", "On this device"),
            Self::SidebarSynced => ("已同步", "Synced"),
            Self::SidebarUsedOf => ("已使用 {used} / {total}", "{used} used of {total}"),
            Self::SidebarPlaylistPlaying => ("正在播放", "Now playing"),
            Self::DiscoverNowPlaying => ("正在播放", "Now playing"),
            Self::DiscoverFromPlaylist => ("来自歌单「{name}」", "From playlist “{name}”"),
            Self::DiscoverPlay => ("播放", "Play"),
            Self::DiscoverPause => ("暂停", "Pause"),
            Self::DiscoverLike => ("收藏", "Like"),
            Self::DiscoverUnlike => ("取消收藏", "Unlike"),
            Self::DiscoverAddToPlaylist => ("添加到歌单", "Add to playlist"),
            Self::AddOnlineToPlaylistAria => (
                "将在线歌曲 {title} 添加到歌单",
                "Add online track {title} to playlist",
            ),
            Self::AddPlaylistEmptyTitle => ("还没有歌单", "No playlists yet"),
            Self::AddPlaylistEmptyBody => ("在上方创建新歌单，这首歌会自动加入其中。", "Create a new playlist above and this track will be added automatically."),
            Self::AddPlaylistCreateLabel => ("新建歌单并添加", "Create a new playlist"),
            Self::AddPlaylistCreatePlaceholder => ("输入新歌单名称", "New playlist name"),
            Self::AddPlaylistCreateSubmit => ("创建并添加", "Create & add"),
            Self::DiscoverMore => ("更多操作", "More actions"),
            Self::DiscoverLyrics => ("歌词", "Lyrics"),
            Self::DiscoverTrackInfo => ("歌曲信息", "Track info"),
            Self::DiscoverSimilar => ("相似歌曲", "Similar tracks"),
            Self::DiscoverImmersive => ("沉浸模式", "Immersive mode"),
            Self::DiscoverLyricsSource => ("歌词来源", "Lyrics source"),
            Self::DiscoverLyricsOffset => ("校准 {value}", "Offset {value}"),
            Self::DiscoverLyricsTranslation => ("翻译", "Translation"),
            Self::DiscoverTranslationOn => ("翻译开", "Translation on"),
            Self::DiscoverQualities => ("高解析音频", "Hi-res audio"),
            Self::PlayerShuffle => ("随机播放", "Shuffle"),
            Self::PlayerPrevious => ("上一首", "Previous"),
            Self::PlayerPlay => ("播放", "Play"),
            Self::PlayerPause => ("暂停", "Pause"),
            Self::PlayerNext => ("下一首", "Next"),
            Self::PlayerRepeatOff => ("循环关闭", "Repeat off"),
            Self::PlayerRepeatAll => ("列表循环", "Repeat all"),
            Self::PlayerRepeatOne => ("单曲循环", "Repeat one"),
            Self::PlayerSeek => ("播放进度", "Playback position"),
            Self::PlayerVolume => ("音量", "Volume"),
            Self::PlayerMute => ("静音", "Mute"),
            Self::PlayerQueue => ("播放列表", "Playlist"),
            Self::QueueEmptyTitle => ("播放列表为空", "Your playlist is empty"),
            Self::QueueEmptyBody => ("从音乐库或歌单播放歌曲后，列表会显示在这里。", "Play a track from your library or a playlist and it will appear here."),
            Self::QueueRemove => ("从播放列表移除", "Remove from playlist"),
            Self::QueueClear => ("清空", "Clear"),
            Self::A11yRemoveFromQueue => (
                "从播放列表移除 {title}",
                "Remove {title} from playlist",
            ),
            Self::PlayerLyrics => ("歌曲播放界面", "Song playback"),
            Self::PlayerNowPlaying => ("当前播放", "Now playing"),
            Self::PlayerFollowLyrics => ("跟随歌词", "Follow lyrics"),
            Self::PlayerQuality => ("音质", "Quality"),
            Self::NowPlayingEyebrow => ("歌曲播放界面", "Now playing"),
            Self::LyricsTitle => ("歌词", "Lyrics"),
            Self::LyricsFooterHint => (
                "点击歌词跳转 · 滚轮滚动会暂停跟随",
                "Click a line to seek · scrolling pauses follow",
            ),
            Self::TrackInfoArtist => ("艺人", "Artist"),
            Self::TrackInfoAlbum => ("专辑", "Album"),
            Self::TrackInfoRelease => ("发行", "Release"),
            Self::TrackInfoDuration => ("时长", "Duration"),
            Self::UpdateReadyTitle => ("新版本 {version} 已就绪", "Update {version} is ready"),
            Self::UpdateReadyBody => (
                "已下载并校验完成，重启后自动升级。",
                "Downloaded and verified. Restart to finish updating.",
            ),
            Self::UpdateRestartNow => ("重启升级", "Restart to update"),
            Self::UpdateSkipVersion => ("跳过这个版本", "Skip this version"),
            Self::UpdateRestartFailed => (
                "无法启动更新程序，请稍后重试。",
                "Could not start the updater. Please try again.",
            ),
            Self::UpdateSkipFailed => (
                "无法保存跳过设置，请稍后重试。",
                "Could not save the skipped version. Please try again.",
            ),
            Self::SearchTitle => ("搜索「{query}」", "Search “{query}”"),
            Self::SearchTitleEmpty => ("搜索音乐", "Search music"),
            Self::SearchSummary => ("找到 {tracks} 首歌曲与 {playlists} 个歌单", "{tracks} tracks and {playlists} playlists found"),
            Self::SearchSummaryEmpty => (
                "输入歌曲、歌手、专辑或歌单名称开始搜索",
                "Type a song, artist, album, or playlist to search",
            ),
            Self::SearchFilterAll => ("全部", "All"),
            Self::SearchFilterPlaylists => ("歌单", "Playlists"),
            Self::SearchFilterTracks => ("歌曲", "Tracks"),
            Self::SearchFilterAlbums => ("专辑", "Albums"),
            Self::SearchFilterArtists => ("歌手", "Artists"),
            Self::SearchMatchedPlaylists => ("匹配歌单", "Matching playlists"),
            Self::SearchMatchedPlaylistsHint => ("从策划精选、个人收藏与你的创作中找到", "Found across editorial picks, saved mixes, and your own work"),
            Self::SearchMatchedTracks => ("歌曲", "Tracks"),
            Self::SearchResultCount => ("{count} 个结果", "{count} results"),
            Self::SearchCreatePlaylist => ("新建歌单", "New playlist"),
            Self::SearchNoResultsTitle => ("没有找到匹配的音乐", "Nothing matched yet"),
            Self::SearchNoResultsBody => ("换个关键词，或检查拼写。曲名、艺人、专辑和歌单都会参与搜索。", "Try another phrase or check the spelling. Titles, artists, albums, and playlists are all searchable."),
            Self::SearchClearQuery => ("清除搜索", "Clear search"),
            Self::SearchSortRelevance => ("按相关度", "By relevance"),
            Self::SearchOnlineSection => ("在线搜索", "Online search"),
            Self::SearchOnlineSummary => (
                "在线找到 {tracks} 首歌曲",
                "{tracks} online tracks found",
            ),
            Self::SearchLocalSection => ("本地搜索", "Local search"),
            Self::SearchLocalSummary => (
                "本地找到 {tracks} 首歌曲",
                "{tracks} local tracks found",
            ),
            Self::SearchLocalEmpty => (
                "本地音乐没有找到匹配歌曲",
                "No local tracks matched",
            ),
            Self::SearchSourceLocal => ("本地", "Local"),
            Self::SearchSourceOnline => ("在线", "Online"),
            Self::SearchOnlineHint => ("来自 {provider}", "via {provider}"),
            Self::SearchOnlineLoading => ("正在搜索在线音乐…", "Searching online music…"),
            Self::SearchOnlineEmpty => ("在线服务没有找到匹配歌曲", "No online tracks matched"),
            Self::SearchOnlineFailed => ("在线搜索失败：{message}", "Online search failed: {message}"),
            Self::SearchOnlineDisabled => (
                "在线服务未启用，请在设置中开启在线搜索",
                "Online search is off. Enable an online service in Settings.",
            ),
            Self::SearchOnlineRetry => ("重试", "Retry"),
            Self::SearchOnlinePlay => ("播放在线歌曲 {title}", "Play online track {title}"),
            Self::SearchOnlineLoadMore => ("加载更多", "Load more"),
            Self::SearchOnlineLoadingMore => ("正在加载更多…", "Loading more…"),
            Self::DiscoverEmptyTitle => ("从你的音乐开始", "Start with your music"),
            Self::DiscoverEmptyBody => (
                "选择一个本地音乐文件夹开始播放，或直接在顶部搜索在线歌曲。",
                "Choose a local music folder to start playing, or search online from the top bar.",
            ),
            Self::PlaylistEditorialPick => ("编辑精选", "Editorial pick"),
            Self::PlaylistCuratedBy => ("{name} 策展", "Curated by {name}"),
            Self::PlaylistCreatedBy => ("{name} 创建", "Created by {name}"),
            Self::PlaylistMyPlaylist => ("我创建的", "Created by me"),
            Self::PlaylistPlay => ("播放歌单", "Play playlist"),
            Self::PlaylistMore => ("更多操作", "More actions"),
            Self::PlaylistUpdatedToday => ("今天更新", "Updated today"),
            Self::PlaylistUpdatedDays => ("{count} 天前更新", "Updated {count} days ago"),
            Self::PlaylistUpdatedWeek => ("1 周前更新", "Updated 1 week ago"),
            Self::PlaylistUpdatedWeeks => ("{count} 周前更新", "Updated {count} weeks ago"),
            Self::PlaylistUpdatedPrefix => ("更新于 {value}", "Updated {value}"),
            Self::PlaylistDescriptionFallback => ("还没有描述。给这个歌单加一句话，让它更容易被记住。", "No description yet. Add a line that makes this playlist easy to remember."),
            Self::PlaylistMissingTitle => ("找不到这个歌单", "Playlist not found"),
            Self::PlaylistMissingBody => ("它可能已被移除、重命名，或尚未同步。", "It may have been removed, renamed, or not synced yet."),
            Self::PlaylistEmptyTitle => ("这个歌单还是空的", "This playlist is empty"),
            Self::PlaylistEmptyBody => ("去发现页挑选一些歌曲加入进来，或创建一个新歌单。", "Find something to add from Discover, or create a new playlist."),
            Self::LibraryTitle => ("音乐库", "Your library"),
            Self::LibrarySubtitle => ("所有可播放的音乐，在一个安静而清晰的地方。", "Every playable track, gathered in one calm, clear place."),
            Self::LibraryImportFolder => ("导入文件夹", "Import folder"),
            Self::LibraryAllTracks => ("全部歌曲", "All tracks"),
            Self::LibraryLocalReady => ("本地曲库已就绪", "Local library ready"),
            Self::LibraryEmptyBadge => ("空曲库", "Empty library"),
            Self::LibraryFilterAll => ("全部", "All"),
            Self::LibraryFilterDownloaded => ("已下载", "Downloaded"),
            Self::LibraryFilterHiRes => ("高解析", "Hi-res"),
            Self::LibraryBrowseSongs => ("全部歌曲", "All songs"),
            Self::LibraryBrowseArtists => ("歌手", "Artists"),
            Self::LibraryBrowseAlbums => ("专辑", "Albums"),
            Self::LibraryBackArtists => ("返回歌手", "Back to artists"),
            Self::LibraryBackAlbums => ("返回专辑", "Back to albums"),
            Self::LibraryUnknownArtist => ("未知歌手", "Unknown artist"),
            Self::LibraryUnknownAlbum => ("未知专辑", "Unknown album"),
            Self::RecentTitle => ("最近播放", "Recently played"),
            Self::RecentSubtitle => ("从你上次停下的地方继续。", "Pick up right where you left off."),
            Self::FavoritesTitle => ("已收藏", "Favorites"),
            Self::FavoritesSubtitle => ("那些值得再听一次的声音。", "The sounds worth returning to."),
            Self::LocalTitle => ("本地音乐", "Local files"),
            Self::LocalSubtitle => ("直接播放设备上的音频文件，无需联网。", "Play audio from this device, no connection required."),
            Self::LocalScanFolder => ("选择音乐文件夹", "Choose music folder"),
            Self::LocalSyncedBadge => ("已同步", "Synced"),
            Self::LocalStorage => ("本地音乐占用", "Local music storage"),
            Self::LocalScanning => ("正在扫描…", "Scanning…"),
            Self::LocalScanCancel => ("取消扫描", "Cancel scan"),
            Self::LocalScanCancelling => ("正在取消…", "Cancelling…"),
            Self::LocalScanProgress => ("已处理 {count} 个文件", "Processed {count} files"),
            Self::LocalRescan => ("重新扫描", "Rescan"),
            Self::LocalMissingCount => ("{count} 首文件缺失", "{count} files missing"),
            Self::LocalMissingHint => ("文件可能已移动或被删除，重新扫描可恢复。", "Files may have moved or been deleted; rescan to refresh."),
            Self::AudioOutputUnavailable => ("音频输出不可用", "Audio output unavailable"),
            Self::AudioOutputDescription => ("无法打开音频设备：{message}", "Couldn't open the audio device: {message}"),
            Self::AudioRetry => ("重试", "Retry"),
            Self::PlayerMissingFile => ("文件缺失", "File missing"),
            Self::LocalTrackMissingTooltip => ("找不到文件：{path}", "File not found: {path}"),
            Self::AudioUnavailableTooltip => ("音频设备不可用，请检查设备后重试", "Audio device unavailable; check your device and retry"),
            Self::SettingsTitle => ("设置", "Settings"),
            Self::SettingsSubtitle => ("让界面忠于你的语言、习惯与审美。", "Shape the interface around your language, habits, and taste."),
            Self::SettingsAppearance => ("外观", "Appearance"),
            Self::SettingsAppearanceDescription => (
                "视觉主题与界面动效",
                "Visual theme and motion",
            ),
            Self::SettingsTheme => ("视觉主题", "Visual theme"),
            Self::SettingsLanguage => ("语言", "Language"),
            Self::SettingsInterfaceLanguage => ("界面语言", "Interface language"),
            Self::ClockAm => ("上午", "AM"),
            Self::ClockPm => ("下午", "PM"),
            Self::Clock12HourFormat => ("{period} {time}", "{time} {period}"),
            Self::SettingsPlayback => ("播放与音频", "Playback & audio"),
            Self::SettingsPlaybackDescription => (
                "交叉淡入淡出、界面动效与音频设置",
                "Crossfade, motion, and audio settings",
            ),
            Self::SettingsCacheSection => ("缓存", "Cache"),
            Self::SettingsCacheSectionDescription => (
                "在线音频缓存的位置、占用空间与清理",
                "Online audio cache location, usage, and cleanup",
            ),
            Self::SettingsAbout => ("关于", "About"),
            Self::SettingsAboutDescription => (
                "版本、本地数据位置与当前运行状态",
                "Version, local data location, and current status",
            ),
            Self::SettingsAboutDataPath => ("本地数据文件", "Local data file"),
            Self::SettingsAboutProject => ("项目与反馈", "Project & feedback"),
            Self::SettingsAboutFeedbackHint => (
                "遇到 Bug 或有功能建议，欢迎在 GitHub 提交 Issue；喜欢 X-MUSIC 的话，欢迎点个 Star；安全问题请发送邮件至 xsi640@gmail.com。",
                "Found a bug or have a feature idea? Open an issue on GitHub. If you enjoy X-MUSIC, a Star is appreciated. For security issues, email xsi640@gmail.com.",
            ),
            Self::SettingsAboutGithub => ("GitHub 仓库", "GitHub repository"),
            Self::SettingsAboutIssues => ("提交 Issue", "Open an issue"),
            Self::SettingsAboutStar => ("Star 项目", "Star on GitHub"),
            Self::ToastOpenLinkFailed => ("无法打开链接", "Couldn't open link"),
            Self::SettingsOnlineSearchToggle => (
                "在线搜索与播放",
                "Online search & playback",
            ),
            Self::SettingsOnlineSearchToggleDescription => (
                "启用后可在搜索页搜索并播放在线歌曲",
                "Search and play online tracks from the search page when enabled",
            ),
            Self::SettingsCrossfade => ("交叉淡入淡出", "Crossfade"),
            Self::SettingsCrossfadeDescription => ("切歌时平滑淡出并淡入", "Smoothly fade out and in between tracks"),
            Self::SettingsCrossfadeOff => ("关闭", "Off"),
            Self::SettingsReduceMotion => ("减少动态效果", "Reduce motion"),
            Self::SettingsReduceMotionDescription => ("减少界面动画与动态效果", "Reduce interface animation and motion"),
            Self::SettingsInstantLanguageNote => ("切换会立即重绘界面，并保留播放进度、搜索词、焦点与歌单草稿。", "Changes apply instantly while preserving playback, queries, focus, and playlist drafts."),
            Self::SettingsContentIndependentNote => ("界面语言不会翻译歌曲、艺人、歌单名和歌词原文。", "Interface language never rewrites songs, artists, playlist names, or original lyrics."),
            Self::SettingsFollowSystem => ("跟随 Windows 显示语言", "Follow Windows display language"),
            Self::SettingsOnlineCache => ("在线歌曲缓存", "Online audio cache"),
            Self::SettingsOnlineCacheDescription => (
                "在线播放时下载的歌曲保存在此目录，可随时清除。",
                "Online tracks downloaded for playback are stored here and can be cleared anytime.",
            ),
            Self::SettingsCacheUsage => ("占用空间", "Space used"),
            Self::SettingsCachePath => ("存储位置", "Storage location"),
            Self::SettingsCacheDefault => ("默认", "Default"),
            Self::SettingsCacheChange => ("更改目录", "Change folder"),
            Self::SettingsCacheReset => ("恢复默认", "Reset to default"),
            Self::SettingsCacheClear => ("清除缓存", "Clear cache"),
            Self::SettingsCacheClearConfirm => ("确认清除", "Confirm clear"),
            Self::SettingsCacheClearCancel => ("取消", "Cancel"),
            Self::SettingsCacheClearHint => (
                "将删除已下载的在线歌曲文件，并移除对应的缓存条目。",
                "Deletes downloaded online audio files and removes their cached entries.",
            ),
            Self::ToastOnlineCacheDirChanged => (
                "在线歌曲缓存目录已更新",
                "Online audio cache folder updated",
            ),
            Self::ToastOnlineCacheDirFailed => (
                "无法使用该缓存目录",
                "Couldn't use that cache folder",
            ),
            Self::ToastOnlineCachePickerFailed => (
                "无法打开文件夹选择器",
                "Couldn't open the folder picker",
            ),
            Self::ToastOnlineCacheClearFailed => (
                "清除在线歌曲缓存失败",
                "Couldn't clear the online audio cache",
            ),
            Self::ToastOnlineCacheCleared => (
                "已清除在线歌曲缓存，释放 {size}",
                "Cleared online audio cache, freed {size}",
            ),
            Self::ToastOnlineCacheClearPartial => (
                "已释放 {size}，但有 {failed} 个文件未能删除",
                "Freed {size}, but {failed} files couldn't be removed",
            ),
            Self::SettingsProviders => ("在线服务", "Online services"),
            Self::SettingsProvidersDescription => (
                "可选音乐来源；仅在你启用后才会用于搜索与播放。",
                "Optional music sources; used for search and playback only after you enable them.",
            ),
            Self::SettingsProvidersEmpty => ("尚未接入在线服务", "No online services connected"),
            Self::SettingsProvidersEmptyBody => (
                "X-MUSIC 保持本地优先，未配置在线来源时本地曲库仍可完整使用。",
                "X-MUSIC stays local-first; your local library works fully without an online source.",
            ),
            Self::SettingsProvidersPrivacy => (
                "状态仅保存在本机，可随时在这里开关。",
                "Stored only on this device and can be turned on or off here at any time.",
            ),
            Self::ToastOnlineServicesEnabled => (
                "已启用在线服务",
                "Online services enabled",
            ),
            Self::ToastOnlineServicesDisabled => (
                "已关闭在线服务",
                "Online services disabled",
            ),
            Self::ProviderErrorNetwork => ("网络连接失败", "Network connection failed"),
            Self::ProviderErrorRateLimited => (
                "请求过于频繁，请稍后再试",
                "Too many requests; try again later",
            ),
            Self::ProviderErrorTimeout => ("请求超时", "Request timed out"),
            Self::ProviderErrorNotFound => ("未找到内容", "Not found"),
            Self::ProviderErrorUnavailable => ("服务暂时不可用", "Service temporarily unavailable"),
            Self::ProviderErrorInvalidResponse => (
                "服务返回了无法识别的数据",
                "The service returned an unexpected response",
            ),
            Self::ProviderErrorOther => ("在线服务出错", "Online service error"),
            Self::ProviderCapabilitySearch => ("搜索", "Search"),
            Self::ProviderCapabilityStream => ("在线播放", "Streaming"),
            Self::ProviderCapabilityDownload => ("下载", "Downloads"),
            Self::ProviderCapabilityLyrics => ("歌词", "Lyrics"),
            Self::ProviderCapabilityRecommendations => ("推荐", "Recommendations"),
            Self::ProviderCapabilityLibrarySync => ("资料库同步", "Library sync"),
            Self::ProviderCapabilityCollaboration => ("协作歌单", "Collaborative playlists"),
            Self::ProviderCapabilityDrm => ("DRM 受保护内容", "DRM-protected content"),
            Self::ProviderCapabilityOfflineLicense => ("离线许可", "Offline licenses"),
            Self::TrayPlay => ("播放", "Play"),
            Self::TrayPause => ("暂停", "Pause"),
            Self::TrayPrevious => ("上一首", "Previous"),
            Self::TrayNext => ("下一首", "Next"),
            Self::TrayShuffleOn => ("随机播放：开", "Shuffle: on"),
            Self::TrayShuffleOff => ("随机播放：关", "Shuffle: off"),
            Self::TrayShow => ("显示 X-MUSIC", "Show X-MUSIC"),
            Self::TrayQuit => ("退出", "Quit"),
            Self::TrayTooltip => ("X-MUSIC", "X-MUSIC"),
            Self::TrayNowPlaying => ("X-MUSIC — {title}", "X-MUSIC — {title}"),
            Self::ThemeAurora => ("极光玻璃", "Aurora Glass"),
            Self::ThemeNeon => ("霓虹脉冲", "Neon Pulse"),
            Self::ThemeVinyl => ("黑胶工坊", "Vinyl Atelier"),
            Self::ThemeEditorial => ("墨白编辑", "Editorial Mono"),
            Self::CreateEyebrow => ("新歌单", "New playlist"),
            Self::CreateTitle => ("把此刻的声音整理成章", "Shape this moment into a collection"),
            Self::CreateSubtitle => ("先从名字开始，再按播放顺序挑选歌曲。", "Start with a name, then choose tracks in listening order."),
            Self::CreateNameLabel => ("歌单名称", "Playlist name"),
            Self::CreateNamePlaceholder => ("例如：凌晨两点的公路", "For example: Roads at 2 a.m."),
            Self::CreateDescriptionLabel => ("描述", "Description"),
            Self::CreateDescriptionPlaceholder => ("写给未来的自己，或写给会打开它的人。", "Write a note for your future self or whoever opens it next."),
            Self::CreateSelectTracks => ("选择歌曲", "Select tracks"),
            Self::CreateSearchTracksPlaceholder => ("按曲名、歌手或专辑筛选", "Filter by title, artist, or album"),
            Self::CreateSelectedCount => ("已选 {count} 首", "{count} selected"),
            Self::CreateSelectedOrderHint => ("已选择的歌曲会按照下方顺序保存。", "Selected tracks keep the order shown below."),
            Self::CreateEmptySelection => ("可以先创建空白歌单，之后再添加歌曲。", "You can create an empty playlist and add tracks later."),
            Self::CreateCandidatesEmptyTitle => ("没有可添加的歌曲", "No tracks to add"),
            Self::CreateCandidatesEmptyBody => ("换个关键词，或先导入本地音乐。", "Try another search or import local music first."),
            Self::CreateCancel => ("取消", "Cancel"),
            Self::CreateSubmit => ("创建歌单", "Create playlist"),
            Self::CreateSubmitHint => ("创建后会立即出现在侧栏中", "Your playlist appears in the sidebar immediately"),
            Self::CreateNameRequired => ("请先为歌单写一个名字。", "Give your playlist a name first."),
            Self::CreateNameTooLong => ("名称请控制在 48 个字符以内。", "Keep the name within 48 characters."),
            Self::CreateDescriptionTooLong => ("描述请控制在 140 个字符以内。", "Keep the description within 140 characters."),
            Self::CreateRemoveTrack => ("从已选歌曲中移除", "Remove from selection"),
            Self::ToastPlaylistCreated => ("歌单「{name}」已创建", "Playlist “{name}” created"),
            Self::ToastPlaylistCreatedWithTrack => ("已创建「{name}」并添加这首歌", "Created “{name}” and added this track"),
            Self::ToastAddedToPlaylist => ("已添加到「{name}」", "Added to “{name}”"),
            Self::ToastAlreadyInPlaylist => ("「{name}」中已有这首歌", "This track is already in “{name}”"),
            Self::ToastLiked => ("已加入收藏", "Added to favorites"),
            Self::ToastUnliked => ("已取消收藏", "Removed from favorites"),
            Self::ToastLanguageChanged => ("界面语言已切换为简体中文", "Interface language changed to English"),
            Self::ToastThemeChanged => ("主题已切换为「{name}」", "Theme changed to “{name}”"),
            Self::ToastStateReset => ("本地数据格式异常，已备份并以空库启动", "Local data was invalid; a backup was kept and the library started empty"),
            Self::ToastStateUnreadable => ("无法读取本地数据，已以只读方式打开且不会覆盖原文件", "Couldn't read local data; opened read-only without overwriting it"),
            Self::ToastStateUnsupported => ("本地数据版本较新，已以只读方式打开且未覆盖原文件", "Local data uses a newer version; opened read-only without overwriting it"),
            Self::ToastAutosaveFailed => ("自动保存失败，将稍后重试", "Autosave failed; retrying shortly"),
            Self::ToastScanStarted => ("正在扫描文件夹…", "Scanning folders…"),
            Self::ToastScanComplete => (
                "扫描完成：共 {tracks} 首本地歌曲，跳过 {issues} 个文件",
                "Scan complete: {tracks} local tracks, {issues} files skipped",
            ),
            Self::ToastScanPickerFailed => ("无法打开文件夹选择器", "Couldn't open the folder picker"),
            Self::ToastScanCancelling => ("正在取消扫描…", "Cancelling scan…"),
            Self::ToastScanCancelled => ("已取消扫描，曲库保持不变", "Scan cancelled; library unchanged"),
            Self::ToastPlaybackError => ("无法播放：{message}", "Couldn't play: {message}"),
            Self::ToastPlaybackMissingFile => ("无法播放：文件已移动或删除", "Couldn't play: file moved or deleted"),
            Self::ToastPlaybackNoSource => ("无法播放：未找到音频来源", "Couldn't play: no audio source"),
            Self::ToastAudioUnavailable => ("音频输出不可用，请检查音频设备后重试", "Audio output unavailable; check your audio device and retry"),
            Self::ToastAudioReady => ("音频输出已恢复", "Audio output restored"),
            Self::ToastProviderEnabled => ("已启用「{name}」", "Enabled “{name}”"),
            Self::ToastProviderDisabled => ("已停用「{name}」", "Disabled “{name}”"),
            Self::ToastScanFailed => ("无法扫描本地音乐", "Couldn't scan local music"),
            Self::ToastOnlinePlaybackFailed => (
                "无法准备在线播放：{message}",
                "Couldn't prepare online playback: {message}",
            ),
            Self::PlayerOnlinePreparing => ("正在准备在线音频…", "Preparing online audio…"),
            Self::OperationFavorite => ("正在更新收藏…", "Updating favorites…"),
            Self::OperationPlaylistUpdate => ("正在更新歌单…", "Updating playlists…"),
            Self::CountTrackOne => ("{count} 首歌曲", "{count} track"),
            Self::CountTrackOther => ("{count} 首歌曲", "{count} tracks"),
            Self::CountPlaylistOne => ("{count} 个歌单", "{count} playlist"),
            Self::CountPlaylistOther => ("{count} 个歌单", "{count} playlists"),
            Self::CountResultOne => ("{count} 个结果", "{count} result"),
            Self::CountResultOther => ("{count} 个结果", "{count} results"),
            Self::UnitHours => ("小时", "hr"),
            Self::UnitMinutes => ("分钟", "min"),
            Self::UnitTracks => ("首", "tracks"),
            Self::UnitPlaylists => ("个歌单", "playlists"),
            Self::CommonYou => ("你", "You"),
            Self::CommonCurated => ("策展", "Curated"),
            Self::CommonOriginal => ("原文", "Original"),
            Self::CommonTranslation => ("翻译", "Translation"),
            Self::CommonViewAll => ("查看全部", "View all"),
            Self::CommonClose => ("关闭", "Close"),
            Self::CommonEdit => ("编辑", "Edit"),
            Self::CommonSave => ("保存", "Save"),
            Self::CommonCancel => ("取消", "Cancel"),
            Self::CommonDelete => ("删除", "Delete"),
            Self::CommonRemove => ("移除", "Remove"),
            Self::CommonSelected => ("已选择", "Selected"),
            Self::A11yPlayTrack => ("播放 {title}", "Play {title}"),
            Self::A11yPauseTrack => ("暂停 {title}", "Pause {title}"),
            Self::A11yLikeTrack => ("收藏 {title}", "Like {title}"),
            Self::A11yUnlikeTrack => ("取消收藏 {title}", "Unlike {title}"),
            Self::A11yAddTrackToPlaylist => ("添加 {title} 到歌单", "Add {title} to playlist"),
            Self::A11yOpenPlaylist => ("打开歌单 {name}", "Open playlist {name}"),
            Self::A11yPlayPlaylist => ("播放歌单 {name}", "Play playlist {name}"),
            Self::A11ySelectTrack => ("选择 {title}", "Select {title}"),
            Self::A11yDeselectTrack => ("取消选择 {title}", "Deselect {title}"),
            Self::A11yRemoveTrack => ("从已选歌曲中移除 {title}", "Remove {title} from selection"),
            Self::A11ySeekPosition => (
                "播放进度：{elapsed} / {duration}",
                "Playback position: {elapsed} of {duration}",
            ),
            Self::A11yLyricLine => (
                "第 {index} 行歌词：{text}，{time}，按 Enter 跳转",
                "Lyric line {index}: {text}, {time}, press Enter to seek",
            ),
            Self::A11yFilterGroup => ("{name} 筛选", "{name} filters"),
            Self::A11yCurrentTheme => ("当前主题：{name}", "Current theme: {name}"),
            Self::A11yCurrentLanguage => ("当前语言：{name}", "Current language: {name}"),
            Self::PlayerNowPlayingTrack => ("当前播放：{title}", "Now playing: {title}"),
            Self::A11yDismissToast => ("关闭通知", "Dismiss notification"),
            Self::A11yScrollbar => ("滚动条", "Scrollbar"),
            Self::AddPlaylistAlreadyIncluded => ("已添加到 {name}", "Already in {name}"),
            Self::A11yResultsUpdated => ("找到 {count} 个结果", "{count} results"),
            Self::A11yCrossfadePreset => ("{value} 毫秒交叉淡入淡出", "{value} ms crossfade"),
            Self::UnitMilliseconds => ("{value} 毫秒", "{value} ms"),
            Self::UnitKilohertz => ("{value} 千赫兹", "{value} kHz"),
            Self::UnitBytes => ("{value} B", "{value} B"),
            Self::UnitKilobytes => ("{value} KB", "{value} KB"),
            Self::UnitMegabytes => ("{value} MB", "{value} MB"),
            Self::UnitGigabytes => ("{value} GB", "{value} GB"),
            Self::UnitTerabytes => ("{value} TB", "{value} TB"),
            Self::LyricsAudioDepth => ("{depth} 位", "{depth}-bit"),
            Self::LyricsEmptyTitle => ("暂无歌词", "No lyrics"),
            Self::LyricsEmptyBody => ("当前曲目暂无可用歌词", "No lyrics available for this track"),
            Self::A11yCloseQueue => ("关闭播放列表", "Close playlist"),
            Self::A11yCloseLyrics => ("关闭歌词", "Close lyrics"),
            Self::A11yCloseCreatePlaylist => ("关闭创建歌单", "Close create playlist"),
            Self::A11yCloseAddToPlaylist => ("关闭添加到歌单", "Close add to playlist"),
            Self::CombinedPlaylistsTracks => ("{playlists} · {tracks}", "{playlists} · {tracks}"),
            Self::CombinedArtistAlbum => ("{artist} · {album}", "{artist} · {album}"),
            Self::CombinedQualitiesTracks => ("{qualities} · {tracks}", "{qualities} · {tracks}"),
            Self::AudioQualityRate => ("{depth}/{rate}", "{depth}/{rate}"),
            Self::SelectionCount => ("已选择 {count} 首", "{count} selected"),
            Self::SelectionPlay => ("播放所选", "Play selected"),
            Self::SelectionLike => ("喜欢所选", "Like selected"),
            Self::SelectionAddToPlaylist => ("添加到歌单", "Add to playlist"),
            Self::SelectionRemoveFromPlaylist => ("从歌单移除", "Remove from playlist"),
            Self::SelectionClear => ("取消选择", "Clear selection"),
            Self::SelectionDelete => ("删除文件", "Delete files"),
            Self::ContextPlay => ("播放", "Play"),
            Self::ContextLike => ("喜欢", "Like"),
            Self::ContextUnlike => ("取消喜欢", "Unlike"),
            Self::ContextAddToPlaylist => ("添加到歌单", "Add to playlist"),
            Self::ContextRemoveFromLibrary => ("从音乐库移除", "Remove from library"),
            Self::ToastRemovedFromLibrary => (
                "已从音乐库移除 {count} 首歌曲",
                "Removed {count} tracks from library",
            ),
            Self::ContextRemoveFromPlaylist => ("从歌单移除", "Remove from playlist"),
            Self::ContextClearSelection => ("取消选择", "Clear selection"),
            Self::ToastAddedTracksToPlaylist => (
                "已添加 {count} 首歌曲到「{name}」",
                "Added {count} tracks to “{name}”",
            ),
            Self::ToastRemovedTracks => ("已移除 {count} 首歌曲", "Removed {count} tracks"),
            Self::ToastPlaylistCreatedWithTracks => (
                "已创建「{name}」并添加 {count} 首歌曲",
                "Created “{name}” with {count} tracks",
            ),
            Self::ContextDeleteLocalFile => ("删除本地文件", "Delete local file"),
            Self::ContextDeleteLocalConfirm => ("确认删除本地文件", "Delete local file"),
            Self::ContextDeleteLocalHint => (
                "将删除磁盘上的文件并从曲库移除，无法撤销。",
                "Deletes the file from disk and removes it from your library; this can't be undone.",
            ),
            Self::PlaylistDelete => ("删除歌单", "Delete playlist"),
            Self::PlaylistDeleteConfirm => ("确认删除歌单", "Delete playlist"),
            Self::PlaylistDeleteHint => (
                "只删除歌单，不会删除歌曲或本地文件。",
                "Only the playlist is deleted; tracks and local files are kept.",
            ),
            Self::ToastPlaylistDeleted => ("歌单已删除", "Playlist deleted"),
            Self::ToastNoPlayableTrack => (
                "没有可播放的曲目，已停止播放",
                "No playable tracks left; playback stopped",
            ),
            Self::ToastLocalFileDeleted => ("已删除本地文件", "Local file deleted"),
            Self::ToastLocalFilesDeleted => (
                "已删除 {count} 个本地文件",
                "Deleted {count} local files",
            ),
            Self::ToastCueRemovedFromLibrary => (
                "已从媒体库移除 {count} 首 CUE 分轨，镜像文件未删除",
                "Removed {count} CUE tracks from library; image files kept",
            ),
            Self::ToastLocalFileDeleteFailed => (
                "删除本地文件失败：{message}",
                "Couldn't delete local file: {message}",
            ),
            Self::ConfirmDeleteLocalTitle => ("删除本地文件？", "Delete local files?"),
            Self::ConfirmDeleteLocalSingle => (
                "将从磁盘删除「{name}」并从曲库移除，此操作无法撤销。",
                "This will delete “{name}” from disk and remove it from your library. This can't be undone.",
            ),
            Self::ConfirmDeleteLocalMultiple => (
                "将删除 {count} 个本地文件并移除对应曲库条目，此操作无法撤销。",
                "This will delete {count} local files and their library entries. This can't be undone.",
            ),
            Self::ConfirmDeleteMixedBody => (
                "将删除 {files} 个本地文件，并仅从媒体库移除 {cue} 首 CUE 分轨（不删除镜像文件）。此操作无法撤销。",
                "This deletes {files} local files and removes {cue} CUE tracks from your library only (image files are kept). This can't be undone.",
            ),
            Self::ConfirmRemoveCueTitle => ("移除 CUE 分轨？", "Remove CUE track?"),
            Self::ConfirmRemoveCueSingle => (
                "将从媒体库移除 CUE 分轨「{name}」，不会删除镜像文件或 CUE 文件。",
                "This removes the CUE track “{name}” from your library without deleting the image or CUE file.",
            ),
            Self::ConfirmRemoveCueMultiple => (
                "将从媒体库移除 {count} 首 CUE 分轨，不会删除镜像文件或 CUE 文件。",
                "This removes {count} CUE tracks from your library without deleting their image or CUE files.",
            ),
            Self::ConfirmDeletePlaylistTitle => ("删除歌单？", "Delete playlist?"),
            Self::ConfirmDeletePlaylistBody => (
                "将删除歌单「{name}」，不会删除歌曲或本地文件。",
                "This will delete the playlist “{name}”. Tracks and local files are kept.",
            ),
            Self::ConfirmClearCacheTitle => ("清除缓存？", "Clear cache?"),
            Self::ConfirmClearCacheBody => (
                "将清除 {size} 的在线歌曲缓存并移除对应条目，此操作无法撤销。",
                "This will clear {size} of cached online audio and remove its library entries. This can't be undone.",
            ),
        };
        match locale {
            Locale::ZhHansCn => zh,
            Locale::EnUs => en,
        }
    }
}

pub fn tr(locale: Locale, key: MessageKey) -> &'static str {
    key.text(locale)
}

pub fn trf(locale: Locale, key: MessageKey, args: &[(&str, &str)]) -> String {
    let mut message = key.text(locale).to_owned();
    for (name, value) in args {
        message = message.replace(&format!("{{{name}}}"), value);
    }
    message
}

pub fn format_number(region: Region, value: u64) -> String {
    let separator = match region {
        Region::EnGb => ' ',
        Region::ZhCn | Region::EnUs => ',',
    };
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(ch);
    }
    out
}

/// Format a byte count using binary units for cache/storage summaries.
pub fn format_storage_size(locale: Locale, region: Region, bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    if bytes < 1024 {
        let value = format_number(region, bytes);
        return trf(locale, MessageKey::UnitBytes, &[("value", &value)]);
    }
    let size = bytes as f64;
    let (scaled, key) = if size < MB {
        (size / KB, MessageKey::UnitKilobytes)
    } else if size < GB {
        (size / MB, MessageKey::UnitMegabytes)
    } else if size < TB {
        (size / GB, MessageKey::UnitGigabytes)
    } else {
        (size / TB, MessageKey::UnitTerabytes)
    };
    let formatted = format!("{scaled:.1}");
    let trimmed = formatted.strip_suffix(".0").unwrap_or(&formatted);
    trf(locale, key, &[("value", trimmed)])
}

/// Format a media position or duration as `m:ss` / `h:mm:ss`.
///
/// This is independent of the user's wall-clock preference: a 13-minute track
/// always displays as `13:00`, whether the clock is set to 12h or 24h.
pub fn format_media_duration(ms: u32) -> String {
    let total_secs = ms / 1000;
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Backwards-compatible alias for [`format_media_duration`].
pub fn format_clock(ms: u32) -> String {
    format_media_duration(ms)
}

/// Format a wall-clock time in 24-hour notation (`HH:MM`).
pub fn format_clock_24h(ms: u32) -> String {
    let total_secs = ms / 1000;
    let hours = (total_secs / 3600) % 24;
    let minutes = (total_secs % 3600) / 60;
    format!("{hours:02}:{minutes:02}")
}

/// Format a wall-clock time in 12-hour notation with a localized AM/PM marker.
pub fn format_clock_12h(locale: Locale, ms: u32) -> String {
    let total_secs = ms / 1000;
    let hours = (total_secs / 3600) % 24;
    let minutes = (total_secs % 3600) / 60;
    let hour_12 = match hours % 12 {
        0 => 12,
        value => value,
    };
    let period = tr(
        locale,
        if hours < 12 {
            MessageKey::ClockAm
        } else {
            MessageKey::ClockPm
        },
    );
    trf(
        locale,
        MessageKey::Clock12HourFormat,
        &[("period", period), ("time", &format!("{hour_12}:{minutes:02}"))],
    )
}

pub fn format_total_duration(locale: Locale, total_ms: u32) -> String {
    let total_minutes = total_ms / 60_000;
    let hours = total_minutes / 60;
    let minutes = total_minutes % 60;
    match locale {
        Locale::ZhHansCn => {
            if hours > 0 {
                format!("{hours} {} {minutes} {}", tr(locale, MessageKey::UnitHours), tr(locale, MessageKey::UnitMinutes))
            } else {
                format!("{minutes} {}", tr(locale, MessageKey::UnitMinutes))
            }
        }
        Locale::EnUs => {
            if hours > 0 {
                format!("{hours} {} {minutes} {}", tr(locale, MessageKey::UnitHours), tr(locale, MessageKey::UnitMinutes))
            } else {
                format!("{minutes} {}", tr(locale, MessageKey::UnitMinutes))
            }
        }
    }
}

pub fn format_track_count(locale: Locale, count: usize) -> String {
    let key = if count == 1 {
        MessageKey::CountTrackOne
    } else {
        MessageKey::CountTrackOther
    };
    trf(locale, key, &[("count", &count.to_string())])
}

pub fn format_playlist_count(locale: Locale, count: usize) -> String {
    let key = if count == 1 {
        MessageKey::CountPlaylistOne
    } else {
        MessageKey::CountPlaylistOther
    };
    trf(locale, key, &[("count", &count.to_string())])
}

pub fn format_result_count(locale: Locale, count: usize) -> String {
    let key = if count == 1 {
        MessageKey::CountResultOne
    } else {
        MessageKey::CountResultOther
    };
    trf(locale, key, &[("count", &count.to_string())])
}

pub fn format_relative_days(
    locale: Locale,
    region: Region,
    days: u16,
) -> String {
    if days == 0 {
        tr(locale, MessageKey::PlaylistUpdatedToday).to_owned()
    } else if days < 7 {
        trf(
            locale,
            MessageKey::PlaylistUpdatedDays,
            &[("count", &format_number(region, days as u64))],
        )
    } else {
        let weeks = (days / 7) as u64;
        trf(
            locale,
            if weeks == 1 {
                MessageKey::PlaylistUpdatedWeek
            } else {
                MessageKey::PlaylistUpdatedWeeks
            },
            &[("count", &format_number(region, weeks))],
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn placeholders(message: &str) -> HashSet<&str> {
        message
            .split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(name, _)| name))
            .collect()
    }

    #[test]
    fn every_key_is_present_and_non_empty_in_both_locales() {
        for key in MessageKey::ALL {
            let zh = key.text(Locale::ZhHansCn);
            let en = key.text(Locale::EnUs);
            assert!(!zh.trim().is_empty(), "empty zh text for {}", key.key());
            assert!(!en.trim().is_empty(), "empty en text for {}", key.key());
            assert_eq!(
                placeholders(zh),
                placeholders(en),
                "placeholder mismatch for {}",
                key.key()
            );
        }
    }

    #[test]
    fn keys_are_unique_and_namespaced() {
        let mut seen = HashSet::new();
        for key in MessageKey::ALL {
            assert!(seen.insert(key.key()), "duplicate key {}", key.key());
            assert!(key.key().contains('.'), "non-namespaced key {}", key.key());
        }
    }

    #[test]
    fn a11y_and_supporting_keys_have_expected_copy_and_placeholders() {
        let cases: &[(MessageKey, &[&str], &str, &str)] = &[
            (MessageKey::A11yPlayTrack, &["title"], "播放 {title}", "Play {title}"),
            (MessageKey::A11yPauseTrack, &["title"], "暂停 {title}", "Pause {title}"),
            (MessageKey::A11yLikeTrack, &["title"], "收藏 {title}", "Like {title}"),
            (MessageKey::A11yUnlikeTrack, &["title"], "取消收藏 {title}", "Unlike {title}"),
            (
                MessageKey::A11yAddTrackToPlaylist,
                &["title"],
                "添加 {title} 到歌单",
                "Add {title} to playlist",
            ),
            (
                MessageKey::A11yOpenPlaylist,
                &["name"],
                "打开歌单 {name}",
                "Open playlist {name}",
            ),
            (
                MessageKey::A11yPlayPlaylist,
                &["name"],
                "播放歌单 {name}",
                "Play playlist {name}",
            ),
            (MessageKey::A11ySelectTrack, &["title"], "选择 {title}", "Select {title}"),
            (
                MessageKey::A11yDeselectTrack,
                &["title"],
                "取消选择 {title}",
                "Deselect {title}",
            ),
            (
                MessageKey::A11yRemoveTrack,
                &["title"],
                "从已选歌曲中移除 {title}",
                "Remove {title} from selection",
            ),
            (
                MessageKey::A11ySeekPosition,
                &["elapsed", "duration"],
                "播放进度：{elapsed} / {duration}",
                "Playback position: {elapsed} of {duration}",
            ),
            (
                MessageKey::A11yLyricLine,
                &["index", "text", "time"],
                "第 {index} 行歌词：{text}，{time}，按 Enter 跳转",
                "Lyric line {index}: {text}, {time}, press Enter to seek",
            ),
            (MessageKey::A11yFilterGroup, &["name"], "{name} 筛选", "{name} filters"),
            (
                MessageKey::A11yCurrentTheme,
                &["name"],
                "当前主题：{name}",
                "Current theme: {name}",
            ),
            (
                MessageKey::A11yCurrentLanguage,
                &["name"],
                "当前语言：{name}",
                "Current language: {name}",
            ),
            (
                MessageKey::PlayerNowPlayingTrack,
                &["title"],
                "当前播放：{title}",
                "Now playing: {title}",
            ),
            (MessageKey::A11yDismissToast, &[], "关闭通知", "Dismiss notification"),
            (
                MessageKey::AddPlaylistAlreadyIncluded,
                &["name"],
                "已添加到 {name}",
                "Already in {name}",
            ),
            (
                MessageKey::A11yResultsUpdated,
                &["count"],
                "找到 {count} 个结果",
                "{count} results",
            ),
            (
                MessageKey::A11yCrossfadePreset,
                &["value"],
                "{value} 毫秒交叉淡入淡出",
                "{value} ms crossfade",
            ),
            (MessageKey::UnitMilliseconds, &["value"], "{value} 毫秒", "{value} ms"),
            (MessageKey::UnitKilohertz, &["value"], "{value} 千赫兹", "{value} kHz"),
            (MessageKey::LyricsAudioDepth, &["depth"], "{depth} 位", "{depth}-bit"),
            (MessageKey::LyricsEmptyTitle, &[], "暂无歌词", "No lyrics"),
            (
                MessageKey::LyricsEmptyBody,
                &[],
                "当前曲目暂无可用歌词",
                "No lyrics available for this track",
            ),
            (MessageKey::A11yCloseQueue, &[], "关闭播放列表", "Close playlist"),
            (MessageKey::A11yCloseLyrics, &[], "关闭歌词", "Close lyrics"),
            (
                MessageKey::A11yCloseCreatePlaylist,
                &[],
                "关闭创建歌单",
                "Close create playlist",
            ),
            (
                MessageKey::A11yCloseAddToPlaylist,
                &[],
                "关闭添加到歌单",
                "Close add to playlist",
            ),
            (
                MessageKey::CombinedPlaylistsTracks,
                &["playlists", "tracks"],
                "{playlists} · {tracks}",
                "{playlists} · {tracks}",
            ),
            (
                MessageKey::CombinedArtistAlbum,
                &["artist", "album"],
                "{artist} · {album}",
                "{artist} · {album}",
            ),
            (
                MessageKey::CombinedQualitiesTracks,
                &["qualities", "tracks"],
                "{qualities} · {tracks}",
                "{qualities} · {tracks}",
            ),
            (
                MessageKey::AudioQualityRate,
                &["depth", "rate"],
                "{depth}/{rate}",
                "{depth}/{rate}",
            ),
        ];

        for &(key, expected_placeholders, expected_zh, expected_en) in cases {
            let zh = key.text(Locale::ZhHansCn);
            let en = key.text(Locale::EnUs);
            assert!(!zh.trim().is_empty(), "empty zh text for {}", key.key());
            assert!(!en.trim().is_empty(), "empty en text for {}", key.key());
            assert_eq!(zh, expected_zh, "unexpected zh text for {}", key.key());
            assert_eq!(en, expected_en, "unexpected en text for {}", key.key());
            let expected: HashSet<&str> = expected_placeholders.iter().copied().collect();
            assert_eq!(placeholders(zh), expected, "zh placeholders for {}", key.key());
            assert_eq!(placeholders(en), expected, "en placeholders for {}", key.key());
        }
    }

    #[test]
    fn interpolation_preserves_original_values() {
        let text = trf(
            Locale::EnUs,
            MessageKey::DiscoverFromPlaylist,
            &[("name", "深夜漫游")],
        );
        assert_eq!(text, "From playlist “深夜漫游”");
    }

    #[test]
    fn inline_playlist_creation_toast_localizes_and_interpolates_name() {
        assert_eq!(
            trf(
                Locale::EnUs,
                MessageKey::ToastPlaylistCreatedWithTrack,
                &[("name", "Late Night")],
            ),
            "Created “Late Night” and added this track"
        );
        assert_eq!(
            trf(
                Locale::ZhHansCn,
                MessageKey::ToastPlaylistCreatedWithTrack,
                &[("name", "深夜漫游")],
            ),
            "已创建「深夜漫游」并添加这首歌"
        );
    }

    #[test]
    fn locale_detection_prefers_supported_languages_and_falls_back_to_english() {
        assert_eq!(Locale::from_system_tag(Some("zh-CN")), Locale::ZhHansCn);
        assert_eq!(Locale::from_system_tag(Some("zh_Hans_CN")), Locale::ZhHansCn);
        assert_eq!(Locale::from_system_tag(Some("en-GB")), Locale::EnUs);
        assert_eq!(Locale::from_system_tag(Some("fr-FR")), Locale::EnUs);
        assert_eq!(Locale::from_system_tag(Some("zh-Hant-TW")), Locale::EnUs);
        assert_eq!(Locale::from_system_tag(None), Locale::EnUs);
    }

    #[test]
    fn plurals_and_duration_are_locale_aware() {
        assert_eq!(format_track_count(Locale::EnUs, 1), "1 track");
        assert_eq!(format_track_count(Locale::EnUs, 5), "5 tracks");
        assert_eq!(format_track_count(Locale::ZhHansCn, 1), "1 首歌曲");
        assert_eq!(format_total_duration(Locale::EnUs, 15_120_000), "4 hr 12 min");
        assert_eq!(format_total_duration(Locale::ZhHansCn, 15_120_000), "4 小时 12 分钟");
        assert_eq!(format_number(Region::EnUs, 1_284), "1,284");
        assert_eq!(format_storage_size(Locale::ZhHansCn, Region::ZhCn, 512), "512 B");
        assert_eq!(
            format_storage_size(Locale::EnUs, Region::EnUs, 1_536),
            "1.5 KB"
        );
        assert_eq!(
            format_storage_size(Locale::EnUs, Region::EnUs, 12 * 1024 * 1024),
            "12 MB"
        );
    }

    #[test]
    fn relative_days_follow_interface_locale_but_keep_content() {
        assert_eq!(format_relative_days(Locale::ZhHansCn, Region::ZhCn, 0), "今天更新");
        assert_eq!(format_relative_days(Locale::EnUs, Region::EnUs, 3), "Updated 3 days ago");
        assert_eq!(format_relative_days(Locale::EnUs, Region::EnUs, 7), "Updated 1 week ago");
        assert_eq!(format_relative_days(Locale::EnUs, Region::EnUs, 13), "Updated 1 week ago");
        assert_eq!(format_relative_days(Locale::EnUs, Region::EnUs, 14), "Updated 2 weeks ago");
    }

    #[test]
    fn media_duration_does_not_depend_on_wall_clock_format() {
        assert_eq!(format_media_duration(65_000), "1:05");
        assert_eq!(format_media_duration(3_661_000), "1:01:01");
        assert_eq!(format_clock(65_000), format_media_duration(65_000));
    }

    #[test]
    fn wall_clock_12h_wraps_at_noon_and_midnight() {
        let sample = 13 * 3_600_000 + 45 * 60_000;
        assert_eq!(format_clock_24h(sample), "13:45");
        assert_eq!(format_clock_24h(0), "00:00");
        assert_eq!(format_clock_12h(Locale::EnUs, sample), "1:45 PM");
        assert_eq!(format_clock_12h(Locale::EnUs, 0), "12:00 AM");
        assert_eq!(format_clock_12h(Locale::EnUs, 12 * 3_600_000), "12:00 PM");
        assert_eq!(format_clock_12h(Locale::ZhHansCn, sample), "下午 1:45");
    }
}
