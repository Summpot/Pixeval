// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq.Expressions;
using AutoSettingsPage;
using Pixeval.Config;
using AutoSettingsPage.Models;
using Avalonia.Controls.Templates;
using Avalonia.Layout;
using Avalonia.Media;
using FluentIcons.Common;
using MaterialSymbols;
using Pixeval.Config;
using Pixeval.Controls;
using Pixeval.Extensions.Common.Settings;
using Pixeval.Localization;
using Pixeval.Services.Background;
using Pixeval.Views.Settings;

namespace Pixeval.Config;

public static class LocalSettingsEntryHelper
{
    private static readonly IDisposable _Localization;
    private static readonly System.Runtime.CompilerServices.ConditionalWeakTable<object, IDisposable> _HeaderSubscriptions = new();
    private static IDataTemplate DoubleValueTemplate { get; } =
        new FuncDataTemplate<INumberSettingsEntry<double>>(static (entry, _) => new DoubleSettingsValue { Entry = entry });

    // A calendar-only editor would silently lose the extension's time, ticks and offset.
    private static IDataTemplate DateTimeOffsetValueTemplate { get; } =
        new FuncDataTemplate<ISingleValueSettingsEntry<DateTimeOffset>>(static (entry, _) => new DateTimeOffsetSettingsValue { Entry = entry });

    private static IDataTemplate LanguageValueTemplate { get; } =
        new FuncDataTemplate<ISingleValueSettingsEntry<string>>(static (entry, _) => new LanguageSettingsValue { Entry = entry });

    private static IDataTemplate IPSetValueTemplate { get; } =
        new FuncDataTemplate<ISingleValueSettingsEntry<ObservableCollection<string>>>(static (entry, _) => new StringListSettingsValue(StringListKind.Address) { Entry = entry });

    private static IDataTemplate FontValueTemplate { get; } =
        new FuncDataTemplate<ISingleValueSettingsEntry<ObservableCollection<string>>>(static (entry, _) => new StringListSettingsValue(StringListKind.Font) { Entry = entry });

    private static IDataTemplate StringCollectionValueTemplate { get; } =
        new FuncDataTemplate<ISingleValueSettingsEntry<ObservableCollection<string>>>(static (entry, _) => new StringListSettingsValue { Entry = entry });

    public static void Initialize()
    {
    }

