// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;
using System.Linq;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Interactivity;
using MaterialSymbols;
using Pixeval.Localization;
using Pixeval.Config;
using Pixeval.Views.Works;
using Pixeval.Views.Download;
using Pixeval.Views.Home;
using Pixeval.Views.Login;
using Pixeval.Views.Search;
using Pixeval.Views.Settings;
using Pixeval.Views.Shell;
using Pixeval.Views.Viewers;

namespace Pixeval.Common;

public static class AvaloniaHelper
{
    static AvaloniaHelper()
    {
    }

    public static void Init()
    {
    }

    extension(TopLevel topLevel)
    {
        public ViewContainerBase? ViewContainer
        {
            get
            {
                var current = topLevel;
                while (current is not null)
                {
                    if (current.Content is ViewContainerBase vc)
                        return vc;

                    if (current is PopupRoot popupRoot)
                    {
                        var target = (popupRoot.Parent as Popup)?.PlacementTarget ?? popupRoot.Parent;
                        if (target is Visual v && TopLevel.GetTopLevel(v) is { } targetTopLevel && targetTopLevel != current)
                        {
                            current = targetTopLevel;
                            continue;
                        }
                    }

                    var parent = current.Parent;
                    if (parent is Popup popup)
                        parent = popup.PlacementTarget ?? popup.Parent;

                    if (parent is not Visual visual || TopLevel.GetTopLevel(visual) is not { } nextTopLevel || nextTopLevel == current)
                        break;

                    current = nextTopLevel;
                }

                if (Avalonia.Application.Current?.ApplicationLifetime is Avalonia.Controls.ApplicationLifetimes.IClassicDesktopStyleApplicationLifetime desktop)
                {
                    var activeWindow = desktop.Windows.FirstOrDefault(static w => w.IsActive) ?? desktop.MainWindow;
                    if (activeWindow?.Content is ViewContainerBase windowVc)
                        return windowVc;
                }

                return null;
            }
        }
    }

