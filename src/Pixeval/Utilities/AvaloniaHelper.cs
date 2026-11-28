// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.IO;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input.Platform;
using Avalonia.Interactivity;
using Avalonia.Platform.Storage;
using MaterialSymbols;
using Pixeval.I18N;
using Pixeval.Models.Navigation;
using Pixeval.Models.Options;
using Pixeval.Views;
using Pixeval.Views.Capability;
using Pixeval.Views.Download;
using Pixeval.Views.Home;
using Pixeval.Views.Login;
using Pixeval.Views.Search;
using Pixeval.Views.Settings;
using Pixeval.Views.ViewContainers;
using Pixeval.Views.Viewers;

namespace Pixeval.Utilities;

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
                while (true)
                {
                    if (topLevel.Content is ViewContainerBase vc)
                        return vc;
                    var parent = topLevel.Parent;
                    if (parent is Popup)
                        parent = parent.Parent;
                    if (parent is not Visual visual || TopLevel.GetTopLevel(visual) is not { } t)
                        return null;
                    topLevel = t;
                }
            }
        }
    }

    public static Dictionary<Type, (MaterialSymbolCodepoint Symbol, string Header)> PageTypeToHeaderMap { get; } =
    [
        Page<HomePage>(MaterialSymbolCodepoint.Home, MainPageResources.Tab.Home),
        Page<LoginPage>(MaterialSymbolCodepoint.Passkey, MainPageResources.Tab.Login, false),
        Page<SearchPage>(MaterialSymbolCodepoint.Search, MainPageResources.Tab.Search),
        Page<WorkRecommendedPage>(MaterialSymbolCodepoint.CalendarMonth, MainPageResources.Tab.WorkRecommended),
        Page<WorkRankingPage>(MaterialSymbolCodepoint.TrendingUp, MainPageResources.Tab.WorkRanking),
        Page<WorkBookmarksPage>(MaterialSymbolCodepoint.Bookmarks, MainPageResources.Tab.WorkBookmarks),
        Page<WorkRelatedPage>(MaterialSymbolCodepoint.Lightbulb, MainPageResources.Tab.WorkRelated, true, false),
        Page<SeriesPage>(MaterialSymbolCodepoint.CollectionsBookmark, MainPageResources.Tab.Series),
        Page<WorkPostsPage>(MaterialSymbolCodepoint.Image, MainPageResources.Tab.WorkPosts),
        Page<WorkSearchResultPage>(MaterialSymbolCodepoint.Search, MainPageResources.Tab.WorkSearchResult, true, false),
        Page<UserFollowingPage>(MaterialSymbolCodepoint.Favorite, MainPageResources.Tab.UserFollowing),
        Page<SpotlightPage>(MaterialSymbolCodepoint.AutoAwesome, MainPageResources.Tab.Spotlight),
        Page<UserRecommendedPage>(MaterialSymbolCodepoint.Groups, MainPageResources.Tab.UserRecommended),
        Page<UserSearchResultPage>(MaterialSymbolCodepoint.Person, MainPageResources.Tab.UserSearchResult, true, false),
        Page<UserFollowerPage>(MaterialSymbolCodepoint.Group, MainPageResources.Tab.UserFollower),
        Page<UserMyPixivPage>(MaterialSymbolCodepoint.Diversity3, MainPageResources.Tab.UserMyPixiv),
        Page<RelatedUsersPage>(MaterialSymbolCodepoint.Groups, MainPageResources.Tab.RelatedUser),
        Page<WorkFollowingPage>(MaterialSymbolCodepoint.NotificationsActive, MainPageResources.Tab.WorkFollowing),
        Page<WorkMyPixivPage>(MaterialSymbolCodepoint.Hub, MainPageResources.Tab.WorkMyPixiv),
        Page<WorkNewPage>(MaterialSymbolCodepoint.Sync, MainPageResources.Tab.WorkNew),
        Page<BrowsingHistoryPage>(MaterialSymbolCodepoint.History, MainPageResources.Tab.BrowsingHistory),
        Page<WatchLaterPage>(MaterialSymbolCodepoint.Schedule, MainPageResources.Tab.WatchLater),
        Page<DownloadPage>(MaterialSymbolCodepoint.Download, MainPageResources.Tab.Download),
        Page<ExtensionsPage>(MaterialSymbolCodepoint.Extension, MainPageResources.Tab.Extensions, false),
        Page<SettingsPage>(MaterialSymbolCodepoint.Settings, MainPageResources.Tab.Settings, false),
        Page<AboutPage>(MaterialSymbolCodepoint.Info, MainPageResources.Tab.About, false, false),
        Page<HelpPage>(MaterialSymbolCodepoint.Help, MainPageResources.Tab.Help, false, false),
        Page<IllustrationViewerPage>(MaterialSymbolCodepoint.Image, MainPageResources.Tab.SingleImage, true, false),
        Page<NovelViewerPage>(MaterialSymbolCodepoint.MenuBook, MainPageResources.Tab.SingleNovel, true, false),
        Page<UserViewerPage>(MaterialSymbolCodepoint.Person, MainPageResources.Tab.SingleUser, true, false),
        Page<SeriesViewerPage>(MaterialSymbolCodepoint.List, MainPageResources.Tab.SingleSeries, true, false),
        Page<WorkInfoPage>(MaterialSymbolCodepoint.ContactPage, MainPageResources.Tab.WorkInfo, true, false),
        Page<CommentsPage>(MaterialSymbolCodepoint.Forum, MainPageResources.Tab.Comments, true, false)
    ];

    public static (MaterialSymbolCodepoint Symbol, string Header) GetPageHeader(Type pageType) => PageTypeToHeaderMap[pageType];

    public static EventHandler<RoutedEventArgs>? LaunchUriTagInWebBrowser { get; }
        = (sender, e) =>
        {
            if (sender is not Control { Tag: { } parameter } s
                || TopLevel.GetTopLevel(s) is not { Launcher: { } launcher })
                return;
            if (parameter is not Uri uri)
                if (parameter is not string str || !Uri.TryCreate(str, UriKind.RelativeOrAbsolute, out uri!))
                    return;
            _ = launcher.LaunchUriAsync(uri);
        };

    public static EventHandler<RoutedEventArgs>? LaunchFileTagInWebBrowser { get; }
        = (sender, e) =>
        {
            if (sender is not Control { Tag: { } parameter } s
                || TopLevel.GetTopLevel(s) is not { Launcher: { } launcher })
                return;
            if (parameter is not string str)
                return;
            if (new FileInfo(str) is { Exists: true } file)
                _ = launcher.LaunchFileInfoAsync(file);
            else if (new DirectoryInfo(str) is { Exists: true } directory)
                _ = launcher.LaunchDirectoryInfoAsync(directory);
        };

    public static EventHandler<RoutedEventArgs>? CopyTagToClipboard { get; }
        = (sender, e) =>
        {
            if (sender is not Control { Tag: { } parameter } s
                || TopLevel.GetTopLevel(s) is not
                {
                    ViewContainer: { } viewContainer,
                    Clipboard: { } clipboard
                })
                return;

            if (parameter is not string str)
                if (parameter is Uri uri)
                    str = uri.OriginalString;
                else
                    return;

            _ = clipboard.SetTextAsync(str)
                .ContinueWith(_ => viewContainer.ShowSuccess(I18NManager.GetResource(MiscResources.Copied)),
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
    private static KeyValuePair<Type, (MaterialSymbolCodepoint Symbol, string Header)> Page<TPage>(
        MaterialSymbolCodepoint icon,
        string headerResource,
        bool needLogin = true,
        bool inNavigation = true)
        where TPage : Page, new()
    {
        var header = I18NManager.GetResource(headerResource);
        if (inNavigation)
        {
            var navigation = new NavigationPageDefinition(
                typeof(TPage).Name[..^4], // XXPage
                typeof(TPage),
                NavigationPageRegistry.CreateDestination<TPage>,
                icon,
                headerResource,
                header,
                needLogin);
            NavigationPageRegistry.Pages.Add(navigation);
        }

        return new(typeof(TPage), (icon, header));
    }
}
