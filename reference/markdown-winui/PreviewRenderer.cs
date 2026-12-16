using Markdig;
using Markdig.Extensions.Tables;
using Markdig.Extensions.TaskLists;
using Markdig.Syntax;
using Markdig.Syntax.Inlines;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using Windows.UI.Text;
using Inline = Microsoft.UI.Xaml.Documents.Inline;
using FontWeights = Microsoft.UI.Text.FontWeights;

namespace MarkdownWinUI;

// Project Markdown onto ordinary WinUI elements. Links are non-interactive,
// images show their alt text and no HTML is executed.
internal sealed class PreviewRenderer(double size)
{
    private static readonly MarkdownPipeline Pipeline = new MarkdownPipelineBuilder()
        .UseEmphasisExtras().UseTaskLists().UsePipeTables().Build();

    private static readonly FontFamily Mono = new("Consolas");
    private static readonly SolidColorBrush Accent = new(Color.FromArgb(255, 82, 207, 236));
    private static readonly SolidColorBrush Rule = new(Color.FromArgb(255, 70, 70, 70));

    public void Render(StackPanel panel, string source)
    {
        panel.Children.Clear();
        panel.Spacing = size * 0.75;
        foreach (var block in Markdown.Parse(source, Pipeline))
            panel.Children.Add(BlockView(block));
    }

    private TextBlock Text(string text) => new()
    {
        Text = text, FontSize = size, TextWrapping = TextWrapping.Wrap,
        IsTextSelectionEnabled = true
    };

    private FrameworkElement BlockView(Markdig.Syntax.Block block)
    {
        switch (block)
        {
            case ListBlock list:
                var items = new StackPanel { Spacing = 4 };
                int.TryParse(list.OrderedStart, out int number);
                foreach (var item in list)
                {
                    var row = new Grid { ColumnSpacing = 8 };
                    row.ColumnDefinitions.Add(new() { Width = GridLength.Auto });
                    row.ColumnDefinitions.Add(new() { Width = new GridLength(1, GridUnitType.Star) });
                    var task = item.Descendants<TaskList>().FirstOrDefault();
                    var label = Text(task != null ? task.Checked ? "☑" : "☐"
                        : list.IsOrdered ? $"{number++}." : "•");
                    label.MinWidth = size;
                    row.Children.Add(label);
                    var child = BlockView(item);
                    Grid.SetColumn(child, 1);
                    row.Children.Add(child);
                    items.Children.Add(row);
                }
                return items;
            case Table table:
                var rows = new StackPanel();
                foreach (TableRow row in table)
                {
                    var cells = new Grid { BorderThickness = new(0, 0, 0, 1), BorderBrush = Rule, Padding = new(6) };
                    foreach (var cell in row)
                    {
                        var content = BlockView(cell);
                        Grid.SetColumn(content, cells.ColumnDefinitions.Count);
                        cells.ColumnDefinitions.Add(new());
                        cells.Children.Add(content);
                    }
                    rows.Children.Add(cells);
                }
                return rows;
            case ContainerBlock group:
                var stack = new StackPanel { Spacing = size * 0.75 };
                foreach (var child in group) stack.Children.Add(BlockView(child));
                if (group is QuoteBlock)
                    return new Border { BorderBrush = Accent, BorderThickness = new(4, 0, 0, 0),
                        Padding = new(size, 0, 0, 0), Child = stack };
                return stack;
            case ThematicBreakBlock:
                return new Border { Height = 1, Background = Rule };
            case CodeBlock code:
                var literal = Text(code.Lines.ToString());
                literal.FontFamily = Mono;
                return new Border { Background = Rule, CornerRadius = new(4), Padding = new(12), Child = literal };
            case LeafBlock leaf:
                var text = Text("");
                if (leaf is HeadingBlock heading)
                {
                    double[] sizes = [2, 1.65, 1.4, 1.25, 1.1, 1];
                    text.FontSize = size * sizes[heading.Level - 1];
                    text.FontWeight = FontWeights.SemiBold;
                }
                if (leaf.Inline is { } inline) AddText(text.Inlines, inline);
                else text.Text = leaf.Lines.ToString();
                return text;
            default:
                return new Grid();
        }
    }

    private static void AddText(InlineCollection output, ContainerInline parent)
    {
        foreach (var node in parent)
        {
            if (node is ContainerInline group)
            {
                var span = new Span();
                switch (node)
                {
                    case EmphasisInline { DelimiterChar: '~' }: span.TextDecorations = TextDecorations.Strikethrough; break;
                    case EmphasisInline { DelimiterCount: 2 }: span.FontWeight = FontWeights.Bold; break;
                    case EmphasisInline: span.FontStyle = FontStyle.Italic; break;
                    case LinkInline { IsImage: false }:
                        span.Foreground = Accent;
                        span.TextDecorations = TextDecorations.Underline;
                        break;
                }
                AddText(span.Inlines, group);
                output.Add(span);
                continue;
            }
            Inline? content = node switch
            {
                LiteralInline literal => new Run { Text = literal.Content.ToString() },
                LineBreakInline line => line.IsHard ? new LineBreak() : new Run { Text = " " },
                CodeInline code => new Run { Text = code.Content, FontFamily = Mono },
                AutolinkInline link => new Run { Text = link.Url, Foreground = Accent, TextDecorations = TextDecorations.Underline },
                HtmlEntityInline entity => new Run { Text = entity.Transcoded.ToString() },
                HtmlInline html => new Run { Text = html.Tag },
                _ => null
            };
            if (content != null) output.Add(content);
        }
    }
}