    public static Dictionary<Type, (MaterialSymbolCodepoint Symbol, string Header)> PageTypeToHeaderMap { get; } =
    [
        Page<HomePage>(MaterialSymbolCodepoint.Home, nameof(Strings.MainPageTabHome)),
        Page<LoginPage>(MaterialSymbolCodepoint.Passkey, nameof(Strings.MainPageTabLogin), false),
        Page<SearchPage>(MaterialSymbolCodepoint.Search, nameof(Strings.MainPageTabSearch)),
        Page<WorkRecommendedPage>(MaterialSymbolCodepoint.CalendarMonth, nameof(Strings.MainPageTabWorkRecommended)),
        Page<WorkRankingPage>(MaterialSymbolCodepoint.TrendingUp, nameof(Strings.MainPageTabWorkRanking)),
        Page<WorkBookmarksPage>(MaterialSymbolCodepoint.Bookmarks, nameof(Strings.MainPageTabWorkBookmarks)),
        Page<WorkRelatedPage>(MaterialSymbolCodepoint.Lightbulb, nameof(Strings.MainPageTabWorkRelated), true, false),
        Page<SeriesPage>(MaterialSymbolCodepoint.CollectionsBookmark, nameof(Strings.MainPageTabSeries)),
        Page<WorkPostsPage>(MaterialSymbolCodepoint.Image, nameof(Strings.MainPageTabWorkPosts)),
        Page<WorkSearchResultPage>(MaterialSymbolCodepoint.Search, nameof(Strings.MainPageTabWorkSearchResult), true, false),
        Page<UserFollowingPage>(MaterialSymbolCodepoint.Favorite, nameof(Strings.MainPageTabUserFollowing)),
        Page<SpotlightPage>(MaterialSymbolCodepoint.AutoAwesome, nameof(Strings.MainPageTabSpotlight)),
        Page<UserRecommendedPage>(MaterialSymbolCodepoint.Groups, nameof(Strings.MainPageTabUserRecommended)),
        Page<UserSearchResultPage>(MaterialSymbolCodepoint.Person, nameof(Strings.MainPageTabUserSearchResult), true, false),
        Page<UserFollowerPage>(MaterialSymbolCodepoint.Group, nameof(Strings.MainPageTabUserFollower)),
        Page<UserMyPixivPage>(MaterialSymbolCodepoint.Diversity3, nameof(Strings.MainPageTabUserMyPixiv)),
        Page<RelatedUsersPage>(MaterialSymbolCodepoint.Groups, nameof(Strings.MainPageTabRelatedUser)),
        Page<WorkFollowingPage>(MaterialSymbolCodepoint.NotificationsActive, nameof(Strings.MainPageTabWorkFollowing)),
        Page<WorkMyPixivPage>(MaterialSymbolCodepoint.Hub, nameof(Strings.MainPageTabWorkMyPixiv)),
        Page<WorkNewPage>(MaterialSymbolCodepoint.Sync, nameof(Strings.MainPageTabWorkNew)),
        Page<BrowsingHistoryPage>(MaterialSymbolCodepoint.History, nameof(Strings.MainPageTabBrowsingHistory)),
        Page<WatchLaterPage>(MaterialSymbolCodepoint.Schedule, nameof(Strings.MainPageTabWatchLater)),
        Page<DownloadPage>(MaterialSymbolCodepoint.Download, nameof(Strings.MainPageTabDownload)),
        Page<ExtensionsPage>(MaterialSymbolCodepoint.Extension, nameof(Strings.MainPageTabExtensions), false),
        Page<SettingsPage>(MaterialSymbolCodepoint.Settings, nameof(Strings.MainPageTabSettings), false),
        Page<AboutPage>(MaterialSymbolCodepoint.Info, nameof(Strings.MainPageTabAbout), false, false),
        Page<HelpPage>(MaterialSymbolCodepoint.Help, nameof(Strings.MainPageTabHelp), false, false),
        Page<IllustrationViewerPage>(MaterialSymbolCodepoint.Image, nameof(Strings.MainPageTabSingleImage), true, false),
        Page<NovelViewerPage>(MaterialSymbolCodepoint.MenuBook, nameof(Strings.MainPageTabSingleNovel), true, false),
        Page<UserViewerPage>(MaterialSymbolCodepoint.Person, nameof(Strings.MainPageTabSingleUser), true, false),
        Page<SeriesViewerPage>(MaterialSymbolCodepoint.List, nameof(Strings.MainPageTabSingleSeries), true, false),
        Page<WorkInfoPage>(MaterialSymbolCodepoint.ContactPage, nameof(Strings.MainPageTabWorkInfo), true, false),
        Page<CommentsPage>(MaterialSymbolCodepoint.Forum, nameof(Strings.MainPageTabComments), true, false)
    ];

    public static Dictionary<HomePageCardSourceKind, (MaterialSymbolCodepoint Symbol, string Header)> HomeCardSourceKindToHeaderMap { get; } =
        new()
        {
            [HomePageCardSourceKind.WorkRecommended] = PageTypeToHeaderMap[typeof(WorkRecommendedPage)],
            [HomePageCardSourceKind.WorkBookmarks] = PageTypeToHeaderMap[typeof(WorkBookmarksPage)],
            [HomePageCardSourceKind.WorkRanking] = PageTypeToHeaderMap[typeof(WorkRankingPage)],
            [HomePageCardSourceKind.WorkNew] = PageTypeToHeaderMap[typeof(WorkNewPage)],
            [HomePageCardSourceKind.WorkFollowing] = PageTypeToHeaderMap[typeof(WorkFollowingPage)],
            [HomePageCardSourceKind.WorkMyPixiv] = PageTypeToHeaderMap[typeof(WorkMyPixivPage)],
            [HomePageCardSourceKind.WorkRelated] = PageTypeToHeaderMap[typeof(WorkRelatedPage)],
            [HomePageCardSourceKind.WorkPosts] = PageTypeToHeaderMap[typeof(WorkPostsPage)],
            [HomePageCardSourceKind.WorkSearch] = PageTypeToHeaderMap[typeof(WorkSearchResultPage)],
            [HomePageCardSourceKind.UserRecommended] = PageTypeToHeaderMap[typeof(UserRecommendedPage)],
            [HomePageCardSourceKind.UserSearch] = PageTypeToHeaderMap[typeof(UserSearchResultPage)],
            [HomePageCardSourceKind.UserFollowing] = PageTypeToHeaderMap[typeof(UserFollowingPage)],
            [HomePageCardSourceKind.UserFollower] = PageTypeToHeaderMap[typeof(UserFollowerPage)],
            [HomePageCardSourceKind.UserMyPixiv] = PageTypeToHeaderMap[typeof(UserMyPixivPage)],
            [HomePageCardSourceKind.Spotlight] = PageTypeToHeaderMap[typeof(SpotlightPage)],
            [HomePageCardSourceKind.SingleSeries] = PageTypeToHeaderMap[typeof(SeriesViewerPage)],
            [HomePageCardSourceKind.SingleImage] = PageTypeToHeaderMap[typeof(IllustrationViewerPage)],
            [HomePageCardSourceKind.SingleNovel] = PageTypeToHeaderMap[typeof(NovelViewerPage)],
            [HomePageCardSourceKind.SingleUser] = PageTypeToHeaderMap[typeof(UserViewerPage)]
        };

