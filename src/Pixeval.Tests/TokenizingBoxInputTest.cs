using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Input.Raw;
using Avalonia.Styling;
using Avalonia.Threading;
using Avalonia.VisualTree;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Controls;
using Pixeval.I18N;

namespace Pixeval.Tests;

[TestClass]
[DoNotParallelize]
public sealed class TokenizingBoxInputTest
{
    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public async Task TextInputCommitsOnceAndKeepsUnfinishedText(bool dark)
    {
        await RunAsync(dark, (window, tokens, box, input, items) =>
        {
            tokens.AllowDuplicateTokens = false;
            List<object?> added = [];
            tokens.TokenAdded += (_, args) => added.Add(args.Item);
            window.KeyTextInput(" 中文 🌸 ");
            Render(window);
            Press(window, Key.Enter, PhysicalKey.Enter);
            CollectionAssert.AreEqual(new[] { "中文 🌸" }, items);
            Assert.AreEqual("", input.Text);
            Assert.HasCount(1, added);
            Press(window, Key.Enter, PhysicalKey.Enter);
            Assert.HasCount(1, added, "Empty Enter does not add another token.");

            window.KeyTextInput("中文 🌸, second, unfinished");
            Render(window);
            CollectionAssert.AreEqual(new[] { "中文 🌸", "second" }, items);
            Assert.AreEqual("unfinished", input.Text);
            Assert.AreEqual(input.Text, tokens.Text);
            Assert.HasCount(2, added, "A duplicate is consumed without an extra add event.");
            Press(window, Key.Enter, PhysicalKey.Enter);
            CollectionAssert.AreEqual(new[] { "中文 🌸", "second", "unfinished" }, items);
            Assert.HasCount(3, added);
        });
    }

    [TestMethod]
    public async Task RejectedSeparatedTokenPreservesTheUncommittedSuffix()
    {
        await RunAsync(false, (window, tokens, box, input, items) =>
        {
            tokens.TokenSeparator = "::";
            tokens.TokenAdding += (_, args) => args.Cancel = Equals(args.Item, "rejected");
            window.KeyTextInput(" first :: rejected :: last");
            Render(window);
            CollectionAssert.AreEqual(new[] { "first" }, items);
            Assert.AreEqual(" rejected :: last", input.Text);
            Assert.AreEqual(input.Text, tokens.Text);
        });
    }

    [TestMethod]
    public async Task BackspaceAndRemoveCommandRespectVetoAndKeepInput()
    {
        await RunAsync(false, (window, tokens, box, input, items) =>
        {
            items.Add("protected");
            items.Add("removable");
            Render(window);
            List<object?> removed = [];
            tokens.TokenRemoving += (_, args) => args.Cancel = Equals(args.Item, "protected");
            tokens.TokenRemoved += (_, args) => removed.Add(args.Item);
            Assert.IsTrue(input.Focus());
            window.KeyTextInput("x");
            Render(window);
            Press(window, Key.Back, PhysicalKey.Backspace);
            Assert.AreEqual("", input.Text);
            Assert.HasCount(2, items, "Backspace edits nonempty text before removing tokens.");
            Press(window, Key.Back, PhysicalKey.Backspace);
            CollectionAssert.AreEqual(new[] { "protected" }, items);
            CollectionAssert.AreEqual(new object[] { "removable" }, removed);
            Press(window, Key.Back, PhysicalKey.Backspace);
            Assert.HasCount(1, items);
            var remove = tokens.GetVisualDescendants().OfType<Button>()
                .Single(button => button.Classes.Contains("tokenizing-token-remove"));
            remove.Command!.Execute(remove.CommandParameter);
            Assert.HasCount(1, items, "The remove button uses the same veto as Backspace.");
            Assert.HasCount(1, removed);
        });
    }

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public async Task FullFieldKeepsLongTokensAndTheirRemoveActionsKeyboardReachable(bool dark)
    {
        await RunAsync(dark, (window, tokens, box, input, items) =>
        {
            tokens.Width = 240;
            tokens.MaxCount = 2;
            var longName = string.Concat(Enumerable.Repeat("长标签🌸", 24));
            items.Add(longName);
            items.Add("fixed");
            var removals = new List<object?>();
            tokens.TokenRemoving += (_, args) => args.Cancel = Equals(args.Item, "fixed");
            tokens.TokenRemoved += (_, args) => removals.Add(args.Item);
            Render(window);
            Assert.IsFalse(box.IsEffectivelyVisible);

            var buttons = tokens.GetVisualDescendants().OfType<Button>()
                .Where(button => button.Classes.Contains("tokenizing-token-remove")).ToArray();
            var rightEdge = buttons[0].TranslatePoint(new Point(buttons[0].Bounds.Width, 0), tokens)!.Value.X;
            Assert.IsTrue(rightEdge <= tokens.Bounds.Width, "The long label must leave space for its remove action.");
            Assert.AreEqual(I18NManager.GetResource(DownloadPageResources.DeleteButton.Label), AutomationProperties.GetName(buttons[0]));
            Assert.AreEqual(longName, AutomationProperties.GetHelpText(buttons[0]));
            Assert.IsTrue(tokens.Focus(NavigationMethod.Tab));
            Render(window);
            Press(window, Key.Tab, PhysicalKey.Tab);
            Assert.AreSame(buttons[0], window.FocusManager!.GetFocusedElement());
            Press(window, Key.Tab, PhysicalKey.Tab);
            Assert.AreSame(buttons[1], window.FocusManager.GetFocusedElement());
            Press(window, Key.Space, PhysicalKey.Space);
            CollectionAssert.AreEqual(new[] { longName, "fixed" }, items);
            Assert.IsEmpty(removals);
            window.KeyPress(Key.Tab, RawInputModifiers.Shift, PhysicalKey.Tab, null);
            window.KeyRelease(Key.Tab, RawInputModifiers.Shift, PhysicalKey.Tab, null);
            Render(window);
            Assert.AreSame(buttons[0], window.FocusManager.GetFocusedElement());
            Press(window, Key.Enter, PhysicalKey.Enter);
            CollectionAssert.AreEqual(new[] { "fixed" }, items);
            CollectionAssert.AreEqual(new object[] { longName }, removals);
            Assert.AreSame(input, window.FocusManager.GetFocusedElement());
            window.KeyTextInput("replacement");
            Press(window, Key.Enter, PhysicalKey.Enter);
            CollectionAssert.AreEqual(new[] { "fixed", "replacement" }, items);
        });
    }

