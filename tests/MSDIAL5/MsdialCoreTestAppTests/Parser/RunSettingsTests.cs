using CompMs.App.MsdialConsole.Parser;
using CompMs.App.MsdialConsole.Process;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Newtonsoft.Json.Linq;
using System;
using System.CommandLine;
using System.IO;
using System.Linq;

namespace MsdialCoreTestAppTests.Parser;

[TestClass]
public sealed class RunSettingsTests
{
    private string _folder = string.Empty;

    [TestInitialize]
    public void Setup() {
        _folder = Path.Combine(Path.GetTempPath(), "RunSettingsTests-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(_folder);
    }

    [TestCleanup]
    public void Cleanup() {
        if (Directory.Exists(_folder)) {
            Directory.Delete(_folder, recursive: true);
        }
    }

    private string MethodFile(params string[] lines) {
        var path = Path.Combine(_folder, "method.txt");
        File.WriteAllLines(path, lines);
        return path;
    }

    [TestMethod]
    public void Read_ResolvesRelativePathsAgainstTheMethodFileFolder() {
        var settings = RunSettings.Read(MethodFile("input: raw", "OUTPUT = results", "Save project: True", "Target m/z: 760.5851"));
        Assert.AreEqual(Path.Combine(_folder, "raw"), settings.Input);
        Assert.AreEqual(Path.Combine(_folder, "results"), settings.Output);
        Assert.AreEqual(true, settings.SaveProject);
        Assert.AreEqual(760.5851f, settings.TargetMz);
    }

    [TestMethod]
    public void Read_KeepsAnAbsolutePath() {
        var absolute = Path.Combine(Path.GetTempPath(), "elsewhere");
        Assert.AreEqual(absolute, RunSettings.Read(MethodFile($"Input: {absolute}")).Input);
    }

    [TestMethod]
    public void Read_AFileWithoutRunSettingsSetsNothing() {
        var settings = RunSettings.Read(MethodFile("Minimum peak height: 1000", "Input:", "# Output: out"));
        Assert.IsNull(settings.Input);
        Assert.IsNull(settings.Output);
        Assert.IsNull(settings.SaveProject);
        Assert.IsNull(settings.TargetMz);
    }

    [DataTestMethod]
    [DataRow("Save project: yes")]
    [DataRow("Target m/z: abc")]
    [DataRow("Target m/z: -5")]
    public void Read_RefusesAValueItCannotUse(string line) {
        var ex = Assert.ThrowsException<MethodFileException>(() => RunSettings.Read(MethodFile(line)));
        CollectionAssert.AreEqual(new[] { line }, ex.UnusableLines.ToArray());
    }

    [TestMethod]
    public void ParameterReader_RecordsRunSettingsAsAppliedNotUnrecognised() {
        var path = MethodFile("Input: raw", "Output: out", "Save project: true", "Target m/z: 300");
        ConfigParser.ReadForLcmsParameter(path);
        var record = JObject.Parse(File.ReadAllText(Path.Combine(_folder, "method.keys.json")));
        Assert.AreEqual(0, ((JArray)record["unrecognised"]!).Count, record.ToString());
        CollectionAssert.AreEquivalent(
            new[] { "Input", "Output", "Save project", "Target m/z" },
            ((JArray)record["applied"]!).Select(token => (string)token!).ToArray());
    }

    [TestMethod]
    public void Template_ShowsTheRunSettingsAsComments() {
        var text = MethodFileTemplate.Create(MethodFileMode.Lcms);
        StringAssert.Contains(text, "# Input: ");
        StringAssert.Contains(text, "# Output: ");
        StringAssert.Contains(text, "# Target m/z: ");
        Assert.IsFalse(MethodFileTemplate.Create(MethodFileMode.Gcms).Contains("Target m/z"));
    }

    private (int Exit, MainProcess.ProcessingRun? Run) Invoke(params string[] args) {
        var root = new RootCommand();
        MainProcess.ProcessingRun? captured = null;
        MainProcess.AddProcessingCommand(root, "lcms", "test", hasTarget: true, run => { captured = run; return 0; });
        var exit = root.Parse(args).Invoke();
        return (exit, captured);
    }

    [TestMethod]
    public void Command_RunsFromTheMethodFileAlone() {
        Directory.CreateDirectory(Path.Combine(_folder, "raw"));
        var path = MethodFile("Input: raw", "Output: out", "Save project: true", "Target m/z: 300");

        var (exit, run) = Invoke("lcms", "-m", path);

        Assert.AreEqual(0, exit);
        Assert.AreEqual(Path.Combine(_folder, "raw"), run!.Input);
        Assert.AreEqual(Path.Combine(_folder, "out"), run.Output);
        Assert.IsTrue(Directory.Exists(run.Output), "The output folder is created.");
        Assert.IsTrue(run.SaveProject);
        Assert.AreEqual(300f, run.TargetMz);
    }

    [TestMethod]
    public void Command_TheCommandLineWinsOverTheMethodFile() {
        Directory.CreateDirectory(Path.Combine(_folder, "raw"));
        var other = Directory.CreateDirectory(Path.Combine(_folder, "other")).FullName;
        var path = MethodFile("Input: raw", "Output: out", "Save project: true", "Target m/z: 300");

        var (exit, run) = Invoke("lcms", "-m", path, "-i", other, "-o", Path.Combine(_folder, "o2"), "-p", "false", "-t", "400");

        Assert.AreEqual(0, exit);
        Assert.AreEqual(other, run!.Input);
        Assert.AreEqual(Path.Combine(_folder, "o2"), run.Output);
        Assert.IsFalse(run.SaveProject);
        Assert.AreEqual(400f, run.TargetMz);
    }

    [TestMethod]
    public void Command_WithoutRunSettingsBehavesAsBefore() {
        var input = Directory.CreateDirectory(Path.Combine(_folder, "raw")).FullName;
        var path = MethodFile("Minimum peak height: 1000");

        var (exit, run) = Invoke("lcms", "-i", input, "-o", Path.Combine(_folder, "out"), "-m", path);

        Assert.AreEqual(0, exit);
        Assert.IsFalse(run!.SaveProject);
        Assert.AreEqual(-1f, run.TargetMz);
        Assert.AreEqual(true, Invoke("lcms", "-i", input, "-o", Path.Combine(_folder, "out"), "-m", path, "-p").Run!.SaveProject);
    }

    [TestMethod]
    public void Command_WithNoInputAnywhereStopsWithExitCode2() {
        var (exit, run) = Invoke("lcms", "-m", MethodFile("Output: out"));
        Assert.AreEqual(2, exit);
        Assert.IsNull(run);
    }

    [TestMethod]
    public void Command_AnUnusableRunSettingStopsWithExitCode2() {
        Directory.CreateDirectory(Path.Combine(_folder, "raw"));
        var (exit, run) = Invoke("lcms", "-m", MethodFile("Input: raw", "Output: out", "Save project: yes"));
        Assert.AreEqual(2, exit);
        Assert.IsNull(run);
    }
}
