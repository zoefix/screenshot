using Screenshot.Studio.Messages;

namespace Screenshot.Studio.Translation;

/// <summary>What it takes to get from one state to the next.</summary>
public sealed partial class ModelSetup
{
    private bool HasConsent(ModelWay way) =>
        way.Host is { } host && (way.IsOnThisComputer || ModelConsent.Of(preferences).Includes(host));

    private void KeepDraft()
    {
        var draft = Draft;
        Draft = null;
        draft?.Invoke();
    }

    /// <summary>Nothing is known there yet.</summary>
    private void MoveTo(ModelPlace? place)
    {
        _turn.Cancel();
        if (place != _place) (Phase, Problem) = (ModelPhase.Idle, null);
        (_place, Models, HasAnswered, HasKey, Seconds) = (place, [], false, null, null);
    }

    private void Turn(ModelPhase phase, ModelProblem? problem = null)
    {
        (Phase, Problem) = (phase, problem);
        Changed?.Invoke();
    }

    private void AskAbout(string host)
    {
        AsksAboutHost = host;
        Changed?.Invoke();
    }

    /// <summary>From here on the field for the key is empty.</summary>
    private void Send(ModelAccess access)
    {
        (_sent, _typed) = (access.Key, "");
        Run(token => GetModels(access, token));
    }

    private async Task<KeyAnswer?> Ask(KeyAction action, ModelAccess access, CancellationToken token)
    {
        var answer = await desk.Ask(action, access, token);
        // It may have come at the very moment in which the user has changed their mind.
        token.ThrowIfCancellationRequested();
        return answer;
    }

    /// <summary>It is no use to go on with this key, and another one must not be typed behind it.</summary>
    private void Fail(ModelProblem problem)
    {
        if (problem.IsAboutKey) (_typed, _sent) = ("", "");
        Turn(ModelPhase.Failed, problem);
        if (_isAwaited) Finished?.Invoke();
    }

    /// <param name="check">Null when there was no answer at all.</param>
    private void Finish(ModelCheck? check)
    {
        if ((check is null ? new ModelProblem(ProblemKind.NoAnswer) : check.Problem) is { } problem)
        {
            Fail(problem);
            return;
        }
        Turn(ModelPhase.Ready);
        if (_isAwaited) Finished?.Invoke();
    }

    /// <summary>Gets the list, which tells at the same time whether the key is right. Only then that is kept.</summary>
    private async Task GetModels(ModelAccess access, CancellationToken token)
    {
        Turn(ModelPhase.Busy);
        var answer = await Ask(KeyAction.Check, access with { Model = ModelChoice.None }, token);
        HasKey = answer?.IsKept ?? HasKey;
        if (answer?.Check is not { Problem: null } check)
        {
            Finish(answer?.Check);
            return;
        }
        if (access.Key.Length > 0)
        {
            HasKey = (await Ask(KeyAction.Keep, access, token))?.IsKept ?? false;
            if (HasKey == false)
            {
                Turn(ModelPhase.Unkept);
                Finished?.Invoke();
                return;
            }
            _sent = "";
        }
        (Models, HasAnswered) = (check.Models, true);
        Compare(access.Model);
        Finish(check);
    }

    private void Run(Func<CancellationToken, Task> steps)
    {
        _turn.Cancel();
        _turn = new CancellationTokenSource();
        Work = Follow(steps, _turn.Token);

        static async Task Follow(Func<CancellationToken, Task> steps, CancellationToken token)
        {
            try
            {
                await steps(token);
            }
            catch (OperationCanceledException) when (token.IsCancellationRequested)
            {
                // The user wants something else by now.
            }
        }
    }

    /// <summary>Whoever copies a key often gets a line break or quotes with it.</summary>
    private static string Clean(string key) => key.Trim().Trim('"', '\'').Trim();
}
