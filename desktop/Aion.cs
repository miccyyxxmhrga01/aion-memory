using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

[assembly: AssemblyTitle("Aion")]
[assembly: AssemblyProduct("Aion Memory")]
[assembly: AssemblyVersion("1.0.0.0")]

internal sealed class VaultPaths
{
    public string vault { get; set; }
    public string starter { get; set; }

    private static bool Valid(string folder)
    {
        if (String.IsNullOrWhiteSpace(folder)) return false;
        return (File.Exists(Path.Combine(folder, "Memory Index.md")) &&
                Directory.Exists(Path.Combine(folder, "Memories")) &&
                Directory.Exists(Path.Combine(folder, "Sessions"))) ||
               (Directory.Exists(Path.Combine(folder, "01_Core_Memory")) &&
                Directory.Exists(Path.Combine(folder, "02_Episodic_Logs")) &&
                Directory.Exists(Path.Combine(folder, "03_Entities")));
    }

    public static VaultPaths Select(string[] args, string profile)
    {
        string forced = args.Length == 2 && args[0] == "--vault"
            ? args[1] : Environment.GetEnvironmentVariable("OBSIDIAN_VAULT_PATH");
        bool choose = args.Length == 1 && args[0] == "--choose-vault";
        if (!choose && !String.IsNullOrWhiteSpace(forced))
        {
            if (!Valid(forced)) throw new IOException("The selected Aion vault is unavailable.");
            return new VaultPaths { vault = Path.GetFullPath(forced) };
        }

        var serializer = new JavaScriptSerializer();
        var file = Path.Combine(profile, "vaults.json");
        var paths = File.Exists(file)
            ? serializer.Deserialize<VaultPaths>(File.ReadAllText(file))
            : new VaultPaths {
                vault = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments),
                                     "Obsidian Vault", "AI Memory")
            };
        if (!choose && Valid(paths.vault)) return paths;
        using (var picker = new FolderBrowserDialog())
        {
            picker.Description = "Select your AI Memory folder or an existing Aion starter vault.";
            picker.ShowNewFolderButton = false;
            while (picker.ShowDialog() == DialogResult.OK)
            {
                if (Valid(picker.SelectedPath))
                {
                    paths.vault = picker.SelectedPath;
                    File.WriteAllText(file, serializer.Serialize(paths));
                    return paths;
                }
                MessageBox.Show("Select the folder with Memory Index.md, Memories and Sessions, or an Aion starter vault.",
                                "Aion", MessageBoxButtons.OK, MessageBoxIcon.Information);
            }
        }
        return null;
    }
}

// A request and its response each occupy one line. Binary bodies are base64.
// No listener, fixed port, remote server, or browser-to-host scripting bridge.
internal sealed class Worker : IDisposable
{
    private readonly Process process;
    private readonly SemaphoreSlim gate = new SemaphoreSlim(1, 1);
    private bool closing;

    public Worker(VaultPaths paths)
    {
        string home = AppDomain.CurrentDomain.BaseDirectory;
        var info = new ProcessStartInfo(Path.Combine(home, "runtime", "python.exe"),
                                        "-B -u -m aion_memory.desktop") {
            WorkingDirectory = home, UseShellExecute = false, CreateNoWindow = true,
            RedirectStandardInput = true, RedirectStandardOutput = true, RedirectStandardError = true
        };
        info.EnvironmentVariables["OBSIDIAN_VAULT_PATH"] = paths.vault;
        info.EnvironmentVariables["AION_DESKTOP_STARTER"] = paths.starter ?? "";
        process = Process.Start(info);
        process.BeginErrorReadLine();
    }

    public async Task<string[]> Request(string method, string path, byte[] content)
    {
        await gate.WaitAsync();
        try
        {
            if (closing || process.HasExited) throw new IOException("The memory worker has stopped.");
            string frame = method + "\t" + path + "\t" + Convert.ToBase64String(content);
            await process.StandardInput.WriteLineAsync(frame);
            string reply = await process.StandardOutput.ReadLineAsync();
            if (reply == null) throw new IOException("No reply from the memory worker.");
            return reply.Split('\t');
        }
        finally { gate.Release(); }
    }