    [TestMethod]
    public async Task ReadOnlyAndFixedSizeSourcesNeverConsumeRejectedInput()
    {
        await RunAsync(false, (window, tokens, box, input, items) =>
        {
            foreach (var source in new System.Collections.IEnumerable[] { new[] { "fixed" }, new ReadOnlyCollection<string>(["read only"]) })
            {
                tokens.ItemsSource = source;
                tokens.Text = "keep";
                Render(window);
                Assert.IsTrue(input.Focus());
                Press(window, Key.Enter, PhysicalKey.Enter);
                Assert.AreEqual("keep", input.Text);
                Assert.AreEqual(1, tokens.TokenCount);
                Assert.IsFalse(tokens.RemoveToken(source.Cast<string>().Single()));
            }
        });
    }

    [TestMethod]
    [DataRow(false)]
    [DataRow(true)]
    public async Task SelectedSuggestionVetoDoesNotFallBackToAddingItsText(bool dark)
    {
        await RunAsync(dark, (window, tokens, box, input, items) =>
        {
            var suggestion = new Suggestion("suggested");
            tokens.SuggestionItemsSource = new[] { suggestion };
            tokens.ItemSelector = (_, item) => ((Suggestion) item).Label;
            tokens.FilterMode = AutoCompleteFilterMode.None;
            tokens.Text = "typed";
            Render(window);
            box.IsDropDownOpen = true;
            Render(window);
            box.SelectedItem = suggestion;
            var calls = 0;
            tokens.TokenAdding += (_, args) =>
            {
                calls++;
                args.Cancel = ReferenceEquals(args.Item, suggestion);
            };
            Assert.AreSame(suggestion, box.SelectedItem);
            var textBefore = input.Text;
            Press(window, Key.Enter, PhysicalKey.Enter);
            Assert.IsEmpty(items, "A rejected selected item must not become an accepted raw string.");
            Assert.AreEqual(1, calls, "One Enter invokes the adding contract once.");
            Assert.AreEqual(textBefore, input.Text);
            Assert.AreSame(suggestion, box.SelectedItem, "A veto keeps the selected candidate available for correction.");
        });
    }

    [TestMethod]
    public async Task AcceptedSuggestionUsesTheTransformedItemAndClearsSelection()
    {
        await RunAsync(false, (window, tokens, box, input, items) =>
        {
            var suggestion = new Suggestion("suggested");
            tokens.SuggestionItemsSource = new[] { suggestion };
            tokens.FilterMode = AutoCompleteFilterMode.None;
            tokens.Text = "typed";
            Render(window);
            box.IsDropDownOpen = true;
            Render(window);
            box.SelectedItem = suggestion;
            var calls = 0;
            tokens.TokenAdding += (_, args) =>
            {
                calls++;
                Assert.AreSame(suggestion, args.Item);
                args.Item = suggestion.Label;
            };
            Press(window, Key.Enter, PhysicalKey.Enter);
            CollectionAssert.AreEqual(new[] { "suggested" }, items);
            Assert.AreEqual(1, calls);
            Assert.AreEqual("", input.Text);
            Assert.IsNull(box.SelectedItem);
            Assert.IsFalse(box.IsDropDownOpen);
        });
    }

