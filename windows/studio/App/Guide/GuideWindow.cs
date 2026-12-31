using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Animation;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Shell;
using Screenshot.Studio.Wording;
using Windows.Graphics;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Guide;

internal enum GuideStep
{
    Welcome,
    Keys,
    Practice,

    /// <summary>No step any more, only where to find everything.</summary>
    Done,
}

/// <summary>Three calm steps after the first start. Whoever closes the window has seen enough of them.</summary>
internal sealed partial class GuideWindow : Window, IStudioWindow
{
    private const int Steps = 3;

    /// <summary>In points: with less room than this everything comes closer to the edges.</summary>
    private const double Roomy = 560;

    private readonly Desk _desk;
    private readonly TitleBar _bar = Bar();
    private readonly ContentControl _body = new()
    {
        HorizontalContentAlignment = HorizontalAlignment.Stretch, VerticalContentAlignment = VerticalAlignment.Stretch, IsTabStop = false,
    };

    private readonly Grid _footer = new() { Style = Look("FooterStyle") };
    private GuidePage? _page;
    private bool _hasPractised;

    public GuideWindow(Desk desk)
    {
        _desk = desk;
        var root = new Grid();
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition());
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.Children.Add(_bar);
        root.Children.Add(_body);
        root.Children.Add(_footer);
        Grid.SetRow(_body, 1);
        Grid.SetRow(_footer, 2);
        Content = root;
        Frame = new WindowFrame(this, root, _bar, new SizeInt32(720, 680), new SizeInt32(480, 520), desk.Recorder);
        if (!Motion.IsCalm) _body.ContentTransitions = new TransitionCollection { new EntranceThemeTransition { FromVerticalOffset = 16 } };
        _body.SizeChanged += (_, _) => Fit();

        Go(GuideStep.Welcome);
        Texts.Changed += OnLanguageChanged;
        desk.Tried += OnTried;
        Closed += (_, _) =>
        {
            Texts.Changed -= OnLanguageChanged;
            desk.Tried -= OnTried;
            _page?.Leave();
            _page = null;
            desk.Send(new FromStudio.GuideDone());
        };
    }

    public WindowFrame Frame { get; }

    internal GuideStep Step { get; private set; }

    internal void Go(GuideStep step)
    {
        var isFirst = _page is null;
        _page?.Leave();
        Step = step;
        if (step != GuideStep.Done) _hasPractised = false;
        // This is the one window that is made to be captured, and only while somebody practises.
        Shield.Expose(Frame.Handle, step == GuideStep.Practice);
        Title = T("studio.onboarding.window");
        _page = step switch
        {
            GuideStep.Welcome => new WelcomePage(_desk),
            GuideStep.Keys => new KeysPage(_desk),
            GuideStep.Practice => new PracticePage(_desk),
            _ => new DonePage(_desk, _hasPractised),
        };
        _body.Content = _page;
        Fit();
        ShowFooter();
        if (!isFirst) Speaker.Say(_body, step == GuideStep.Done ? _page.Spoken : $"{StepDots.Spoken((int)step, Steps)}. {_page.Spoken}");
    }

    private void Fit() => _page?.Fit(_body.ActualWidth < Roomy ? 20 : 40);

    private void ShowFooter()
    {
        var dots = new StepDots(Steps);
        if (Step != GuideStep.Done) dots.Show((int)Step);
        List<Button> buttons = [];
        if (Step is GuideStep.Keys or GuideStep.Practice) buttons.Add(TextButton(T("studio.onboarding.back"), () => Go(Step - 1)));
        if (Step != GuideStep.Done) buttons.Add(TextButton(T("studio.onboarding.skip"), () => Go(GuideStep.Done)));
        // Practising leads on by itself.
        var next = Step switch
        {
            GuideStep.Practice => null,
            GuideStep.Done => TextButton(T("action.done"), Close, "AccentButtonStyle"),
            _ => TextButton(T("action.next"), () => Go(Step + 1), "AccentButtonStyle"),
        };
        if (next is not null) buttons.Add(next);
        foreach (var button in buttons) button.MinWidth = 96;
        _footer.Children.Clear();
        _footer.Children.Add(Ends(Step == GuideStep.Done ? new Border() : dots, Row(8, [.. buttons])));
        // The one that leads on has the keyboard, so Enter is all it takes.
        if (next is { } onward) onward.Loaded += (_, _) => onward.Focus(FocusState.Programmatic);
    }

    private void OnTried()
    {
        if (Step != GuideStep.Practice) return;
        _hasPractised = true;
        Go(GuideStep.Done);
        Frame.ComeToFront();
    }

    private void OnLanguageChanged() => Go(Step);
}