    public static (MaterialSymbolCodepoint Symbol, string Header) GetPageHeader(Type pageType)
    {
        var value = PageTypeToHeaderMap[pageType];
        return (value.Symbol, Strings.GetString(value.Header));
    }

    public static (MaterialSymbolCodepoint Symbol, string Header) GetHomeCardHeader(HomePageCardSourceKind sourceKind)
    {
        var value = HomeCardSourceKindToHeaderMap[sourceKind];
        return (value.Symbol, Strings.GetString(value.Header));
    }

    public static EventHandler<RoutedEventArgs>? LaunchUriTagInWebBrowser { get; }
        = (sender, e) =>
        {
            if (sender is not Control { Tag: { } parameter } control)
                return;
            var launcher = control.LauncherService;
            if (parameter is not Uri uri)
                if (parameter is not string str || !Uri.TryCreate(str, UriKind.RelativeOrAbsolute, out uri!))
                    return;
            _ = launcher.LaunchUriAsync(uri);
        };

    public static EventHandler<RoutedEventArgs>? CopyTagToClipboard { get; }
        = (sender, e) =>
        {
            if (sender is not Control { Tag: { } parameter } control)
                return;
            var clipboard = control.ClipboardService;

            if (parameter is not string str)
                if (parameter is Uri uri)
                    str = uri.OriginalString;
                else
                    return;

            var notifications = control.Notifications;
            _ = clipboard.SetTextAsync(str)
                .ContinueWith(_ => notifications.ShowSuccess(Strings.MiscCopied()),
                    TaskScheduler.FromCurrentSynchronizationContext());
        };

    extension(Dictionary<Type, (MaterialSymbolCodepoint Symbol, string Header)> dictionary)
    {
        private void Add(KeyValuePair<Type, (MaterialSymbolCodepoint Symbol, string Header)> item)
        {
            dictionary[item.Key] = item.Value;
        }
    }

    /// <summary>
    /// 
    /// </summary>
    /// <typeparam name="TPage"></typeparam>
    /// <param name="icon"></param>
    /// <param name="headerResource"></param>
    /// <param name="needLogin">需要登录后才能打开的页面</param>
    /// <param name="inNavigation">需要参数而无法直接从导航栏打开的页</param>
    /// <returns></returns>
    private static KeyValuePair<Type, (MaterialSymbolCodepoint Symbol, string Header)> Page<[DynamicallyAccessedMembers(DynamicallyAccessedMemberTypes.PublicConstructors)] TPage>(
        MaterialSymbolCodepoint icon,
        string headerResource,
        bool needLogin = true,
        bool inNavigation = true)
        where TPage : Page
    {
        var header = headerResource;
        if (inNavigation)
        {
            var navigation = new NavigationPageDefinition(
                typeof(TPage).Name[..^4], // XXPage
                typeof(TPage),
                icon,
                headerResource,
                header,
                needLogin);
            NavigationPageRegistry.Pages.Add(navigation);
        }

        return new(typeof(TPage), (icon, header));
    }
}