    [TestMethod]
    public async Task ClickingSuggestionCommitsTheClickedObjectOnceAndRespectsVeto()
    {
        await RunAsync(false, (window, tokens, box, input, items) =>
        {
            var first = new Suggestion("first");
            var second = new Suggestion("second");
            tokens.SuggestionItemsSource = new[] { first, second };
            tokens.ItemSelector = (_, item) => ((Suggestion) item).Label;
            tokens.FilterMode = AutoCompleteFilterMode.None;
            window.KeyTextInput("draft");
            Render(window);
            box.IsDropDownOpen = true;
            Render(window);
            var calls = new List<object?>();
            tokens.TokenAdding += (_, args) =>
            {
                calls.Add(args.Item);
                args.Cancel = ReferenceEquals(args.Item, first);
                args.Item = ((Suggestion) args.Item!).Label;
            };
            Click(first, MouseButton.Right);
            Assert.IsEmpty(calls, "Secondary clicks must not submit a suggestion.");
            Click(first, MouseButton.Left);
            CollectionAssert.AreEqual(new object[] { first }, calls);
            Assert.IsEmpty(items);
            Assert.IsTrue(box.IsDropDownOpen, "The rejected suggestion stays available for correction.");
            Click(second, MouseButton.Left);
            CollectionAssert.AreEqual(new object[] { first, second }, calls);
            CollectionAssert.AreEqual(new[] { second.Label }, items);
            Assert.AreEqual("", input.Text);
            Assert.IsFalse(box.IsDropDownOpen);
            Assert.AreSame(input, window.FocusManager!.GetFocusedElement());

            void Click(Suggestion suggestion, MouseButton button)
            {
                var popup = box.GetVisualDescendants().OfType<Popup>().Single();
                var row = popup.Child!.GetVisualDescendants().OfType<ListBoxItem>()
                    .Single(item => ReferenceEquals(item.DataContext, suggestion));
                var topLevel = TopLevel.GetTopLevel(row)!;
                var point = row.TranslatePoint(new Rect(row.Bounds.Size).Center, topLevel)!.Value;
                topLevel.MouseMove(point);
                topLevel.MouseDown(point, button);
                topLevel.MouseUp(point, button);
                Render(window);
            }
        });
    }

    [TestMethod]
    public async Task HandledEnterDoesNotMutateTokens()
    {
        await RunAsync(false, (window, tokens, box, input, items) =>
        {
            window.KeyTextInput("keep");
            Render(window);
            input.RaiseEvent(new KeyEventArgs { RoutedEvent = InputElement.KeyDownEvent, Key = Key.Enter, Handled = true });
            Assert.IsEmpty(items);
            Assert.AreEqual("keep", input.Text);
        });
    }

    private static async Task RunAsync(bool dark, Action<Window, TokenizingBox, AutoCompleteBox, TextBox, ObservableCollection<string>> verify)
    {
        await using var session = HeadlessUnitTestSession.StartNew(typeof(MaterialThemeIntegrationTest.MaterialTestApplication));
        await session.Dispatch(() =>
        {
            var items = new ObservableCollection<string>();
            var tokens = new TokenizingBox { ItemsSource = items, Width = 500 };
            var window = new Window { Width = 640, Height = 480, RequestedThemeVariant = dark ? ThemeVariant.Dark : ThemeVariant.Light, Content = tokens };
            try
            {
                window.Show();
                Render(window);
                var box = tokens.GetVisualDescendants().OfType<AutoCompleteBox>().Single();
                var input = box.GetVisualDescendants().OfType<TextBox>().Single();
                Assert.IsTrue(input.Focus());
                verify(window, tokens, box, input, items);
            }
            finally
            {
                window.Content = null;
                window.Close();
            }
        }, default);
    }

    private static void Press(Window window, Key key, PhysicalKey physicalKey)
    {
        window.KeyPress(key, RawInputModifiers.None, physicalKey, null);
        window.KeyRelease(key, RawInputModifiers.None, physicalKey, null);
        Render(window);
    }

    private static void Render(Window window)
    {
        window.UpdateLayout();
        Dispatcher.UIThread.RunJobs();
    }

    private sealed record Suggestion(string Label);
}