    public void Dispose()
    {
        closing = true;
        // EOF lets any in-flight atomic write finish before Python exits.
        try { process.StandardInput.Close(); } catch (IOException) { }
        process.WaitForExit(2500);
        process.Dispose();
    }
}

internal sealed class MainWindow : Form
{
    private const string Origin = "https://aion.local";
    private readonly WebView2 view = new WebView2();
    private readonly Dictionary<string, string> files = new Dictionary<string, string>();
    private readonly Worker worker;
    private readonly string profile;

    [DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int value, int size);

    public MainWindow(Worker backend, string userProfile)
    {
        worker = backend;
        profile = userProfile;
        Text = "Aion";
        Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        BackColor = Color.FromArgb(6, 9, 17);
        // WinForms can center on a different monitor from PrimaryScreen.
        // Size and position the window using the same monitor's working area.
        var area = Screen.FromPoint(Cursor.Position).WorkingArea;
        StartPosition = FormStartPosition.Manual;
        MinimumSize = new Size(Math.Min(760, area.Width), Math.Min(580, area.Height));
        Size = new Size(Math.Min(1440, area.Width - 36), Math.Min(940, area.Height - 32));
        Location = new Point(area.Left + (area.Width - Width) / 2,
                             area.Top + (area.Height - Height) / 2);
        if (area.Width <= 1024 || area.Height <= 800) WindowState = FormWindowState.Maximized;
        view.Dock = DockStyle.Fill;
        view.DefaultBackgroundColor = BackColor;
        Controls.Add(view);
        int dark = 1;
        DwmSetWindowAttribute(Handle, 20, ref dark, sizeof(int));
        Shown += Initialize;
    }

