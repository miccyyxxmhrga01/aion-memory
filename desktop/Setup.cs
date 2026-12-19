using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Windows.Forms;

[assembly: AssemblyTitle("Aion Setup")]
[assembly: AssemblyProduct("Aion Memory")]
[assembly: AssemblyVersion("1.0.0.0")]

internal static class Setup
{
    private static void Shortcut(Environment.SpecialFolder location, string executable)
    {
        string path = Path.Combine(Environment.GetFolderPath(location), "Aion.lnk");
        dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
        dynamic link = shell.CreateShortcut(path);
        if (File.Exists(path) && !String.Equals((string)link.TargetPath, executable, StringComparison.OrdinalIgnoreCase))
            return;
        link.TargetPath = executable;
        link.WorkingDirectory = Path.GetDirectoryName(executable);
        link.Description = "Aion Memory";
        link.IconLocation = executable + ",0";
        link.Save();
    }

    [STAThread]
    private static int Main(string[] args)
    {
        Application.EnableVisualStyles();
        bool quiet = Array.IndexOf(args, "--quiet") >= 0;
        string folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                                     "Programs", "Aion");
        string app = Path.Combine(folder, "Aion.exe");
        try
        {
            if (!quiet && MessageBox.Show("Install Aion for this account and add Desktop and Start menu shortcuts?\n\n" +
                folder, "Aion Setup", MessageBoxButtons.OKCancel, MessageBoxIcon.Information) != DialogResult.OK)
                return 0;
            if (Directory.Exists(folder) && Directory.GetFileSystemEntries(folder).Length > 0 &&
                !File.Exists(Path.Combine(folder, "runtime", "Lib", "site-packages", "aion_memory", "desktop.py")))
                throw new IOException("A different app already uses " + folder);
            if (Process.GetProcessesByName("Aion").Length != 0)
                throw new IOException("Please close Aion before installing an update.");
            // Check before extracting anything. A background worker can still
            // be using the embedded runtime after the desktop window closes.
            string runtime = Path.Combine(folder, "runtime", "python.exe");
            if (File.Exists(runtime))
            {
                try { using (File.Open(runtime, FileMode.Open, FileAccess.Write, FileShare.None)) { } }
                catch (IOException)
                {
                    throw new IOException("Aion's background runtime is still in use. Wait for jobs to finish, " +
                        "then sign out and back in and run Setup before opening Aion.");
                }
            }
            using (var data = Assembly.GetExecutingAssembly().GetManifestResourceStream("Aion.zip"))
            using (var zip = new ZipArchive(data, ZipArchiveMode.Read))
            {
                foreach (var entry in zip.Entries)
                {
                    string target = Path.GetFullPath(Path.Combine(folder, entry.FullName));
                    if (!target.StartsWith(folder + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase))
                        throw new InvalidDataException("Unexpected package path.");
                    Directory.CreateDirectory(Path.GetDirectoryName(target));
                    entry.ExtractToFile(target, true);
                }
            }
            Shortcut(Environment.SpecialFolder.Programs, app);
            Shortcut(Environment.SpecialFolder.DesktopDirectory, app);
            if (!quiet) Process.Start(app);
            return 0;
        }
        catch (Exception ex)
        {
            if (!quiet) MessageBox.Show(ex.Message, "Aion Setup", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }
}
