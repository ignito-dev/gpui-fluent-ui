using System.Text;
using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.Windows.Storage.Pickers;
using Windows.Graphics;
using Windows.System;
using Windows.UI.Core;

namespace MarkdownWinUI;

public sealed partial class MainWindow : Window
{
    private sealed class Tab(Document file)
    {
        public Document File { get; } = file;
        public TabViewItem Item { get; } = new();
        public TextBox Source { get; } = new()
        {
            AcceptsReturn = true, Text = file.SavedText, TextWrapping = TextWrapping.Wrap,
            FontFamily = new("Consolas"), Padding = new(20), BorderThickness = new(0),
            Background = new SolidColorBrush(Colors.Transparent), VerticalContentAlignment = VerticalAlignment.Top,
            IsSpellCheckEnabled = false, IsTextPredictionEnabled = false
        };
        public bool Previewing { get; set; }
        public bool Dirty => File.SavedText != Source.Text;

        public string Title
        {
            get
            {
                if (File.FilePath != null) return File.Name;
                var firstLine = string.Concat(Source.Text.EnumerateRunes()
                    .TakeWhile(r => r.Value is not ('\r' or '\n')).Take(48)).Trim();
                return firstLine.Length == 0 ? "Untitled" : firstLine;
            }
        }

        public void UpdateHeader()
        {
            Item.Header = Title + (Dirty ? "   ●" : "");
            ToolTipService.SetToolTip(Item, File.FilePath ?? Title);
        }
    }

    private Tab Active => (Tab)((TabViewItem)Tabs.SelectedItem).Tag;
    private IEnumerable<Tab> Documents => Tabs.TabItems.Cast<TabViewItem>().Select(item => (Tab)item.Tag);
    private int zoom = 100;
    private bool busy;
    private bool closing;

    public MainWindow()
    {
        InitializeComponent();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(DragRegion);
        AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Standard;
        AppWindow.TitleBar.ButtonForegroundColor = Colors.White;
        AppWindow.TitleBar.ButtonBackgroundColor = Colors.Transparent;
        AppWindow.TitleBar.ButtonInactiveBackgroundColor = Colors.Transparent;
        Tabs.AddTabButtonClick += (_, _) => Add(new());
        Tabs.TabCloseRequested += (_, args) => Run(() => CloseDocument((Tab)args.Tab.Tag));
        AppWindow.Closing += OnClosing;
        Root.Loaded += OnLoaded;
    }