    private async void Initialize(object sender, EventArgs args)
    {
        try
        {
            string assets = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "ui");
            if (!File.Exists(Path.Combine(assets, "index.html")))
                throw new IOException("The dashboard assets are missing. Reinstall Aion.");
            var environment = await CoreWebView2Environment.CreateAsync(null, Path.Combine(profile, "WebView2"));
            if (IsDisposed) return;
            await view.EnsureCoreWebView2Async(environment);
            var core = view.CoreWebView2;
            core.Settings.IsStatusBarEnabled = false;
            core.Settings.AreHostObjectsAllowed = false;
            core.Settings.IsWebMessageEnabled = false;
            core.Settings.IsZoomControlEnabled = true;
            // Map only packaged files. One handler owns both the UI and API
            // so the WebView2 folder mapper cannot swallow an API fetch.
            files["/index.html"] = Path.Combine(assets, "index.html");
            foreach (string file in Directory.GetFiles(Path.Combine(assets, "assets")))
                files["/assets/" + Path.GetFileName(file)] = file;
            core.AddWebResourceRequestedFilter(Origin + "/*", CoreWebView2WebResourceContext.All);
            core.WebResourceRequested += HandleRequest;
            core.NavigationStarting += (s, e) => {
                if (!e.Uri.StartsWith(Origin + "/", StringComparison.OrdinalIgnoreCase)) e.Cancel = true;
            };
            core.NewWindowRequested += (s, e) => {
                e.Handled = true;
                Uri url;
                if (e.IsUserInitiated && Uri.TryCreate(e.Uri, UriKind.Absolute, out url) &&
                    (url.Scheme == "https" || url.Scheme == "http") && url.Host != "aion.local")
                    Process.Start(new ProcessStartInfo(url.AbsoluteUri) { UseShellExecute = true });
            };
            core.Navigate(Origin + "/index.html");
            // Start only from the desktop window. The runner owns a per-user
            // lock and outlives the window so queued work can finish.
            var appDir = AppDomain.CurrentDomain.BaseDirectory;
            var runner = new ProcessStartInfo(Path.Combine(appDir, "runtime", "python.exe"),
                                              "-I -B -m aion_memory.team_runner") {
                WorkingDirectory = appDir, UseShellExecute = false, CreateNoWindow = true
            };
            using (Process.Start(runner)) { }
            view.Focus();
        }
        catch (Exception ex)
        {
            if (IsDisposed) return;
            MessageBox.Show(this, "Aion could not open its window. Check that Microsoft Edge WebView2 is installed.\n\n" +
                            ex.Message, "Aion", MessageBoxButtons.OK, MessageBoxIcon.Error);
            Close();
        }
    }

    private static string MimeType(string path)
    {
        switch (Path.GetExtension(path))
        {
            case ".html": return "text/html; charset=utf-8";
            case ".js": return "text/javascript; charset=utf-8";
            case ".css": return "text/css; charset=utf-8";
            case ".svg": return "image/svg+xml";
            case ".woff2": return "font/woff2";
            case ".glb": return "model/gltf-binary";
            default: return "application/octet-stream";
        }
    }

    private async void HandleRequest(object sender, CoreWebView2WebResourceRequestedEventArgs e)
    {
        var pending = e.GetDeferral();
        try
        {
            var request = e.Request;
            var uri = new Uri(request.Uri);
            if (uri.GetLeftPart(UriPartial.Authority) != Origin)
                throw new InvalidOperationException();
            if (!uri.AbsolutePath.StartsWith("/api/", StringComparison.Ordinal))
            {
                string file;
                if (request.Method == "GET" && files.TryGetValue(uri.AbsolutePath, out file))
                {
                    e.Response = view.CoreWebView2.Environment.CreateWebResourceResponse(
                        new MemoryStream(File.ReadAllBytes(file)), 200, "OK",
                        "Content-Type: " + MimeType(file) + "\r\nCache-Control: no-store");
                }
                else e.Response = view.CoreWebView2.Environment.CreateWebResourceResponse(
                    new MemoryStream(), 404, "Not Found", "Content-Type: text/plain");
                return;
            }
            byte[] data;
            using (var stream = new MemoryStream())
            {
                var body = request.Content;
                if (body != null) body.CopyTo(stream);
                data = stream.ToArray();
            }
            var response = await worker.Request(request.Method, uri.PathAndQuery, data);
            if (IsDisposed) return;
            int status = Int32.Parse(response[0]);
            e.Response = view.CoreWebView2.Environment.CreateWebResourceResponse(
                new MemoryStream(Convert.FromBase64String(response[2])), status,
                status < 400 ? "OK" : "Error", "Content-Type: " + response[1] + "\r\nCache-Control: no-store");
        }
        catch (Exception)
        {
            if (IsDisposed) return;
            var error = System.Text.Encoding.UTF8.GetBytes(
                "{\"detail\":\"Cannot reach Aion. Check the vault folder and reopen the app.\"}");
            e.Response = view.CoreWebView2.Environment.CreateWebResourceResponse(
                new MemoryStream(error), 503, "Unavailable", "Content-Type: application/json");
        }
        finally { pending.Complete(); }
    }
}

internal static class Program
{
    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern bool ShowWindow(IntPtr hwnd, int command);

    [STAThread]
    private static void Main(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        bool first;
        using (var mutex = new Mutex(true, @"Local\Aion.Memory.Desktop", out first))
        {
            if (!first)
            {
                foreach (var instance in Process.GetProcessesByName("Aion"))
                {
                    var handle = instance.MainWindowHandle;
                    if (handle == IntPtr.Zero) continue;
                    if (IsIconic(handle)) ShowWindow(handle, 9);
                    SetForegroundWindow(handle);
                    break;
                }
                return;
            }
            try
            {
                var profile = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Aion");
                Directory.CreateDirectory(profile);
                var paths = VaultPaths.Select(args, profile);
                if (paths == null) return;
                using (var worker = new Worker(paths))
                using (var main = new MainWindow(worker, profile))
                    Application.Run(main);
            }
            catch (Exception ex)
            {
                MessageBox.Show("Aion could not start.\n\n" + ex.Message, "Aion",
                                MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }
    }
}
