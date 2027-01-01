using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Microsoft.UI.Xaml.Shapes;
using Screenshot.Studio.Desktop;
using Windows.Foundation;
using Windows.UI;

namespace Screenshot.Studio.Reading;

/// <summary>A light that passes over a picture for as long as somebody reads it. It has a color, because many pictures are white.</summary>
internal sealed class Beam
{
    /// <summary>Compared with the width of the picture.</summary>
    private const double Breadth = 0.4;

    private const double Strength = 0.34;
    private static readonly TimeSpan s_pass = TimeSpan.FromMilliseconds(1100);

    private readonly LinearGradientBrush _brush = new();
    private Storyboard? _passing;

    public Beam() => Element = new Rectangle { Fill = _brush, IsHitTestVisible = false, Visibility = Visibility.Collapsed };

    /// <summary>As large as the picture.</summary>
    public Rectangle Element { get; }

    public bool IsShown => Element.Visibility == Visibility.Visible;

    public void Show(bool isShown)
    {
        if (isShown == IsShown) return;
        Element.Visibility = isShown ? Visibility.Visible : Visibility.Collapsed;
        _passing?.Stop();
        _passing = null;
        if (!isShown) return;

        var accent = Computer.Accent;
        _brush.GradientStops.Clear();
        foreach (var (place, strength) in new[] { (0.0, 0.0), (0.5, Strength), (1.0, 0.0) })
        {
            var color = Color.FromArgb((byte)Math.Round(strength * 255), accent.R, accent.G, accent.B);
            _brush.GradientStops.Add(new GradientStop { Offset = place, Color = color });
        }
        // Without movement it lies in the middle and waits there.
        const double middle = (1 - Breadth) / 2;
        (_brush.StartPoint, _brush.EndPoint) = (OnTheWay(middle), OnTheWay(middle + Breadth));
        if (Motion.IsCalm) return;
        _passing = new Storyboard { Children = { Pass("StartPoint", -Breadth), Pass("EndPoint", 0) } };
        _passing.Begin();
    }

    /// <summary>From one side of the picture to the other, and a little downwards.</summary>
    private static Point OnTheWay(double share) => new(share, 0.35 + 0.3 * share);

    private PointAnimation Pass(string property, double from)
    {
        var pass = new PointAnimation
        {
            From = OnTheWay(from), To = OnTheWay(from + 1 + Breadth), Duration = s_pass, RepeatBehavior = RepeatBehavior.Forever,
            EnableDependentAnimation = true,
        };
        Storyboard.SetTarget(pass, _brush);
        Storyboard.SetTargetProperty(pass, property);
        return pass;
    }
}