    private void OnLoaded(object sender, RoutedEventArgs e)
    {
        Root.Loaded -= OnLoaded;
        double scale = Root.XamlRoot.RasterizationScale;
        AppWindow.Resize(new SizeInt32((int)(920 * scale), (int)(780 * scale)));
        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.PreferredMinimumWidth = (int)(680 * scale);
            presenter.PreferredMinimumHeight = (int)(360 * scale);
        }
        Add(new());
        if (Environment.GetCommandLineArgs() is [_, string path, ..]) Run(() => OpenFile(path));
    }

    private void NewTab(object sender, RoutedEventArgs e) => Add(new());
    private void Open(object sender, RoutedEventArgs e) => Run(() => OpenFile(null));
    private void Save(object sender, RoutedEventArgs e) => Run(() => SaveFile(Active));
    private void SaveAs(object sender, RoutedEventArgs e) => Run(() => SaveFile(Active, true));
    private void CloseTab(object sender, RoutedEventArgs e) => Run(() => CloseDocument(Active));

    private void Add(Document file)
    {
        var tab = new Tab(file);
        tab.Item.Tag = tab;
        tab.UpdateHeader();
        AutomationProperties.SetName(tab.Source, "Markdown source");
        ScrollViewer.SetVerticalScrollBarVisibility(tab.Source, ScrollBarVisibility.Auto);
        tab.Source.TextChanged += OnTextChanged;
        tab.Source.SelectionChanged += OnSelectionChanged;
        Editors.Children.Add(tab.Source);
        Tabs.TabItems.Add(tab.Item);
        Tabs.SelectedItem = tab.Item;
    }

    private void Remove(Tab tab)
    {
        // Keep a valid selection throughout removal, even for the last tab.
        if (Tabs.TabItems.Count == 1) Add(new());
        else if (Active == tab)
            Tabs.SelectedIndex += Tabs.SelectedIndex + 1 < Tabs.TabItems.Count ? 1 : -1;
        tab.Source.TextChanged -= OnTextChanged;
        tab.Source.SelectionChanged -= OnSelectionChanged;
        Editors.Children.Remove(tab.Source);
        Tabs.TabItems.Remove(tab.Item);
        tab.Item.Tag = null;
    }

    private void OnTextChanged(object sender, TextChangedEventArgs e)
    {
        var tab = Documents.FirstOrDefault(t => t.Source == (TextBox)sender);
        tab?.UpdateHeader();
        UpdateStatus();
    }

    private void OnSelectionChanged(object sender, RoutedEventArgs e) => UpdateStatus();

    private void OnTabChanged(object sender, SelectionChangedEventArgs e)
    {
        if (Tabs.SelectedItem != null) ShowDocument();
    }

    private void ShowDocument()
    {
        var tab = Active;
        bool preview = tab.Previewing;
        foreach (var other in Documents)
            other.Source.Visibility = other == tab && !preview ? Visibility.Visible : Visibility.Collapsed;
        Preview.Visibility = preview ? Visibility.Visible : Visibility.Collapsed;
        EditMenu.IsEnabled = !preview;
        foreach (var button in Tools.Children.Cast<Button>()) button.IsEnabled = !preview;
        SwitchMode.Text = preview ? "Edit source" : "Preview";
        ModeLabel.Text = preview ? "Edit" : "Preview";
        ModeIcon.Glyph = preview ? "\uE70F" : "\uE890";
        if (preview)
        {
            new PreviewRenderer(16 * zoom / 100.0).Render(Rendered, Document.Markdown(tab.Source.Text));
            Preview.ChangeView(null, 0, null, true);
            Preview.Focus(FocusState.Programmatic);
        }
        else
        {
            tab.Source.FontSize = 16 * zoom / 100.0;
            tab.Source.Focus(FocusState.Programmatic);
        }
        UpdateStatus();
    }

    private void UpdateStatus()
    {
        if (Tabs.SelectedItem is null) return;
        var tab = Active;
        string text = tab.Source.Text;
        int caret = Math.Min(text.Length, tab.Source.SelectionStart);
        int line = 1 + text.AsSpan(0, caret).Count('\r');
        int start = text.AsSpan(0, caret).LastIndexOf('\r') + 1;
        int column = 1 + text[start..caret].EnumerateRunes().Count();
        int count = text.EnumerateRunes().Count();
        Position.Text = $"Ln {line}, Col {column}";
        Count.Text = count == 1 ? "1 character" : $"{count} characters";
        ScaleLabel.Text = $"{zoom}%";
        Mode.Text = tab.Previewing ? "Preview" : "Markdown";
        Endings.Text = tab.File.CrLf ? "Windows (CRLF)" : "Unix (LF)";
        EncodingLabel.Text = tab.File.Bom ? "UTF-8 BOM" : "UTF-8";
    }

    // Serialize the file pickers and close prompts. A canceled picker or failed
    // write leaves the tab open, including on a window close request.
    private async void Run(Func<Task> operation)
    {
        if (busy) return;
        busy = true;
        try { await operation(); }
        catch (Exception ex)
        {
            await new ContentDialog
            {
                XamlRoot = Root.XamlRoot, Title = "File operation failed",
                Content = ex.Message, CloseButtonText = "OK"
            }.ShowAsync();
        }
        finally { busy = false; }
    }

    private async Task OpenFile(string? path)
    {
        if (path == null)
        {
            var picker = new FileOpenPicker(AppWindow.Id);
            picker.FileTypeFilter.Add(".md");
            picker.FileTypeFilter.Add(".markdown");
            picker.FileTypeFilter.Add(".txt");
            path = (await picker.PickSingleFileAsync())?.Path;
            if (path == null) return;
        }
        path = Path.GetFullPath(path);
        if (Documents.FirstOrDefault(t => SamePath(t, path)) is { } found)
        {
            Tabs.SelectedItem = found.Item;
            return;
        }
        var file = await Document.Read(path);
        var old = Active;
        bool replace = Tabs.TabItems.Count == 1 && old.File.FilePath == null && !old.Dirty;
        Add(file);
        if (replace) Remove(old);
    }

    private static bool SamePath(Tab tab, string path) =>
        string.Equals(tab.File.FilePath, path, StringComparison.OrdinalIgnoreCase);

    private async Task<bool> SaveFile(Tab tab, bool saveAs = false)
    {
        string? path = tab.File.FilePath;
        if (saveAs || path == null)
        {
            var picker = new FileSavePicker(AppWindow.Id)
            {
                SuggestedFileName = path == null ? "Untitled.md" : tab.File.Name
            };
            picker.FileTypeChoices.Add("Markdown", [".md", ".markdown"]);
            picker.FileTypeChoices.Add("Plain text", [".txt"]);
            path = (await picker.PickSaveFileAsync())?.Path;
            if (path == null) return false;
            if (Documents.Any(t => t != tab && SamePath(t, path)))
                throw new IOException("This file is open in another tab.");
        }
        await tab.File.Write(path, tab.Source.Text);
        tab.UpdateHeader();
        return !tab.Dirty;
    }

    private async Task<bool> CloseDocument(Tab tab)
    {
        if (tab.Dirty)
        {
            Tabs.SelectedItem = tab.Item;
            var answer = await new ContentDialog
            {
                XamlRoot = Root.XamlRoot, Title = $"Save changes to {tab.Title}?",
                PrimaryButtonText = "Save", SecondaryButtonText = "Discard",
                CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary
            }.ShowAsync();
            if (answer == ContentDialogResult.None ||
                (answer == ContentDialogResult.Primary && !await SaveFile(tab))) return false;
        }
        Remove(tab);
        return true;
    }

    private void OnClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (closing) return;
        args.Cancel = busy || Documents.Any(t => t.Dirty);
        if (!args.Cancel) return;
        Run(async () =>
        {
            while (Documents.FirstOrDefault(t => t.Dirty) is { } dirty)
                if (!await CloseDocument(dirty)) return;
            closing = true;
            Close();
        });
    }

    private void Edit(object sender, RoutedEventArgs e)
    {
        var box = Active.Source;
        box.Focus(FocusState.Programmatic);
        switch (((MenuFlyoutItem)sender).Tag)
        {
            case "undo": box.Undo(); break;
            case "redo": box.Redo(); break;
            case "cut": box.CutSelectionToClipboard(); break;
            case "copy": box.CopySelectionToClipboard(); break;
            case "paste": box.PasteFromClipboard(); break;
            case "all": box.SelectAll(); break;
        }
    }

    private void Format(object sender, RoutedEventArgs e) => Apply((string)((FrameworkElement)sender).Tag);

    private void Apply(string command)
    {
        if (Active.Previewing) return;
        var box = Active.Source;
        var edit = Formatting.Apply(box.Text, box.SelectionStart, box.SelectionLength, command);
        box.Focus(FocusState.Programmatic);
        box.Select(edit.Start, edit.Length);
        box.SelectedText = edit.Text;
        box.Select(edit.SelectAt, edit.SelectLength);
    }

    private void TogglePreview(object sender, RoutedEventArgs e)
    {
        Active.Previewing = !Active.Previewing;
        ShowDocument();
    }

    private void Zoom(object sender, RoutedEventArgs e) => SetZoom(int.Parse((string)((MenuFlyoutItem)sender).Tag));

    private void SetZoom(int delta)
    {
        zoom = delta == 0 ? 100 : Math.Clamp(zoom + delta, 50, 200);
        ZoomIn.IsEnabled = zoom < 200;
        ZoomOut.IsEnabled = zoom > 50;
        ShowDocument();
    }

    private void OnShortcut(object sender, KeyRoutedEventArgs e)
    {
        static bool Down(VirtualKey key) =>
            InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(CoreVirtualKeyStates.Down);
        if (busy || !Down(VirtualKey.Control) || Down(VirtualKey.Menu)) return;
        bool shift = Down(VirtualKey.Shift);
        e.Handled = true;
        switch (e.Key)
        {
            case VirtualKey.N or VirtualKey.T: Add(new()); break;
            case VirtualKey.O: Open(sender, e); break;
            case VirtualKey.S: Run(() => SaveFile(Active, shift)); break;
            case VirtualKey.W: CloseTab(sender, e); break;
            case VirtualKey.Tab:
                int count = Tabs.TabItems.Count;
                Tabs.SelectedIndex = (Tabs.SelectedIndex + (shift ? count - 1 : 1)) % count;
                break;
            case VirtualKey.B: Apply("bold"); break;
            case VirtualKey.I: Apply("italic"); break;
            case VirtualKey.K: Apply("link"); break;
            case VirtualKey.V when shift: TogglePreview(sender, e); break;
            case VirtualKey.Add or (VirtualKey)0xBB: SetZoom(10); break;
            case VirtualKey.Subtract or (VirtualKey)0xBD: SetZoom(-10); break;
            case VirtualKey.Number0 or VirtualKey.NumberPad0: SetZoom(0); break;
            default: e.Handled = false; break;
        }
    }
}
