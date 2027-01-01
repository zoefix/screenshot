using Screenshot.Studio.Messages;

namespace Screenshot.Studio.Resident;

/// <summary>The way to the program that stays open, or to something that behaves like it.</summary>
internal interface ILink
{
    void Send(FromStudio message);
}
