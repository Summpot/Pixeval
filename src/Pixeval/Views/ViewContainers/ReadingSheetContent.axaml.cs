// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

using Avalonia.Controls;

namespace Pixeval.Views.ViewContainers;

public partial class ReadingSheetContent : UserControl
{
    public ReadingSheetContent() => InitializeComponent();

    internal ReadingSheetContent(string title, Control content) : this()
    {
        Heading.Text = title;
        Body.Content = content;
    }
}
