using System;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Input;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Headless;
using Avalonia.Input;
using Avalonia.Threading;
using Avalonia.VisualTree;
using AvaloniaEdit;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Controls;
using Pixeval.Utilities;

namespace Pixeval.Tests;

[TestClass]
[DoNotParallelize]
public sealed class KeyboardShortcutTest
{
    [TestMethod]
    public void MatchingGesture_ExecutesCommandAndHandlesEvent()
    {
        var command = new RecordingCommand();
        var args = CreateArgs(Key.Right);

        var executed = KeyboardShortcut.TryExecute(args, Key.Right, command, "parameter");

        Assert.IsTrue(executed);
        Assert.IsTrue(args.Handled);
        Assert.AreEqual(1, command.ExecutionCount);
        Assert.AreEqual("parameter", command.Parameter);
    }

    [TestMethod]
    public void HandledEvent_DoesNotExecuteParentShortcut()
    {
        var command = new RecordingCommand();
        var args = CreateArgs(Key.V, KeyModifiers.Control);
        args.Handled = true;

        var executed = KeyboardShortcut.TryExecutePaste(args, command);

        Assert.IsFalse(executed);
        Assert.AreEqual(0, command.ExecutionCount);
    }

    [TestMethod]
    public void DisabledCommand_DoesNotHandleEvent()
    {
        var command = new RecordingCommand(false);
        var args = CreateArgs(Key.Left);

        var executed = KeyboardShortcut.TryExecute(args, Key.Left, command);

        Assert.IsFalse(executed);
        Assert.IsFalse(args.Handled);
        Assert.AreEqual(0, command.ExecutionCount);
    }

    [TestMethod]
    public void PlatformCommandGesture_RequiresExactModifiers()
    {
        var gesture = KeyboardShortcut.CreatePlatformCommandGesture(Key.S, KeyModifiers.Shift);
        var matching = CreateArgs(Key.S, gesture.KeyModifiers);
        var missingCommandModifier = CreateArgs(Key.S, KeyModifiers.Shift);
        var extraModifier = CreateArgs(Key.S, gesture.KeyModifiers | KeyModifiers.Alt);

        Assert.AreEqual(KeyModifiers.Control | KeyModifiers.Shift, gesture.KeyModifiers);
        Assert.IsTrue(gesture.Matches(matching));
        Assert.IsFalse(gesture.Matches(missingCommandModifier));
        Assert.IsFalse(gesture.Matches(extraModifier));
    }

    [TestMethod]
    public async Task IsEditableTextInput_IdentifiesTextInputsPopupsAndNonEditableControls()
    {
        Assert.IsFalse(KeyboardShortcut.IsEditableTextInput(null));
        Assert.IsFalse(KeyboardShortcut.IsEditableTextInput(new object()));

        await using var session = HeadlessUnitTestSession.StartNew(typeof(MaterialThemeIntegrationTest.MaterialTestApplication));
        await session.DispatchAsync(async () =>
        {
            var textBox = new TextBox { Text = "draft" };
            var textEditor = new TextEditor { Text = "yaml" };
            var comboBox = new ComboBox { ItemsSource = new[] { "A", "B" }, SelectedIndex = 0 };
            var autoCompleteBox = new AutoCompleteBox { ItemsSource = new[] { "alpha", "beta" } };
            var button = new Button { Content = new TextBlock { Text = "Action" } };
            var slider = new PagePreviewSlider { ItemsSource = new object[] { "1", "2" } };
            var popupContent = new Border { Width = 40, Height = 20 };
            var popup = new Popup
            {
                Child = popupContent,
                PlacementTarget = button
            };

            var panel = new StackPanel
            {
                Children =
                {
                    textBox,
                    textEditor,
                    comboBox,
                    autoCompleteBox,
                    button,
                    slider,
                    popup
                }
            };

            var window = new Window { Width = 480, Height = 480, Content = panel };
            try
            {
                window.Show();
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                await Task.Yield();

                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(textBox));
                var textBoxChild = textBox.GetVisualDescendants().FirstOrDefault(v => !ReferenceEquals(v, textBox));
                Assert.IsNotNull(textBoxChild);
                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(textBoxChild));

                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(textEditor));
                var textEditorChild = textEditor.GetVisualDescendants().FirstOrDefault(v => !ReferenceEquals(v, textEditor));
                Assert.IsNotNull(textEditorChild);
                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(textEditorChild));

                Assert.IsFalse(KeyboardShortcut.IsEditableTextInput(comboBox));
                comboBox.IsDropDownOpen = true;
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                Assert.IsTrue(comboBox.IsDropDownOpen);
                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(comboBox));
                comboBox.IsDropDownOpen = false;

                Assert.IsFalse(KeyboardShortcut.IsEditableTextInput(autoCompleteBox));
                var autoCompleteTextBox = autoCompleteBox.GetVisualDescendants().OfType<TextBox>().Single();
                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(autoCompleteTextBox));
                autoCompleteBox.Text = "a";
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                autoCompleteBox.IsDropDownOpen = true;
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                Assert.IsTrue(autoCompleteBox.IsDropDownOpen);
                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(autoCompleteBox));
                autoCompleteBox.IsDropDownOpen = false;

                popup.Open();
                window.UpdateLayout();
                Dispatcher.UIThread.RunJobs();
                var popupHost = popupContent.GetSelfAndVisualAncestors()
                    .FirstOrDefault(static v => v is PopupRoot or OverlayPopupHost);
                Assert.IsNotNull(popupHost);
                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(popupHost));
                Assert.IsTrue(KeyboardShortcut.IsEditableTextInput(popupContent));
                popup.Close();

                Assert.IsFalse(KeyboardShortcut.IsEditableTextInput(button));
                var buttonChild = button.GetVisualDescendants().FirstOrDefault(v => !ReferenceEquals(v, button));
                Assert.IsNotNull(buttonChild);
                Assert.IsFalse(KeyboardShortcut.IsEditableTextInput(buttonChild));

                Assert.IsFalse(KeyboardShortcut.IsEditableTextInput(slider));
                var sliderChild = slider.GetVisualDescendants().FirstOrDefault(v => !ReferenceEquals(v, slider));
                Assert.IsNotNull(sliderChild);
                Assert.IsFalse(KeyboardShortcut.IsEditableTextInput(sliderChild));
            }
            finally
            {
                window.Close();
            }
        });
    }

    private static KeyEventArgs CreateArgs(
        Key key,
        KeyModifiers modifiers = KeyModifiers.None) =>
        new()
        {
            Key = key,
            KeyModifiers = modifiers
        };

    private sealed class RecordingCommand(bool canExecute = true) : ICommand
    {
        public int ExecutionCount { get; private set; }

        public object? Parameter { get; private set; }

        public event EventHandler? CanExecuteChanged
        {
            add { }
            remove { }
        }

        public bool CanExecute(object? parameter) => canExecute;

        public void Execute(object? parameter)
        {
            ++ExecutionCount;
            Parameter = parameter;
        }
    }
}
