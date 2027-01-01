namespace Screenshot.Studio.Keyboard;

/// <summary>Records one hot key at a time. The others rest meanwhile, or pressing them would take a screenshot.</summary>
/// <param name="pause">Lets the other hot keys rest, or work again.</param>
/// <param name="choose">Gets the new keys, or nothing for none.</param>
public sealed class KeyRecorder(Action<bool> pause, Action<HotKeySlot, HotKey?> choose)
{
    private const ushort Backspace = 0x08;
    private const ushort Tab = 0x09;
    private const ushort Escape = 0x1B;
    private const ushort Delete = 0x2E;

    /// <summary>Something that the windows show has changed.</summary>
    public event Action? Changed;

    /// <summary>What a hot key is being recorded for.</summary>
    public HotKeySlot? Slot { get; private set; }

    /// <summary>The modifiers that are held down right now.</summary>
    public Modifiers Held { get; private set; }

    /// <summary>What is wrong with the keys that were just pressed.</summary>
    public Refusal Refusal { get; private set; }

    public void Start(HotKeySlot slot)
    {
        if (Slot == slot) return;
        if (Slot is null) pause(true);
        (Slot, Held, Refusal) = (slot, Modifiers.None, Refusal.None);
        Changed?.Invoke();
    }

    public void Stop()
    {
        if (Slot is null) return;
        (Slot, Held, Refusal) = (null, Modifiers.None, Refusal.None);
        pause(false);
        Changed?.Invoke();
    }

    public void Hold(Modifiers modifiers)
    {
        if (Slot is null || Held == modifiers) return;
        Held = modifiers;
        Changed?.Invoke();
    }

    /// <summary>Returns whether the keys were meant for the recorder.</summary>
    public bool Press(HotKey key)
    {
        if (Slot is not { } slot) return false;
        switch (key)
        {
            // Takes the keyboard to the next control, as everywhere else.
            case { Modifiers: Modifiers.None or Modifiers.Shift, Key: Tab }:
                Stop();
                return false;
            case { Modifiers: Modifiers.None, Key: Escape }:
                Stop();
                return true;
            case { Modifiers: Modifiers.None, Key: Backspace or Delete }:
                Finish(slot, null);
                return true;
        }
        if (KeyRules.Check(key) is not Refusal.None and var refusal)
        {
            Refusal = refusal;
            Changed?.Invoke();
        }
        else
        {
            Finish(slot, key);
        }
        return true;
    }

    private void Finish(HotKeySlot slot, HotKey? key)
    {
        // First of all, so that the other program never takes the old one again.
        choose(slot, key);
        Stop();
    }
}
