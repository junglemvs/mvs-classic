using System;
using System.Diagnostics;
using System.IO;
using System.Windows.Forms;

static class PlayInstalledMods
{
    [STAThread]
    private static int Main()
    {
        string directory = AppDomain.CurrentDomain.BaseDirectory;
        string launcher = Path.Combine(directory, "Play Online or Drop Mod.exe");

        try
        {
            if (!File.Exists(launcher))
                throw new FileNotFoundException("Keep Play Installed Mods beside Play Online or Drop Mod.exe.");

            var start = new ProcessStartInfo(launcher, "--mod-playtest")
            {
                UseShellExecute = false,
                WorkingDirectory = directory
            };
            using (Process.Start(start)) { }
            return 0;
        }
        catch (Exception error)
        {
            MessageBox.Show(error.Message, "Classic Mod Installer", MessageBoxButtons.OK, MessageBoxIcon.Information);
            return 1;
        }
    }
}
