using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.History;
using Windows.Foundation;

namespace Screenshot.Studio.Reading;

/// <summary>Rectangles with round corners, as many as it takes, for a single path.</summary>
internal static class Figures
{
    /// <param name="areas">None of them may be empty.</param>
    public static PathGeometry Of(IEnumerable<Light> areas)
    {
        var geometry = new PathGeometry { FillRule = FillRule.Nonzero };
        foreach (var area in areas) geometry.Figures.Add(Around(area));
        return geometry;
    }

    /// <summary>A large one with holes, which must not lie on each other.</summary>
    public static PathGeometry Without(Light whole, IEnumerable<Light> holes)
    {
        var geometry = Of(holes.Prepend(whole));
        geometry.FillRule = FillRule.EvenOdd;
        return geometry;
    }

    private static PathFigure Around(Light shape)
    {
        var area = shape.Area;
        var round = Math.Clamp(shape.Radius, 0, Math.Min(area.Width, area.Height) / 2);
        var figure = new PathFigure { StartPoint = new Point(area.Left + round, area.Top), IsClosed = true, IsFilled = true };
        Side(area.Right - round, area.Top, area.Right, area.Top + round);
        Side(area.Right, area.Bottom - round, area.Right - round, area.Bottom);
        Side(area.Left + round, area.Bottom, area.Left, area.Bottom - round);
        Side(area.Left, area.Top + round, area.Left + round, area.Top);
        return figure;

        // Along an edge, and around the corner at its end.
        void Side(double x, double y, double nextX, double nextY)
        {
            figure.Segments.Add(new LineSegment { Point = new Point(x, y) });
            if (round <= 0) return;
            figure.Segments.Add(new ArcSegment
            {
                Point = new Point(nextX, nextY), Size = new Size(round, round), SweepDirection = SweepDirection.Clockwise,
            });
        }
    }
}
