using Screenshot.Studio.Looks;

namespace Screenshot.Studio.Painting;

/// <summary>Everything about a finished image that can glide from one look to the next. Lengths are points of that image.</summary>
/// <param name="Zoom">How large such a point is in the preview.</param>
public readonly record struct Pose(double Zoom, double CornerRadius, Room Room, double Sigma, double OffsetY, double Opacity)
{
    /// <summary>
    /// The most room above and below a sample without a backdrop, and on both sides of it. However much of it is used, the sample keeps
    /// its size.
    /// </summary>
    private const double Margins = 2 * OutputLook.MostShadowRoom;

    /// <summary>Pixels per point of the screen that the sample could be from.</summary>
    private const double Density = 2;

    /// <summary>As large as it can be in a preview of this size.</summary>
    public static Pose Of(OutputLook look, double width, double height)
    {
        const double wide = SamplePicture.Width, high = SamplePicture.Height;
        var room = RoomAround(look);
        var zoom = look.Backdrop is null
            ? Math.Min(width / (wide + Margins), height / (high + Margins))
            : Math.Min(width / (wide + room.Left + room.Right), height / (high + room.Top + room.Bottom));
        return new Pose(
            zoom, look.CornerRadiusFor(wide, high), room, look.Shadow?.Sigma ?? 0, look.Shadow?.OffsetY ?? 0, look.Shadow?.Opacity ?? 0);
    }

    /// <summary>The room that a look leaves around the sample, in points.</summary>
    public static Room RoomAround(OutputLook look) => look.RoomAround(SamplePicture.Width, SamplePicture.Height, Density);

    public static Pose Between(Pose from, Pose to, double share)
    {
        return new Pose(
            Mix(from.Zoom, to.Zoom), Mix(from.CornerRadius, to.CornerRadius),
            new Room(
                Mix(from.Room.Top, to.Room.Top), Mix(from.Room.Left, to.Room.Left),
                Mix(from.Room.Bottom, to.Room.Bottom), Mix(from.Room.Right, to.Room.Right)),
            Mix(from.Sigma, to.Sigma), Mix(from.OffsetY, to.OffsetY), Mix(from.Opacity, to.Opacity));

        double Mix(double one, double other) => one + (other - one) * share;
    }
}
