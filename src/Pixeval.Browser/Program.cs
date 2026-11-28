using System;
using System.IO;
using System.Threading.Tasks;
using Avalonia;
using Avalonia.Browser;
using Pixeval;
using Pixeval.I18N;
using Pixeval.Utilities;

internal sealed partial class Program
{
    private static Task Main(string[] args)
    {
        // The language plugin reads directories. Populate the browser's virtual filesystem
        // from the managed bundle before App.Initialize discovers the available cultures.
        var root = Path.Combine(Path.GetTempPath(), "PixevalResources");
        var assembly = typeof(Program).Assembly;
        foreach (var resource in assembly.GetManifestResourceNames())
        {
            var name = resource.Replace('\\', '/');
            if (!name.StartsWith("i18n/", StringComparison.Ordinal))
                continue;
            var path = Path.Combine(root, name);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            using var source = assembly.GetManifestResourceStream(resource)!;
            using var target = File.Create(path);
            source.CopyTo(target);
        }
        I18NManager.CandidatePaths.Add(root);
        return BuildAvaloniaApp()
            .WithPixevalFonts()
#if DEBUG
            .WithDeveloperTools()
#endif
            .StartBrowserAppAsync("out");
    }

    public static AppBuilder BuildAvaloniaApp()
        => AppBuilder.Configure<App>();
}
