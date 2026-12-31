using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Guide;

/// <summary>How far along the user is.</summary>
internal sealed partial class StepDots : Compound
{
    private readonly List<Border> _dots = [];

    public StepDots(int count)
    {
        var row = Row(6);
        for (var index = 0; index < count; index++)
        {
            var dot = new Border { Height = 6, Width = 6, CornerRadius = new CornerRadius(3) };
            _dots.Add(dot);
            row.Children.Add(dot);
        }
        VerticalAlignment = VerticalAlignment.Center;
        Content = row;
    }

    /// <param name="step">Counted from 0.</param>
    public void Show(int step)
    {
        for (var index = 0; index < _dots.Count; index++)
        {
            _dots[index].Width = index == step ? 20 : 6;
            _dots[index].Style = Look(index <= step ? "PassedDotStyle" : "ComingDotStyle");
        }
        AutomationProperties.SetName(this, Spoken(step, _dots.Count));
    }

    /// <summary>The same in words.</summary>
    public static string Spoken(int step, int count) => Texts.Of("studio.onboarding.progress", step + 1, count);
}
