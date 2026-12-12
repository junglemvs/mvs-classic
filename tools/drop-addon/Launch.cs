using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;

internal static class Launch
{
    private static readonly string Root = AppDomain.CurrentDomain.BaseDirectory;
    private static readonly string OfficialLauncher = Path.Combine(Root, "MVSC Launcher.exe");
    private static readonly string OfficialGame = Path.Combine(Root, "game", "MVS Classic.exe");
    private static readonly string Runtime = Path.Combine(Root, "mod-runtime", "MVS Classic.exe");

    [STAThread]
    private static int Main(string[] args)
    {
        try
        {
            string key;
            using (var sha = SHA256.Create())
                key = BitConverter.ToString(sha.ComputeHash(Encoding.UTF8.GetBytes(Root.ToUpperInvariant())));
            using (var mutex = new Mutex(false, @"Local\MvsStockOrMod-" + key))
            {
                bool acquired;
                try { acquired = mutex.WaitOne(0); }
                catch (AbandonedMutexException) { acquired = true; }
                if (!acquired) return 0;
                try
                {
                    if (!File.Exists(OfficialLauncher) || !File.Exists(OfficialGame))
                        throw new InvalidOperationException("Extract this add-on into the folder that contains the official MVSC Launcher.exe.");
                    if (args.Length == 0) StartStock();
                    else if (args.Length == 2 && args[0] == "--return-from-mod")
                    {
                        WaitForModExit(args[1]);
                        StartStock();
                    }
                    else StartMod(args.Length == 1 && args[0] == "--mod-playtest" ? new string[0] : args);
                    return 0;
                }
                finally { mutex.ReleaseMutex(); }
            }
        }
        catch (Exception error)
        {
            MessageBox.Show(error.Message, "MVS Classic", MessageBoxButtons.OK, MessageBoxIcon.Information);
            return 1;
        }
    }

