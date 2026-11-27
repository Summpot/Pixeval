// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using System;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Material3Expressive.Components;
using Material3Expressive.Foundation.Rendering;
using Pixeval.I18N;
using Pixeval.Utilities;
using Pixeval.Views.Capability;

namespace Pixeval.Views.Home;

public partial class HomeLayoutEditor : UserControl
{
    public HomeLayoutEditor() => InitializeComponent();

    internal HomeLayoutEditor(HomePage owner) : this()
    {
        AddCard.Command = owner.AddConfiguredCardCommand;
        DeleteCard.Command = owner.DeleteSelectedCardCommand;
        DataContext = owner.ViewModel;
        Sections.SelectedIndex = owner.ViewModel.HasSelectedCard ? 1 : 0;
        foreach (var template in owner.ViewModel.CardTemplates)
        {
            var item = new DropdownMenuItem
            {
                Content = template.Title,
                LeadingIcon = new MaterialSymbol { Symbol = template.Symbol }
            };
            item.Click += (_, _) =>
            {
                owner.ViewModel.SelectTemplate(template);
                SourcePicker.IsExpanded = false;
            };
            Sources.Items.Add(item);
        }
    }

    private void OnSourceExpanded(object? sender, ExpandedChangeRequestedEventArgs e) => SourcePicker.IsExpanded = e.Expanded;

    private void RankingDate_OnTemplateApplied(object? sender, TemplateAppliedEventArgs e)
    {
        // DisplayDateEnd alone does not reject dates entered through the text box.
        if (sender is CalendarDatePicker { BlackoutDates: { } dates })
        {
            dates.Clear();
            dates.Add(new(WorkRankingPage.MaxDate.Date.AddDays(1), DateTime.MaxValue.Date));
        }
    }

    private void RankingDate_OnDateValidationError(object? sender, CalendarDatePickerDateValidationErrorEventArgs e) =>
        TopLevel.GetTopLevel(this)?.ViewContainer?.ShowWarning(
            I18NManager.GetResource(WorkRankingPageResources.InvalidDate.Title),
            I18NManager.GetResource(WorkRankingPageResources.InvalidDate.Content, WorkRankingPage.MaxDate.ToString("d")));
}
