// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using Avalonia.Controls;
using MaterialSymbols;
using Mako.Global.Enum;
using Pixeval.Controls;
using Pixeval.I18N;
using Pixeval.Models.Home;
using Pixeval.Models.Options;
using Pixeval.Utilities;
using Pixeval.ViewModels.Home;

namespace Pixeval.Views.Home;

public sealed class HomeCardDefinition(
    HomePageCardSourceKind sourceKind,
    HomeCardParameterKinds parameters,
    Func<HomePageCardLayout, CancellationToken, Task<HomeCardPreviewSource>> previewSourceFactory,
    Action<HomePageCardLayout, HomeCardPreviewSource, TopLevel> pageOpener,
    Func<HomePageCardLayout, IReadOnlyList<string>>? titleParameterFactory = null,
    int defaultColumnSpan = 2,
    int defaultRowSpan = 2,
    WorkType workType = WorkType.Illustration,
    SimpleWorkType simpleWorkType = SimpleWorkType.Illustration,
    PrivacyPolicy privacyPolicy = PrivacyPolicy.Public,
    bool useCurrentUserAsDefault = false)
{
    public HomePageCardSourceKind SourceKind { get; } = sourceKind;

    private (MaterialSymbolCodepoint Icon, string TitleKey) Header => SourceKind switch
    {
        HomePageCardSourceKind.WorkRecommended => (MaterialSymbolCodepoint.AutoAwesome, MainPageResources.Tab.WorkRecommended),
        HomePageCardSourceKind.WorkBookmarks => (MaterialSymbolCodepoint.Bookmarks, MainPageResources.Tab.WorkBookmarks),
        HomePageCardSourceKind.WorkRanking => (MaterialSymbolCodepoint.TrendingUp, MainPageResources.Tab.WorkRanking),
        HomePageCardSourceKind.WorkNew => (MaterialSymbolCodepoint.NewReleases, MainPageResources.Tab.WorkNew),
        HomePageCardSourceKind.WorkFollowing => (MaterialSymbolCodepoint.NotificationsActive, MainPageResources.Tab.WorkFollowing),
        HomePageCardSourceKind.WorkMyPixiv => (MaterialSymbolCodepoint.Groups, MainPageResources.Tab.WorkMyPixiv),
        HomePageCardSourceKind.WorkRelated => (MaterialSymbolCodepoint.EmojiObjects, MainPageResources.Tab.WorkRelated),
        HomePageCardSourceKind.WorkPosts => (MaterialSymbolCodepoint.Image, MainPageResources.Tab.WorkPosts),
        HomePageCardSourceKind.WorkSearch => (MaterialSymbolCodepoint.Search, MainPageResources.Tab.WorkSearchResult),
        HomePageCardSourceKind.UserRecommended => (MaterialSymbolCodepoint.Group, MainPageResources.Tab.UserRecommended),
        HomePageCardSourceKind.UserSearch => (MaterialSymbolCodepoint.PersonSearch, MainPageResources.Tab.UserSearchResult),
        HomePageCardSourceKind.UserFollowing => (MaterialSymbolCodepoint.PersonAdd, MainPageResources.Tab.UserFollowing),
        HomePageCardSourceKind.UserFollower => (MaterialSymbolCodepoint.People, MainPageResources.Tab.UserFollower),
        HomePageCardSourceKind.UserMyPixiv => (MaterialSymbolCodepoint.Groups, MainPageResources.Tab.UserMyPixiv),
        HomePageCardSourceKind.Spotlight => (MaterialSymbolCodepoint.Collections, MainPageResources.Tab.Spotlight),
        HomePageCardSourceKind.SingleSeries => (MaterialSymbolCodepoint.ViewList, MainPageResources.Tab.SingleSeries),
        HomePageCardSourceKind.SingleImage => (MaterialSymbolCodepoint.Image, MainPageResources.Tab.SingleImage),
        HomePageCardSourceKind.SingleNovel => (MaterialSymbolCodepoint.MenuBook, MainPageResources.Tab.SingleNovel),
        HomePageCardSourceKind.SingleUser => (MaterialSymbolCodepoint.Person, MainPageResources.Tab.SingleUser),
        _ => throw new ArgumentOutOfRangeException(nameof(SourceKind))
    };

    public MaterialSymbolCodepoint Symbol => Header.Icon;

    public HomeCardParameterKinds Parameters { get; } = parameters;

    public int DefaultColumnSpan { get; } = defaultColumnSpan;

    public int DefaultRowSpan { get; } = defaultRowSpan;

    public WorkType WorkType { get; } = workType;

    public SimpleWorkType SimpleWorkType { get; } = simpleWorkType;

    public PrivacyPolicy PrivacyPolicy { get; } = privacyPolicy;

    public bool UseCurrentUserAsDefault { get; } = useCurrentUserAsDefault;

    public string Title => I18NManager.GetResource(Header.TitleKey);

    public string Description => SymbolComboBoxItem.GetResource(SourceKind, nameof(Description));

    public bool HasParameter(HomeCardParameterKinds parameter) =>
        (Parameters & parameter) is not HomeCardParameterKinds.None;

    public Task<HomeCardPreviewSource> CreatePreviewSourceAsync(HomePageCardLayout card, CancellationToken token) =>
        previewSourceFactory(card, token);

    public void OpenCardPage(HomePageCardLayout card, HomeCardPreviewSource source, TopLevel topLevel)
    {
        try
        {
            pageOpener(card, source, topLevel);
        }
        finally
        {
            source.Dispose();
        }
    }

    public string BuildTitle(HomePageCardLayout card)
    {
        var parts = new List<string> { Title };
        if (titleParameterFactory is not null)
            parts.AddRange(titleParameterFactory(card));

        return string.Join(I18NManager.GetResource(HomePageResources.CardTitle.ParameterSeparator), parts);
    }
}