    private static void WaitForModExit(string value)
    {
        int id;
        if (!int.TryParse(value, out id) || id <= 0)
            throw new InvalidOperationException("Invalid Mod Playtest process ID.");
        Process process;
        try { process = Process.GetProcessById(id); }
        catch (ArgumentException) { return; } // The playtest may have exited before the bridge started.
        using (process)
        {
            if (process.HasExited) return;
            string image;
            try { image = process.MainModule.FileName; }
            catch (InvalidOperationException) { if (process.HasExited) return; throw; }
            catch (System.ComponentModel.Win32Exception) { if (process.HasExited) return; throw; }
            if (!string.Equals(image, Runtime, StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException("The return request did not come from Mod Playtest.");
            process.WaitForExit();
        }
    }

    private static void StartStock()
    {
        if (IsRunning(OfficialGame) || IsRunning(OfficialLauncher)) return;
        using (var update = Start(OfficialGame, "--update-now"))
        {
            update.WaitForExit();
            // Exit 0 hands off to the verified installer, which reopens the official launcher.
            if (update.ExitCode == 0) return;
            // Exit 3 means the installed release is current. On an update error, show the launcher.
            using (Start(OfficialLauncher, update.ExitCode == 3 ? "--play" : "")) { }
        }
    }

    private static void StartMod(string[] paths)
    {
        if (!File.Exists(Runtime))
            throw new InvalidOperationException("The add-on's mod-runtime folder is missing. Extract the complete add-on.");
        if (IsRunning(Runtime))
            throw new InvalidOperationException("Close the mod playtest before dropping in a new mod.");

        var mods = new List<string>();
        foreach (var path in paths)
        {
            var file = Path.GetFullPath(path);
            if (!File.Exists(file) || !IsMod(file))
                throw new InvalidOperationException("Drop .mvschar, .mvsskins, .mvsperks, or .tune.json files on the launcher.");
            mods.Add(Quote(file));
        }

        var data = Path.Combine(Root, "Mod Playtest", "data");
        var store = Path.Combine(data, "store");
        var manifest = Path.Combine(store, "store.json");
        if (!File.Exists(manifest))
        {
            if (Compatibility(OfficialGame) != Compatibility(Runtime))
                throw new InvalidOperationException("This mod runtime needs an update for the installed official release.");
            var source = Path.Combine(OfficialDataRoot(), "store");
            var original = Path.Combine(source, "store.json");
            if (!File.Exists(original))
                throw new InvalidOperationException("Finish setup in the official launcher, then drop the mod again.");
            Directory.CreateDirectory(store);
            foreach (var name in StoreFiles(original))
                File.Copy(Path.Combine(source, name), Path.Combine(store, name), true);
            File.Copy(original, manifest + ".part", true);
            File.Move(manifest + ".part", manifest);
        }
        using (Start(Runtime, "--play --data " + Quote(data) + " --store " + Quote(store) + " " + string.Join(" ", mods))) { }
    }

    private static IEnumerable<string> StoreFiles(string manifest)
    {
        var json = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(File.ReadAllText(manifest));
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        names.Add((string)json["catalog"]);
        foreach (var item in ((Dictionary<string, object>)json["kinds"]).Values)
        {
            var name = (string)((Dictionary<string, object>)item)["file"];
            names.Add(name);
            if (File.Exists(Path.Combine(Path.GetDirectoryName(manifest), name + ".deps")))
                names.Add(name + ".deps");
        }
        foreach (var name in names)
        {
            if (string.IsNullOrEmpty(name) || name != Path.GetFileName(name) || name == "." || name == "..")
                throw new InvalidOperationException("The official store lists an invalid file name.");
            yield return name;
        }
    }

    private static string OfficialDataRoot()
    {
        var standard = Path.Combine(Root, "data");
        var settings = Path.Combine(standard, "settings.json");
        if (!File.Exists(settings)) return standard;
        try
        {
            var json = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(File.ReadAllText(settings));
            object section;
            if (!json.TryGetValue("launcher", out section)) return standard;
            var launcher = section as Dictionary<string, object>;
            object configured;
            if (launcher != null && (launcher.TryGetValue("data_root", out configured) || launcher.TryGetValue("dataRoot", out configured)))
            {
                var value = configured as string;
                if (!string.IsNullOrEmpty(value)) return Path.GetFullPath(value);
            }
        }
        catch (ArgumentException) { }
        return standard;
    }

    private static bool IsMod(string path)
    {
        foreach (var extension in new[] { ".mvschar", ".mvsskins", ".mvsperks", ".tune.json" })
            if (path.EndsWith(extension, StringComparison.OrdinalIgnoreCase)) return true;
        return false;
    }

    private static bool IsRunning(string file)
    {
        foreach (var process in Process.GetProcessesByName(Path.GetFileNameWithoutExtension(file)))
        {
            using (process)
            {
                try
                {
                    if (string.Equals(process.MainModule.FileName, file, StringComparison.OrdinalIgnoreCase))
                        return true;
                }
                catch (InvalidOperationException) { }
                catch (System.ComponentModel.Win32Exception) { }
            }
        }
        return false;
    }

    private static string Compatibility(string exe)
    {
        var info = Info(exe, "--compat-id");
        info.RedirectStandardOutput = true;
        using (var process = Process.Start(info))
        {
            var result = process.StandardOutput.ReadToEnd().Trim();
            process.WaitForExit();
            if (process.ExitCode != 0 || result.Length == 0)
                throw new InvalidOperationException("Could not read the build's compatibility ID.");
            return result;
        }
    }

    private static Process Start(string exe, string args) { return Process.Start(Info(exe, args)); }

    private static ProcessStartInfo Info(string exe, string args)
    {
        return new ProcessStartInfo(exe, args) {
            WorkingDirectory = Path.GetDirectoryName(exe), UseShellExecute = false, CreateNoWindow = true
        };
    }

    private static string Quote(string path) { return "\"" + path + "\""; }
}