    static LocalSettingsEntryHelper()
    {
        _Localization = AppLocalization.Instance.Subscribe(() =>
        {
            foreach (var items in RegisteredAttach.Values)
                foreach (var item in items) item.RefreshLocalization();
        });
        SettingsEntryAttribute.SettingsResourceKeysProvider = new SettingsResourceKeysProviderImpl();

        // Equally specific value registrations resolve in insertion order. Keep fractional
        // display for all application/extension doubles; the presets still handle integers.
        _ = SettingsEntryHelper.ValueFactoryDictionary.AddValue<INumberSettingsEntry<double>>(DoubleValueTemplate);

        _ = SettingsEntryHelper.FactoryDictionary
            .AddPredefined()
            .AddOpenGeneric<ISingleValueSettingsEntry<ObservableCollection<string>>, StringCollectionSettingsExpander>(typeof(CollectionSettingsEntry<,>))
            .AddOpenGeneric<ISingleValueSettingsEntry<ObservableCollection<string>>, StringCollectionSettingsExpander>(typeof(FontSettingsEntry<>))
            .AddOpenGeneric<IMultiValuesWithMainValueSettingsEntry<ISingleValueSettingsEntry<bool>>, DomainFrontingSettingsExpander>(typeof(DomainFrontingSettingsEntry<,>))
            .Add<DownloadMacroSettingsEntry, DownloadMacroSettingsExpander>()
            .Add<WorkSubscriptionsSettingsEntry, WorkSubscriptionsSettingsExpander>()
            .Add<BlockedUsersSettingsEntry, BlockedUsersSettingsExpander>()
            .Add<ExtensionSettingsEntry<IStringsArraySettingsExtension, ObservableCollection<string>>, StringCollectionSettingsExpander>();

        _ = SettingsEntryHelper.ValueFactoryDictionary
            .AddValue<ISingleValueSettingsEntry<DateTimeOffset>>(DateTimeOffsetValueTemplate)
            .AddOpenGenericValue<ISingleValueSettingsEntry<string>>(
                typeof(LanguageSettingsEntry<>),
                LanguageValueTemplate)
            .AddOpenGenericValue<ISingleValueSettingsEntry<ObservableCollection<string>>>(
                typeof(IPSetSettingsEntry<>),
                IPSetValueTemplate)
            .AddOpenGenericValue<ISingleValueSettingsEntry<ObservableCollection<string>>>(
                typeof(FontSettingsEntry<>),
                FontValueTemplate)
            .AddOpenGenericValue<ISingleValueSettingsEntry<ObservableCollection<string>>>(
                typeof(CollectionSettingsEntry<,>),
                StringCollectionValueTemplate)
            .AddValue<ExtensionSettingsEntry<IStringsArraySettingsExtension, ObservableCollection<string>>>(
                StringCollectionValueTemplate);

        RegisterAttach<TargetFilter>(t =>
        {
            t.RegisterDirect(TargetFilter.ForAndroid, "Android");
            t.RegisterDirect(TargetFilter.ForIos, "iOS");
        });
        RegisterAttach<DomainFrontingType>(t =>
        {
            t.Register(DomainFrontingType.Fragmentation, nameof(Strings.EnumDomainFrontingTypeFragmentation));
            // t.RegisterDirect(DomainFrontingType.Ech, "ECH");
            // t.Register(DomainFrontingType.Desync, nameof(Strings.EnumDomainFrontingTypeDesync));
        });
        RegisterAttach<IllustSearchTarget>(t =>
        {
            t.Register(IllustSearchTarget.PartialMatchForTags, nameof(Strings.EnumSearchIllustrationTagMatchOptionPartialMatchForTags));
            t.Register(IllustSearchTarget.ExactMatchForTags, nameof(Strings.EnumSearchIllustrationTagMatchOptionExactMatchForTags));
            t.Register(IllustSearchTarget.TitleAndCaption, nameof(Strings.EnumSearchIllustrationTagMatchOptionTitleAndCaption));
        });
        RegisterAttach<NovelSearchTarget>(t =>
        {
            t.Register(NovelSearchTarget.PartialMatchForTags, nameof(Strings.EnumSearchNovelTagMatchOptionPartialMatchForTags));
            t.Register(NovelSearchTarget.ExactMatchForTags, nameof(Strings.EnumSearchNovelTagMatchOptionExactMatchForTags));
            t.Register(NovelSearchTarget.Text, nameof(Strings.EnumSearchNovelTagMatchOptionText));
            t.Register(NovelSearchTarget.Keyword, nameof(Strings.EnumSearchNovelTagMatchOptionKeyword));
        });
        RegisterAttach<SearchIllustrationContentType>(t =>
        {
            t.Register(SearchIllustrationContentType.IllustrationAndMangaAndUgoira, nameof(Strings.EnumSearchIllustrationContentTypeIllustrationAndMangaAndUgoira));
            t.Register(SearchIllustrationContentType.IllustrationAndUgoira, nameof(Strings.EnumSearchIllustrationContentTypeIllustrationAndUgoira));
            t.Register(SearchIllustrationContentType.Illustration, nameof(Strings.EnumSearchIllustrationContentTypeIllustration));
            t.Register(SearchIllustrationContentType.Manga, nameof(Strings.EnumSearchIllustrationContentTypeManga));
            t.Register(SearchIllustrationContentType.Ugoira, nameof(Strings.EnumSearchIllustrationContentTypeUgoira));
        });
        RegisterAttach<SearchIllustrationRatioPattern>(t =>
        {
            t.Register(SearchIllustrationRatioPattern.All, nameof(Strings.EnumSearchIllustrationRatioPatternAll));
            t.Register(SearchIllustrationRatioPattern.Landscape, nameof(Strings.EnumSearchIllustrationRatioPatternLandscape));
            t.Register(SearchIllustrationRatioPattern.Portrait, nameof(Strings.EnumSearchIllustrationRatioPatternPortrait));
            t.Register(SearchIllustrationRatioPattern.Square, nameof(Strings.EnumSearchIllustrationRatioPatternSquare));
        });
        RegisterAttach<SearchNovelContentLengthOption>(t =>
        {
            t.Register(SearchNovelContentLengthOption.None, nameof(Strings.EnumSearchNovelContentLengthOptionNone));
            t.Register(SearchNovelContentLengthOption.TextLength, nameof(Strings.EnumSearchNovelContentLengthOptionTextLength));
            t.Register(SearchNovelContentLengthOption.WordCount, nameof(Strings.EnumSearchNovelContentLengthOptionWordCount));
            t.Register(SearchNovelContentLengthOption.ReadingTime, nameof(Strings.EnumSearchNovelContentLengthOptionReadingTime));
        });
        RegisterAttach<SortOrder>(t =>
        {
            t.Register(SortOrder.DateDesc, MaterialSymbolCodepoint.ArrowDownward, nameof(Strings.EnumWorkSortOptionPublishDateDescending));
            t.Register(SortOrder.DateAsc, MaterialSymbolCodepoint.ArrowUpward, nameof(Strings.EnumWorkSortOptionPublishDateAscending));
            t.Register(SortOrder.PopularDesc, MaterialSymbolCodepoint.TrendingUp, nameof(Strings.EnumWorkSortOptionPopularityDescending));
        });
        RegisterAttach<PrivacyRestrict>(t =>
        {
            t.Register(PrivacyRestrict.Public, MaterialSymbolCodepoint.Person, nameof(Strings.EnumPrivacyPolicyPublic));
            t.Register(PrivacyRestrict.Private, MaterialSymbolCodepoint.PersonOff, nameof(Strings.EnumPrivacyPolicyPrivate));
        });
        RegisterAttach<FontWeight>(t =>
        {
            t.Register(FontWeight.Thin, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightThin));
            t.Register(FontWeight.ExtraLight, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightExtraLight));
            t.Register(FontWeight.Light, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightLight));
            t.Register(FontWeight.SemiLight, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightSemiLight));
            t.Register(FontWeight.Normal, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightNormal));
            t.Register(FontWeight.Medium, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightMedium));
            t.Register(FontWeight.SemiBold, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightSemiBold));
            t.Register(FontWeight.Bold, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightBold));
            t.Register(FontWeight.ExtraBold, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightExtraBold));
            t.Register(FontWeight.Black, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightBlack));
            t.Register(FontWeight.ExtraBlack, MaterialSymbolCodepoint.FontDownload, nameof(Strings.EnumFontWeightExtraBlack));
        });
        RegisterAttach<WorkKind>(t =>
        {
            t.Register(WorkKind.Illustration, MaterialSymbolCodepoint.Image, nameof(Strings.EnumWorkTypeIllustration));
            t.Register(WorkKind.Manga, MaterialSymbolCodepoint.Stacks, nameof(Strings.EnumWorkTypeManga));
            t.Register(WorkKind.Novel, MaterialSymbolCodepoint.Book, nameof(Strings.EnumWorkTypeNovel));
        });
        RegisterAttach<SimpleWorkKind>(t =>
        {
            t.Register(SimpleWorkKind.Illustration, MaterialSymbolCodepoint.Image, nameof(Strings.EnumWorkTypeIllustration));
            t.Register(SimpleWorkKind.Novel, MaterialSymbolCodepoint.Book, nameof(Strings.EnumWorkTypeNovel));
        });
        RegisterAttach<Orientation>(t =>
        {
            t.Register(Orientation.Horizontal, MaterialSymbolCodepoint.SwapHoriz, nameof(Strings.EnumOrientationHorizontal));
            t.Register(Orientation.Vertical, MaterialSymbolCodepoint.SwapVert, nameof(Strings.EnumOrientationVertical));
        });

        foreach (var kind in System.Enum.GetValues<SimpleWorkKind>())
            RegisterAttach<RankMode>(kind, t =>
            {
                foreach (var mode in PixevalMakoMethods.SupportedRankModes(kind))
                    t.Register(mode, "EnumRankOption" + mode);
            });
    }

    public static Dictionary<object, IReadOnlyList<SymbolComboBoxItem>> RegisteredAttach { get; } = [];

    public static void RegisterAttach<TEnum>(Action<RegisterAttachHelper<TEnum>> config)
        where TEnum : struct, Enum
    {
        var list = new List<SymbolComboBoxItem>();
        var helper = new RegisterAttachHelper<TEnum>(list);
        config(helper);
        RegisteredAttach[typeof(TEnum)] = list;
    }

    public static void RegisterAttach<TEnum>(object key, Action<RegisterAttachHelper<TEnum>> config)
        where TEnum : struct, Enum
    {
        var list = new List<SymbolComboBoxItem>();
        var helper = new RegisterAttachHelper<TEnum>(list);
        config(helper);
        RegisteredAttach[key] = list;
    }

    extension(ISettingsEntry entry)
    {
        public void LocalValueReset(AppSettings resetAppSettings)
        {
            if (entry is ISettingsValueReset<AppSettings> i)
                i.ValueReset(resetAppSettings);
            if (entry is ISettingsValueReset<ApplicationSettingsGroup> application)
                application.ValueReset(resetAppSettings.ApplicationSettings);
            if (entry is ISettingsValueReset<NetworkSettingsGroup> network)
                network.ValueReset(resetAppSettings.NetworkSettings);
            if (entry is ISettingsValueReset<BrowsingExperienceSettingsGroup> browsingExperience)
                browsingExperience.ValueReset(resetAppSettings.BrowsingExperienceSettings);
            if (entry is ISettingsValueReset<SearchSettingsGroup> search)
                search.ValueReset(resetAppSettings.SearchSettings);
            if (entry is ISettingsValueReset<DownloadSettingsGroup> download)
                download.ValueReset(resetAppSettings.DownloadSettings);
#if PIXEVAL_MCP
            if (entry is ISettingsValueReset<McpSettingsGroup> mcp)
                mcp.ValueReset(resetAppSettings.McpSettings);
#endif
            if (entry is ISettingsValueReset<NovelSettingsGroup> novel)
                novel.ValueReset(resetAppSettings.NovelSettings);

            if (entry is ISettingsValueReset<HomePageSettings> homePage)
                homePage.ValueReset(resetAppSettings.ApplicationSettings.HomePage);

            if (entry is ISettingsValueReset<AutoPlaySettings> autoPlay)
                autoPlay.ValueReset(resetAppSettings.BrowsingExperienceSettings.AutoPlay);

            if (entry is ISettingsValueReset<FileCacheSettings> fileCache)
                fileCache.ValueReset(resetAppSettings.ApplicationSettings.FileCache);

            if (entry is ISettingsValueReset<ThumbnailLayoutSettings> thumbnailLayout)
                thumbnailLayout.ValueReset(resetAppSettings.BrowsingExperienceSettings.ThumbnailLayout);

            if (entry is ISettingsValueReset<RankOptionsSettings> rankOptions)
                rankOptions.ValueReset(resetAppSettings.SearchSettings.RankOptions);

            if (entry is ISettingsValueReset<DownloadFormatsSettings> downloadFormats)
                downloadFormats.ValueReset(resetAppSettings.DownloadSettings.DownloadFormats);

            if (entry is ISettingsValueReset<PixivDomainFrontingSettings> pixivDomainFronting)
                pixivDomainFronting.ValueReset(resetAppSettings.NetworkSettings.PixivDomainFronting);

            if (entry is ISettingsValueReset<GitHubDomainFrontingSettings> gitHubDomainFronting)
                gitHubDomainFronting.ValueReset(resetAppSettings.NetworkSettings.GitHubDomainFronting);

            if (entry is ISettingsValueReset<ProxySettings> proxySettings)
                proxySettings.ValueReset(resetAppSettings.NetworkSettings.ProxySettings);

            if (entry is IMultiValuesWithMainValueSettingsEntry multiValuesWithMainValue)
                multiValuesWithMainValue.MainValue.LocalValueReset(resetAppSettings);

            if (entry is IMultiValuesSettingsEntry m)
            {
                foreach (var e in m.Entries)
                    e.LocalValueReset(resetAppSettings);
            }
        }
    }

    private static Expression<Func<TSettings, object>> Transform<TSettings, TEnum>(Expression<Func<TSettings, TEnum>> property)
        where TEnum : struct, Enum =>
        Expression.Lambda<Func<TSettings, object>>(
            Expression.Convert(property.Body, typeof(object)),
            property.Parameters);

    extension<TSettings>(ISettingsGroupBuilder<TSettings> builder)
    {
        public ISettingsGroupBuilder<TSettings> Enum<TEnum>(
            Expression<Func<TSettings, TEnum>> property,
            Action<EnumSettingsEntry<TSettings, object>>? config = null)
            where TEnum : struct, Enum =>
            builder.Enum(Transform(property), SymbolComboBoxItem.GetValues<TEnum>(), config);

        public ISettingsGroupBuilder<TSettings> Enum<TEnum>(
            Expression<Func<TSettings, TEnum>> property,
            object key,
            Action<EnumSettingsEntry<TSettings, object>>? config = null)
            where TEnum : struct, Enum =>
            builder.Enum(Transform(property), SymbolComboBoxItem.GetValues<TEnum>(key), config);

        public ISettingsGroupBuilder<TSettings> Enum<TEnum>(
            WorkTypeEnum workType,
            Expression<Func<TSettings, TEnum>> property,
            Action<EnumSettingsEntry<TSettings, object>>? config = null)
            where TEnum : struct, Enum =>
            builder.Enum(workType, Transform(property), SymbolComboBoxItem.GetValues<TEnum>(), config);

        public ISettingsGroupBuilder<TSettings> Enum<TEnum>(
            WorkTypeEnum workType,
            Expression<Func<TSettings, TEnum>> property,
            object key,
            Action<EnumSettingsEntry<TSettings, object>>? config = null)
            where TEnum : struct, Enum =>
            builder.Enum(workType, Transform(property), SymbolComboBoxItem.GetValues<TEnum>(key), config);

        public ISettingsGroupBuilder<TSettings> Enum<TEnum>(
            WorkTypeEnum workType,
            Expression<Func<TSettings, TEnum>> property,
            IReadOnlyList<IReadOnlyStringPair<TEnum>> enumItems,
            Action<EnumSettingsEntry<TSettings, TEnum>>? config = null)
        {
            return builder.Add(new EnumSettingsEntry<TSettings, TEnum>(builder.Settings, property, enumItems), entry =>
            {
                entry.Description = "";
                (entry.Icon, var header) = workType switch
                {
                    WorkTypeEnum.Illustration => (Symbol.Image, nameof(Strings.EnumWorkTypeEnumIllustration)),
                    WorkTypeEnum.Manga => (Symbol.ImageMultiple, nameof(Strings.EnumWorkTypeEnumManga)),
                    WorkTypeEnum.Ugoira => (Symbol.Gif, nameof(Strings.EnumWorkTypeEnumUgoira)),
                    WorkTypeEnum.Novel => (Symbol.BookOpen, nameof(Strings.EnumWorkTypeEnumNovel)),
                    _ => throw new ArgumentOutOfRangeException(nameof(workType))
                };
                entry.Header = Strings.GetString(header);
                _HeaderSubscriptions.Add(entry, AppLocalization.Instance.Subscribe(() => entry.Header = Strings.GetString(header)));
                config?.Invoke(entry);
            });
        }

        public ISettingsGroupBuilder<TSettings> MultiValuesWithMainValue<TSubSettings, TEnum>(
            Expression<Func<TSettings, TSubSettings>> subSettingsProperty,
            Expression<Func<TSubSettings, TEnum>> mainValueProperty,
            Action<ISettingsGroupBuilder<TSubSettings>>? configValues = null,
            Action<MultiValuesWithMainValueEntry<TSettings, TSubSettings, EnumSettingsEntry<TSubSettings, object>>>? config = null)
            where TEnum : struct, Enum =>
            builder.MultiValuesWithMainValue(subSettingsProperty, mainValueProperty,
                static (settings, property) => new EnumSettingsEntry<TSubSettings, object>(
                    settings, Transform(property), SymbolComboBoxItem.GetValues<TEnum>()), configValues, config);

        public ISettingsGroupBuilder<TSettings> Language(
            Expression<Func<TSettings, string>> property,
            Action<LanguageSettingsEntry<TSettings>>? config = null) =>
            builder.Add(new(builder.Settings, property), config);

        public ISettingsGroupBuilder<TSettings> IPSet(
            Expression<Func<TSettings, ObservableCollection<string>>> property,
            Action<IPSetSettingsEntry<TSettings>>? config = null) =>
            builder.Add(new(builder.Settings, property), config);

        public ISettingsGroupBuilder<TSettings> DomainFronting<TSubSettings>(
            Expression<Func<TSettings, TSubSettings>> subSettingsProperty,
            Expression<Func<TSubSettings, bool>> mainValueProperty,
            Action<ISettingsGroupBuilder<TSubSettings>>? configValues,
            Action<DomainFrontingSettingsEntry<TSettings, TSubSettings>>? config = null)
        {
            var subSettings = subSettingsProperty.Compile(preferInterpretation: true)(builder.Settings)
                ?? throw new InvalidOperationException("The sub-settings property returned null.");
            var entries = SettingsBuilder.CreateGroup(subSettings);
            configValues?.Invoke(entries);
            return builder.Add(new(subSettings, subSettingsProperty, mainValueProperty, entries.Build()), config);
        }

        public ISettingsGroupBuilder<TSettings> Font(
            Expression<Func<TSettings, ObservableCollection<string>>> property,
            Action<FontSettingsEntry<TSettings>>? config = null) =>
            builder.Add(new(builder.Settings, property), config);
    }

    extension(ISettingsGroupBuilder<NetworkSettingsGroup> builder)
    {
        public ISettingsGroupBuilder<NetworkSettingsGroup> Proxy(
            Action<ProxySettingsEntry>? config = null) =>
            builder.Add(new(builder.Settings), config);
    }

    extension(ISettingsGroupBuilder<DownloadSettingsGroup> builder)
    {
        public ISettingsGroupBuilder<DownloadSettingsGroup> DownloadMacro(
            Expression<Func<DownloadSettingsGroup, string>> expression,
            Action<DownloadMacroSettingsEntry>? config = null) =>
            builder.Add(new(builder.Settings, expression), config);

        public ISettingsGroupBuilder<DownloadSettingsGroup> WorkSubscriptions(
            Expression<Func<DownloadSettingsGroup, byte>> expression,
            Action<WorkSubscriptionsSettingsEntry>? config = null) =>
            builder.Add(new(expression), config);
    }

    extension(ISettingsGroupBuilder<DownloadFormatsSettings> builder)
    {
        public ISettingsGroupBuilder<DownloadFormatsSettings> IllustrationDownloadFormat(
            ExtensionService extensions,
            Action<IllustrationDownloadFormatSettingsEntry>? config = null) =>
            builder.Add(new IllustrationDownloadFormatSettingsEntry(builder.Settings, extensions), config);

        public ISettingsGroupBuilder<DownloadFormatsSettings> UgoiraDownloadFormat(
            ExtensionService extensions,
            Action<UgoiraDownloadFormatSettingsEntry>? config = null) =>
            builder.Add(new UgoiraDownloadFormatSettingsEntry(builder.Settings, extensions), config);

        public ISettingsGroupBuilder<DownloadFormatsSettings> NovelDownloadFormat(
            ExtensionService extensions,
            Action<NovelDownloadFormatSettingsEntry>? config = null) =>
            builder.Add(new NovelDownloadFormatSettingsEntry(builder.Settings, extensions), config);

    }

    extension(ISettingsGroupBuilder<BrowsingExperienceSettingsGroup> builder)
    {
        public ISettingsGroupBuilder<BrowsingExperienceSettingsGroup> BlockedUsers(
            Expression<Func<BrowsingExperienceSettingsGroup, byte>> expression,
            Action<BlockedUsersSettingsEntry>? config = null) =>
            builder.Add(new(expression), config);
    }

    private class SettingsResourceKeysProviderImpl : ISettingsResourceKeysProvider
    {
        /// <inheritdoc />
        public string this[string resourceKey] => Strings.GetString(resourceKey);
    }
}

public class RegisterAttachHelper<TEnum>(IList<SymbolComboBoxItem> list)
    where TEnum : struct, Enum
{
    public void RegisterDirect(TEnum value, MaterialSymbolCodepoint symbol, string resource) => list.Add(new SymbolComboBoxItem(value, resource, symbol));

    public void RegisterDirect(TEnum value, string resource) => RegisterDirect(value, default, resource);

    public void Register(TEnum value, MaterialSymbolCodepoint symbol, string key) => list.Add(new SymbolComboBoxItem(value, "", symbol) { ResourceKey = key });

    public void Register(TEnum value, string key) => Register(value, default, key);
}
