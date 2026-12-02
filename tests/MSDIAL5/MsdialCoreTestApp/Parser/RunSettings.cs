using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;

namespace CompMs.App.MsdialConsole.Parser;

/// <summary>
/// What a processing command runs on and where it writes: the input, the output folder, whether a
/// project is saved and the target m/z. Each can be written in the method file or given on the
/// command line; the command line wins.
/// </summary>
/// <remarks>
/// WHY THESE ARE IN THE METHOD FILE TOO. On a Linux server a run is usually started by a scheduler
/// or a script, and the one file that describes it is the thing that gets kept, copied and
/// reviewed. With these four keys a method file describes a whole run, and
/// <c>MSDIALCUI lcms -m run.txt</c> is the complete command.
///
/// NOTHING CHANGES FOR AN EXISTING METHOD FILE. None of the four keys was read before, so a file
/// without them runs exactly as it did, with -i and -o on the command line as before. A file that
/// already had a line spelled like one of them had it reported as having no effect; it now takes
/// effect, and only when the command line does not give the same setting.
///
/// RELATIVE PATHS are resolved against the folder of the method file, the rule every other path in
/// a method file follows, so a run folder can be moved or copied as a whole.
/// </remarks>
public sealed class RunSettings
{
    public const string InputKey = "Input";
    public const string OutputKey = "Output";
    public const string SaveProjectKey = "Save project";
    public const string TargetMzKey = "Target m/z";

    private static readonly HashSet<string> Keys = new HashSet<string>(StringComparer.OrdinalIgnoreCase) {
        InputKey, OutputKey, SaveProjectKey, TargetMzKey,
    };

    /// <summary>The input folder or analysis-file list, as a full path; null when the file does not set it.</summary>
    public string? Input { get; private set; }

    /// <summary>The output folder, as a full path; null when the file does not set it.</summary>
    public string? Output { get; private set; }

    public bool? SaveProject { get; private set; }

    public float? TargetMz { get; private set; }

    /// <summary>True for a key this class reads, so the parameter readers do not report it as having no effect.</summary>
    public static bool IsKey(string key) => Keys.Contains(key.Trim());

    /// <summary>
    /// Reads the run settings of a method file. Every other line is left to the parameter readers.
    /// </summary>
    /// <exception cref="MethodFileException">A run setting has a value that cannot be used.</exception>
    public static RunSettings Read(string methodFile) {
        var settings = new RunSettings();
        var folder = Path.GetDirectoryName(Path.GetFullPath(methodFile)) ?? string.Empty;
        var unusable = new List<string>();
        foreach (var line in File.ReadLines(methodFile, Encoding.UTF8)) {
            ConfigParser.ReadFieldValues(line, out var key, out var value, out var isReadable);
            if (!isReadable || value.Length == 0 || !IsKey(key)) {
                continue;
            }
            switch (key.Trim().ToLowerInvariant()) {
                case "input":
                    settings.Input = Path.GetFullPath(Path.Combine(folder, value));
                    break;
                case "output":
                    settings.Output = Path.GetFullPath(Path.Combine(folder, value));
                    break;
                case "save project":
                    if (bool.TryParse(value, out var save)) {
                        settings.SaveProject = save;
                    }
                    else {
                        unusable.Add($"{key}: {value}");
                    }
                    break;
                case "target m/z":
                    if (float.TryParse(value, NumberStyles.Float, CultureInfo.InvariantCulture, out var mz) && mz > 0) {
                        settings.TargetMz = mz;
                    }
                    else {
                        unusable.Add($"{key}: {value}");
                    }
                    break;
            }
        }
        if (unusable.Count > 0) {
            throw new MethodFileException(
                $"Method file '{Path.GetFileName(methodFile)}': these run settings cannot be used: {string.Join("; ", unusable)}. 'Save project' is true or false, and 'Target m/z' is a positive number.",
                unusable);
        }
        return settings;
    }
}
