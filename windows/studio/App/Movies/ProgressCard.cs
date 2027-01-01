using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Movies;

/// <summary>How far something has come that is being made, and the way to stop it.</summary>
internal sealed partial class ProgressCard : Compound
{
    /// <summary>In percent. Screen readers say nothing in between.</summary>
    private const int Quarter = 25;

    private readonly ProgressBar _bar = new() { Maximum = 1 };
    private readonly TextBlock _words = Words("", "NumberStyle");
    private readonly Button _stop;
    private int _said;

    public ProgressCard()
    {
        _stop = TextButton("", () => Stopped?.Invoke());
        (_stop.HorizontalAlignment, _stop.MinWidth) = (HorizontalAlignment.Center, 96);
        (_words.HorizontalAlignment, _words.TextAlignment) = (HorizontalAlignment.Center, TextAlignment.Center);
        Content = new Border { Style = Look("ProgressCardStyle"), Child = Column(16, _words, _bar, _stop) };
        Visibility = Visibility.Collapsed;
        Motion.LetAppear(this);
    }

    /// <summary>Somebody has changed their mind.</summary>
    public event Action? Stopped;

    /// <summary>In the language that it is now.</summary>
    public void Speak() => _stop.Content = T("action.cancel");

    /// <param name="share">From 0 to 1, or null when nothing is being made.</param>
    public void Show(double? share)
    {
        var hasBegun = share is not null && Visibility == Visibility.Collapsed;
        Visibility = share is null ? Visibility.Collapsed : Visibility.Visible;
        if (share is not { } done) return;
        var percent = (int)(done * 100);
        _bar.Value = done;
        _words.Text = Texts.Of("movie.exporting", percent);
        AutomationProperties.SetName(_bar, _words.Text);
        if (hasBegun)
        {
            _said = -Quarter;
            UpdateLayout();
            _stop.Focus(FocusState.Programmatic);
        }
        if (percent < _said + Quarter) return;
        _said = percent;
        Speaker.Say(_bar, _words.Text);
    }
}
